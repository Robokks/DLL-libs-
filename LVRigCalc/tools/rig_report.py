"""HTML report: output parameters of every test rig type, from the real DLL.

Usage:  python tools/rig_report.py [--library path] [--report rig_report.html]

For each rig type an example operating point is calculated with LRC_Execute.
The page lists the shaft values and only the parameters that rig type outputs
(SPEC.md section 7).
"""

import argparse
import html
import math
import os

from lvrigcalc_dll import MOTOR, RIG_TYPES, SHAFTS, RigCalc, station_config

# Example operating points (drive). shaft: (speed rpm at the measuring point, torque Nm)
TRANSMISSION = {"IP": (2000, 300), "OP": (500, 1150)}
AXLE = {"IP": (2000, 330), "RA_LH": (500, 618), "RA_RH": (500, 618)}
FRONT = {"IP": (2000, 330), "FA_LH": (500, 618), "FA_RH": (500, 618)}
FOUR_BY_FOUR = {"IP": (2000, 400), "FA_LH": (125, 1100), "FA_RH": (125, 1100),
                "RA_LH": (125, 1700), "RA_RH": (125, 1700)}
PTO = {"PTO": (1000, 40)}
WITH_PTO_FRONT = {"IP": (2000, 330), "FA_LH": (500, 560), "FA_RH": (500, 560)}
WITH_PTO_REAR = {"IP": (2000, 330), "RA_LH": (500, 560), "RA_RH": (500, 560)}

EXAMPLES = [
    # rig, motors, pto, settings, shaft values, SGB on shafts (motor torque)
    (1, "2", False, {}, TRANSMISSION, []),
    (2, "2", False, {"mid_speed_measured": 1}, {"IP": (2000, 300), "MID": (500, 1169.6), "OP": (750, 760)}, []),
    (3, "3", False, {"downstream_ratio": 1.0}, {"IP": (2000, 330), "RA_LH": (1500, 200), "RA_RH": (1500, 200)}, ["RA_LH", "RA_RH"]),
    (4, "3", False, {"downstream_ratio": 1.0}, {"IP": (2000, 330), "RA_LH": (1500, 200), "RA_RH": (1500, 200)}, ["RA_LH", "RA_RH"]),
    (5, "3", False, {"downstream_ratio": 1.0}, AXLE, []),
    (6, "3", False, {"expected_rear_ratio": 4.0}, AXLE, []),
    (7, "3", False, {"expected_front_ratio": 4.0}, FRONT, []),
    (8, "4 (with PTO)", True, {"downstream_ratio": 1.0, "expected_pto_ratio": 2.0}, {**WITH_PTO_FRONT, **PTO}, []),
    (9, "3", False, {"downstream_ratio": 1.0}, AXLE, []),
    (10, "5 (without PTO)", False, {"downstream_ratio": 4.0, "expected_front_ratio": 16, "expected_rear_ratio": 16}, FOUR_BY_FOUR, []),
    (11, "2", False, {"downstream_ratio": 2.0}, {"IP": (2000, 300), "OP": (250, 2300)}, []),
    (12, "3", False, {"downstream_ratio": 2.0, "expected_front_ratio": 8, "expected_rear_ratio": 8},
     {"IP": (2000, 400), "FA_LH": (250, 1100), "RA_LH": (250, 1900)}, []),
    (13, "3", False, {"downstream_ratio": 4.0, "expected_front_ratio": 16}, {"IP": (2000, 330), "FA_LH": (125, 2300), "FA_RH": (125, 2300)}, []),
    (14, "3", False, {"downstream_ratio": 4.0, "expected_rear_ratio": 16}, {"IP": (2000, 330), "RA_LH": (125, 2300), "RA_RH": (125, 2300)}, []),
    (15, "5", False, {"downstream_ratio": 4.0, "expected_front_ratio": 16, "expected_rear_ratio": 16}, FOUR_BY_FOUR, []),
]

# Output parameters per rig type (SPEC.md section 7).
COMMON = [("power_in", "Input power", "kW"), ("power_out", "Output power", "kW"),
          ("power_loss", "Losses", "kW"), ("efficiency", "Efficiency", "%"),
          ("flow_mode", "Power flow", "")]
