"""Closed-loop simulator: the real LVActuator DLL drives simulated actuators.

Every cycle:
  1. each plant moves according to the solenoid outputs of the last cycle;
  2. the plant switches are written to the DLL feedback inputs;
  3. LVA_Execute runs;
  4. the cycle is recorded for the timing diagrams.

Used by `server.py` (live dashboard) and `run_scenarios.py` (HTML report).
"""

from collections import deque

from lvactuator_dll import (COMMAND_NAMES, ERROR_NAMES, POSITION_NAMES, SENSOR_FAULT_NAMES,
                            LVActuatorDll, describe_fault, make_config, make_sensor_config)
from plant import ActuatorPlant, ConveyorPlant, apply_fault

# Signals recorded every cycle (order used by timing.js).
SIGNALS = ["command", "engage", "disengage", "fb_disengaged", "fb_engaged", "fb_mid",
           "task_over", "fault_id", "stroke", "sensor_fault"]

SOURCE_NAMES = {0: "Limit switches", 1: "Position sensor", 2: "Sensor + switches"}


class ActuatorSetup:
    """Description of one simulated actuator: DLL configuration + plant.

    sensor: None (limit switches only) or a dict of `make_sensor_config` values.
    plant: "cylinder" (ActuatorPlant) or "conveyor" (ConveyorPlant with
           proximity sensors and stoppers).
    """

    def __init__(self, name, travel_time_ms=1000, start_percent=0.0, sensor=None,
                 plant="cylinder", **config):
        self.name = name
        self.plant = plant
        self.travel_time_ms = travel_time_ms
        self.start_percent = start_percent
        self.config_values = config
        self.config = make_config(**config)
        self.sensor = make_sensor_config(**sensor) if sensor is not None else None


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
            if setup.sensor is None:
                self.dll.configure(actuator_id, setup.config)
                raw_range = (4.0, 20.0)
            else:
                self.dll.configure_sensor(actuator_id, setup.config, setup.sensor)
                raw_range = (setup.sensor.raw_at_disengaged, setup.sensor.raw_at_engaged)
            if setup.plant == "conveyor":
                plant = ConveyorPlant(travel_time_ms=setup.travel_time_ms,
                                      feedback_count=setup.config.feedback_count,
                                      start_percent=setup.start_percent,
                                      sensor_raw_range=raw_range, seed=actuator_id + 1)
            else:
                plant = ActuatorPlant(double_acting=bool(setup.config.acting_type),
                                      travel_time_ms=setup.travel_time_ms,
                                      feedback_count=setup.config.feedback_count,
                                      start_percent=setup.start_percent,
                                      sensor_raw_range=raw_range, seed=actuator_id + 1)
            self.plants.append(plant)
        self._overloaded = [False] * len(setups)
        self._last_attempt = [0] * len(setups)

        # One history per actuator: deque of [time_ms, *SIGNALS].
        self.history = [deque(maxlen=history_cycles) for _ in setups]
        self.events = deque(maxlen=200)
        self._last_fault = [0] * len(setups)
        self._last_sensor_fault = [0] * len(setups)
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
            self.dll.position_raw[actuator_id] = plant.sensor_raw()

    def _record(self):
        dll = self.dll
        for actuator_id, plant in enumerate(self.plants):
            fault_id = dll.fault_id[actuator_id]
            self.history[actuator_id].append([
                self.now_ms, dll.command[actuator_id], dll.engage[actuator_id],
                dll.disengage[actuator_id], dll.disengaged_feedback[actuator_id],
                dll.engaged_feedback[actuator_id], dll.mid_feedback[actuator_id],
                dll.task_over[actuator_id], fault_id, round(plant.position_percent, 1),
                dll.sensor_fault[actuator_id],
            ])
            if fault_id != self._last_fault[actuator_id]:
                if fault_id:
                    self.log(f"FAULT {fault_id}: {describe_fault(fault_id)}")
                self._last_fault[actuator_id] = fault_id
            overloaded = getattr(plant, "overloaded", False)
            if overloaded and not self._overloaded[actuator_id]:
                self.log(f"MOTOR OVERLOAD: {self.setups[actuator_id].name} hit the stopper")
            self._overloaded[actuator_id] = overloaded
            if dll.retry_attempt[actuator_id] != self._last_attempt[actuator_id]:
                if dll.retry_attempt[actuator_id]:
                    self.log(f"RETRY {dll.retry_attempt[actuator_id]}: "
                             f"{self.setups[actuator_id].name}")
                self._last_attempt[actuator_id] = dll.retry_attempt[actuator_id]
            sensor_fault = dll.sensor_fault[actuator_id]
            if sensor_fault != self._last_sensor_fault[actuator_id]:
                if sensor_fault:
                    self.log(f"SENSOR FAULT {sensor_fault}: {self.setups[actuator_id].name}: "
                             f"{SENSOR_FAULT_NAMES[sensor_fault]}")
                self._last_sensor_fault[actuator_id] = sensor_fault

    def log(self, text):
        self.events.append({"time_ms": self.now_ms, "text": text})

    # -- operator actions ---------------------------------------------------

    def set_command(self, actuator_id, command):
        self.dll.command[actuator_id] = command
        self.log(f"{self.setups[actuator_id].name}: command {COMMAND_NAMES[command]}")

    def set_input(self, actuator_id, name, value):
        """name: 'interlock' (interlock number, 0 = OK) or 'permissive' (TRUE = OK)."""
        if name == "interlock":
            number = int(value)
            if not 0 <= number <= 65535:
                raise ValueError("interlock number must be 0..65535")
            self.dll.interlock[actuator_id] = number
            self.log(f"{self.setups[actuator_id].name}: interlock {number if number else 'OK (0)'}")
            return
        else:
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
            "interlock": int(dll.interlock[actuator_id] == 0),  # TRUE = OK (dashboard)
            "interlock_id": dll.interlock[actuator_id],
            "probe_location": dll.probe_location[actuator_id],
            "probe_location_text": dll.text("LVA_GetLocationText", dll.probe_location[actuator_id]),
            "probe_reason": dll.probe_reason[actuator_id],
            "probe_reason_text": dll.text("LVA_GetInterlockText", dll.probe_reason[actuator_id]),
            "probe_time_ms": dll.probe_time_ms[actuator_id],
            "interlock_source": dll.interlock_source[actuator_id],
            "permissive": dll.permissive[actuator_id],
            "stroke": round(plant.position_percent, 1),
            "has_sensor": setup.sensor is not None,
            "plant": setup.plant,
            "retry_attempt": dll.retry_attempt[actuator_id],
            "retry_total": dll.retry_total[actuator_id],
            "retry_warning": dll.retry_warning[actuator_id],
            "momentary": bool(setup.config.commands[1].feedback_type),
            "overloaded": getattr(plant, "overloaded", False),
            "feedback_source": SOURCE_NAMES[setup.sensor.feedback_source if setup.sensor else 0],
            "sensor_raw": round(dll.position_raw[actuator_id], 2),
            "actual_position": round(dll.actual_position[actuator_id], 1),
            "speed": round(dll.speed[actuator_id], 1),
            "sensor_fault": dll.sensor_fault[actuator_id],
            "sensor_fault_text": SENSOR_FAULT_NAMES[dll.sensor_fault[actuator_id]],
            "plant_faults": {
                "jammed": plant.jammed, "slow_factor": plant.slow_factor,
                "stuck": plant.stuck_switches, "broken_solenoid": plant.broken_solenoid,
                "sensor_broken": plant.sensor_broken,
                "sensor_stuck": plant.sensor_stuck_at is not None,
                "sticky_attempts": plant.sticky_attempts,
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
