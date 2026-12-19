"""LabVIEW host stand-in: plays the LabVIEW RGS host loop in Python, so the web UI and the
servo simulator can be checked end to end without LabVIEW.

It does exactly what the LabVIEW host VI must do every cycle (see README "LabVIEW host VI"):

1. read the newest ``rgs/hmi``      (12 DBL) -> RgsInputs[0..11]
2. read the newest ``rgs/feedback`` (7 DBL)  -> RgsInputs actual[12..14], torque[18..20]
   (tolerance[15..17] is a host constant, 0.2 mm)
3. ``RGS_Execute(time_ms, inputs, outputs)``
4. write ``rgs/command`` (10 DBL) = outputs position[3..5], velocity[6..8], torque_limit[9..11], phase[23]
5. write ``rgs/status``  (28 DBL) = all outputs
6. every 10th cycle: ``RGS_GetPath`` (19 rows x 5 DBL) and write ``rgs/path``
   = [count, x0, y0, z0, phase0, row0, x1, ...] (1 + 5 * count DBL; [0] when no move is planned)
7. wait for the next period (10 ms)

The DLL is loaded through ``LVRgs/tools/lvrgs_dll.py`` (default: ``LVRgs/target/release/lvrgs.dll``
when built, else ``LVRgs/labview/lvrgs.dll``; DLL 0.2.0+ needed) and configured with a preset from
``LVRgs/labview/Tests/reference_configs.json`` (default ``machine``), as 293 DBL: a 289-value
entry is padded by ``rgs_info.load_config``. ``machine`` gets the PLACEHOLDER default neutral N-D
(``rgs_info.MACHINE_NEUTRAL_DEFAULT``, enabled) and home mode 2, so homing ends at N-D.
"""

from __future__ import annotations

import argparse
import ctypes as C
import statistics
import sys
import time
from pathlib import Path
from typing import List, Optional, Sequence

import nwstreams as nw

import rgs_info
from rgs_servo_sim import _enable_fine_timer, item_url

sys.path.insert(0, str(rgs_info.LVRGS / "tools"))
import lvrgs_dll  # noqa: E402

DBL_ARRAY = nw.Array(nw.DBL)
PATH_EVERY = 10  # cycles between rgs/path writes


def read_path(rgs: "lvrgs_dll.Rgs") -> List[float]:
    """``RGS_GetPath`` as the rgs/path array: [count, x, y, z, phase, row, ...]."""
    rows = rgs_info.MAX_PATH_ROWS
    buf, n = (C.c_double * (rows * rgs_info.PATH_ROW_DBL))(), C.c_uint32()
    code = rgs.lib.RGS_GetPath(buf, rows, C.byref(n))
    if code != 0:
        return [0.0]
    return [float(n.value), *buf[:n.value * rgs_info.PATH_ROW_DBL]]


def newest_array(values: Sequence[object], length: int) -> Optional[List[float]]:
    for v in reversed(values):
        if isinstance(v, list) and len(v) >= length:
            return [float(x) for x in v]
    return None


