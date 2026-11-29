"""DLL test bench: offline web app that tests every LabVIEW DLL from Python.

    python testbench/server.py            then open http://localhost:8765

Standard library only (no install, no internet). For each library it:
  * finds the DLL / .so for this platform and reads its version,
  * runs the condition tests (the library's tests/test_api.py, through the C interface),
  * runs the stress test (testbench/stress/<library>.py) with live progress,
  * serves the library's HTML simulator, if it has one.
Tests run in their own process, so a crash in a DLL cannot stop the web app.
"""

import json
import os
import re
import runpy
import subprocess
import sys
import threading
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs

import libraries as libs
from sims import drive as sim_drive
from sims import actuator as sim_actuator
from sims import filter as sim_filter
from sims import rgs as sim_rgs
from sims import rigcalc as sim_rigcalc

# Interactive simulators: key -> module (each calls the real DLL, see sims/__init__.py).
SIMULATORS = {"actuator": sim_actuator, "drive": sim_drive, "filter": sim_filter,
              "rigcalc": sim_rigcalc, "rgs": sim_rgs}
sim_instances = {}
sim_lock = threading.Lock()

PORT = int(os.environ.get("TESTBENCH_PORT", "8765"))
WEB = os.path.join(libs.HERE, "web")
TEST_LINE = re.compile(r"^(test\w+) \(([^)]*)\).*?\.\.\. (ok|FAIL|ERROR|skipped.*)$")
TEST_START = re.compile(r"^(test\w+) \(([^)]*)\).*?\.\.\. ")
RESULT_ONLY = re.compile(r"^(ok|FAIL|ERROR)$")

def script_command(script, *args):
    """Command that runs a test / stress script in its own process. In the exe there is
    no separate Python, so the exe runs the script itself (see run_script)."""
    if libs.FROZEN:
        return [sys.executable, "--run-script", script, *args]
    return [sys.executable, script, *args]


def run_script(script, args):
    """Exe child process: runs one script as __main__ with the given arguments."""
    sys.argv = [script, *args]
    sys.path.insert(0, os.path.dirname(script))
    runpy.run_path(script, run_name="__main__")


stress_jobs = {}          # key -> {"process", "state": latest JSON line, "running", "log"}
stress_lock = threading.Lock()


def status():
    rows = []
    for key, (folder, crate, release, _, simulator, description) in libs.LIBRARIES.items():
        path = libs.locate(key)
        row = {"key": key, "name": folder, "description": description, "path": path,
               "found": bool(path), "version": None, "error": None,
               "simulator": key in SIMULATORS,
               "searched": libs.candidates(key)}
        if path:
            try:
                row["version"] = libs.version(key, path)
            except OSError as error:  # wrong architecture, missing runtime, ...
                row["error"] = str(error)
        rows.append(row)
    return {"platform": libs.PLATFORM, "python": sys.version.split()[0], "libraries": rows}


def run_conditions(key):
    """Runs the library's test_api.py in its own process; one row per test."""
    path = libs.locate(key)
    if not path:
        return {"key": key, "error": "Library file not found", "tests": []}
    script = libs.test_script(key)
    try:
        done = subprocess.run(script_command(script, path, "-v"), capture_output=True, text=True,
                              timeout=600, cwd=os.path.dirname(script))
    except subprocess.TimeoutExpired:
        return {"key": key, "error": "Timeout after 600 s", "tests": []}
    output = done.stderr + done.stdout
    tests, details = [], {}
    for block in re.split(r"^=+$", output, flags=re.M):
        m = re.search(r"^(FAIL|ERROR): (test\w+)", block, re.M)
        if m:
            details[m.group(2)] = block.strip()[:3000]
    pending = None  # a test whose result follows its own printed output
    for line in output.splitlines():
        line = line.strip()
        m = TEST_LINE.match(line)
        start = TEST_START.match(line)
        if m:
            name, result = m.group(1), m.group(3)
        elif start:
            pending = start.group(1)
            continue
        elif pending and RESULT_ONLY.match(line):
            name, result, pending = pending, line, None
        else:
            continue
        state = "pass" if result == "ok" else "skip" if result.startswith("skipped") else "fail"
        tests.append({"name": name, "status": state, "detail": details.get(name, "")})
    crashed = done.returncode not in (0, 1) or not tests
    return {"key": key, "tests": tests, "passed": done.returncode == 0 and bool(tests),
            "crashed": crashed, "returncode": done.returncode, "output": output[-6000:] if crashed else ""}


