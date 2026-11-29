"""Formula Node equivalence check: rig_calc.formula.txt (compiled as C) vs the DLL.

Usage: python check_formula.py <liblvrigcalc.so> [cases]
Builds formula_harness.c with gcc, runs random configurations and inputs through
both (averaging 1, SGB gear selected explicitly) and compares every output.
"""

import ctypes as C
import math
import os
import random
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "tools"))
from lvrigcalc_dll import MOTOR, RigCalc, station_config  # noqa: E402

# Formula Node output -> DLL result field
OUTPUTS = {
    "p_in": "power_in", "p_out": "power_out", "p_loss": "power_loss", "eff": "efficiency",
    "eff_valid": "efficiency_valid", "eff_plaus": "efficiency_plausible", "flow": "flow_mode",
    "eff1": "efficiency_1", "eff2": "efficiency_2", "eff_est": "efficiency_estimated",
    "ratio_valid": "ratio_valid", "r_all": "ratio_overall", "gear": "detected_gear",
    "gear_err": "gear_ratio_error", "r_front": "ratio_front", "r_front_err": "ratio_front_error",
    "r_rear": "ratio_rear", "r_rear_err": "ratio_rear_error", "r_pto": "ratio_pto",
    "r_pto_err": "ratio_pto_error", "dn_front": "diff_speed_front", "dn_rear": "diff_speed_rear",
    "spl_lf": "split_left_front", "spl_lr": "split_left_rear", "spl_front": "split_front",
    "p_pto": "pto_power", "pto_share": "pto_share", "tq_ratio": "torque_ratio",
    "r_t1": "ratio_t1", "r_t2": "ratio_t2", "gear2": "detected_gear_2",
    "gear2_err": "gear_ratio_error_2", "exp_split": "expected_split_front", "split_err": "split_error", "split_chk": "split_check",
}


def build():
    out = os.path.join(tempfile.mkdtemp(), "formula.so")
    subprocess.run(["gcc", "-O1", "-shared", "-fPIC", "-o", out,
                    os.path.join(HERE, "formula_harness.c"), "-lm"], check=True)
    return C.CDLL(out)


def close(a, b):
    return a == b or abs(a - b) <= 1e-9 * max(1.0, abs(a), abs(b))


