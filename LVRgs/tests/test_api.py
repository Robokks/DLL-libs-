"""ABI and condition test of the LVRgs DLL through its C interface (like LabVIEW).

Usage: python tests/test_api.py <path to lvrgs.dll or liblvrgs.so>
Each test runs the block with a simulated robot (tools/lvrgs_dll.py).
"""

import ctypes as C
import math
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lvrgs_dll import Config, Outputs, Inputs, Rgs, Robot, h_pattern_config  # noqa: E402

LIBRARY = os.path.abspath(sys.argv.pop(1))
OK, INVALID_CONFIG, NULL_POINTER, NOT_INITIALIZED = 0, 4, 6, 9


class Bench:
    """Block + robot; helpers for pulses and waiting."""

    def __init__(self, config=None):
        self.rgs = Rgs(LIBRARY)
        assert self.rgs.start(config or h_pattern_config()) == OK
        self.robot = Robot(self.rgs)
        self.cycle()

    def cycle(self):
        assert self.rgs.cycle() == OK
        self.robot.step()

    def pulse(self, name, cycles=2):
        setattr(self.rgs.inputs, name, 1)
        for _ in range(cycles):
            self.cycle()
        setattr(self.rgs.inputs, name, 0)
        self.cycle()

    def wait(self, done, seconds=20):
        for _ in range(seconds * 100):
            self.cycle()
            if done(self.rgs.out):
                return True
        return False

    def home(self, last_range=0):
        self.rgs.inputs.last_range = last_range
        self.pulse("home")
        assert self.wait(lambda o: o.home_done == 1), "home done"
        self.pulse("operator_ack")
        assert self.wait(lambda o: o.homed == 1), "homed"

    def shift(self, gear, high=0):
        self.rgs.inputs.target_gear, self.rgs.inputs.target_range = gear, high
        self.pulse("start")
        return self.wait(lambda o: o.busy == 0)


