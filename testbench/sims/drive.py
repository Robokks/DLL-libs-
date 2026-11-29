"""Ramp simulator: the real LVDrive DLL ramps a set point; a simple drive model
follows the ramp output (actual value). 10 ms real-time loop, one channel."""

import ctypes as C
import math

from . import Loop, Ring

PAGE = "sim_drive.html"
STATES = ["Reached", "Accelerating", "Decelerating", "Quick stop", "Held", "Tracking",
          "Bypass (disabled)", "Invalid set point"]


class RampConfig(C.Structure):
    _fields_ = [(n, C.c_double) for n in (
        "ramp_time_mode", "acceleration", "deceleration", "quick_stop_rate", "jerk",
        "rate_limit", "max_value", "max_count", "fly_catch", "tracking_window")]


DEFAULT_CONFIG = dict(ramp_time_mode=0, acceleration=500, deceleration=800, quick_stop_rate=3000,
                      jerk=0, rate_limit=0, max_value=3000, max_count=16384, fly_catch=0,
                      tracking_window=0)


class DriveSim:
    def __init__(self, path):
        self.lib = C.CDLL(path)
        lib = self.lib
        lib.LDR_RampConfigure.argtypes = [C.c_int32, C.POINTER(RampConfig)]
        lib.LDR_RampPreset.argtypes = [C.c_int32, C.c_double]
        d, u8 = C.POINTER(C.c_double), C.POINTER(C.c_uint8)
        lib.LDR_RampExecute.argtypes = [C.c_uint32, C.c_int32, d, d, u8, u8, u8, u8, d,
                                        C.POINTER(C.c_int16), u8, u8, d]
        assert lib.LDR_RampInit(1) == 0
        self.config = dict(DEFAULT_CONFIG)
        self.inputs = dict(setpoint=0.0, enable=1, quick_stop=0, hold=0, sync=0)
        self.drive = dict(lag_ms=150, torque_limited=0)   # plant settings
        self.error = ""
        self.apply_config()
        self.setpoint, self.actual = (C.c_double * 1)(), (C.c_double * 1)()
        self.en, self.qs, self.hold, self.sync = ((C.c_uint8 * 1)() for _ in range(4))
        self.value, self.rate = (C.c_double * 1)(), (C.c_double * 1)()
        self.counts, self.over, self.state = (C.c_int16 * 1)(), (C.c_uint8 * 1)(), (C.c_uint8 * 1)()
        self.now, self.history = 0, Ring(1200)
        self.loop = Loop(self.step, 10)
        self.loop.start()

    def apply_config(self):
        code = self.lib.LDR_RampConfigure(0, C.byref(RampConfig(**self.config)))
        self.error = "" if code == 0 else f"LDR_RampConfigure returned {code} (INVALID_CONFIG: check the settings)"
        return code

    def step(self):
        self.now = (self.now + 10) & 0xFFFFFFFF
        sp = self.inputs["setpoint"]
        self.setpoint[0] = sp
        self.en[0], self.qs[0] = int(self.inputs["enable"]), int(self.inputs["quick_stop"])
        self.hold[0], self.sync[0] = int(self.inputs["hold"]), int(self.inputs["sync"])
        code = self.lib.LDR_RampExecute(self.now, 1, self.setpoint, self.actual, self.en, self.qs,
                                        self.hold, self.sync, self.value, self.counts, self.over,
                                        self.state, self.rate)
        self.inputs["sync"] = 0  # pulse
        # Drive model: first-order lag; with "torque limited" it cannot accelerate.
        lag = max(10.0, float(self.drive["lag_ms"]))
        change = (self.value[0] - self.actual[0]) * min(1.0, 10.0 / lag)
        if self.drive["torque_limited"] and abs(self.actual[0] + change) > abs(self.actual[0]):
            change = 0.0
        self.actual[0] += change
        self.history.add(dict(t=self.now / 1000, sp=sp if math.isfinite(sp) else None,
                              value=self.value[0], actual=self.actual[0], state=self.state[0],
                              rate=self.rate[0], code=code))

    def get(self, name, query):
        if name == "state":
            since = int(query.get("since", ["0"])[0])
            with self.loop.lock:
                last = self.history.items[-1] if self.history.items else {}
                return dict(history=self.history.since(since), config=self.config, inputs=self.inputs,
                            drive=self.drive, error=self.error, counts=self.counts[0],
                            ramp_over=self.over[0], state_text=STATES[last.get("state", 0)] if last else "")
        return {"error": "unknown"}

    def post(self, name, body):
        with self.loop.lock:
            if name == "config":
                self.config.update({k: float(v) for k, v in body.items() if k in self.config})
                return {"code": self.apply_config(), "error": self.error}
            if name == "inputs":
                for k, v in body.items():
                    if k == "setpoint":
                        self.inputs[k] = float(v) if v not in ("nan", "inf") else float(v)
                    elif k in self.inputs:
                        self.inputs[k] = int(v)
                return {"ok": True}
            if name == "drive":
                self.drive.update({k: float(v) for k, v in body.items() if k in self.drive})
                return {"ok": True}
            if name == "preset":
                return {"code": self.lib.LDR_RampPreset(0, float(body.get("value", 0)))}
        return {"error": "unknown"}


def create(path):
    return DriveSim(path)
