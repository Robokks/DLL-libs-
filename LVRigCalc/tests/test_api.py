"""ABI test: loads the built library and checks the C interface.

Usage: python tests/test_api.py <path to lvrigcalc.dll or liblvrigcalc.so>
"""

import ctypes as C
import math
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lvrigcalc_dll import Result, RigCalc, StationConfig, ShaftConfig, station_config  # noqa: E402

LIBRARY = os.path.abspath(sys.argv.pop(1))
OK, INVALID_ID, INVALID_CONFIG, NULL_POINTER, ARRAY_SIZE, NOT_INITIALIZED = 0, 1, 4, 6, 8, 9


class RigCalcApiTests(unittest.TestCase):
    def tearDown(self):
        RigCalc(1, LIBRARY).close()

    def test_layouts(self):
        self.assertEqual(C.sizeof(ShaftConfig), 29 * 8)
        self.assertEqual(C.sizeof(StationConfig), 272 * 8)
        self.assertEqual(C.sizeof(Result), 36 * 8)

    def test_transmission_through_c_interface(self):
        rig = RigCalc(2, LIBRARY)
        self.assertEqual(rig.code, OK)
        self.assertEqual(rig.configure(1, station_config(1)), OK)
        rig.set_shaft(1, "IP", 2000, 300)
        rig.set_shaft(1, "OP", 500, 1150)
        self.assertEqual(rig.execute(), OK)
        r = rig.result(1)
        self.assertAlmostEqual(r["power_in"], 62.83, places=2)
        self.assertAlmostEqual(r["efficiency"], 95.83, places=2)
        self.assertEqual(r["detected_gear"], 3)
        self.assertEqual(rig.result(0)["configured"], 0, "unconfigured station")
        self.assertAlmostEqual(rig.shaft_power[8], 62.83, places=2)

    def test_diff_lock(self):
        rig = RigCalc(1, LIBRARY)
        rig.configure(0, station_config(12))
        rig.set_shaft(0, "IP", 2000, 400)
        rig.set_shaft(0, "FA_LH", 250, 900)
        rig.set_shaft(0, "RA_LH", 250, 2100)
        rig.execute()
        self.assertEqual(rig.result(0)["expected_split_front"], 30)
        self.assertEqual(rig.result(0)["split_check"], 1)
        self.assertEqual(rig.set_diff_lock(0, 1), OK)
        rig.execute()
        self.assertEqual(rig.result(0)["expected_split_front"], 50)
        self.assertEqual(rig.result(0)["split_check"], 2)
        self.assertEqual(rig.set_diff_lock(0, 5), INVALID_CONFIG)

    def test_error_text(self):
        buffer = C.create_string_buffer(100)
        self.assertEqual(RigCalc(1, LIBRARY).lib.LRC_GetErrorText(4, buffer, 100), OK)
        self.assertIn(b"INVALID_CONFIG", buffer.value)
        small = C.create_string_buffer(8)
        self.assertEqual(RigCalc(1, LIBRARY).lib.LRC_GetErrorText(4, small, 8), OK)
        self.assertEqual(len(small.value), 7)

    def test_nan_input(self):
        rig = RigCalc(1, LIBRARY)
        rig.configure(0, station_config(10, pto=True))
        rig.set_shaft(0, "IP", math.nan, 300)
        self.assertEqual(rig.execute(), OK)
        self.assertTrue(all(math.isfinite(v) for v in rig.result(0).values()))

    def test_errors(self):
        rig = RigCalc(1, LIBRARY)
        rig.close()
        self.assertEqual(rig.execute(), NOT_INITIALIZED)
        rig = RigCalc(2, LIBRARY)
        self.assertEqual(rig.configure(2, station_config(1)), INVALID_ID)
        self.assertEqual(rig.configure(0, station_config(16)), INVALID_CONFIG)
        self.assertEqual(rig.execute(count=3), ARRAY_SIZE)
        self.assertEqual(rig.lib.LRC_Configure(0, None), NULL_POINTER)
        self.assertEqual(RigCalc(17, LIBRARY).code, ARRAY_SIZE)


if __name__ == "__main__":
    unittest.main(verbosity=2)
