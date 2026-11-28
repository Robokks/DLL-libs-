"""ABI test: loads the built DLL / .so like LabVIEW and calls the ramp functions.

Usage: python tests/test_api.py <path to lvdrive.dll or liblvdrive.so>
Behaviour is covered by the Rust tests (cargo test); this checks the C interface.
"""

import ctypes as C
import math
import os
import sys
import unittest

LIBRARY = C.CDLL(os.path.abspath(sys.argv.pop(1)))
OK, INVALID_ID, INVALID_CONFIG, NULL_POINTER, ARRAY_SIZE, NOT_INITIALIZED = 0, 1, 4, 6, 8, 9


class RampConfig(C.Structure):
    _fields_ = [(name, C.c_double) for name in (
        "ramp_time_mode", "acceleration", "deceleration", "quick_stop_rate", "jerk",
        "rate_limit", "max_value", "max_count", "fly_catch", "tracking_window")]


def declare(name, *argument_types):
    function = getattr(LIBRARY, name)
    function.argtypes = list(argument_types)
    function.restype = C.c_int32
    return function


F64P, U8P = C.POINTER(C.c_double), C.POINTER(C.c_uint8)
init = declare("LDR_RampInit", C.c_int32)
close = declare("LDR_RampClose")
configure = declare("LDR_RampConfigure", C.c_int32, C.POINTER(RampConfig))
preset = declare("LDR_RampPreset", C.c_int32, C.c_double)
execute = declare("LDR_RampExecute", C.c_uint32, C.c_int32, F64P, F64P, U8P, U8P, U8P, U8P,
                  F64P, C.POINTER(C.c_int16), U8P, U8P, F64P)
version = declare("LDR_GetVersion", *(3 * [C.POINTER(C.c_uint32)]))


def speed_ramp():
    return RampConfig(ramp_time_mode=0, acceleration=1000, deceleration=500,
                      quick_stop_rate=5000, jerk=0, rate_limit=0, max_value=3000,
                      max_count=16384, fly_catch=0, tracking_window=0)


class Arrays:
    def __init__(self, n):
        self.n = n
        self.setpoint = (C.c_double * n)()
        self.actual = (C.c_double * n)()
        self.enable = (C.c_uint8 * n)(*([1] * n))
        self.quick_stop = (C.c_uint8 * n)()
        self.hold = (C.c_uint8 * n)()
        self.sync = (C.c_uint8 * n)()
        self.value = (C.c_double * n)()
        self.counts = (C.c_int16 * n)()
        self.ramp_over = (C.c_uint8 * n)()
        self.state = (C.c_uint8 * n)()
        self.rate = (C.c_double * n)()

    def run(self, time_ms, count=None):
        return execute(time_ms, self.n if count is None else count, self.setpoint, self.actual,
                       self.enable, self.quick_stop, self.hold, self.sync, self.value,
                       self.counts, self.ramp_over, self.state, self.rate)


class RampApiTests(unittest.TestCase):
    def tearDown(self):
        close()

    def test_layout_and_version(self):
        self.assertEqual(C.sizeof(RampConfig), 80)
        major, minor, patch = C.c_uint32(), C.c_uint32(), C.c_uint32()
        self.assertEqual(version(C.byref(major), C.byref(minor), C.byref(patch)), OK)
        self.assertEqual((major.value, minor.value, patch.value), (0, 1, 0))

    def test_ramp_through_c_interface(self):
        self.assertEqual(init(3), OK)
        self.assertEqual(configure(2, C.byref(speed_ramp())), OK)
        arrays = Arrays(3)
        self.assertEqual(arrays.run(0), OK)
        arrays.setpoint[2] = 1500.0
        for t in range(10, 1010, 10):
            self.assertEqual(arrays.run(t), OK)
        self.assertAlmostEqual(arrays.value[2], 1000.0)
        self.assertAlmostEqual(arrays.rate[2], 1000.0)
        self.assertEqual(arrays.state[2], 1)
        self.assertEqual(arrays.counts[2], 5461)
        self.assertEqual(arrays.value[0], 0.0, "unconfigured channel")
        for t in range(1010, 1600, 10):
            arrays.run(t)
        self.assertEqual(arrays.ramp_over[2], 1)
        self.assertEqual(arrays.counts[2], 8192)

    def test_preset_and_nan(self):
        self.assertEqual(init(1), OK)
        configure(0, C.byref(speed_ramp()))
        self.assertEqual(preset(0, 700.0), OK)
        arrays = Arrays(1)
        arrays.setpoint[0] = math.nan
        arrays.run(0)
        arrays.run(100)
        self.assertEqual(arrays.value[0], 700.0)
        self.assertEqual(arrays.state[0], 7)

    def test_errors(self):
        self.assertEqual(Arrays(1).run(0), NOT_INITIALIZED)
        self.assertEqual(init(0), ARRAY_SIZE)
        self.assertEqual(init(2), OK)
        self.assertEqual(configure(2, C.byref(speed_ramp())), INVALID_ID)
        self.assertEqual(configure(0, None), NULL_POINTER)
        bad = speed_ramp()
        bad.max_count = 40000
        self.assertEqual(configure(0, C.byref(bad)), INVALID_CONFIG)
        self.assertEqual(Arrays(2).run(0, count=3), ARRAY_SIZE)
        arrays = Arrays(2)
        arrays.hold = None
        self.assertEqual(arrays.run(0), NULL_POINTER)


if __name__ == "__main__":
    unittest.main(verbosity=2)
