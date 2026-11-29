"""Python wrapper for the LVActuator DLL / .so (ctypes).

Calls the library exactly like LabVIEW does: same functions, same structures,
same arrays. Used by the simulator, the dashboard and the scenario runner.
"""

import ctypes as C
import os
import sys

# ---------------------------------------------------------------------------
# Constants (match lvactuator.h)
# ---------------------------------------------------------------------------

NO_ACTIVITY, DISENGAGE, ENGAGE, MID = -1, 0, 1, 2
COMMAND_NAMES = {NO_ACTIVITY: "No activity", DISENGAGE: "Disengage", ENGAGE: "Engage", MID: "Mid"}

POSITION_NAMES = ["Unknown", "Disengaged", "Engaged", "Mid", "Moving"]

FAULT_NAMES = {
    1: "Engage timeout", 2: "Disengage timeout", 3: "Mid timeout",
    4: "Multiple feedbacks", 5: "Feedback mismatch", 6: "Position lost",
    7: "Max solenoid ON time", 8: "Interlock trip",
}

SENSOR_FAULT_NAMES = {0: "No sensor fault", 1: "Sensor out of range",
                      2: "No movement", 3: "Switch / sensor disagreement"}

SWITCHES_ONLY, SENSOR_ONLY, SENSOR_AND_SWITCHES = 0, 1, 2

ERROR_NAMES = {
    0: "OK", 1: "INVALID_ID", 2: "INVALID_CMD", 3: "CMD_NOT_SUPPORTED",
    4: "INVALID_CONFIG", 5: "POSITION_UNKNOWN", 6: "NULL_POINTER",
    7: "PERMISSIVE_MISSING", 8: "ARRAY_SIZE", 9: "NOT_INITIALIZED", 10: "INTERNAL_ERROR",
}

SINGLE_ACTING, DOUBLE_ACTING = 0, 1
BYPASS, FEEDBACK_ONLY, FEEDBACK_AND_TIME = 0, 1, 2
PULSE, HOLD_UNTIL_FEEDBACK = 0, 1
CONTINUOUS, MOMENTARY = 0, 1


def describe_fault(fault_id):
    """'Actuator 3: Engage timeout' for a FaultID (0 = no fault)."""
    if fault_id == 0:
        return "No fault"
    actuator_id, fault_type = divmod(fault_id - 1, 8)
    return f"Actuator {actuator_id}: {FAULT_NAMES[fault_type + 1]}"


# ---------------------------------------------------------------------------
# Structures
# ---------------------------------------------------------------------------

class CommandSettings(C.Structure):
    _fields_ = [(name, C.c_uint32) for name in (
        "solenoid_on_time_ms", "feedback_delay_ms", "feedback_mode",
        "feedback_check_enable", "fault_enable", "solenoid_mode", "simulated_travel_ms",
        "feedback_type", "retry_count", "retry_delay_ms")]


class ActuatorConfig(C.Structure):
    _fields_ = [(name, C.c_uint32) for name in (
        "medium", "acting_type", "feedback_count", "max_solenoid_on_ms",
        "fault_type_enable", "interlock_latch")] + [("commands", CommandSettings * 3)]


def make_config(acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                solenoid_on_time_ms=500, feedback_delay_ms=2000, solenoid_mode=PULSE,
                max_solenoid_on_ms=0, fault_type_enable=0xFF, interlock_latch=0, medium=1,
                feedback_type=CONTINUOUS, retry_count=0, retry_delay_ms=500):
    """Configuration with the same settings for all three commands."""
    command = CommandSettings(
        solenoid_on_time_ms=solenoid_on_time_ms,
        feedback_delay_ms=feedback_delay_ms,
        feedback_mode=feedback_mode,
        feedback_check_enable=int(feedback_mode != BYPASS),
        fault_enable=1,
        solenoid_mode=solenoid_mode,
        simulated_travel_ms=300,
        feedback_type=feedback_type,
        retry_count=retry_count,
        retry_delay_ms=retry_delay_ms,
    )
    return ActuatorConfig(
        medium=medium, acting_type=acting_type, feedback_count=feedback_count,
        max_solenoid_on_ms=max_solenoid_on_ms, fault_type_enable=fault_type_enable,
        interlock_latch=interlock_latch,
        commands=(CommandSettings * 3)(command, command, command),
    )