def start_stress(key, cycles, seed):
    path = libs.locate(key)
    if not path:
        return {"error": "Library file not found"}
    with stress_lock:
        job = stress_jobs.get(key)
        if job and job["running"]:
            return {"error": "Already running"}
        process = subprocess.Popen(script_command(libs.stress_script(key), path, "--cycles",
                                                  str(cycles), "--seed", str(seed)),
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        job = {"process": process, "running": True, "state": {"done": 0, "total": cycles},
               "log": [], "cycles": cycles, "seed": seed}
        stress_jobs[key] = job

    def read():
        for line in process.stdout:
            line = line.strip()
            try:
                job["state"] = json.loads(line)
            except ValueError:
                job["log"].append(line)
                del job["log"][:-40]
        code = process.wait()
        job["running"] = False
        if job["state"].get("type") != "result":
            job["state"]["type"] = "result"
            job["state"]["passed"] = False
            job["state"]["crashed"] = True
            job["state"]["message"] = f"Stress process ended with code {code}"
    threading.Thread(target=read, daemon=True).start()
    return {"started": True}


def simulator(key):
    """The running simulator of a library (created on first use), or an error text."""
    with sim_lock:
        if key not in sim_instances:
            path = libs.locate(key)
            if not path:
                return None, "DLL not found: " + ", ".join(libs.candidates(key))
            try:
                sim_instances[key] = SIMULATORS[key].create(path)
            except Exception as error:  # load or init failure: show it on the page
                return None, f"{type(error).__name__}: {error}"
        return sim_instances[key], None


def stop_stress(key):
    job = stress_jobs.get(key)
    if job and job["running"]:
        job["process"].terminate()
        job["state"]["message"] = "Stopped by user"
    return {"stopped": True}


def stress_status():
    return {key: {"running": j["running"], "state": j["state"], "log": j["log"][-10:],
                  "cycles": j["cycles"], "seed": j["seed"]} for key, j in stress_jobs.items()}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):  # quiet console
        pass

    def send(self, code, body, kind="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def file(self, path, kind):
        try:
            with open(path, "rb") as f:
                self.send(200, f.read(), kind)
        except OSError:
            self.send(404, {"error": "not found"})

    def do_GET(self):
        if self.path in ("/", "/index.html"):
            return self.file(os.path.join(WEB, "index.html"), "text/html; charset=utf-8")
        m = re.fullmatch(r"/static/([\w.]+)", self.path)
        if m and m.group(1) in ("sim.css", "sim.js"):
            kind = "text/css" if m.group(1).endswith(".css") else "text/javascript"
            return self.file(os.path.join(WEB, m.group(1)), kind + "; charset=utf-8")
        if self.path == "/api/status":
            return self.send(200, status())
        if self.path == "/api/stress":
            return self.send(200, stress_status())
        m = re.fullmatch(r"/sim/(\w+)(/.*)?", self.path)
        if m and m.group(1) in SIMULATORS:
            return self.simulator_get(m.group(1), m.group(2) or "")
        self.send(404, {"error": "not found"})

    def simulator_get(self, key, rest):
        if rest == "":
            self.send_response(302)
            self.send_header("Location", f"/sim/{key}/")
            self.end_headers()
            return None
        page_dir = getattr(SIMULATORS[key], "PAGE_DIR", WEB)
        if rest == "/":
            return self.file(os.path.join(page_dir, SIMULATORS[key].PAGE), "text/html; charset=utf-8")
        asset = re.fullmatch(r"/([\w-]+\.(css|js))", rest)
        if asset:  # style sheet / script next to a hosted page
            kind = "text/css" if asset.group(2) == "css" else "text/javascript"
            return self.file(os.path.join(page_dir, asset.group(1)), kind + "; charset=utf-8")
        m = re.fullmatch(r"/api/(\w+)(?:\?(.*))?", rest)
        if not m:
            return self.send(404, {"error": "not found"})
        if m.group(1) == "info":
            path = libs.locate(key)
            return self.send(200, {"library": path, "version": path and libs.version(key, path),
                                   "name": libs.LIBRARIES[key][0], "platform": libs.PLATFORM})
        sim, error = simulator(key)
        if error:
            return self.send(200, {"error": error})
        return self.send(200, sim.get(m.group(1), parse_qs(m.group(2) or "")))

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(length) or b"{}")
        m = re.fullmatch(r"/sim/(\w+)/api/(\w+)", self.path)
        if m and m.group(1) in SIMULATORS:
            sim, error = simulator(m.group(1))
            return self.send(200, {"error": error} if error else sim.post(m.group(2), body))
        m = re.fullmatch(r"/api/(conditions|stress|stop)/(\w+)", self.path)
        if not m or m.group(2) not in libs.LIBRARIES:
            return self.send(404, {"error": "not found"})
        action, key = m.groups()
        if action == "conditions":
            return self.send(200, run_conditions(key))
        if action == "stress":
            cycles = max(100, min(5_000_000, int(body.get("cycles", 100_000))))
            return self.send(200, start_stress(key, cycles, int(body.get("seed", 1))))
        return self.send(200, stop_stress(key))


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "--run-script":
        run_script(sys.argv[2], sys.argv[3:])
        return
    server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    print(f"DLL test bench on http://localhost:{PORT}  (platform {libs.PLATFORM}, Ctrl+C to stop)")
    for row in status()["libraries"]:
        print(f"  {row['name']:<12} {'v' + row['version'] if row['version'] else '':<8} {row['path'] or 'NOT FOUND'}")
    if libs.FROZEN and "--no-browser" not in sys.argv:
        webbrowser.open(f"http://localhost:{PORT}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
