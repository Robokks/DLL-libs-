"""ABI test: loads the built DLL / .so exactly like LabVIEW and calls every function.

Usage: python tests/test_api.py <path to lvactuator.dll or liblvactuator.so>

The behaviour itself is covered by the Rust scenario tests (cargo test).
This test checks the C interface: function names, argument types, structure
layout, array handling and error codes on every platform.
"""

import ctypes as C
import os
import sys
import unittest

LIBRARY = C.CDLL(os.path.abspath(sys.argv.pop(1)))

# Error codes (lvactuator.h)
OK, INVALID_ID, INVALID_CONFIG, NULL_POINTER, ARRAY_SIZE, NOT_INITIALIZED = 0, 1, 4, 6, 8, 9

ENGAGE = 1
POSITION_DISENGAGED, POSITION_ENGAGED = 1, 2


class CommandSettings(C.Structure):
    _fields_ = [(name, C.c_uint32) for name in (
        "solenoid_on_time_ms", "feedback_delay_ms", "feedback_mode",
        "feedback_check_enable", "fault_enable", "solenoid_mode", "simulated_travel_ms",
        "feedback_type", "retry_count", "retry_delay_ms")]


class ActuatorConfig(C.Structure):
    _fields_ = [(name, C.c_uint32) for name in (
        "medium", "acting_type", "feedback_count", "max_solenoid_on_ms",
        "fault_type_enable", "interlock_latch")] + [("commands", CommandSettings * 3)]


class SensorConfig(C.Structure):
    _fields_ = [("feedback_source", C.c_uint32), ("raw_at_disengaged", C.c_float),
                ("raw_at_engaged", C.c_float), ("disengaged_limit_pct", C.c_float),
                ("engaged_limit_pct", C.c_float), ("mid_center_pct", C.c_float),
                ("mid_window_pct", C.c_float), ("range_low_pct", C.c_float),
                ("range_high_pct", C.c_float), ("out_of_range_delay_ms", C.c_uint32),
                ("no_movement_distance_pct", C.c_float), ("no_movement_time_ms", C.c_uint32),
                ("disagreement_delay_ms", C.c_uint32), ("sensor_fault_enable", C.c_uint32)]


class Status(C.Structure):
    _fields_ = [("last_command", C.c_int32)] + [(name, C.c_uint32) for name in (
        "position", "task_over", "engage", "disengage", "solenoid_timer_ms",
        "feedback_timer_ms", "travel_time_ms", "cycle_count", "fault_id", "command_error")]


def declare(name, *argument_types):
    function = getattr(LIBRARY, name)
    function.argtypes = list(argument_types)
    function.restype = C.c_int32
    return function


U8P, U16P, U32P = C.POINTER(C.c_uint8), C.POINTER(C.c_uint16), C.POINTER(C.c_uint32)
F32P = C.POINTER(C.c_float)

init = declare("LVA_Init", C.c_int32)
close = declare("LVA_Close")
configure = declare("LVA_Configure", C.c_int32, C.POINTER(ActuatorConfig))
execute = declare("LVA_Execute", C.c_uint32, C.c_uint8, C.c_uint8, C.c_int32, C.POINTER(C.c_int8),
                  U8P, U8P, U8P, U16P, U8P,
                  U8P, U8P, U8P, U32P, U32P, U8P, U32P, U32P, U16P, U8P, U8P, U32P, U8P, U16P)
configure_sensor = declare("LVA_ConfigureSensor", C.c_int32, C.POINTER(ActuatorConfig),
                           C.POINTER(SensorConfig))
execute_sensor = declare("LVA_ExecuteSensor", C.c_uint32, C.c_uint8, C.c_uint8, C.c_int32,
                         C.POINTER(C.c_int8), U8P, U8P, U8P, U16P, U8P, F32P,
                         U8P, U8P, U8P, U32P, U32P, U8P, U32P, U32P, U16P, U8P,
                         U8P, U32P, U8P, F32P, F32P, U8P, U16P)