class RgsApiTests(unittest.TestCase):
    def tearDown(self):
        Rgs(LIBRARY).lib.RGS_Close()

    def test_layouts_and_version(self):
        self.assertEqual(C.sizeof(Config), 293 * 8)
        self.assertEqual(C.sizeof(Inputs), 21 * 8)
        self.assertEqual(C.sizeof(Outputs), 28 * 8)
        self.assertEqual(Rgs(LIBRARY).version()[0], 0)

    def test_not_homed_rejects_auto(self):
        b = Bench()
        self.assertEqual(b.rgs.out.interlock, 20, "interlock: not homed")
        b.shift(3)
        self.assertEqual(b.rgs.out.fault_code, 4, "homing required")
        self.assertEqual(b.rgs.text("RGS_GetFaultText", 4), "Homing required")

    def test_homing_location_when_z_already_up(self):
        b = Bench()  # robot starts with Z = 0: homing step 1 (Z to 0) is not needed
        b.pulse("home", 1)
        self.assertEqual(b.rgs.out.location, 1102, "step 2, X / Y to home (not 'Z to 0')")

    def test_homing_sequence(self):
        b = Bench()
        b.rgs.inputs.last_range = 0
        b.pulse("home")
        self.assertTrue(b.wait(lambda o: o.home_done == 1))
        self.assertEqual((b.rgs.out.location, b.rgs.out.interlock), (1103, 21))
        self.assertAlmostEqual(b.robot.pos[2], 0, delta=0.2, msg="Z lifted")
        b.pulse("operator_ack")
        self.assertTrue(b.wait(lambda o: o.homed == 1))
        self.assertEqual((b.rgs.out.current_gear, b.rgs.out.current_range), (0, 0))

    def test_shifts_with_different_lengths(self):
        b = Bench()
        b.home()
        for gear, x, y in [(1, -40, 20), (2, -40, -50), (4, 0, -50), (5, 40, 50)]:
            self.assertTrue(b.shift(gear))
            self.assertEqual((b.rgs.out.fault_code, b.rgs.out.current_gear), (0, gear))
            self.assertAlmostEqual(b.robot.pos[0], x, delta=0.2)
            self.assertAlmostEqual(b.robot.pos[1], y, delta=0.2)

    def test_range_change_passes_both_neutrals(self):
        b = Bench()
        b.home()
        b.shift(2)
        b.rgs.inputs.target_gear, b.rgs.inputs.target_range = 7, 1
        b.pulse("start", 1)
        seen = set()
        while b.rgs.out.busy == 1:
            seen.add(int(b.rgs.out.position_index))
            b.cycle()
        self.assertTrue({15, 16} <= seen, f"N-L and N-H on the path: {seen}")
        self.assertEqual((b.rgs.out.current_gear, b.rgs.out.current_range), (7, 1))

    def test_range_mismatch_and_invalid_gear(self):
        b = Bench()
        b.home()
        b.shift(3, high=1)
        self.assertEqual(b.rgs.out.fault_code, 3)
        b.pulse("fault_reset")
        b.shift(9)
        self.assertEqual(b.rgs.out.fault_code, 2, "gear 9 not enabled")
        b.pulse("fault_reset")
        b.shift(13)
        self.assertEqual(b.rgs.out.fault_code, 1, "invalid ID")

    def test_blocked_engage_retries_then_faults(self):
        b = Bench()
        b.home()
        b.robot.blocked = 10_000
        b.shift(3)
        self.assertEqual(b.rgs.out.fault_code, 9, "engage failed")
        self.assertEqual(b.rgs.out.total_retries, 3)
        self.assertEqual((b.rgs.out.location, b.rgs.out.interlock), (30, 40))
        events = [int(e[2]) for e in b.rgs.trace()]
        self.assertGreaterEqual(events.count(30), 3, "retry events in the trace")

    def test_short_block_recovers_with_retry(self):
        b = Bench()
        b.home()
        b.robot.blocked = 60  # 0.6 s
        self.assertTrue(b.shift(4))
        self.assertEqual((b.rgs.out.fault_code, b.rgs.out.current_gear), (0, 4))
        self.assertGreaterEqual(b.rgs.out.total_retries, 1)

    def test_stop_aborts_and_keeps_outputs_still(self):
        b = Bench()
        b.home()
        b.rgs.inputs.target_gear = 5
        b.pulse("start", 1)
        for _ in range(20):
            b.cycle()
        b.rgs.inputs.stop = 1
        b.cycle()
        b.cycle()
        self.assertEqual(list(b.rgs.out.velocity), [0, 0, 0])
        self.assertEqual(b.rgs.out.interlock, 32)

    def test_manual_move_limits_and_return_to_auto(self):
        b = Bench()
        b.home()
        b.rgs.inputs.mode = 1
        b.rgs.inputs.set_position[:] = [10, 10, 5]
        b.pulse("start")
        self.assertTrue(b.wait(lambda o: o.busy == 0))
        self.assertAlmostEqual(b.robot.pos[0], 10, delta=0.2)
        b.rgs.inputs.set_position[:] = [500, 0, 0]
        b.pulse("start")
        self.assertEqual(b.rgs.out.fault_code, 6, "outside limits")
        b.pulse("fault_reset")
        b.rgs.inputs.mode = 0
        b.cycle()
        self.assertEqual(b.rgs.out.homed, 0, "manual -> auto needs homing (default)")

    def test_texts_and_trace(self):
        b = Bench()
        self.assertEqual(b.rgs.text("RGS_GetLocationText", 2301), "Auto: engage, step 1")
        self.assertEqual(b.rgs.text("RGS_GetInterlockText", 21), "Waiting for operator ack")
        self.assertEqual(b.rgs.text("RGS_GetEventText", 43), "Homed")
        b.home()
        self.assertIn(43, [int(e[2]) for e in b.rgs.trace()])

    def test_errors(self):
        r = Rgs(LIBRARY)
        r.lib.RGS_Close()
        self.assertEqual(r.cycle(), NOT_INITIALIZED)
        c = h_pattern_config()
        c.speed_select = 0
        self.assertEqual(r.start(c), INVALID_CONFIG)
        self.assertEqual(r.lib.RGS_Configure(0, None), NULL_POINTER)
        self.assertTrue(all(math.isfinite(v) for v in [r.out.state]))


def nd_config(home_mode=2):
    """h_pattern_config() with the default neutral N-D at (0, 2.5, 11) enabled."""
    c = h_pattern_config()
    c.neutral_default_enabled, c.home_mode = 1, home_mode
    c.neutral_default_x, c.neutral_default_y, c.neutral_default_z = 0, 2.5, 11
    return c


