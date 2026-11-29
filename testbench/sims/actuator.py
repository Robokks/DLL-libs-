"""Actuator simulator: the existing LVActuator dashboard (LVActuator/simulator) hosted in
the test bench. Eight actuator types with a physical plant model and fault injection; the
real LVActuator DLL runs every 10 ms (LVA_ExecuteSensor + LVA_GetProbe)."""

import importlib.util
import os
import sys

import libraries as libs
from . import Loop

SIM_DIR = os.path.join(libs.ROOT, "LVActuator", "simulator")
PAGE_DIR = os.path.join(SIM_DIR, "web")
PAGE = "dashboard.html"


class ActuatorSim:
    def __init__(self, path):
        if SIM_DIR not in sys.path:
            sys.path.insert(0, SIM_DIR)
        # LVActuator/simulator/server.py holds the demo actuators; load it by path under
        # its own name (the test bench has a server.py too).
        spec = importlib.util.spec_from_file_location("lvactuator_sim_server",
                                                      os.path.join(SIM_DIR, "server.py"))
        actuator_server = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(actuator_server)
        from simulator import Simulator
        self.sim = Simulator(actuator_server.DEMO_ACTUATORS, cycle_ms=10, history_cycles=3000,
                             library_path=path)
        self.actions = {
            "command": lambda a: self.sim.set_command(a["id"], int(a["value"])),
            "reset": lambda a: self.sim.reset(a["id"]),
            "reset_all": lambda a: self.sim.reset_all(),
            "input": lambda a: self.sim.set_input(a["id"], a["name"], a["value"]),
            "health": lambda a: self.sim.set_system_health(a["value"]),
            "plant_fault": lambda a: self.sim.inject_fault(a["id"], a["fault"], a.get("value", 1)),
        }
        self.loop = Loop(self.sim.step, 10)
        self.loop.start()

    def get(self, name, query):
        with self.loop.lock:
            if name == "state":
                return self.sim.state()
            if name == "history":
                return self.sim.history_since(int(query["id"][0]), int(query.get("since", ["-1"])[0]))
        return {"error": "unknown"}

    def post(self, name, body):
        if name != "action":
            return {"error": "unknown"}
        handler = self.actions.get(body.get("type"))
        if handler is None:
            return {"error": "unknown action"}
        try:
            with self.loop.lock:
                handler(body)
        except (KeyError, ValueError, RuntimeError) as error:
            return {"error": str(error)}
        return {"ok": True}


def create(path):
    return ActuatorSim(path)