reset = declare("LVA_Reset", C.c_int32)
reset_all = declare("LVA_ResetAll")
get_status = declare("LVA_GetStatus", C.c_int32, C.POINTER(Status))
set_cycle_count = declare("LVA_SetCycleCount", C.c_int32, C.c_uint32)
set_simulation = declare("LVA_SetSimulation", C.c_uint8)
get_version = declare("LVA_GetVersion", U32P, U32P, U32P)
get_probe = declare("LVA_GetProbe", C.c_int32, U32P, U32P, U32P, U16P)
get_trace = declare("LVA_GetTrace", C.POINTER(C.c_double), C.c_uint32, U32P)
location_text = declare("LVA_GetLocationText", C.c_uint32, C.c_char_p, C.c_uint32)


def double_acting_config():
    command = CommandSettings(solenoid_on_time_ms=500, feedback_delay_ms=2000, feedback_mode=1,
                              feedback_check_enable=1, fault_enable=1, solenoid_mode=0,
                              simulated_travel_ms=300)
    return ActuatorConfig(medium=1, acting_type=1, feedback_count=2, max_solenoid_on_ms=0,
                          fault_type_enable=0xFF, interlock_latch=0,
                          commands=(CommandSettings * 3)(command, command, command))


class Arrays:
    """All Execute arrays for `count` actuators, like LabVIEW would pass them."""

    def __init__(self, count):
        self.count = count
        self.command = (C.c_int8 * count)(*([-1] * count))
        self.engaged = (C.c_uint8 * count)()
        self.disengaged = (C.c_uint8 * count)(*([1] * count))
        self.mid = (C.c_uint8 * count)()
        self.reset = 0   # common fault reset
        self.interlock = (C.c_uint16 * count)()  # interlock number per actuator, 0 = OK
        self.permissive = (C.c_uint8 * count)(*([1] * count))
        self.engage = (C.c_uint8 * count)()
        self.disengage = (C.c_uint8 * count)()
        self.task_over = (C.c_uint8 * count)()
        self.solenoid_timer = (C.c_uint32 * count)()
        self.feedback_timer = (C.c_uint32 * count)()
        self.position = (C.c_uint8 * count)()
        self.travel_time = (C.c_uint32 * count)()
        self.cycle_count = (C.c_uint32 * count)()
        self.fault_id = (C.c_uint16 * count)()
        self.command_error = (C.c_uint8 * count)()
        self.retry_attempt = (C.c_uint8 * count)()
        self.retry_total = (C.c_uint32 * count)()
        self.retry_warning = (C.c_uint8 * count)()
        self.first_out = C.c_uint16()
        self.position_raw = (C.c_float * count)(*([4.0] * count))
        self.actual_position = (C.c_float * count)()
        self.speed = (C.c_float * count)()
        self.sensor_fault = (C.c_uint8 * count)()

    def run(self, time_ms, count=None, healthy=1):
        return execute(time_ms, healthy, self.reset, self.count if count is None else count,
                       self.command, self.engaged, self.disengaged, self.mid,
                       self.interlock, self.permissive, self.engage, self.disengage,
                       self.task_over, self.solenoid_timer, self.feedback_timer, self.position,
                       self.travel_time, self.cycle_count, self.fault_id, self.command_error,
                       self.retry_attempt, self.retry_total, self.retry_warning,
                       C.byref(self.first_out))

    def run_sensor(self, time_ms):
        return execute_sensor(time_ms, 1, self.reset, self.count,
                              self.command, self.engaged, self.disengaged, self.mid,
                              self.interlock, self.permissive, self.position_raw,
                              self.engage, self.disengage, self.task_over, self.solenoid_timer,
                              self.feedback_timer, self.position, self.travel_time,
                              self.cycle_count, self.fault_id, self.command_error,
                              self.retry_attempt, self.retry_total, self.retry_warning,
                              self.actual_position, self.speed, self.sensor_fault,
                              C.byref(self.first_out))


