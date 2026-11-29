"""Stress test of the LVRgs DLL (robotic gear shifter) through its C interface.

A simulated robot and a random operator: start with random gear IDs / ranges, stop,
home, operator ack, fault reset, Auto / Manual changes, manual set points, blocked
synchronizer and slow drive. Every cycle checks: finite outputs, flags and codes in
range, velocity within the axis limits, state / fault / busy agree, gear unknown
while not homed, interlock 40 on a fault, location never 0.

Usage: python rgs.py <library> [--cycles N] [--seed S]
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "LVRgs", "tools"))
from common import Stress  # noqa: E402
from lvrgs_dll import OUTPUT_FIELDS, Rgs, Robot, h_pattern_config  # noqa: E402


def main():
    s = Stress("rgs")
    r = s.random
    rgs = Rgs(s.library)
    config = h_pattern_config()
    assert rgs.start(config) == 0
    robot = Robot(rgs)
    inp = rgs.inputs
    for name in ("homed", "shift done", "range change", "retry", "engage failed", "manual move",
                 "waiting operator", "stopped", "fault"):
        s.hit(name, False)
    while s.done < s.total:
        for bit in ("start", "home", "operator_ack", "fault_reset"):
            setattr(inp, bit, 0)
        if r.random() < 0.01:
            inp.start = 1
            inp.target_gear = r.choice([1, 2, 3, 4, 5, 6, 7, 0, 0, -1, -2, 9, 13, 2.5])
            inp.target_range = r.choice([0, 0, 1])
        if r.random() < 0.002:
            inp.home = 1
        if r.random() < 0.02:
            inp.operator_ack = 1
        if r.random() < 0.01:
            inp.fault_reset = 1
        if r.random() < 0.0015:
            inp.mode = 1 - inp.mode
        if r.random() < 0.002:
            inp.stop = 1
        elif inp.stop and r.random() < 0.02:
            inp.stop = 0
        if r.random() < 0.005:
            inp.set_position[:] = [r.uniform(-250, 250), r.uniform(-100, 100), r.uniform(0, 30)]
        if r.random() < 0.002:
            robot.blocked = r.randint(10, 400)
        if r.random() < 0.002:
            robot.speed = r.choice([1.0, 1.0, 0.4, 0.0])
        inp.last_range = r.choice([inp.last_range, 0, 1])

        code = rgs.cycle()
        s.check(code == 0, f"RGS_Execute returned {code}")
        o = rgs.out
        flat = [v for n in OUTPUT_FIELDS for v in (getattr(o, n) if n in ("position", "velocity", "torque_limit") else [getattr(o, n)])]
        s.check(all(math.isfinite(v) for v in flat), "output not finite")
        for flag in ("busy", "in_position", "done", "home_done", "homed"):
            s.check(getattr(o, flag) in (0, 1), f"{flag} = {getattr(o, flag)}")
        s.check(0 <= o.state <= 6 and 0 <= o.fault_code <= 10 and 0 <= o.phase <= 5, "codes out of range")
        s.check((o.state == 6) == (o.fault_code != 0), f"state {o.state} vs fault {o.fault_code}")
        s.check((o.busy == 1) == (o.state in (1, 3, 5)), f"busy {o.busy} vs state {o.state}")
        s.check((o.home_done == 1) == (o.state == 2), "home_done vs state")
        if o.homed == 0:
            s.check(o.current_gear == -99, f"gear {o.current_gear} known while not homed")
        if o.busy == 0:
            s.check(list(o.velocity) == [0, 0, 0], "velocity while idle")
        for a in range(3):
            s.check(0 <= o.velocity[a] <= config.max_speed[a] * (1 + 1e-9), f"velocity axis {a}")
        s.check(o.retry_count <= config.retry_count, "retry count")
        s.check(o.location > 0, "location 0")
        if o.state == 6 and o.interlock != 32:
            s.check(o.interlock == 40, f"fault without interlock 40 ({o.interlock})")
        s.hit("homed", o.homed == 1)
        s.hit("shift done", o.done == 1 and o.current_gear != -99)
        s.hit("range change", o.position_index in (15, 16))
        s.hit("retry", o.location in (2501, 2502))
        s.hit("engage failed", o.fault_code == 9)
        s.hit("manual move", o.location == 3001)
        s.hit("waiting operator", o.state == 2)
        s.hit("stopped", o.location == 40)
        s.hit("fault", o.fault_code != 0)
        robot.step()
        s.step()
    rgs.lib.RGS_Close()
    s.finish()


if __name__ == "__main__":
    main()
