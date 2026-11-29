"""Generates execute_reference.json (next to this script): a cycle-exact RGS_Execute reference
for RGS Execute Test.vi (case d, via RGS Execute Replay.vi).

Run with a 64-bit Python (py -3.12) against labview/lvrgs.dll, the same DLL LabVIEW uses.
Sequence: machine config (reference_configs.json key "machine"), RGS_Configure at time_ms 0,
time_ms = 10 * cycle starting at 0; a perfect follower (actual = commanded position of the
previous cycle), start position (122, 145, 0) mm, tolerance 0.2 mm; home = 1 on cycles 5..34;
after Home Done, operator ack = 1 for 30 cycles; then target gear 1 and start = 1 for 30 cycles;
stops at the first cycle after that pulse with Done = 1 (or after 3000 cycles).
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


def main():
    config = json.load(open(os.path.join(HERE, "reference_configs.json")))["machine"]
    rgs = L.Rgs(os.path.join(LVRGS, "labview", "lvrgs.dll"))
    execute = rgs.lib.RGS_Execute
    execute.argtypes = [C.c_uint32, C.POINTER(C.c_double), C.POINTER(C.c_double)]
    cfg = (C.c_double * 289)(*config)
    assert rgs.lib.RGS_Init() == 0
    assert rgs.lib.RGS_Configure(0, C.cast(cfg, C.POINTER(L.Config))) == 0

    inp, out = (C.c_double * 21)(), (C.c_double * 28)()
    for a in range(3):
        inp[12 + a], inp[15 + a] = START[a], 0.2
    phase, t_phase = "home", HOME_AT
    times, inputs, outputs = [], [], []
    k = 0
    while k < MAX_CYCLES:
        pulse = t_phase <= k < t_phase + PULSE
        inp[9] = 1.0 if phase == "home" and pulse else 0.0      # home
        inp[10] = 1.0 if phase == "ack" and pulse else 0.0      # operator ack
        inp[6] = 1.0 if phase == "shift" and pulse else 0.0     # start
        if phase == "shift":
            inp[1] = 1.0                                        # target gear 1
        row = list(inp)
        code = execute(STEP_MS * k, inp, out)
        assert code == 0, code
        times.append(STEP_MS * k)
        inputs.append(row)
        outputs.append(list(out))
        for a in range(3):                                      # perfect follower
            inp[12 + a] = out[3 + a]
        k += 1
        if phase == "home" and k > t_phase + PULSE and out[17] == 1:
            phase, t_phase = "ack", k
        elif phase == "ack" and k >= t_phase + PULSE:
            phase, t_phase = "shift", k
        elif phase == "shift" and k > t_phase + PULSE and out[16] == 1:
            break
    rgs.lib.RGS_Close()

    n = len(times)
    stored = list(range(n)) if n <= 400 else sorted(set(range(0, n, 10)) | {n - 1})
    doc = {
        "_note": "RGS_Execute reference made by make_execute_reference.py (see its docstring for the "
                 "sequence). inputs: 21 DBL per cycle; outputs: 28 DBL at the cycles in output_cycles "
                 "(every cycle when there are 400 or fewer, else every 10th plus the last).",
        "cycles": n,
        "time_ms": times,
        "inputs": inputs,
        "output_cycles": stored,
        "outputs": [outputs[i] for i in stored],
    }
    with open(os.path.join(HERE, "execute_reference.json"), "w") as f:
        f.write(json.dumps(doc, separators=(",", ":")))
    print(f"cycles {n}, stored {len(stored)}, final state {out[19]:g}, gear {out[12]:g}, fault {out[20]:g}")


if __name__ == "__main__":
    main()