def main():
    library = sys.argv[1]
    cases = int(sys.argv[2]) if len(sys.argv) > 2 else 20000
    fn = build()
    dbl = lambda name: C.c_double.in_dll(fn, name)          # noqa: E731
    arr = lambda name, n: (C.c_double * n).in_dll(fn, name)  # noqa: E731
    rng = random.Random(1)
    pick = rng.choice
    failures = 0
    for case in range(cases):
        rig = rng.randint(1, 15)
        pto = rig in (8, 9, 10) and rng.random() < 0.5
        gears = [pick([12, 8, 4, 2.8, 1.5, 1, -10, 3.9]) for _ in range(rng.randint(0, 12))]
        settings = dict(
            downstream_ratio=pick([0, 1, 2, 4]), expected_front_ratio=pick([0, 8, 16]),
            expected_rear_ratio=pick([0, 4, 8]), expected_pto_ratio=pick([0, 2]),
            ratio_tolerance_pct=pick([0.5, 2, 10]), min_speed_rpm=pick([0, 50]),
            min_power_kw=pick([0, 0.5]), mid_speed_measured=pick([0, 1]),
            b2b_first_ratio=pick([0, 2, 4]), agb_rear_share_pct=pick([0, 60, 70]),
            split_tolerance_pct=pick([0, 2, 40]))
        diff_lock = pick([0, 1])
        config = station_config(rig, pto=pto, gears=gears or (1,), **settings)
        config.gear_count = len(gears)
        gears2 = [pick([5, 2.5, 4, 1, -3]) for _ in range(rng.randint(0, 12))]
        config.gear_count_2 = len(gears2)
        for i, ratio in enumerate(gears2):
            config.gear_ratios_2[i] = ratio
        calc = RigCalc(1, library)
        sel = []
        for shaft in config.shafts:
            shaft.torque_source = pick([0, 1, 2, 2])
            shaft.torque_sign, shaft.speed_sign = pick([1, -1]), pick([1, -1])
            shaft.friction_torque = pick([0, 5])
            ratio, em, eu = 0.0, 1.0, 1.0
            if rng.random() < 0.4:
                ratio, em, eu = pick([1.0, 2.5, 3.0]), pick([0.97, 0.9]), pick([0.96, 0.92])
                shaft.sgb_count, shaft.sgb_ratio[0] = 1, ratio
                shaft.sgb_eff_to_motor[0], shaft.sgb_eff_to_uut[0] = em, eu
            sel.append((ratio, em, eu))
        assert calc.configure(0, config) == 0, case
        calc.set_diff_lock(0, diff_lock)
        for i in range(8):
            calc.speed[i] = pick([0, 1, -800, 2000, 500, 250, 1250, math.nan, 1e9])
            calc.motor_torque[i] = pick([0, 50, -300, 1100, math.inf])
            calc.rts_torque[i] = pick([0, 120, -60, 1900, math.nan])
            calc.sgb_gear[i] = 1 if sel[i][0] else 0
        assert calc.execute() == 0
        expected = calc.result(0)
        # Same case through the Formula Node code
        for name, value in [("rig_type", rig), ("pto", float(pto)), ("gear_count", len(gears)),
                            ("downstream", settings["downstream_ratio"]),
                            ("exp_front", settings["expected_front_ratio"]),
                            ("exp_rear", settings["expected_rear_ratio"]),
                            ("exp_pto", settings["expected_pto_ratio"]),
                            ("tol_pct", settings["ratio_tolerance_pct"]),
                            ("min_speed", settings["min_speed_rpm"]),
                            ("min_power", settings["min_power_kw"]),
                            ("mid_measured", settings["mid_speed_measured"]),
                            ("b2b_ratio1", settings["b2b_first_ratio"]),
                            ("agb_rear", settings["agb_rear_share_pct"]),
                            ("split_tol", settings["split_tolerance_pct"]),
                            ("diff_lock", diff_lock), ("gear_count2", len(gears2))]:
            dbl(name).value = value
        g = arr("gears", 12)
        g2 = arr("gears2", 12)
        for i in range(12):
            g[i] = gears[i] if i < len(gears) else 0
            g2[i] = gears2[i] if i < len(gears2) else 0
        for i, shaft in enumerate(config.shafts):
            arr("speed", 8)[i], arr("mtq", 8)[i] = calc.speed[i], calc.motor_torque[i]
            arr("rtq", 8)[i], arr("src", 8)[i] = calc.rts_torque[i], shaft.torque_source
            arr("tsign", 8)[i], arr("ssign", 8)[i] = shaft.torque_sign, shaft.speed_sign
            arr("sgb_i", 8)[i], arr("eff_m", 8)[i], arr("eff_u", 8)[i] = sel[i]
            arr("friction", 8)[i] = shaft.friction_torque
        fn.formula_node()
        bad = [f"{fo}={dbl(fo).value!r} dll={expected[fd]!r}"
               for fo, fd in OUTPUTS.items() if not close(dbl(fo).value, expected[fd])]
        for name, dll in (("sh_tq", calc.shaft_torque), ("sh_n", calc.shaft_speed),
                          ("sh_p", calc.shaft_power)):
            bad += [f"{name}[{i}]={arr(name, 8)[i]!r} dll={dll[i]!r}"
                    for i in range(8) if not close(arr(name, 8)[i], dll[i])]
        calc.close()
        if bad:
            failures += 1
            if failures <= 5:
                print(f"case {case} rig {rig} pto {pto}: " + "; ".join(bad[:6]))
    print(f"{cases - failures}/{cases} cases identical")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
