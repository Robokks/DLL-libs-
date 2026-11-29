"""ctypes wrapper of the LVRigCalc DLL (used by the ABI test and the report)."""

import ctypes as C
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SHAFTS = ["IP", "OP", "MID", "FA_LH", "FA_RH", "RA_LH", "RA_RH", "PTO"]
NONE, RTS, MOTOR = 0, 1, 2

RIG_TYPES = {
    1: "Transmission", 2: "Back-to-back (two transmissions)",
    3: "Transmission with axle and slave gearbox", 4: "Transaxle with slave gearbox",
    5: "Transaxle without slave gearbox", 6: "Rear axle", 7: "Front axle",
    8: "Transmission with front axle", 9: "Transmission with rear axle",
    10: "Transmission with front and rear axle", 11: "Transmission with AGB 4x2",
    12: "Transmission with AGB 4x4", 13: "Transmission with AGB and front axle",
    14: "Transmission with AGB and rear axle", 15: "Transmission with AGB, front and rear axle",
}


class ShaftConfig(C.Structure):
    _fields_ = [("torque_source", C.c_double), ("torque_sign", C.c_double),
                ("speed_sign", C.c_double), ("sgb_count", C.c_double),
                ("sgb_ratio", C.c_double * 8), ("sgb_eff_to_motor", C.c_double * 8),
                ("sgb_eff_to_uut", C.c_double * 8), ("friction_torque", C.c_double)]


class StationConfig(C.Structure):
    _fields_ = [("rig_type", C.c_double), ("pto_present", C.c_double),
                ("gear_count", C.c_double), ("gear_ratios", C.c_double * 12)] + [
        (name, C.c_double) for name in (
            "downstream_ratio", "expected_front_ratio", "expected_rear_ratio",
            "expected_pto_ratio", "ratio_tolerance_pct", "min_speed_rpm", "min_power_kw",
            "averaging_samples", "mid_speed_measured", "b2b_first_ratio",
            "agb_rear_share_pct", "split_tolerance_pct", "gear_count_2")
    ] + [("gear_ratios_2", C.c_double * 12), ("shafts", ShaftConfig * 8)]


RESULT_FIELDS = [
    "power_in", "power_out", "power_loss", "efficiency", "efficiency_valid",
    "efficiency_plausible", "flow_mode", "efficiency_1", "efficiency_2",
    "efficiency_estimated", "ratio_valid", "ratio_overall", "detected_gear",
    "gear_ratio_error", "ratio_front", "ratio_front_error", "ratio_rear",
    "ratio_rear_error", "ratio_pto", "ratio_pto_error", "diff_speed_front",
    "diff_speed_rear", "split_left_front", "split_left_rear", "split_front",
    "pto_power", "pto_share", "torque_ratio", "ratio_t1", "ratio_t2", "detected_gear_2",
    "gear_ratio_error_2", "expected_split_front", "split_error",
    "split_check", "configured",
]


class Result(C.Structure):
    _fields_ = [(name, C.c_double) for name in RESULT_FIELDS]


def default_library_path():
    name = {"win32": "lvrigcalc.dll"}.get(sys.platform, "liblvrigcalc.so")
    return os.path.join(HERE, "..", "target", "release", name)


def station_config(rig_type, pto=False, gears=(12, 8, 4, 2.8, 1.5, 1, -10), **settings):
    config = StationConfig(rig_type=rig_type, pto_present=float(pto), gear_count=len(gears),
                           ratio_tolerance_pct=2, min_speed_rpm=50, min_power_kw=0.5,
                           averaging_samples=1)
    config.gear_count_2 = len(gears)  # back-to-back: transmission 2 uses the same table by default
    for i, ratio in enumerate(gears):
        config.gear_ratios[i] = config.gear_ratios_2[i] = ratio
    for name, value in settings.items():
        setattr(config, name, value)
    for shaft in config.shafts:
        shaft.torque_source, shaft.torque_sign, shaft.speed_sign = RTS, 1, 1
        for i in range(8):
            shaft.sgb_eff_to_motor[i] = shaft.sgb_eff_to_uut[i] = 1
    return config


class RigCalc:
    def __init__(self, stations, library_path=None):
        self.lib = C.CDLL(os.path.abspath(library_path or default_library_path()))
        f64p, u8p, u32p = C.POINTER(C.c_double), C.POINTER(C.c_uint8), C.POINTER(C.c_uint32)
        for name, args in {
            "LRC_Init": [C.c_int32], "LRC_Close": [], "LRC_Reset": [C.c_int32],
            "LRC_SetDiffLock": [C.c_int32, C.c_int32],
            "LRC_Configure": [C.c_int32, C.POINTER(StationConfig)],
            "LRC_Execute": [C.c_int32, f64p, f64p, f64p, f64p, f64p, f64p, f64p, u8p, u8p,
                            C.POINTER(Result)],
            "LRC_GetVersion": [u32p, u32p, u32p],
        }.items():
            function = getattr(self.lib, name)
            function.argtypes, function.restype = args, C.c_int32
        self.n = stations
        per_shaft = stations * 8
        self.speed, self.motor_torque = (C.c_double * per_shaft)(), (C.c_double * per_shaft)()
        self.rts_torque, self.sgb_gear = (C.c_double * per_shaft)(), (C.c_double * per_shaft)()
        self.shaft_torque, self.shaft_speed = (C.c_double * per_shaft)(), (C.c_double * per_shaft)()
        self.shaft_power = (C.c_double * per_shaft)()
        self.shaft_source, self.sgb_gear_used = (C.c_uint8 * per_shaft)(), (C.c_uint8 * per_shaft)()
        self.results = (Result * stations)()
        self.code = self.lib.LRC_Init(stations)

    def configure(self, station, config):
        return self.lib.LRC_Configure(station, C.byref(config))

    def set_diff_lock(self, station, locked):
        return self.lib.LRC_SetDiffLock(station, int(locked))

    def set_shaft(self, station, shaft, speed, torque):
        index = station * 8 + SHAFTS.index(shaft)
        self.speed[index] = speed
        self.motor_torque[index] = self.rts_torque[index] = torque

    def execute(self, count=None):
        return self.lib.LRC_Execute(
            self.n if count is None else count, self.speed, self.motor_torque, self.rts_torque,
            self.sgb_gear, self.shaft_torque, self.shaft_speed, self.shaft_power,
            self.shaft_source, self.sgb_gear_used, self.results)

    def result(self, station):
        r = self.results[station]
        return {name: getattr(r, name) for name in RESULT_FIELDS}

    def close(self):
        self.lib.LRC_Close()
