"""Generates trace_path_reference.json (next to this script): an RGS_GetPath / RGS_GetTrace
reference for RGS Trace Path Test.vi (case b, via RGS Trace Path Replay.vi).

Run with a 64-bit Python (py -3.12) against labview/lvrgs.dll, the same DLL LabVIEW uses.
Sequence: the same as make_execute_reference.py - machine config (reference_configs.json key
"machine"), RGS_Init, RGS_Configure at time_ms 0, time_ms = 10 * cycle starting at 0; a perfect
follower (actual = commanded position of the previous cycle), start position (122, 145, 0) mm,
tolerance 0.2 mm; home = 1 on cycles 5..34; after Home Done, operator ack = 1 for 30 cycles; then
target gear 1 and start = 1 for 30 cycles; stops at the first cycle after that pulse with Done = 1.

Recorded:
- path: RGS_GetPath (rows 19) right after the RGS_Execute of path_cycle, the cycle in the MIDDLE
  of the gear-1 shift (the busy cycles of the shift phase whose path has rows);
- trace: RGS_GetTrace (rows 256) after the last cycle;
- path_rows_at_end: RGS_GetPath row count after the last cycle (0: idle).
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
PATH_ROWS, TRACE_ROWS = 19, 256      # 1 + MAX_STEPS (src/planner.rs), TRACE_SIZE (src/diag.rs)


def get_rows(fn, rows, cols):
    buf, n = (C.c_double * (rows * cols))(), C.c_uint32()
    code = fn(buf, rows, C.byref(n))
    assert code == 0, code
    return [list(buf[i * cols:(i + 1) * cols]) for i in range(n.value)]


def main():
    config = json.load(open(os.path.join(HERE, "reference_configs.json")))["machine"]
    rgs = L.Rgs(os.path.join(LVRGS, "labview", "lvrgs.dll"))
    lib = rgs.lib
    lib.RGS_Execute.argtypes = [C.c_uint32, C.POINTER(C.c_double), C.POINTER(C.c_double)]
    for name in ("RGS_GetPath", "RGS_GetTrace"):
        getattr(lib, name).argtypes = [C.POINTER(C.c_double), C.c_uint32, C.POINTER(C.c_uint32)]
    cfg = (C.c_double * 289)(*config)
    assert lib.RGS_Init() == 0
    assert lib.RGS_Configure(0, C.cast(cfg, C.POINTER(L.Config))) == 0

    inp, out = (C.c_double * 21)(), (C.c_double * 28)()
    for a in range(3):
        inp[12 + a], inp[15 + a] = START[a], 0.2
    phase, t_phase = "home", HOME_AT
    times, inputs, shift_paths = [], [], {}
    k = 0
    while k < MAX_CYCLES:
        pulse = t_phase <= k < t_phase + PULSE
        inp[9] = 1.0 if phase == "home" and pulse else 0.0      # home
        inp[10] = 1.0 if phase == "ack" and pulse else 0.0      # operator ack
        inp[6] = 1.0 if phase == "shift" and pulse else 0.0     # start
        if phase == "shift":
            inp[1] = 1.0                                        # target gear 1
        times.append(STEP_MS * k)
        inputs.append(list(inp))
        assert lib.RGS_Execute(STEP_MS * k, inp, out) == 0
        if phase == "shift" and out[14] == 1:                   # busy in the gear-1 shift
            path = get_rows(lib.RGS_GetPath, PATH_ROWS, 5)
            if path:
                shift_paths[k] = path
        for a in range(3):                                      # perfect follower
            inp[12 + a] = out[3 + a]
        k += 1
        if phase == "home" and k > t_phase + PULSE and out[17] == 1:
            phase, t_phase = "ack", k
        elif phase == "ack" and k >= t_phase + PULSE:
            phase, t_phase = "shift", k
        elif phase == "shift" and k > t_phase + PULSE and out[16] == 1:
            break
    trace = get_rows(lib.RGS_GetTrace, TRACE_ROWS, 4)
    path_rows_at_end = len(get_rows(lib.RGS_GetPath, PATH_ROWS, 5))
    lib.RGS_Close()

    busy = sorted(shift_paths)
    assert busy, "no busy cycle with a path in the shift"
    path_cycle = busy[len(busy) // 2]
    doc = {
        "_note": "RGS_GetPath / RGS_GetTrace reference made by make_trace_path_reference.py (see its "
                 "docstring for the sequence). inputs: 21 DBL per cycle. path: rows of 5 DBL (x, y, z, "
                 "phase, table row) read right after the RGS_Execute of cycle path_cycle (0-based). "
                 "trace: rows of 4 DBL (time ms, location, event, value) after the last cycle.",
        "cycles": len(times),
        "time_ms": times,
        "inputs": inputs,
        "path_cycle": path_cycle,
        "path_max_rows": PATH_ROWS,
        "path": shift_paths[path_cycle],
        "trace_max_rows": TRACE_ROWS,
        "trace": trace,
        "path_rows_at_end": path_rows_at_end,
    }
    with open(os.path.join(HERE, "trace_path_reference.json"), "w") as f:
        f.write(json.dumps(doc, separators=(",", ":")))
    print(f"cycles {len(times)}, busy shift cycles {busy[0]}..{busy[-1]}, path_cycle {path_cycle}, "
          f"path rows {len(shift_paths[path_cycle])}, trace rows {len(trace)}, "
          f"path rows at end {path_rows_at_end}")
    for row in shift_paths[path_cycle]:
        print("  path", row)


if __name__ == "__main__":
    main()