class DefaultNeutralTests(unittest.TestCase):
    """Third neutral N-D: gear 0 + range 2 (separate class: not replayed by the LabVIEW Unit Test)."""

    def tearDown(self):
        Rgs(LIBRARY).lib.RGS_Close()

    def at_nd(self, b):
        for a, v in enumerate((0, 2.5, 11)):
            self.assertAlmostEqual(b.robot.pos[a], v, delta=0.2)

    def start_and_path(self, b, gear, rng):
        b.rgs.inputs.target_gear, b.rgs.inputs.target_range = gear, rng
        b.pulse("start", 1)
        path = b.rgs.path()
        self.assertTrue(b.wait(lambda o: o.busy == 0))
        return [(int(r[3]), int(r[4])) for r in path[1:]]  # (phase, row) after the start row

    def test_home_mode_2_ends_at_default_neutral(self):
        b = Bench(nd_config())
        b.home(last_range=1)
        self.assertEqual((b.rgs.out.current_gear, b.rgs.out.current_range, b.rgs.out.state), (0, 2, 4))
        self.at_nd(b)
        self.assertEqual(b.rgs.text("RGS_GetLocationText", 1115),
                         "Homing 5: Z down, engaging the lever at the default neutral")

    def test_paths_via_range_neutrals(self):
        b = Bench(nd_config())
        b.home()
        path = self.start_and_path(b, 1, 0)
        self.assertEqual(path[0], (2, 15), f"N-D -> N-L first: {path}")
        self.assertEqual((b.rgs.out.current_gear, b.rgs.out.current_range), (1, 0))
        path = self.start_and_path(b, 0, 2)
        self.assertEqual(path[-2:], [(2, 15), (2, 17)], f"N-L then N-D: {path}")
        self.assertEqual((b.rgs.out.current_gear, b.rgs.out.current_range), (0, 2))
        self.at_nd(b)
        path = self.start_and_path(b, 7, 1)
        self.assertEqual(path[0], (2, 16), f"N-D -> N-H first: {path}")
        self.assertNotIn((2, 15), path)
        self.assertEqual((b.rgs.out.fault_code, b.rgs.out.current_gear, b.rgs.out.current_range), (0, 7, 1))

    def test_fault_reset_and_position_watch_at_default_neutral(self):
        b = Bench(nd_config())
        b.home()
        b.shift(3, high=1)
        self.assertEqual(b.rgs.out.fault_code, 3, "range mismatch, lever stays at N-D")
        b.pulse("fault_reset")
        self.assertEqual((b.rgs.out.state, b.rgs.out.homed, b.rgs.out.current_range), (4, 1, 2))
        b.robot.pos[0] += 5  # moved by hand
        b.cycle()
        b.cycle()
        self.assertEqual((b.rgs.out.homed, b.rgs.out.current_gear), (0, -99))
        self.assertIn(83, [int(e[2]) for e in b.rgs.trace()])

    def test_n_d_beyond_the_software_limits_homes_there(self):
        c = nd_config()
        c.limit_max[2] = 5  # like the machine: Z maximum below the engaged Z of rows and N-D
        b = Bench(c)
        b.home()
        self.assertEqual((b.rgs.out.fault_code, b.rgs.out.current_gear, b.rgs.out.current_range), (0, 0, 2))
        self.at_nd(b)

    def test_invalid_configs_and_disabled_n_d(self):
        r = Rgs(LIBRARY)
        c = nd_config()
        c.neutral_default_enabled = 0
        self.assertEqual(r.start(c), INVALID_CONFIG, "home mode 2 needs N-D")
        c = nd_config()
        c.neutral_default_z = math.inf
        self.assertEqual(r.start(c), INVALID_CONFIG, "N-D not finite")
        c = nd_config()
        c.neutral_default_z = 300
        self.assertEqual(r.start(c), OK, "N-D is not checked against the software limits")
        r.lib.RGS_Close()
        b = Bench()  # N-D disabled
        b.home()
        b.shift(0, high=2)
        self.assertEqual(b.rgs.out.fault_code, 2, "gear not enabled")


if __name__ == "__main__":
    unittest.main(verbosity=2)