class ApiTests(unittest.TestCase):
    def tearDown(self):
        close()

    def test_layout_sizes(self):
        self.assertEqual(C.sizeof(CommandSettings), 40)
        self.assertEqual(C.sizeof(ActuatorConfig), 6 * 4 + 3 * 40)
        self.assertEqual(C.sizeof(Status), 11 * 4)
        self.assertEqual(C.sizeof(SensorConfig), 14 * 4)

    def test_version(self):
        major, minor, patch = C.c_uint32(), C.c_uint32(), C.c_uint32()
        self.assertEqual(get_version(C.byref(major), C.byref(minor), C.byref(patch)), OK)
        self.assertEqual((major.value, minor.value, patch.value), (2, 0, 0))
        self.assertEqual(get_version(None, C.byref(minor), C.byref(patch)), NULL_POINTER)

    def test_not_initialized(self):
        self.assertEqual(Arrays(1).run(0), NOT_INITIALIZED)
        self.assertEqual(reset_all(), NOT_INITIALIZED)

    def test_engage_cycle_through_c_interface(self):
        self.assertEqual(init(4), OK)
        config = double_acting_config()
        for actuator_id in range(4):
            self.assertEqual(configure(actuator_id, C.byref(config)), OK)

        arrays = Arrays(4)
        self.assertEqual(arrays.run(1000), OK)
        self.assertEqual(arrays.position[3], POSITION_DISENGAGED)

        arrays.command[3] = ENGAGE
        self.assertEqual(arrays.run(1010), OK)
        self.assertEqual(list(arrays.engage), [0, 0, 0, 1])
        self.assertEqual(arrays.solenoid_timer[3], 500)
        self.assertEqual(arrays.feedback_timer[3], 2000)

        arrays.disengaged[3], arrays.engaged[3] = 0, 1
        self.assertEqual(arrays.run(1250), OK)
        self.assertEqual(arrays.task_over[3], 1)
        self.assertEqual(arrays.position[3], POSITION_ENGAGED)
        self.assertEqual(arrays.travel_time[3], 240)
        self.assertEqual(arrays.cycle_count[3], 1)

        status = Status()
        self.assertEqual(get_status(3, C.byref(status)), OK)
        self.assertEqual((status.last_command, status.position, status.engage), (1, 2, 1))

        # Probe and trace (SPEC.md 18): actuator 3 task over, monitoring (2001).
        location, interlock, time_ms = (C.c_uint32 * 4)(), (C.c_uint32 * 4)(), (C.c_uint32 * 4)()
        source = (C.c_uint16 * 4)()
        self.assertEqual(get_probe(4, location, interlock, time_ms, source), OK)
        self.assertEqual((location[3], interlock[3], time_ms[3], source[3]), (2001, 0, 0, 0))
        self.assertEqual(get_probe(3, location, interlock, time_ms, source), ARRAY_SIZE)

        # Interlock number 4711 on actuator 1: outputs OFF, probe shows the source.
        arrays.interlock[1] = 4711
        self.assertEqual(arrays.run(1300), OK)
        self.assertEqual(get_probe(4, location, interlock, time_ms, source), OK)
        self.assertEqual((location[1], interlock[1], source[1]), (40, 1, 4711))
        rows, written = (C.c_double * (64 * 5))(), C.c_uint32()
        self.assertEqual(get_trace(rows, 64, C.byref(written)), OK)
        events = [(int(rows[i * 5 + 1]), int(rows[i * 5 + 3])) for i in range(written.value)]
        self.assertIn((3, 1), events)   # command changed
        self.assertIn((3, 3), events)   # task over
        text = C.create_string_buffer(100)
        self.assertEqual(location_text(1201, text, 100), OK)
        self.assertEqual(text.value, b"Command engage: solenoid pulse running")

    def test_fault_id_and_reset(self):
        self.assertEqual(init(3), OK)
        config = double_acting_config()
        self.assertEqual(configure(2, C.byref(config)), OK)
        arrays = Arrays(3)
        arrays.run(0)
        arrays.command[2] = ENGAGE
        arrays.disengaged[2] = 0
        arrays.run(10)
        arrays.run(2010)
        self.assertEqual(arrays.fault_id[2], 2 * 8 + 1)
        self.assertEqual(arrays.first_out.value, 17)
        self.assertEqual(reset(2), OK)
        arrays.run(2020)
        self.assertEqual(arrays.fault_id[2], 0)
        self.assertEqual(arrays.first_out.value, 0)

    def test_errors(self):
        self.assertEqual(init(0), ARRAY_SIZE)
        self.assertEqual(init(257), ARRAY_SIZE)
        self.assertEqual(init(2), OK)
        config = double_acting_config()
        self.assertEqual(configure(5, C.byref(config)), INVALID_ID)
        self.assertEqual(configure(0, None), NULL_POINTER)
        config.feedback_count = 7
        self.assertEqual(configure(0, C.byref(config)), INVALID_CONFIG)
        self.assertEqual(reset(1), INVALID_ID)
        self.assertEqual(set_cycle_count(1, 5), INVALID_ID)
        self.assertEqual(set_simulation(1), OK)
        self.assertEqual(Arrays(2).run(0, count=3), ARRAY_SIZE)

    def test_null_array_pointer(self):
        self.assertEqual(init(1), OK)
        arrays = Arrays(1)
        arrays.permissive = None
        self.assertEqual(arrays.run(0), NULL_POINTER)


    def test_position_sensor(self):
        self.assertEqual(init(2), OK)
        sensor = SensorConfig(feedback_source=1, raw_at_disengaged=4.0, raw_at_engaged=20.0,
                              disengaged_limit_pct=2.0, engaged_limit_pct=98.0,
                              mid_center_pct=50.0, mid_window_pct=3.0, range_low_pct=-5.0,
                              range_high_pct=105.0, out_of_range_delay_ms=200,
                              no_movement_distance_pct=2.0, no_movement_time_ms=500,
                              disagreement_delay_ms=300, sensor_fault_enable=7)
        config = double_acting_config()
        self.assertEqual(configure_sensor(1, C.byref(config), C.byref(sensor)), OK)
        self.assertEqual(configure(0, C.byref(config)), OK)
        self.assertEqual(configure_sensor(0, C.byref(config), None), NULL_POINTER)

        arrays = Arrays(2)
        arrays.disengaged[1] = 0           # switches ignored: sensor only
        self.assertEqual(arrays.run_sensor(0), OK)
        self.assertEqual(arrays.position[1], POSITION_DISENGAGED)

        arrays.command[1] = ENGAGE
        arrays.run_sensor(10)
        arrays.position_raw[1] = 12.0      # 50 %
        arrays.run_sensor(20)
        self.assertAlmostEqual(arrays.actual_position[1], 50.0, places=3)
        arrays.position_raw[1] = 20.0      # 100 %
        arrays.run_sensor(30)
        self.assertEqual(arrays.position[1], POSITION_ENGAGED)
        self.assertGreater(arrays.speed[1], 0.0)

        arrays.position_raw[1] = 0.0       # broken wire
        arrays.run_sensor(40)
        arrays.run_sensor(300)
        self.assertEqual(arrays.sensor_fault[1], 1)
        self.assertEqual(arrays.sensor_fault[0], 0)
        self.assertEqual(arrays.actual_position[0], 0.0)

        sensor.raw_at_engaged = 4.0
        self.assertEqual(configure_sensor(1, C.byref(config), C.byref(sensor)), INVALID_CONFIG)


if __name__ == "__main__":
    unittest.main(verbosity=2)
