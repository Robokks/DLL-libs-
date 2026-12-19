"""Generates unit_test_reference.json (next to this script): the cycle-exact reference of the
cases of tests/test_api.py for RGS Unit Test.vi (step 9 of the LabVIEW VI Build Guide).

Run with a 64-bit Python (py -3.12) against labview/lvrgs.dll, the same DLL LabVIEW uses:
    py -3.12 make_unit_test_reference.py

How: the test methods of tests/test_api.py are RUN unchanged (their own assertions must pass),
with recording hooks on lvrgs_dll.Rgs.start / Rgs.cycle, lvrgs_dll.Robot.step, test_api.Bench.pulse
and the unittest assertion methods. Nothing of the test procedure is re-written here.

Per case that runs the block (key = test method name):
- time_ms: time of each RGS_Execute (10, 20, 30 ... ms; RGS_Configure ran at 0 ms);
- inputs: the 21 DBL given to each RGS_Execute (operator inputs 0-11 set by the test, robot feedback
  12-20 from lvrgs_dll.Robot);
- outputs: the 28 DBL after each RGS_Execute (every cycle);
- robot_position: lvrgs_dll.Robot.pos (X, Y, Z mm) after the robot step of each cycle;
- block_cycle / block_count: the test sets Robot.blocked = block_count just before the robot step
  of cycle block_cycle (-1 / 0: never);
- checkpoints: for each assertion of the test, in order, the index of the last cycle run when it
  was made (assertions lists them as text);
- pulse_cycles / pulse_names: for each Bench.pulse, the index of its first cycle and the input;
- trace: RGS_GetTrace (rows 256) after the last cycle.
All replayed cases use tools/lvrgs_dll.py h_pattern_config() (293 DBL, default neutral N-D
disabled; checked here). Only the 13 step-9 cases (STEP9_CASES) are run.
test_layouts_and_version and test_errors do not run the block cyclically and are not recorded.
"""
import ctypes as C
import json
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
LVRGS = os.path.abspath(os.path.join(HERE, "..", ".."))
DLL = os.path.join(LVRGS, "labview", "lvrgs.dll")
sys.path.insert(0, os.path.join(LVRGS, "tools"))
sys.path.insert(0, os.path.join(LVRGS, "tests"))
sys.argv[1:] = [DLL]                      # test_api takes the DLL path from argv[1]
import lvrgs_dll as L  # noqa: E402
import test_api as T  # noqa: E402

NOT_RECORDED = ("test_layouts_and_version", "test_errors")
STEP9_CASES = ("test_layouts_and_version", "test_not_homed_rejects_auto", "test_homing_location_when_z_already_up",
               "test_homing_sequence", "test_shifts_with_different_lengths",
               "test_range_change_passes_both_neutrals", "test_range_mismatch_and_invalid_gear",
               "test_blocked_engage_retries_then_faults", "test_short_block_recovers_with_retry",
               "test_stop_aborts_and_keeps_outputs_still", "test_manual_move_limits_and_return_to_auto",
               "test_texts_and_trace", "test_errors")
ASSERTS = ("assertEqual", "assertTrue", "assertAlmostEqual", "assertIn", "assertGreaterEqual")


class Recorder:
    def __init__(self):
        self.session, self.rgs, self.depth = None, None, 0

    def new(self, rgs, config):
        self.rgs = rgs
        self.session = {"config": list((C.c_double * 293).from_buffer(config)), "time_ms": [],
                        "inputs": [], "outputs": [], "robot_position": [], "blocked": [],
                        "checkpoints": [], "assertions": [], "pulse_cycles": [], "pulse_names": []}


REC = Recorder()
_start, _cycle, _step, _pulse = L.Rgs.start, L.Rgs.cycle, L.Robot.step, T.Bench.pulse


def start(self, config):
    code = _start(self, config)
    REC.new(self, config)
    return code


