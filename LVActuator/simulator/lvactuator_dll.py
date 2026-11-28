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

ERROR_NAMES = {
    0: "OK", 1: "INVALID_ID", 2: "INVALID_CMD", 3: "CMD_NOT_SUPPORTED",
    4: "INVALID_CONFIG", 5: "POSITION_UNKNOWN", 6: "NULL_POINTER",
    7: "PERMISSIVE_MISSING", 8: "ARRAY_SIZE", 9: "NOT_INITIALIZED", 10: "INTERNAL_ERROR",
}

SINGLE_ACTING, DOUBLE_ACTING = 0, 1
BYPASS, FEEDBACK_ONLY, FEEDBACK_AND_TIME = 0, 1, 2
PULSE, HOLD_UNTIL_FEEDBACK = 0, 1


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
        "feedback_check_enable", "fault_enable", "solenoid_mode", "simulated_travel_ms")]


class ActuatorConfig(C.Structure):
    _fields_ = [(name, C.c_uint32) for name in (
        "medium", "acting_type", "feedback_count", "max_solenoid_on_ms",
        "fault_type_enable", "interlock_latch")] + [("commands", CommandSettings * 3)]


def make_config(acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                solenoid_on_time_ms=500, feedback_delay_ms=2000, solenoid_mode=PULSE,
                max_solenoid_on_ms=0, fault_type_enable=0xFF, interlock_latch=0, medium=1):
    """Configuration with the same settings for all three commands."""
    command = CommandSettings(
        solenoid_on_time_ms=solenoid_on_time_ms,
        feedback_delay_ms=feedback_delay_ms,
        feedback_mode=feedback_mode,
        feedback_check_enable=int(feedback_mode != BYPASS),
        fault_enable=1,
        solenoid_mode=solenoid_mode,
        simulated_travel_ms=300,
    )
    return ActuatorConfig(
        medium=medium, acting_type=acting_type, feedback_count=feedback_count,
        max_solenoid_on_ms=max_solenoid_on_ms, fault_type_enable=fault_type_enable,
        interlock_latch=interlock_latch,
        commands=(CommandSettings * 3)(command, command, command),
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
        signatures = {
            "LVA_Init": [C.c_int32],
            "LVA_Close": [],
            "LVA_Configure": [C.c_int32, C.POINTER(ActuatorConfig)],
            "LVA_Execute": [C.c_uint32, C.c_uint8, C.c_int32, C.POINTER(C.c_int8),
                            u8p, u8p, u8p, u8p, u8p, u8p,
                            u8p, u8p, u8p, u32p, u32p, u8p, u32p, u32p, u16p, u8p, u16p],
            "LVA_Reset": [C.c_int32],
            "LVA_ResetAll": [],
            "LVA_SetCycleCount": [C.c_int32, C.c_uint32],
            "LVA_SetSimulation": [C.c_uint8],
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
        self.fault_reset = (C.c_uint8 * n)()
        self.interlock = (C.c_uint8 * n)(*([1] * n))
        self.permissive = (C.c_uint8 * n)(*([1] * n))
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
        self.first_out_fault_id = C.c_uint16()

    @staticmethod
    def _check(function, code):
        if code != 0:
            raise DllError(function, code)

    # -- functions ----------------------------------------------------------

    def configure(self, actuator_id, config):
        self._check("LVA_Configure", self.lib.LVA_Configure(actuator_id, C.byref(config)))

    def execute(self, time_ms, system_health=True):
        self._check("LVA_Execute", self.lib.LVA_Execute(
            time_ms & 0xFFFFFFFF, int(system_health), self.count,
            self.command, self.engaged_feedback, self.disengaged_feedback, self.mid_feedback,
            self.fault_reset, self.interlock, self.permissive,
            self.engage, self.disengage, self.task_over,
            self.solenoid_timer_ms, self.feedback_timer_ms, self.position,
            self.travel_time_ms, self.cycle_count, self.fault_id, self.command_error,
            C.byref(self.first_out_fault_id)))

    def reset(self, actuator_id):
        self._check("LVA_Reset", self.lib.LVA_Reset(actuator_id))

    def reset_all(self):
        self._check("LVA_ResetAll", self.lib.LVA_ResetAll())

    def set_cycle_count(self, actuator_id, value):
        self._check("LVA_SetCycleCount", self.lib.LVA_SetCycleCount(actuator_id, value))

    def close(self):
        self.lib.LVA_Close()