class SensorConfig(C.Structure):
    _fields_ = [("feedback_source", C.c_uint32), ("raw_at_disengaged", C.c_float),
                ("raw_at_engaged", C.c_float), ("disengaged_limit_pct", C.c_float),
                ("engaged_limit_pct", C.c_float), ("mid_center_pct", C.c_float),
                ("mid_window_pct", C.c_float), ("range_low_pct", C.c_float),
                ("range_high_pct", C.c_float), ("out_of_range_delay_ms", C.c_uint32),
                ("no_movement_distance_pct", C.c_float), ("no_movement_time_ms", C.c_uint32),
                ("disagreement_delay_ms", C.c_uint32), ("sensor_fault_enable", C.c_uint32)]


def make_sensor_config(feedback_source=SENSOR_ONLY, raw_at_disengaged=4.0, raw_at_engaged=20.0,
                       disengaged_limit_pct=2.0, engaged_limit_pct=98.0, mid_center_pct=50.0,
                       mid_window_pct=3.0, range_low_pct=-5.0, range_high_pct=105.0,
                       out_of_range_delay_ms=200, no_movement_distance_pct=2.0,
                       no_movement_time_ms=500, disagreement_delay_ms=300,
                       sensor_fault_enable=0b111):
    """Sensor settings with the SPEC.md 15.3 example values (4-20 mA)."""
    return SensorConfig(
        feedback_source=feedback_source, raw_at_disengaged=raw_at_disengaged,
        raw_at_engaged=raw_at_engaged, disengaged_limit_pct=disengaged_limit_pct,
        engaged_limit_pct=engaged_limit_pct, mid_center_pct=mid_center_pct,
        mid_window_pct=mid_window_pct, range_low_pct=range_low_pct,
        range_high_pct=range_high_pct, out_of_range_delay_ms=out_of_range_delay_ms,
        no_movement_distance_pct=no_movement_distance_pct,
        no_movement_time_ms=no_movement_time_ms, disagreement_delay_ms=disagreement_delay_ms,
        sensor_fault_enable=sensor_fault_enable,
    )


class DllError(RuntimeError):
    def __init__(self, function, code):
        super().__init__(f"{function} returned {code} ({ERROR_NAMES.get(code, '?')})")
        self.code = code


# ---------------------------------------------------------------------------
# Library
# ---------------------------------------------------------------------------

def default_library_path():
    """Release build next to this folder (../target/release)."""
    name = {"win32": "lvactuator.dll", "darwin": "liblvactuator.dylib"}.get(
        sys.platform, "liblvactuator.so")
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(here, "..", "target", "release", name)