def cycle(self, ms=10):
    row = list((C.c_double * 21).from_buffer(self.inputs))
    code = _cycle(self, ms)
    s = REC.session
    if s is not None and self is REC.rgs:
        assert code == 0, f"RGS_Execute returned {code}"
        s["time_ms"].append(self.now)
        s["inputs"].append(row)
        s["outputs"].append(list((C.c_double * 28).from_buffer(self.out)))
    return code


def step(self, ms=10, torque=10.0):
    s = REC.session
    if s is not None and self.rgs is REC.rgs:
        assert len(s["blocked"]) == len(s["time_ms"]) - 1, "one robot step per cycle"
        s["blocked"].append(self.blocked)
    _step(self, ms, torque)
    if s is not None and self.rgs is REC.rgs:
        s["robot_position"].append(list(self.pos))


def pulse(self, name, cycles=2):
    REC.session["pulse_cycles"].append(len(REC.session["time_ms"]))
    REC.session["pulse_names"].append(name)
    return _pulse(self, name, cycles)


def hook_assert(name):
    original = getattr(unittest.TestCase, name)

    def wrapper(self, *args, **kwargs):
        s = REC.session
        if s is not None and REC.depth == 0:
            s["checkpoints"].append(len(s["time_ms"]) - 1)
            s["assertions"].append(f"{name}{args!r}")
        REC.depth += 1
        try:
            return original(self, *args, **kwargs)
        finally:
            REC.depth -= 1
    setattr(T.RgsApiTests, name, wrapper)


def block_event(blocked):
    """(cycle, count) where the test set Robot.blocked, from the value seen before each step."""
    events, expected = [], 0
    for k, b in enumerate(blocked):
        if b != expected:
            events.append((k, b))
        expected = max(b - 1, 0)
    assert len(events) <= 1, f"more than one Robot.blocked change: {events}"
    return events[0] if events else (-1, 0)


def main():
    L.Rgs.start, L.Rgs.cycle, L.Robot.step, T.Bench.pulse = start, cycle, step, pulse
    for name in ASSERTS:
        hook_assert(name)
    h_pattern = list((C.c_double * 293).from_buffer(L.h_pattern_config()))
    # The 13 cases of build guide step 9 (RGS Unit Test.vi), in sorted order; the default-neutral
    # tests added to test_api.py with DLL 0.2.0 are covered by RGS Default Neutral Test.vi instead.
    names = sorted(STEP9_CASES)
    cases = {}
    for name in names:
        REC.session, REC.rgs = None, None
        test = T.RgsApiTests(name)
        getattr(test, name)()                # the test's own assertions must pass
        s = REC.session
        if name not in NOT_RECORDED:
            assert s["config"] == h_pattern, f"{name}: config is not h_pattern_config()"
            trace = [list(r) for r in REC.rgs.trace()]
            block_cycle, block_count = block_event(s["blocked"])
            cases[name] = {
                "cycles": len(s["time_ms"]), "time_ms": s["time_ms"], "inputs": s["inputs"],
                "outputs": s["outputs"], "robot_position": s["robot_position"],
                "block_cycle": block_cycle, "block_count": block_count,
                "checkpoints": s["checkpoints"], "assertions": s["assertions"],
                "pulse_cycles": s["pulse_cycles"], "pulse_names": s["pulse_names"], "trace": trace}
            print(f"{name}: cycles {len(s['time_ms'])}, checkpoints {s['checkpoints']}, "
                  f"pulses {list(zip(s['pulse_names'], s['pulse_cycles']))}, "
                  f"block {block_cycle}/{block_count}, trace rows {len(trace)}")
        test.tearDown()
    doc = {"_note": "Reference of tests/test_api.py made by make_unit_test_reference.py (see its "
                    "docstring). One entry per test method under cases.",
           "cases": cases}
    with open(os.path.join(HERE, "unit_test_reference.json"), "w") as f:
        f.write(json.dumps(doc, separators=(",", ":")))


if __name__ == "__main__":
    main()
