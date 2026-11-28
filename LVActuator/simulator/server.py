"""Live dashboard: runs the simulator in real time and serves the web page.

Usage:
    python server.py [--port 8080] [--library path/to/lvactuator.dll]
Then open http://localhost:8080 in a browser.

The simulation runs in a background thread at a fixed cycle (10 ms), like a
LabVIEW timed loop. The page polls the state and sends operator actions.
"""

import argparse
import json
import os
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

from lvactuator_dll import (BYPASS, DOUBLE_ACTING, FEEDBACK_AND_TIME, FEEDBACK_ONLY,
                            HOLD_UNTIL_FEEDBACK, MOMENTARY, SENSOR_AND_SWITCHES, SENSOR_ONLY, SINGLE_ACTING)
from simulator import ActuatorSetup, Simulator

WEB_FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web")
CONTENT_TYPES = {".html": "text/html", ".js": "text/javascript", ".css": "text/css"}

# Demo plant: one actuator of each kind.
DEMO_ACTUATORS = [
    ActuatorSetup("Clamp cylinder (2 retries)", travel_time_ms=1200,
                  acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                  solenoid_on_time_ms=500, feedback_delay_ms=2000, max_solenoid_on_ms=10000,
                  retry_count=2, retry_delay_ms=500),
    ActuatorSetup("Gate valve (3 position)", travel_time_ms=2000,
                  acting_type=DOUBLE_ACTING, feedback_count=3, feedback_mode=FEEDBACK_ONLY,
                  solenoid_mode=HOLD_UNTIL_FEEDBACK, feedback_delay_ms=3000),
    ActuatorSetup("Spring return valve", travel_time_ms=800,
                  acting_type=SINGLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_AND_TIME,
                  feedback_delay_ms=1500),
    ActuatorSetup("Hydraulic lift", travel_time_ms=1500, medium=0,
                  acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_AND_TIME,
                  feedback_delay_ms=2500),
    ActuatorSetup("Damper (no feedback)", travel_time_ms=1000,
                  acting_type=DOUBLE_ACTING, feedback_count=0, feedback_mode=BYPASS,
                  solenoid_on_time_ms=1000),
    ActuatorSetup("Process valve (4-20 mA sensor)", travel_time_ms=2500,
                  sensor={"feedback_source": SENSOR_ONLY},
                  acting_type=DOUBLE_ACTING, feedback_count=3, feedback_mode=FEEDBACK_ONLY,
                  solenoid_mode=HOLD_UNTIL_FEEDBACK, feedback_delay_ms=4000),
    ActuatorSetup("Press (sensor + switches)", travel_time_ms=1500, medium=0,
                  sensor={"feedback_source": SENSOR_AND_SWITCHES},
                  acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                  solenoid_mode=HOLD_UNTIL_FEEDBACK, feedback_delay_ms=2500),
    ActuatorSetup("Up/down conveyor (proximity)", plant="conveyor", travel_time_ms=3000,
                  start_percent=5.0, acting_type=DOUBLE_ACTING, feedback_count=3,
                  feedback_mode=FEEDBACK_ONLY, solenoid_mode=HOLD_UNTIL_FEEDBACK,
                  feedback_delay_ms=2800, feedback_type=MOMENTARY),
]


class SimulationThread(threading.Thread):
    """Steps the simulator in real time."""

    def __init__(self, simulator):
        super().__init__(daemon=True)
        self.simulator = simulator
        self.lock = threading.Lock()

    def run(self):
        cycle_s = self.simulator.cycle_ms / 1000
        next_cycle = time.monotonic()
        while True:
            with self.lock:
                self.simulator.step()
            next_cycle += cycle_s
            time.sleep(max(0.0, next_cycle - time.monotonic()))


def make_handler(sim_thread):
    simulator = sim_thread.simulator

    actions = {
        "command": lambda a: simulator.set_command(a["id"], int(a["value"])),
        "reset": lambda a: simulator.reset(a["id"]),
        "reset_all": lambda a: simulator.reset_all(),
        "input": lambda a: simulator.set_input(a["id"], a["name"], a["value"]),
        "health": lambda a: simulator.set_system_health(a["value"]),
        "plant_fault": lambda a: simulator.inject_fault(a["id"], a["fault"], a.get("value", 1)),
    }

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass  # keep the console quiet

        def send(self, body, content_type="application/json", status=200):
            data = body if isinstance(body, bytes) else json.dumps(body).encode()
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            url = urlparse(self.path)
            if url.path == "/api/state":
                with sim_thread.lock:
                    return self.send(simulator.state())
            if url.path == "/api/history":
                query = parse_qs(url.query)
                actuator_id = int(query["id"][0])
                since_ms = int(query.get("since", ["-1"])[0])
                with sim_thread.lock:
                    return self.send(simulator.history_since(actuator_id, since_ms))
            name = "dashboard.html" if url.path == "/" else os.path.basename(url.path)
            path = os.path.join(WEB_FOLDER, name)
            if not os.path.isfile(path):
                return self.send({"error": "not found"}, status=404)
            with open(path, "rb") as file:
                self.send(file.read(), CONTENT_TYPES.get(os.path.splitext(name)[1], "text/plain"))

        def do_POST(self):
            length = int(self.headers.get("Content-Length", 0))
            action = json.loads(self.rfile.read(length) or b"{}")
            handler = actions.get(action.get("type"))
            if handler is None:
                return self.send({"error": "unknown action"}, status=400)
            try:
                with sim_thread.lock:
                    handler(action)
            except (KeyError, ValueError, RuntimeError) as error:
                return self.send({"error": str(error)}, status=400)
            self.send({"ok": True})

    return Handler


def main():
    parser = argparse.ArgumentParser(description="LVActuator live simulator dashboard")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--library", help="path to lvactuator.dll / liblvactuator.so")
    args = parser.parse_args()

    simulator = Simulator(DEMO_ACTUATORS, cycle_ms=10, history_cycles=3000,
                          library_path=args.library)
    sim_thread = SimulationThread(simulator)
    sim_thread.start()

    server = ThreadingHTTPServer((args.host, args.port), make_handler(sim_thread))
    print(f"Simulator running: open http://{args.host}:{args.port}  (Ctrl+C to stop)")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
