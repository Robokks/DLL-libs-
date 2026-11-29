"""Stress test of the LVFilter_V2 DLL through its C interface.

64 filter IDs with random filter types / settings, random signals including NaN /
Inf / huge values, reconfiguration (transactions), reset and release.
Checks: return codes only from the documented set, outputs finite when OK, the
output buffer untouched on an error, pass-through equals the input, moving average
within the min / max of its window.

Usage: python filter.py <library> [--cycles N] [--seed S]
"""

import ctypes as C
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Stress  # noqa: E402

CODES = {0, -1, -2, -4, -6, -7, -8, -9}
SENTINEL = -777.0


def main():
    s = Stress("filter")
    r = s.random
    lib = C.CDLL(s.library)
    P = C.POINTER(C.c_double)
    f = lib.LVF_AutoFilter
    f.argtypes = [C.c_uint32, C.c_int32, C.c_int32, P, C.c_int32, P, C.c_int32, P, C.c_int32]
    f.restype = C.c_int32
    ids = list(range(1, 65))
    configs, history = {}, {i: [] for i in ids}
    for name in ("ok", "bad input rejected", "reconfigured", "released", "moving average checked"):
        s.hit(name, False)
    while s.done < s.total:
        i = r.choice(ids)
        if i not in configs or r.random() < 0.01:
            kind = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8])
            window = r.choice([2, 4, 16])
            configs[i] = [kind, 100, 5, 20, window, 0.2]
            history[i] = []
            s.hit("reconfigured")
        cfg = configs[i]
        if r.random() < 0.005:
            s.check(f(i, 2, 0, None, 0, None, 0, None, 0) in CODES, "release code")
            configs.pop(i)
            s.hit("released")
            s.step()
            continue
        bad = r.random() < 0.03
        value = r.choice([math.nan, math.inf, 1e151]) if bad else r.uniform(-100, 100)
        x = (C.c_double * 1)(value)
        c = (C.c_double * 6)(*cfg)
        out = (C.c_double * 1)(SENTINEL)
        code = f(i, 3, 0, x, 1, c, 6, out, 1)
        s.check(code in CODES, f"id {i}: unexpected code {code}")
        if bad:
            s.check(code != 0 and out[0] == SENTINEL, f"id {i}: bad input {value} accepted ({code})")
            s.hit("bad input rejected", code != 0)
        elif code == 0:
            s.hit("ok")
            s.check(math.isfinite(out[0]), f"id {i}: output not finite")
            history[i].append(value)
            if cfg[0] == 0:
                s.check(out[0] == value, f"id {i}: pass-through {out[0]} != {value}")
            if cfg[0] == 4:
                window = history[i][-int(cfg[4]):]
                s.check(min(window) - 1e-9 <= out[0] <= max(window) + 1e-9, f"id {i}: moving average outside window")
                s.hit("moving average checked")
        else:
            s.check(out[0] == SENTINEL, f"id {i}: output written on error {code}")
        s.step()
    for i in ids:
        f(i, 2, 0, None, 0, None, 0, None, 0)
    s.finish()


if __name__ == "__main__":
    main()