GEAR = [("ratio_overall", "Overall ratio", ""), ("detected_gear", "Detected gear", ""),
        ("gear_ratio_error", "Gear ratio error", "%"), ("torque_ratio", "Torque ratio", "")]
B2B = [("ratio_t1", "Ratio T1 (IP/MID)", ""), ("detected_gear", "Gear T1", ""),
       ("ratio_t2", "Ratio T2 (OP/MID)", ""), ("detected_gear_2", "Gear T2", ""),
       ("efficiency_1", "Efficiency transmission 1", "%"), ("efficiency_2", "Efficiency transmission 2", "%"),
       ("efficiency_estimated", "Estimated (√η total)", "")]
REAR = [("ratio_rear", "Rear ratio", ""), ("ratio_rear_error", "Rear ratio error", "%"),
        ("diff_speed_rear", "Rear diff. speed LH−RH", "rpm"), ("split_left_rear", "Rear left torque share", "%")]
FRONT_OUT = [("ratio_front", "Front ratio", ""), ("ratio_front_error", "Front ratio error", "%"),
             ("diff_speed_front", "Front diff. speed LH−RH", "rpm"), ("split_left_front", "Front left torque share", "%")]
SPLIT = [("split_front", "Front power share", "%")]
AGB_SPLIT = [("expected_split_front", "Expected front share (diff lock off)", "%"),
             ("split_error", "Split error", "% pts"), ("split_check", "Split check", "")]
PTO_OUT = [("pto_power", "PTO power", "kW"), ("pto_share", "PTO share of input", "%"),
           ("ratio_pto", "PTO ratio", ""), ("ratio_pto_error", "PTO ratio error", "%")]


def parameters(rig, pto):
    params = list(COMMON)
    if rig not in (6, 7):
        params += GEAR
    if rig == 2:
        params = COMMON + [("ratio_overall", "Overall ratio IP/OP", ""), ("torque_ratio", "Torque ratio", "")] + B2B
    if rig in (7, 8, 10, 13, 15):
        params += FRONT_OUT
    if rig in (3, 4, 5, 6, 9, 10, 14, 15):
        params += REAR
    if rig == 12:  # single front / rear AGB outputs: ratios, no wheel split
        params += FRONT_OUT[:2] + REAR[:2]
    if rig in (10, 12, 15):
        params += SPLIT
    if rig in (12, 15):
        params += AGB_SPLIT
    if pto:
        params += PTO_OUT
    return params