class LVActuatorDll:
    """One engine of `count` actuators plus the arrays passed to LVA_Execute."""

    def __init__(self, count, library_path=None):
        self.lib = C.CDLL(os.path.abspath(library_path or default_library_path()))
        self._declare_functions()
        self.count = count
        self._allocate_arrays(count)
        self._check("LVA_Init", self.lib.LVA_Init(count))

    def _declare_functions(self):
        u8p, u16p, u32p = C.POINTER(C.c_uint8), C.POINTER(C.c_uint16), C.POINTER(C.c_uint32)
        f32p = C.POINTER(C.c_float)
        signatures = {
            "LVA_Init": [C.c_int32],
            "LVA_Close": [],
            "LVA_Configure": [C.c_int32, C.POINTER(ActuatorConfig)],
            "LVA_Execute": [C.c_uint32, C.c_uint8, C.c_uint8, C.c_int32, C.POINTER(C.c_int8),
                            u8p, u8p, u8p, u16p, u8p,
                            u8p, u8p, u8p, u32p, u32p, u8p, u32p, u32p, u16p, u8p, u8p, u32p, u8p, u16p],
            "LVA_ConfigureSensor": [C.c_int32, C.POINTER(ActuatorConfig),
                                    C.POINTER(SensorConfig)],
            "LVA_ExecuteSensor": [C.c_uint32, C.c_uint8, C.c_uint8, C.c_int32,
                                  C.POINTER(C.c_int8), u8p, u8p, u8p, u16p, u8p, f32p,
                                  u8p, u8p, u8p, u32p, u32p, u8p, u32p, u32p, u16p, u8p,
                                  u8p, u32p, u8p, f32p, f32p, u8p, u16p],
            "LVA_Reset": [C.c_int32],
            "LVA_ResetAll": [],
            "LVA_SetCycleCount": [C.c_int32, C.c_uint32],
            "LVA_SetSimulation": [C.c_uint8],
            "LVA_GetProbe": [C.c_int32, u32p, u32p, u32p, u16p],
        }
        for name, argument_types in signatures.items():
            function = getattr(self.lib, name)
            function.argtypes = argument_types
            function.restype = C.c_int32

    def _allocate_arrays(self, n):
        # Inputs
        self.command = (C.c_int8 * n)(*([NO_ACTIVITY] * n))
        self.engaged_feedback = (C.c_uint8 * n)()
        self.disengaged_feedback = (C.c_uint8 * n)()
        self.mid_feedback = (C.c_uint8 * n)()
        self.fault_reset = 0   # common fault reset (U8)
        self.interlock = (C.c_uint16 * n)()  # interlock number per actuator, 0 = OK
        self.permissive = (C.c_uint8 * n)(*([1] * n))
        self.position_raw = (C.c_float * n)()
        # Outputs
        self.engage = (C.c_uint8 * n)()
        self.disengage = (C.c_uint8 * n)()
        self.task_over = (C.c_uint8 * n)()
        self.solenoid_timer_ms = (C.c_uint32 * n)()
        self.feedback_timer_ms = (C.c_uint32 * n)()
        self.position = (C.c_uint8 * n)()
        self.travel_time_ms = (C.c_uint32 * n)()
        self.cycle_count = (C.c_uint32 * n)()
        self.fault_id = (C.c_uint16 * n)()
        self.command_error = (C.c_uint8 * n)()
        self.retry_attempt = (C.c_uint8 * n)()
        self.retry_total = (C.c_uint32 * n)()
        self.retry_warning = (C.c_uint8 * n)()
        self.first_out_fault_id = C.c_uint16()
        self.actual_position = (C.c_float * n)()
        self.speed = (C.c_float * n)()
        self.sensor_fault = (C.c_uint8 * n)()
        # Probe (DLL 2.0): location, reason, time in location, interlock source
        self.probe_location = (C.c_uint32 * n)()
        self.probe_reason = (C.c_uint32 * n)()
        self.probe_time_ms = (C.c_uint32 * n)()
        self.interlock_source = (C.c_uint16 * n)()

    @staticmethod
    def _check(function, code):
        if code != 0:
            raise DllError(function, code)

    # -- functions ----------------------------------------------------------

    def configure(self, actuator_id, config):
        self._check("LVA_Configure", self.lib.LVA_Configure(actuator_id, C.byref(config)))

    def configure_sensor(self, actuator_id, config, sensor):
        self._check("LVA_ConfigureSensor",
                    self.lib.LVA_ConfigureSensor(actuator_id, C.byref(config), C.byref(sensor)))

    def execute(self, time_ms, system_health=True):
        """Runs LVA_ExecuteSensor (works for actuators with and without sensor)."""
        self._check("LVA_ExecuteSensor", self.lib.LVA_ExecuteSensor(
            time_ms & 0xFFFFFFFF, int(system_health), self.fault_reset, self.count,
            self.command, self.engaged_feedback, self.disengaged_feedback, self.mid_feedback,
            self.interlock, self.permissive, self.position_raw,
            self.engage, self.disengage, self.task_over,
            self.solenoid_timer_ms, self.feedback_timer_ms, self.position,
            self.travel_time_ms, self.cycle_count, self.fault_id, self.command_error,
            self.retry_attempt, self.retry_total, self.retry_warning,
            self.actual_position, self.speed, self.sensor_fault,
            C.byref(self.first_out_fault_id)))
        self._check("LVA_GetProbe", self.lib.LVA_GetProbe(
            self.count, self.probe_location, self.probe_reason, self.probe_time_ms,
            self.interlock_source))

    def text(self, function, ident):
        """LVA_GetLocationText / LVA_GetInterlockText / LVA_GetEventText."""
        buffer = C.create_string_buffer(120)
        getattr(self.lib, function)(int(ident), buffer, 120)
        return buffer.value.decode()

    def reset(self, actuator_id):
        self._check("LVA_Reset", self.lib.LVA_Reset(actuator_id))

    def reset_all(self):
        self._check("LVA_ResetAll", self.lib.LVA_ResetAll())

    def set_cycle_count(self, actuator_id, value):
        self._check("LVA_SetCycleCount", self.lib.LVA_SetCycleCount(actuator_id, value))

    def close(self):
        self.lib.LVA_Close()
