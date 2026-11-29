"""Stress test of the LVDrive ramp block through its C interface.

64 channels with random configurations (rate / full range / time to target, S-curve,
rate limit, fly catch, tracking window), random set points including NaN / Inf,
enable, quick stop, hold, sync and an actual value lagging behind the output.
Every cycle checks: finite outputs, counts consistent with the value (clamped to ± max_count),
state 0..7, hold and invalid set point keep the output, linear rate mode never
faster than its rates, Reached means output = set point.

Usage: python drive.py <library> [--cycles N] [--seed S]
"""

import ctypes as C
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Stress  # noqa: E402

N = 64
DT = 0.01


class RampConfig(C.Structure):
    _fields_ = [(n, C.c_double) for n in (
        "ramp_time_mode", "acceleration", "deceleration", "quick_stop_rate", "jerk",
        "rate_limit", "max_value", "max_count", "fly_catch", "tracking_window")]


def main():
    s = Stress("drive")
    lib = C.CDLL(s.library)
    lib.LDR_RampConfigure.argtypes = [C.c_int32, C.POINTER(RampConfig)]
    r = s.random
    configs = []
    assert lib.LDR_RampInit(N) == 0
    for i in range(N):
        mode = r.choice([0, 1, 2])
        rate = r.choice([100.0, 500.0, 3000.0]) if mode == 0 else r.choice([0.5, 2.0, 5.0])
        c = RampConfig(mode, rate, rate * r.choice([0.5, 1, 2]), r.choice([2000.0, 10000.0]),
                       r.choice([0.0, 0.0, 5000.0]), r.choice([0.0, 0.0, 800.0]),
                       r.choice([1400.0, 3000.0]), r.choice([16384.0, 4000.0]),
                       r.choice([0.0, 1.0]), r.choice([0.0, 0.0, 50.0]))
        assert lib.LDR_RampConfigure(i, C.byref(c)) == 0, f"config {i}"
        configs.append(c)

    d, u8 = C.c_double * N, C.c_uint8 * N
    setpoint, actual = d(), d()
    enable, quick, hold, sync = u8(*([1] * N)), u8(), u8(), u8()
    value, rate_out = d(), d()
    counts, ramp_over, state = (C.c_int16 * N)(), u8(), u8()
    previous = [0.0] * N
    prev_state = [0] * N
    prev_enable = [1] * N
    for k in range(8):
        s.hit(f"state {k}", False)
    now = 0
    while s.done < s.total:
        now = (now + 10) & 0xFFFFFFFF
        for i in range(N):
            c = configs[i]
            if r.random() < 0.01:
                setpoint[i] = r.choice([0.0, c.max_value, -c.max_value, c.max_value * 0.37,
                                        -c.max_value * 0.6, 5 * c.max_value, math.nan, math.inf])
            if r.random() < 0.002:
                enable[i] = 1 - enable[i]
            quick[i] = int(r.random() < 0.003) if not quick[i] else int(r.random() < 0.97)
            hold[i] = int(r.random() < 0.003) if not hold[i] else int(r.random() < 0.95)
            sync[i] = int(r.random() < 0.001)
            # Actual follows the output with a lag; sometimes it is held back (torque limit).
            if r.random() > 0.2:
                actual[i] += (value[i] - actual[i]) * 0.2
        code = lib.LDR_RampExecute(now, N, setpoint, actual, enable, quick, hold, sync,
                                   value, counts, ramp_over, state, rate_out)
        s.check(code == 0, f"LDR_RampExecute returned {code}")
        for i in range(N):
            c, v, st = configs[i], value[i], state[i]
            s.check(math.isfinite(v) and math.isfinite(rate_out[i]), f"channel {i}: not finite")
            s.check(st <= 7 and ramp_over[i] in (0, 1), f"channel {i}: state {st}")
            # Counts = value scaled to drive counts, clamped to full scale (± max_count).
            expected = max(-c.max_count, min(c.max_count, round(v / c.max_value * c.max_count)))
            s.check(abs(counts[i] - expected) <= 1, f"channel {i}: counts {counts[i]} vs {expected}")
            # Sync and enable with fly catch set the output to the actual value on purpose.
            restart = sync[i] or prev_state[i] == 6 or enable[i] != prev_enable[i]
            if st in (4, 7) and not restart:
                s.check(v == previous[i], f"channel {i}: output moved in state {st} "
                        f"(prev {previous[i]:.3f} -> {v:.3f}, setpoint {setpoint[i]}, enable {enable[i]}, "
                        f"quick {quick[i]}, hold {hold[i]}, sync {sync[i]}, prev state {prev_state[i]}, "
                        f"fly {c.fly_catch}, actual {actual[i]:.2f})")
            if st == 0 and math.isfinite(setpoint[i]) and enable[i] and not quick[i] and not hold[i]:
                target = max(-c.max_value, min(c.max_value, setpoint[i]))
                s.check(abs(v - target) < 1e-6 * c.max_value or abs(v - setpoint[i]) < 1e-6 * c.max_value,
                        f"channel {i}: reached but {v} != {setpoint[i]}")
            if c.ramp_time_mode == 0 and c.jerk == 0 and st in (1, 2) and not restart:
                limit = max(c.acceleration, c.deceleration) * DT * 1.0001 + 1e-9
                if c.rate_limit:
                    limit = min(limit, c.rate_limit * DT * 1.0001 + 1e-9)
                s.check(abs(v - previous[i]) <= limit, f"channel {i}: step {v - previous[i]:.3f} > {limit:.3f} "
                        f"(state {st}, prev state {prev_state[i]}, enable {enable[i]}, fly {c.fly_catch}, "
                        f"track {c.tracking_window}, setpoint {setpoint[i]}, prev {previous[i]:.2f}, actual {actual[i]:.2f})")
            s.hit(f"state {st}")
            previous[i] = v
            prev_state[i] = st
            prev_enable[i] = enable[i]
        s.step()
    lib.LDR_RampClose()
    s.finish()


if __name__ == "__main__":
    main()
