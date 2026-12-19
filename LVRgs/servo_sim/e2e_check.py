"""End-to-end check without LabVIEW.

Starts the LabVIEW stand-in (real lvrgs.dll, Machine preset) and the servo simulator with its web
server, then drives everything through the web API like a browser would:

    HTTP -> web server -> rgs/hmi -> stand-in (RGS_Execute) -> rgs/command -> servo sim
         -> rgs/feedback -> stand-in -> rgs/status -> web server -> HTTP

Scenario: home -> operator ack (Machine: ends at the default neutral N-D, gear 0 range 2) ->
shift 1 -> 7 -> R1 -> N (default, range 2) -> N-L without fault; then a blocked engage
(simulator block injection) -> fault 9 "engage failed" after the retries -> clear the block ->
fault reset (SPEC.md 8: position known, next shift via neutral) -> shift 3 succeeds.

``--no-spawn`` uses processes that are already running (e.g. real LabVIEW + simulator).
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
import time
import urllib.request
from typing import Callable, List, Optional

import proc_util

MACHINE_START = ["122", "145", "0"]  # web simulator's Machine preset: N-L + (7, 5), Z 0


class Api:
    def __init__(self, base: str) -> None:
        self.base = base

    def get(self, path: str) -> dict:
        with urllib.request.urlopen(self.base + path, timeout=5) as r:
            return json.loads(r.read())

    def post(self, path: str, body: dict) -> dict:
        req = urllib.request.Request(self.base + path, json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=5) as r:
            return json.loads(r.read())

    def status(self) -> Optional[dict]:
        return self.get("/api/state").get("link", {}).get("status")

    def wait(self, what: str, cond: Callable[[dict], bool], timeout: float) -> float:
        t0 = time.perf_counter()
        while time.perf_counter() - t0 < timeout:
            st = self.get("/api/state")
            s = st.get("link", {}).get("status")
            if s is not None and cond(s):
                return time.perf_counter() - t0
            time.sleep(0.02)
        s = self.status()
        raise AssertionError(f"timeout waiting for {what}; status: "
                             + (json.dumps({k: s[k] for k in ("state_text", "fault_code", "fault_text",
                                                               "interlock_text", "location_text", "current_gear",
                                                               "busy")}) if s else "none"))


def shift(api: Api, gear: int, rng: int, latencies: List[float], timeout: float = 30) -> dict:
    api.post("/api/hmi", {"set": {"mode": 0, "target_gear": gear, "target_range": rng}})
    time.sleep(0.1)
    t0 = time.perf_counter()
    api.post("/api/hmi", {"press": "start"})
    api.wait("busy", lambda s: s["busy"] == 1 or s["fault_code"] != 0, 3)
    latencies.append(time.perf_counter() - t0)
    api.wait("shift finished", lambda s: s["busy"] == 0, timeout)
    return api.status() or {}


def main(argv: Optional[List[str]] = None) -> int:
    p = argparse.ArgumentParser(description="End-to-end check through the web API")
    p.add_argument("--web", type=int, default=8781, help="web port (default 8781)")
    p.add_argument("--no-spawn", action="store_true", help="use running stand-in/LabVIEW + simulator")
    p.add_argument("--sync", choices=("free", "lockstep"), default="free")
    a = p.parse_args(argv)

    procs = []
    if not a.no_spawn:
        procs.append(("simulator", proc_util.start("rgs_servo_sim.py", ["--quiet", "--sync", a.sync, "--web", str(a.web),
                                                                         "--start", *MACHINE_START])))
        time.sleep(1.5)
        procs.append(("stand-in", proc_util.start("labview_standin.py", [])))
    api = Api(f"http://127.0.0.1:{a.web}")
    ok = True
    press_lat: List[float] = []
    try:
        t0 = time.perf_counter()
        while True:
            try:
                st = api.get("/api/state")
                if st.get("link", {}).get("labview_alive") and st["link"].get("hmi_ok"):
                    break
            except OSError:
                pass
            if time.perf_counter() - t0 > 20:
                raise AssertionError("web server / LabVIEW status not up within 20 s")
            time.sleep(0.2)
        print(f"up after {time.perf_counter() - t0:.1f} s; config '{api.get('/api/config')['config_key']}'")

        t = time.perf_counter()
        api.post("/api/hmi", {"set": {"last_range": 0}})
        api.post("/api/hmi", {"press": "home"})
        api.wait("homing started", lambda s: s["state"] != 0, 3)
        press_lat.append(time.perf_counter() - t)
        api.wait("home done", lambda s: s["home_done"] == 1, 30)
        api.post("/api/hmi", {"press": "operator_ack"})
        api.wait("homed", lambda s: s["homed"] == 1, 30)
        s = api.status() or {}
        has_nd = any(r["name"] == "N-D" for r in api.get("/api/config")["table"])
        good = not has_nd or (s["current_gear"] == 0 and s["current_range"] == 2)
        ok &= good
        print(f"homed after {time.perf_counter() - t:.2f} s, gear {s['current_gear']:g} range {s['current_range']:g}"
              f" {'(N-D expected) ' if has_nd else ''}-> {'ok' if good else 'FAIL'}")

        moves = [(1, 0, "1"), (7, 1, "7"), (-1, 0, "R1")]
        if has_nd:
            moves += [(0, 2, "N-D"), (0, 0, "N-L")]
        for gear, rng, name in moves:
            t = time.perf_counter()
            s = shift(api, gear, rng, press_lat)
            good = s["fault_code"] == 0 and s["current_gear"] == gear and s["current_range"] == rng
            ok &= good
            print(f"shift {name:>3}: {time.perf_counter() - t:5.2f} s, gear {s['current_gear']:g} range "
                  f"{s['current_range']:g}, fault {s['fault_code']:g}, retries {s['total_retries']:g} "
                  f"-> {'ok' if good else 'FAIL'}")

        # blocked engage -> fault 9 -> clear -> fault reset -> shift again
        api.post("/api/sim", {"block_cycles": 100000})
        t = time.perf_counter()
        s = shift(api, 3, 0, press_lat)
        st = api.get("/api/state")
        good = s["fault_code"] == 9 and s["interlock"] == 40
        ok &= good
        print(f"blocked engage to 3: {time.perf_counter() - t:5.2f} s, fault {s['fault_code']:g} "
              f"'{s['fault_text']}', retries {s['retry_count']:g}, interlock {s['interlock']:g} "
              f"'{s['interlock_text']}', sim stalled seen: {st['sim']['blocked'] > 0} -> {'ok' if good else 'FAIL'}")
        api.post("/api/sim", {"block_cycles": 0})
        time.sleep(0.1)
        api.post("/api/hmi", {"press": "fault_reset"})
        api.wait("fault cleared", lambda s: s["fault_code"] == 0, 3)
        s = api.status() or {}
        good = s["state"] == 4 and s["homed"] == 1
        ok &= good
        print(f"fault reset: state '{s['state_text']}', gear {s['current_gear']:g}, event {s['last_event']:g} "
              f"'{s['event_text']}' -> {'ok' if good else 'FAIL'}")
        s = shift(api, 3, 0, press_lat)
        good = s["fault_code"] == 0 and s["current_gear"] == 3
        ok &= good
        print(f"shift 3 after reset: gear {s['current_gear']:g}, fault {s['fault_code']:g} -> {'ok' if good else 'FAIL'}")

        st = api.get("/api/state")
        link, sim = st["link"], st["sim"]
        print(f"status rate {link['status_rate']:.0f}/s, status age {link['status_age_ms']:.1f} ms, "
              f"sim step avg {sim['step_ms_avg']:.2f} ms max {sim['step_ms_max']:.2f} ms, "
              f"command age {sim['cmd_age_ms']:.1f} ms, commands {sim['cmd_count']}")
        print("web button -> DLL reacts (POST press -> status shows it, incl. 20 ms HTTP polling): "
              f"median {statistics.median(press_lat) * 1000:.0f} ms, max {max(press_lat) * 1000:.0f} ms")
        sse = urllib.request.urlopen(api.base + "/api/stream", timeout=5)
        n, t = 0, time.perf_counter()
        while n < 20:
            if sse.readline().startswith(b"data: "):
                n += 1
        sse.close()
        print(f"SSE stream: {n / (time.perf_counter() - t):.0f} events/s")
        html = urllib.request.urlopen(api.base + "/", timeout=5).read()
        js = urllib.request.urlopen(api.base + "/static/app.js", timeout=5).read()
        print(f"page {len(html)} B, app.js {len(js)} B served")
    except AssertionError as exc:
        ok = False
        print("FAIL:", exc)
    finally:
        for name, proc in reversed(procs):
            text = proc_util.stop(proc).strip()
            if text:
                print(f"--- {name} output (tail) ---\n" + "\n".join(text.splitlines()[-6:]))
    print("RESULT:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
