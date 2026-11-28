"""Closed-loop simulator: the real LVActuator DLL drives simulated actuators.

Every cycle:
  1. each plant moves according to the solenoid outputs of the last cycle;
  2. the plant switches are written to the DLL feedback inputs;
  3. LVA_Execute runs;
  4. the cycle is recorded for the timing diagrams.

Used by `server.py` (live dashboard) and `run_scenarios.py` (HTML report).
"""

from collections import deque

from lvactuator_dll import (COMMAND_NAMES, ERROR_NAMES, POSITION_NAMES, LVActuatorDll,
                            describe_fault, make_config)
from plant import ActuatorPlant, apply_fault

# Signals recorded every cycle (order used by timing.js).
SIGNALS = ["command", "engage", "disengage", "fb_disengaged", "fb_engaged", "fb_mid",
           "task_over", "fault_id", "stroke"]


class ActuatorSetup:
    """Description of one simulated actuator: DLL configuration + plant."""

    def __init__(self, name, travel_time_ms=1000, start_percent=0.0, **config):
        self.name = name
        self.travel_time_ms = travel_time_ms
        self.start_percent = start_percent
        self.config_values = config
        self.config = make_config(**config)


class Simulator:
    def __init__(self, setups, cycle_ms=10, history_cycles=None, library_path=None):
        self.setups = setups
        self.cycle_ms = cycle_ms
        self.now_ms = 0
        self.system_health = True
        self.simulation_mode = False

        self.dll = LVActuatorDll(len(setups), library_path)
        self.plants = []
        for actuator_id, setup in enumerate(setups):
            self.dll.configure(actuator_id, setup.config)
            self.plants.append(ActuatorPlant(
                double_acting=bool(setup.config.acting_type),
                travel_time_ms=setup.travel_time_ms,
                feedback_count=setup.config.feedback_count,
                start_percent=setup.start_percent,
            ))

        # One history per actuator: deque of [time_ms, *SIGNALS].
        self.history = [deque(maxlen=history_cycles) for _ in setups]
        self.events = deque(maxlen=200)
        self._last_fault = [0] * len(setups)
        self._write_feedback()
        self.step()  # start-up cycle: the DLL reads the initial positions

    # -- cyclic execution ---------------------------------------------------

    def step(self):
        dll = self.dll
        for actuator_id, plant in enumerate(self.plants):
            plant.step(self.cycle_ms, bool(dll.engage[actuator_id]),
                       bool(dll.disengage[actuator_id]))
        self._write_feedback()
        dll.execute(self.now_ms, self.system_health)
        self._record()
        self.now_ms += self.cycle_ms

    def run(self, duration_ms):
        for _ in range(int(duration_ms // self.cycle_ms)):
            self.step()

    def _write_feedback(self):
        for actuator_id, plant in enumerate(self.plants):
            feedback = plant.feedback()
            self.dll.disengaged_feedback[actuator_id] = int(feedback["disengaged"])
            self.dll.engaged_feedback[actuator_id] = int(feedback["engaged"])
            self.dll.mid_feedback[actuator_id] = int(feedback["mid"])

    def _record(self):
        dll = self.dll
        for actuator_id, plant in enumerate(self.plants):
            fault_id = dll.fault_id[actuator_id]
            self.history[actuator_id].append([
                self.now_ms, dll.command[actuator_id], dll.engage[actuator_id],
                dll.disengage[actuator_id], dll.disengaged_feedback[actuator_id],
                dll.engaged_feedback[actuator_id], dll.mid_feedback[actuator_id],
                dll.task_over[actuator_id], fault_id, round(plant.position_percent, 1),
            ])
            if fault_id != self._last_fault[actuator_id]:
                if fault_id:
                    self.log(f"FAULT {fault_id}: {describe_fault(fault_id)}")
                self._last_fault[actuator_id] = fault_id

    def log(self, text):
        self.events.append({"time_ms": self.now_ms, "text": text})

    # -- operator actions ---------------------------------------------------

    def set_command(self, actuator_id, command):
        self.dll.command[actuator_id] = command
        self.log(f"{self.setups[actuator_id].name}: command {COMMAND_NAMES[command]}")

    def set_input(self, actuator_id, name, value):
        """name: 'interlock' or 'permissive'."""
        getattr(self.dll, name)[actuator_id] = int(bool(value))
        self.log(f"{self.setups[actuator_id].name}: {name} {'ON' if value else 'OFF'}")

    def reset(self, actuator_id):
        self.dll.reset(actuator_id)
        self.log(f"{self.setups[actuator_id].name}: fault reset")

    def reset_all(self):
        self.dll.reset_all()
        self.log("Reset all")

    def set_system_health(self, healthy):
        self.system_health = bool(healthy)
        self.log(f"System health {'TRUE' if healthy else 'FALSE'}")

    def inject_fault(self, actuator_id, fault, value=1):
        apply_fault(self.plants[actuator_id], fault, value)
        self.log(f"{self.setups[actuator_id].name}: plant fault '{fault}' = {value}")

    # -- state for the dashboard / report -----------------------------------

    def actuator_state(self, actuator_id):
        dll, setup, plant = self.dll, self.setups[actuator_id], self.plants[actuator_id]
        config = setup.config
        return {
            "id": actuator_id,
            "name": setup.name,
            "acting": "Double" if config.acting_type else "Single",
            "medium": "Pneumatic" if config.medium else "Hydraulic",
            "feedback_count": config.feedback_count,
            "command": dll.command[actuator_id],
            "engage": dll.engage[actuator_id],
            "disengage": dll.disengage[actuator_id],
            "fb_disengaged": dll.disengaged_feedback[actuator_id],
            "fb_engaged": dll.engaged_feedback[actuator_id],
            "fb_mid": dll.mid_feedback[actuator_id],
            "task_over": dll.task_over[actuator_id],
            "position": POSITION_NAMES[dll.position[actuator_id]],
            "solenoid_timer_ms": dll.solenoid_timer_ms[actuator_id],
            "feedback_timer_ms": dll.feedback_timer_ms[actuator_id],
            "travel_time_ms": dll.travel_time_ms[actuator_id],
            "cycle_count": dll.cycle_count[actuator_id],
            "fault_id": dll.fault_id[actuator_id],
            "fault_text": describe_fault(dll.fault_id[actuator_id]),
            "command_error": ERROR_NAMES[dll.command_error[actuator_id]],
            "interlock": dll.interlock[actuator_id],
            "permissive": dll.permissive[actuator_id],
            "stroke": round(plant.position_percent, 1),
            "plant_faults": {
                "jammed": plant.jammed, "slow_factor": plant.slow_factor,
                "stuck": plant.stuck_switches, "broken_solenoid": plant.broken_solenoid,
            },
        }

    def state(self):
        first_out = self.dll.first_out_fault_id.value
        return {
            "time_ms": self.now_ms,
            "system_health": self.system_health,
            "first_out_fault_id": first_out,
            "first_out_text": describe_fault(first_out),
            "actuators": [self.actuator_state(i) for i in range(len(self.setups))],
            "events": list(self.events)[-30:],
        }

    def history_since(self, actuator_id, since_ms):
        return [row for row in self.history[actuator_id] if row[0] > since_ms]

    def close(self):
        self.dll.close()
