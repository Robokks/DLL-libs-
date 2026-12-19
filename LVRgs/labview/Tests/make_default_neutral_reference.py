"""Generates the five default_neutral_reference_<n>.json files (next to this script): the cycle-exact
RGS_Execute reference of RGS Default Neutral Test.vi (default neutral N-D, DLL 0.2.0).

Run with a 64-bit Python (py -3.12) against labview/lvrgs.dll, the same DLL LabVIEW uses:
    py -3.12 make_default_neutral_reference.py

Configuration: reference_configs.json key "machine_nd" = RGS Default Config.vi (machine preset,
N-D enabled at X 67.5 Y 140 Z 85, home mode 2 = Default Neutral), RGS_Init, RGS_Configure at
time_ms 0. time_ms = 10 * cycle starting at 0; a perfect follower (actual = commanded position of
the previous cycle), start position (122, 145, 0) mm, tolerance 0.2 mm, torque 0.

One continuous run, cut into five segments; each segment is one file, replayed in order by
RGS Execute Replay.vi (the DLL keeps its state between the files):
  1 home   - home = 1 for 30 cycles from cycle 5; after Home Done operator ack = 1 for 30 cycles;
             ends at the first cycle with Homed = 1 and State Ready: gear 0, range 2 at N-D.
  2 N-L    - target gear 0 (N) + target range 0 (Low), start = 1 for 30 cycles: gear 0, range 0.
  3 gear 1 - target gear 1 + target range 0 (its table range): gear 1, range 0.
  4 N-D    - target gear 0 + target range 2 (N alone = default neutral): gear 0, range 2.
  5 gear 7 - target gear 7 + target range 1 (its table range); from N-D the path runs through
             N-H (path row 16): gear 7, range 1.
A shift segment ends at the first cycle after its start pulse with Done = 1 and Busy = 0.
Every segment checks Fault Code 0 and the expected gear / range in Python before it is written.

File format: as execute_reference.json (time_ms, inputs 21 DBL, output_cycles, outputs 28 DBL),
with EVERY cycle stored, plus segment, expected_gear, expected_range
and path_rows (Get Path table rows seen while busy, for information).
"""
import ctypes as C
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LVRGS = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(LVRGS, "tools"))
import lvrgs_dll as L  # noqa: E402

MAX_CYCLES, PULSE, HOME_AT, STEP_MS = 3000, 30, 5, 10
START = (122.0, 145.0, 0.0)
ND = (67.5, 140.0, 85.0)
# (file suffix, target gear ID, target range, expected gear, expected range)
SHIFTS = [("2_n_low", 0, 0, 0, 0), ("3_gear_1", 1, 0, 1, 0),
          ("4_n_default", 0, 2, 0, 2), ("5_gear_7", 7, 1, 7, 1)]


def main():
    config = json.load(open(os.path.join(HERE, "reference_configs.json")))["machine_nd"]
    rgs = L.Rgs(os.path.join(LVRGS, "labview", "lvrgs.dll"))
    lib = rgs.lib
    lib.RGS_Execute.argtypes = [C.c_uint32, C.POINTER(C.c_double), C.POINTER(C.c_double)]
    lib.RGS_GetPath.argtypes = [C.POINTER(C.c_double), C.c_uint32, C.POINTER(C.c_uint32)]
    cfg = (C.c_double * 293)(*config)
    assert lib.RGS_Init() == 0
    assert lib.RGS_Configure(0, C.cast(cfg, C.POINTER(L.Config))) == 0

    inp, out = (C.c_double * 21)(), (C.c_double * 28)()
    for a in range(3):
        inp[12 + a], inp[15 + a] = START[a], 0.2
    k = 0

    def run(segment, step_inputs, done, expected):
        nonlocal k
        times, inputs, outputs, rows, first = [], [], [], set(), k
        while True:
            assert k < MAX_CYCLES, segment
            step_inputs(k - first)
            inputs.append(list(inp))
            times.append(STEP_MS * k)
            assert lib.RGS_Execute(STEP_MS * k, inp, out) == 0
            outputs.append(list(out))
            if out[14] == 1:
                buf, n = (C.c_double * 95)(), C.c_uint32()
                assert lib.RGS_GetPath(buf, 19, C.byref(n)) == 0
                rows |= {int(buf[i * 5 + 4]) for i in range(n.value)}
            for a in range(3):                                  # perfect follower
                inp[12 + a] = out[3 + a]
            k += 1
            if done(k - first):
                break
        gear, rng, index = expected
        assert out[20] == 0, f"{segment}: fault {out[20]}"
        assert (out[12], out[13]) == (gear, rng), f"{segment}: gear {out[12]} range {out[13]}"
        doc = {"_note": "Segment of the default neutral reference made by make_default_neutral_reference.py "
                        "(see its docstring). Every cycle is stored.",
               "segment": segment, "cycles": len(times), "time_ms": times, "inputs": inputs,
               "output_cycles": list(range(len(times))), "outputs": outputs,
               "expected_gear": gear, "expected_range": rng,
               "path_rows": sorted(rows)}
        with open(os.path.join(HERE, f"default_neutral_reference_{segment}.json"), "w") as f:
            f.write(json.dumps(doc, separators=(",", ":")))
        print(f"{segment}: cycles {len(times)}, gear {out[12]:g}, range {out[13]:g}, "
              f"position index {out[0]:g}, X/Y/Z {out[3]:g}/{out[4]:g}/{out[5]:g}, path rows {sorted(rows)}")

    # 1 home: home pulse, ack pulse after Home Done, until Homed and Ready
    state = {"phase": "home", "t": HOME_AT}

    def home_inputs(i):
        p, t = state["phase"], state["t"]
        inp[9] = 1.0 if p == "home" and t <= i < t + PULSE else 0.0
        inp[10] = 1.0 if p == "ack" and t <= i < t + PULSE else 0.0

    def home_done(i):
        if state["phase"] == "home" and i > state["t"] + PULSE and out[17] == 1:
            state["phase"], state["t"] = "ack", i
        return state["phase"] == "ack" and i >= state["t"] + PULSE and out[18] == 1 and out[19] == 4

    run("1_home", home_inputs, home_done, (0, 2, None))
    assert [round(out[3 + a], 9) for a in range(3)] == list(ND), "homing did not end at N-D"

    for segment, gear, rng, eg, er in SHIFTS:
        def shift_inputs(i, gear=gear, rng=rng):
            inp[1], inp[2] = float(gear), float(rng)
            inp[6] = 1.0 if i < PULSE else 0.0

        run(segment, shift_inputs, lambda i: i > PULSE and out[16] == 1 and out[14] == 0, (eg, er, None))
    lib.RGS_Close()


if __name__ == "__main__":
    main()