def main(argv: Optional[Sequence[str]] = None) -> int:
    p = argparse.ArgumentParser(description="LabVIEW RGS host stand-in (DLL + DataSocket)")
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=3015)
    p.add_argument("--dll", default=str(rgs_info.DEFAULT_DLL))
    p.add_argument("--config-json", default=str(rgs_info.DEFAULT_CONFIGS))
    p.add_argument("--config-key", default="machine")
    p.add_argument("--period-ms", type=int, default=10)
    p.add_argument("--tolerance", type=float, default=0.2, help="in-position tolerance, mm (all axes)")
    p.add_argument("--item-prefix", default="rgs", metavar="PREFIX",
                   help="default item names dstp://localhost/PREFIX/<name> (default rgs)")
    p.add_argument("--hmi-item")
    p.add_argument("--status-item")
    p.add_argument("--command-item")
    p.add_argument("--feedback-item")
    p.add_argument("--path-item", help="planned path item ('none' disables it)")
    p.add_argument("--duration", type=float, help="stop after S seconds")
    a = p.parse_args(argv)
    for name in ("hmi", "status", "command", "feedback", "path"):
        if getattr(a, f"{name}_item") is None:
            setattr(a, f"{name}_item", item_url(a.item_prefix, name))

    rgs = lvrgs_dll.Rgs(a.dll)
    values = rgs_info.load_config(Path(a.config_json), a.config_key)
    cfg = lvrgs_dll.Config.from_buffer_copy((C.c_double * len(values))(*values))
    code = rgs.start(cfg)
    if code != 0:
        hint = " (the default neutral needs DLL 0.2.0+: --dll LVRgs/target/release/lvrgs.dll)" if rgs.version() < (0, 2, 0) else ""
        raise SystemExit(f"RGS_Configure returned {code}{hint}")
    inp = rgs.inputs
    for i in range(3):
        inp.tolerance[i] = a.tolerance

    ds = nw.DataSocketClient(a.host, a.port)
    hmi = ds.open(a.hmi_item)
    fb = ds.open(a.feedback_item)
    cmd = ds.open(a.command_item, mode=ds.MODE_WRITE)
    status = ds.open(a.status_item, mode=ds.MODE_WRITE)
    path = None if a.path_item.lower() == "none" else ds.open(a.path_item, mode=ds.MODE_WRITE)
    time.sleep(0.05)
    ds.drain(hmi)  # stale value from an earlier run: wait for a fresh one
    nd = f"N-D at {values[290]:g}/{values[291]:g}/{values[292]:g}" if values[289] else "N-D disabled"
    print(f"stand-in: RGS {'.'.join(map(str, rgs.version()))}, config '{a.config_key}' ({nd}, home mode {values[285]:g}), "
          f"{a.period_ms} ms, DataSocket {a.host}:{a.port}", flush=True)

    _enable_fine_timer()
    period = a.period_ms / 1000.0
    t0 = time.perf_counter()
    deadline = t0 + period
    end = None if a.duration is None else t0 + a.duration
    exec_us: List[float] = []
    lateness: List[float] = []
    have_fb = False
    cycles = 0
    try:
        while end is None or time.perf_counter() < end:
            h = newest_array(ds.drain(hmi), rgs_info.HMI_LEN)
            if h is not None:
                (inp.mode, inp.target_gear, inp.target_range, inp.set_position[0], inp.set_position[1],
                 inp.set_position[2], inp.start, inp.stop, inp.fault_reset, inp.home, inp.operator_ack,
                 inp.last_range) = h[:12]
            f = newest_array(ds.drain(fb), 7)
            if f is not None:
                have_fb = True
                for i in range(3):
                    inp.actual[i], inp.torque[i] = f[i], f[3 + i]
            if have_fb:  # Execute only once the drives have reported an actual position
                now_ms = int((time.perf_counter() - t0) * 1000)
                rgs.now = now_ms - a.period_ms  # Rgs.cycle adds the step
                te = time.perf_counter()
                code = rgs.cycle(a.period_ms)
                exec_us.append((time.perf_counter() - te) * 1e6)
                if code != 0:
                    print(f"RGS_Execute returned {code}", flush=True)
                o = rgs.out
                ds.write(cmd, [*o.position, *o.velocity, *o.torque_limit, o.phase], dtype=DBL_ARRAY)
                ds.write(status, list((C.c_double * rgs_info.OUTPUTS_LEN).from_buffer_copy(o)), dtype=DBL_ARRAY)
                if path is not None and cycles % PATH_EVERY == 0:
                    ds.write(path, read_path(rgs), dtype=DBL_ARRAY)
                cycles += 1
            delay = deadline - time.perf_counter()
            lateness.append(-delay * 1000)
            if delay > 0:
                time.sleep(delay)
            deadline += period
            if delay < -5 * period:
                deadline = time.perf_counter() + period
    except KeyboardInterrupt:
        pass
    finally:
        ds.close()
        if exec_us:
            print(f"stand-in: {cycles} cycles, RGS_Execute median {statistics.median(exec_us):.1f} us; "
                  f"loop overrun cycles {sum(1 for x in lateness if x > 0)}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