def fmt(value, unit, key):
    if key == "flow_mode":
        return {0: "Idle", 1: "Drive", 2: "Coast"}[int(value)]
    if key in ("detected_gear", "detected_gear_2"):
        return f"{int(value)}" if value else "none"
    if key == "split_check":
        return {0: "not checked", 1: "OK", 2: "outside"}[int(value)]
    if key == "efficiency_estimated":
        return "yes" if value else "no"
    return f"{value:,.2f} {unit}".strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library")
    parser.add_argument("--report", default="rig_report.html")
    args = parser.parse_args()

    cards = []
    for rig, motors, pto, settings, values, sgb_shafts in EXAMPLES:
        calc = RigCalc(1, args.library)
        config = station_config(rig, pto=pto, **settings)
        for name in sgb_shafts:
            shaft = config.shafts[SHAFTS.index(name)]
            shaft.torque_source, shaft.sgb_count = MOTOR, 1
            shaft.sgb_ratio[0], shaft.sgb_eff_to_motor[0] = 3.0, 0.97
        assert calc.configure(0, config) == 0, rig
        for name, (speed, torque) in values.items():
            calc.set_shaft(0, name, speed, torque)
        assert calc.execute() == 0
        result = calc.result(0)
        rows = []
        for i, name in enumerate(SHAFTS):
            power = calc.shaft_power[i]
            if name not in values:
                continue
            source = {0: "—", 1: "RTS", 2: "Motor"}[calc.shaft_source[i]]
            sgb = f" · SGB {calc.sgb_gear_used[i]}" if calc.sgb_gear_used[i] else ""
            rows.append(f"<tr><td>{name}</td><td>{calc.shaft_speed[i]:,.1f}</td>"
                        f"<td>{calc.shaft_torque[i]:,.1f}</td><td>{power:,.2f}</td><td>{source}{sgb}</td></tr>")
        outputs = "".join(
            f"<div class='kv'><span>{html.escape(label)}</span><b>{fmt(result[key], unit, key)}</b></div>"
            for key, label, unit in parameters(rig, pto))
        calc.close()
        assert all(math.isfinite(v) for v in result.values())
        cards.append(f"""<section class="card">
<header><span class="num">{rig}</span><div><h2>{html.escape(RIG_TYPES[rig])}</h2>
<p>{motors} motors</p></div></header>
<div class="wrap"><table><thead><tr><th>Shaft</th><th>rpm</th><th>Nm</th><th>kW</th><th>Source</th></tr></thead>
<tbody>{''.join(rows)}</tbody></table></div>
<div class="outputs">{outputs}</div></section>""")

    page = f"""<title>Test Rig Parameters</title>
<meta name="claude:viewport-fit-sides" content="cover">
<style>
:root {{ --bg:#f3f5f7; --panel:#fff; --line:#dbe1e8; --text:#18202a; --muted:#5b6778; --accent:#2d6aa8; }}
@media (prefers-color-scheme: dark) {{ :root:not([data-theme="light"]) {{ --bg:#10141a; --panel:#181d25;
  --line:#2b333f; --text:#e3e8ee; --muted:#98a4b4; --accent:#6aa3e8; color-scheme: dark; }} }}
:root[data-theme="dark"] {{ --bg:#10141a; --panel:#181d25; --line:#2b333f; --text:#e3e8ee; --muted:#98a4b4;
  --accent:#6aa3e8; color-scheme: dark; }}
body {{ margin:0; background:var(--bg); color:var(--text); font:14px/1.5 system-ui,sans-serif;
  padding-left:max(16px, env(safe-area-inset-left, 0px)); padding-right:max(16px, env(safe-area-inset-right, 0px)); }}
.top {{ max-width:1200px; margin:0 auto; padding-block:20px 4px; }}
h1 {{ margin:0; font-size:21px; text-wrap:balance; }} .top p {{ margin:4px 0 0; color:var(--muted); max-width:75ch; }}
main {{ max-width:1200px; margin:0 auto; padding-block:16px; display:grid;
  grid-template-columns:repeat(auto-fit, minmax(min(100%, 360px), 1fr)); gap:14px; }}
.card {{ background:var(--panel); border:1px solid var(--line); border-radius:10px; padding:14px; min-width:0; }}
.card header {{ display:flex; gap:12px; align-items:center; margin-bottom:10px; }}
.num {{ width:30px; height:30px; border-radius:8px; background:var(--accent); color:var(--panel); display:grid; place-items:center; font-weight:700; flex:none; }}
h2 {{ margin:0; font-size:15px; }} .card header p {{ margin:0; color:var(--muted); font-size:12px; }}
.wrap {{ overflow-x:auto; }}
table {{ width:100%; border-collapse:collapse; font-size:12.5px; font-variant-numeric:tabular-nums; margin-bottom:10px; }}
th, td {{ text-align:right; padding:3px 6px; border-bottom:1px solid var(--line); }}
th:first-child, td:first-child, th:last-child, td:last-child {{ text-align:left; }}
th {{ color:var(--muted); font-weight:600; }}
.outputs {{ display:grid; grid-template-columns:1fr 1fr; gap:4px 14px; font-size:12.5px; }}
.kv {{ display:flex; justify-content:space-between; gap:8px; border-bottom:1px dotted var(--line); padding:2px 0; }}
.kv span {{ color:var(--muted); }} .kv b {{ font-variant-numeric:tabular-nums; white-space:nowrap; }}
@media (max-width:420px) {{ .outputs {{ grid-template-columns:1fr; }} }}
</style>
<div class="top"><h1>Test rig output parameters</h1>
<p>Each card: an example operating point calculated with the real LVRigCalc DLL, and the parameters that rig type outputs (SPEC.md section 7).
Shaft values are at the unit under test (after SGB correction).</p></div>
<main>{''.join(cards)}</main>"""
    with open(args.report, "w", encoding="utf-8") as file:
        file.write(page)
    print(f"Report written to {os.path.abspath(args.report)}")


if __name__ == "__main__":
    main()
