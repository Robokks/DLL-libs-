"""Draws ramp block profiles from the real DLL into one HTML page.

Usage:  python tools/ramp_report.py [--library path/to/lvdrive.dll] [--report ramp_report.html]

Each case configures one ramp channel, runs 10 ms cycles through
LDR_RampExecute and plots set point, actual value and ramp output.
"""

import argparse
import ctypes as C
import html
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


class RampConfig(C.Structure):
    _fields_ = [(name, C.c_double) for name in (
        "ramp_time_mode", "acceleration", "deceleration", "quick_stop_rate", "jerk",
        "rate_limit", "max_value", "max_count", "fly_catch", "tracking_window")]


def load(path):
    name = {"win32": "lvdrive.dll"}.get(sys.platform, "liblvdrive.so")
    lib = C.CDLL(os.path.abspath(path or os.path.join(HERE, "..", "target", "release", name)))
    f64p, u8p = C.POINTER(C.c_double), C.POINTER(C.c_uint8)
    lib.LDR_RampInit.argtypes = [C.c_int32]
    lib.LDR_RampConfigure.argtypes = [C.c_int32, C.POINTER(RampConfig)]
    lib.LDR_RampExecute.argtypes = [C.c_uint32, C.c_int32, f64p, f64p, u8p, u8p, u8p, u8p,
                                    f64p, C.POINTER(C.c_int16), u8p, u8p, f64p]
    return lib


def base(**changes):
    values = dict(ramp_time_mode=0, acceleration=1000, deceleration=500, quick_stop_rate=4000,
                  jerk=0, rate_limit=0, max_value=3000, max_count=16384, fly_catch=0,
                  tracking_window=0)
    values.update(changes)
    return RampConfig(**values)


# Each case: title, description, config, duration ms, events {time_ms: {input: value}}.
CASES = [
    ("Rate mode", "Acceleration 1000/s, deceleration 500/s: 0 → 1500 → 0.",
     base(), 6000, {0: {"setpoint": 1500}, 2500: {"setpoint": 0}}),
    ("Zero crossing", "+1000 → −1000: decelerates to zero at 500/s, then accelerates at 1000/s.",
     base(), 6000, {0: {"setpoint": 1000}, 1500: {"setpoint": -1000}}),
    ("Time to target", "Ramp time 2 s for every set point change, whatever the step size.",
     base(ramp_time_mode=2, acceleration=2, deceleration=2), 7000,
     {0: {"setpoint": 600}, 2500: {"setpoint": 2600}, 5000: {"setpoint": 1000}}),
    ("S-curve", "Linear ramp vs. jerk 4000/s²: smooth start and stop, no overshoot.",
     base(jerk=4000), 4500, {0: {"setpoint": 1500}, 2200: {"setpoint": 300}}),
    ("Fly catch", "Ramp enabled while the motor still turns at 1800: starts from the actual value.",
     base(fly_catch=1), 4000,
     {0: {"enable": 0, "actual": 1800, "setpoint": 0}, 500: {"enable": 1, "setpoint": 600}}),
    ("Tracking window", "Drive at its limit (actual stays at 400): output held at most 100 ahead, then ramps normally.",
     base(tracking_window=100), 4000,
     {0: {"setpoint": 2000, "actual": 400}, 2500: {"actual": 2000}}),
    ("Quick stop and hold", "Hold at 1 s freezes, quick stop at 2.5 s ramps to 0 at 4000/s.",
     base(), 4000, {0: {"setpoint": 2000}, 1000: {"hold": 1}, 1800: {"hold": 0},
                    2500: {"quick_stop": 1}}),
]


def run_case(lib, config, duration_ms, events):
    lib.LDR_RampInit(1)
    lib.LDR_RampConfigure(0, C.byref(config))
    inputs = {"setpoint": 0.0, "actual": 0.0, "enable": 1, "quick_stop": 0, "hold": 0, "sync": 0}
    rows = []
    for time_ms in range(0, duration_ms + 1, 10):
        inputs.update(events.get(time_ms, {}))
        arrays = [(C.c_double * 1)(inputs["setpoint"]), (C.c_double * 1)(inputs["actual"])]
        flags = [(C.c_uint8 * 1)(int(inputs[k])) for k in ("enable", "quick_stop", "hold", "sync")]
        value, rate = (C.c_double * 1)(), (C.c_double * 1)()
        counts, over, state = (C.c_int16 * 1)(), (C.c_uint8 * 1)(), (C.c_uint8 * 1)()
        code = lib.LDR_RampExecute(time_ms, 1, *arrays, *flags, value, counts, over, state, rate)
        assert code == 0, code
        actual = inputs["actual"] if inputs["actual"] or inputs["setpoint"] == 0 else None
        rows.append((time_ms, inputs["setpoint"], inputs["actual"], value[0]))
    lib.LDR_RampClose()
    return rows


