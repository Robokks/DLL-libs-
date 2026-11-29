"""Stress test of the LVRigCalc DLL through its C interface.

16 stations, every rig type, random configurations (gear tables, SGB, signs,
friction, averaging, diff lock) and random measurements including NaN / Inf / 1e300.
Every cycle checks: no NaN / Inf in any output, flags and codes in range, power
balance (losses = input - output), detected gears inside the tables.

Usage: python rigcalc.py <library> [--cycles N] [--seed S]
"""

import ctypes as C
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "LVRigCalc", "tools"))
from common import Stress  # noqa: E402
from lvrigcalc_dll import MOTOR, RESULT_FIELDS, RigCalc, station_config  # noqa: E402

STATIONS = 16


def random_config(r, rig):
    config = station_config(rig, pto=rig in (8, 9, 10) and r.random() < 0.5,
                            gears=tuple(r.choice([12, 8, 4, 2.8, 1.5, 1, -10]) for _ in range(r.randint(1, 12))))
    config.downstream_ratio = r.choice([0, 1, 2, 4])
    config.averaging_samples = r.choice([1, 1, 5, 50])
    config.mid_speed_measured = r.choice([0, 1])
    config.b2b_first_ratio = r.choice([0, 2])
    config.gear_count_2 = r.randint(0, 12)
    for g in range(int(config.gear_count_2)):
        config.gear_ratios_2[g] = r.choice([5, 2.5, 1, -3])
    for shaft in config.shafts:
        shaft.torque_source = r.choice([0, 1, 2, 2])
        shaft.torque_sign, shaft.speed_sign = r.choice([1, -1]), r.choice([1, -1])
        shaft.friction_torque = r.choice([0, 5])
        if r.random() < 0.3:
            shaft.sgb_count = 2
            shaft.sgb_ratio[0], shaft.sgb_ratio[1] = 1.0, 3.0
            for k in range(2):
                shaft.sgb_eff_to_motor[k], shaft.sgb_eff_to_uut[k] = 0.97, 0.96
    return config


def main():
    s = Stress("rigcalc")
    r = s.random
    rig = RigCalc(STATIONS, s.library)
    assert rig.code == 0
    configs = []
    for station in range(STATIONS):
        configs.append(random_config(r, station % 15 + 1))
        assert rig.configure(station, configs[-1]) == 0
    for name in ("efficiency valid", "gear detected", "gear 2 detected", "split OK", "split outside", "coast"):
        s.hit(name, False)
    values = [2000.0, 500.0, 1250.0, 125.0, -800.0, 0.0, 30.0]
    torques = [300.0, 1100.0, -300.0, 0.0, 40.0]
    while s.done < s.total:
        if r.random() < 0.01:
            station = r.randrange(STATIONS)
            configs[station] = random_config(r, r.randint(1, 15))
            s.check(rig.configure(station, configs[station]) == 0, "configure rejected a valid config")
        if r.random() < 0.01:
            rig.lib.LRC_SetDiffLock(r.randrange(STATIONS), r.randint(0, 1))
        for i in range(STATIONS * 8):
            bad = r.random() < 0.05
            rig.speed[i] = r.choice([math.nan, math.inf, 1e300]) if bad else r.choice(values) * (1 + r.uniform(-0.01, 0.01))
            rig.motor_torque[i] = r.choice(torques)
            rig.rts_torque[i] = r.choice(torques) if r.random() > 0.03 else math.nan
            rig.sgb_gear[i] = r.choice([0, 0, 1, 2, 9])
        code = rig.execute()
        s.check(code == 0, f"LRC_Execute returned {code}")
        for st in range(STATIONS):
            res = rig.result(st)
            bad = [k for k, v in res.items() if not math.isfinite(v)]
            s.check(not bad, f"station {st}: not finite {bad}")
            if bad:
                continue
            for flag in ("efficiency_valid", "efficiency_plausible", "efficiency_estimated", "ratio_valid", "configured"):
                s.check(res[flag] in (0, 1), f"station {st}: {flag} = {res[flag]}")
            s.check(res["flow_mode"] in (0, 1, 2) and res["split_check"] in (0, 1, 2), f"station {st}: codes")
            diff = res["power_in"] - res["power_out"]
            if math.isfinite(diff):
                scale = max(1.0, abs(res["power_in"]), abs(res["power_out"]))
                s.check(abs(res["power_loss"] - diff) <= 1e-9 * scale, f"station {st}: power balance")
            c = configs[st]
            s.check(res["detected_gear"] <= c.gear_count and res["detected_gear"] == int(res["detected_gear"]),
                    f"station {st}: gear {res['detected_gear']}")
            s.check(res["detected_gear_2"] <= c.gear_count_2, f"station {st}: gear 2 {res['detected_gear_2']}")
            s.hit("efficiency valid", res["efficiency_valid"] == 1)
            s.hit("gear detected", res["detected_gear"] > 0)
            s.hit("gear 2 detected", res["detected_gear_2"] > 0)
            s.hit("split OK", res["split_check"] == 1)
            s.hit("split outside", res["split_check"] == 2)
            s.hit("coast", res["flow_mode"] == 2)
        s.check(all(math.isfinite(rig.shaft_power[i]) for i in range(STATIONS * 8)), "shaft power not finite")
        s.step()
    rig.close()
    s.finish()


if __name__ == "__main__":
    main()