def plot(rows, show_actual):
    width, height, left, bottom, top = 720, 260, 56, 30, 12
    t_max = rows[-1][0]
    values = [v for r in rows for v in (r[1], r[3]) + ((r[2],) if show_actual else ())]
    low, high = min(values + [0]), max(values + [0])
    span = (high - low) or 1
    low -= span * 0.05
    high += span * 0.05
    x = lambda t: left + (t / t_max) * (width - left - 10)
    y = lambda v: top + (high - v) / (high - low) * (height - top - bottom)
    parts = [f'<svg viewBox="0 0 {width} {height}" role="img">']
    for i in range(5):
        v = low + (high - low) * i / 4
        parts.append(f'<line class="grid" x1="{left}" x2="{width - 10}" y1="{y(v):.1f}" y2="{y(v):.1f}"/>')
        parts.append(f'<text class="tick" x="{left - 6}" y="{y(v) + 4:.1f}" text-anchor="end">{v:.0f}</text>')
    for t in range(0, t_max + 1, 1000):
        parts.append(f'<text class="tick" x="{x(t):.1f}" y="{height - 10}" text-anchor="middle">{t // 1000} s</text>')

    def line(index, css):
        points = " ".join(f"{x(r[0]):.1f},{y(r[index]):.1f}" for r in rows)
        parts.append(f'<polyline class="{css}" points="{points}"/>')

    line(1, "setpoint")
    if show_actual:
        line(2, "actual")
    line(3, "output")
    parts.append("</svg>")
    return "".join(parts)


def main():
    parser = argparse.ArgumentParser(description="LVDrive ramp block profiles")
    parser.add_argument("--library")
    parser.add_argument("--report", default="ramp_report.html")
    args = parser.parse_args()
    lib = load(args.library)

    sections = []
    for title, text, config, duration, events in CASES:
        rows = run_case(lib, config, duration, events)
        show_actual = any("actual" in e for e in events.values())
        sections.append(f'<section><h2>{html.escape(title)}</h2><p>{html.escape(text)}</p>'
                        f'{plot(rows, show_actual)}</section>')

    page = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Ramp Block Profiles</title>
<style>
:root {{ --bg:#f6f7f9; --panel:#fff; --line:#d9dee5; --text:#1b2028; --muted:#5d6877;
  --sp:#8a94a3; --act:#2f7d4f; --out:#d0661a; color-scheme: light; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#101318; --panel:#181c22; --line:#2c333d;
  --text:#e6e9ee; --muted:#96a2b2; --sp:#8a94a3; --act:#4cc27a; --out:#ff9a4a; color-scheme: dark; }} }}
body {{ margin:0; background:var(--bg); color:var(--text); font:15px/1.5 system-ui,sans-serif; }}
main {{ max-width: 1100px; margin: 0 auto; padding: 20px max(16px, env(safe-area-inset-left)); display:grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 480px), 1fr)); gap: 16px; }}
header {{ padding: 18px max(16px, env(safe-area-inset-left)) 0; max-width: 1100px; margin: 0 auto; }}
h1 {{ margin: 0; font-size: 21px; }} h2 {{ margin: 0 0 4px; font-size: 16px; }}
p {{ margin: 0 0 8px; color: var(--muted); font-size: 14px; }}
section {{ background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 14px; min-width: 0; }}
svg {{ width: 100%; height: auto; display: block; }}
.grid {{ stroke: var(--line); }} .tick {{ fill: var(--muted); font-size: 11px; }}
polyline {{ fill: none; stroke-width: 2; }}
.setpoint {{ stroke: var(--sp); stroke-dasharray: 5 4; }} .actual {{ stroke: var(--act); }}
.output {{ stroke: var(--out); stroke-width: 2.5; }}
.legend span {{ display: inline-flex; align-items: center; gap: 6px; margin-right: 16px; font-size: 13px; }}
.legend i {{ width: 22px; height: 0; border-top: 3px solid; display: inline-block; }}
</style></head><body>
<header><h1>LVDrive ramp block</h1>
<p>Generated from the real DLL with tools/ramp_report.py, 10 ms cycles.</p>
<p class="legend"><span><i style="border-color:var(--sp);border-top-style:dashed"></i>Set point</span>
<span><i style="border-color:var(--act)"></i>Actual value</span>
<span><i style="border-color:var(--out)"></i>Ramp output</span></p></header>
<main>{''.join(sections)}</main></body></html>"""
    with open(args.report, "w", encoding="utf-8") as file:
        file.write(page)
    print(f"Report written to {os.path.abspath(args.report)}")


if __name__ == "__main__":
    main()
