"""Filter simulator: a signal generator feeds the same signal into four channels of the
real LVFilter_V2 DLL (one LVF_AutoFilter call, mode 3) every 10 ms (fs = 100 Hz)."""

import ctypes as C
import math
import random

from . import Loop, Ring

PAGE = "sim_filter.html"
TYPES = ["Bypass", "Low pass", "High pass", "Band pass", "Moving average",
         "Cumulative average", "Exponential moving average", "Band stop", "Moving RMS"]
CHANNELS = 4
FS = 100.0
ID = 1


class FilterSim:
    def __init__(self, path):
        lib = C.CDLL(path)
        p = C.POINTER(C.c_double)
        self.f = lib.LVF_AutoFilter
        self.f.argtypes = [C.c_uint32, C.c_int32, C.c_int32, p, C.c_int32, p, C.c_int32, p, C.c_int32]
        self.f.restype = C.c_int32
        self.signal = dict(offset=0.0, amp1=10.0, freq1=0.5, amp2=2.0, freq2=12.0, noise=1.0, step=0.0)
        self.channels = [dict(type=1, f1=2.0, f2=10.0, window=10, alpha=0.1),
                         dict(type=4, f1=2.0, f2=10.0, window=20, alpha=0.1),
                         dict(type=6, f1=2.0, f2=10.0, window=10, alpha=0.05),
                         dict(type=8, f1=2.0, f2=10.0, window=25, alpha=0.1)]
        self.x, self.y = (C.c_double * CHANNELS)(), (C.c_double * CHANNELS)()
        self.config = (C.c_double * (6 * CHANNELS))()
        self.reset_pulse, self.spike, self.code, self.t = 1, 0.0, 0, 0.0
        self.random = random.Random(1)
        self.history = Ring(1500)
        self.loop = Loop(self.step, 10)
        self.loop.start()

    def build_config(self):
        for i, c in enumerate(self.channels):
            self.config[6 * i:6 * i + 6] = [c["type"], FS, c["f1"], c["f2"], c["window"], c["alpha"]]

    def step(self):
        self.t += 1 / FS
        s = self.signal
        v = (s["offset"] + s["step"] + s["amp1"] * math.sin(2 * math.pi * s["freq1"] * self.t)
             + s["amp2"] * math.sin(2 * math.pi * s["freq2"] * self.t)
             + s["noise"] * self.random.gauss(0, 1) + self.spike)
        self.spike = 0.0
        for i in range(CHANNELS):
            self.x[i] = v
            self.y[i] = math.nan
        self.build_config()
        self.code = self.f(ID, 3, self.reset_pulse, self.x, CHANNELS, self.config, 6 * CHANNELS, self.y, CHANNELS)
        self.reset_pulse = 0
        sample = dict(t=self.t, x=v, code=self.code)
        for i in range(CHANNELS):
            sample[f"y{i}"] = self.y[i] if self.code == 0 else None
        self.history.add(sample)

    def get(self, name, query):
        if name == "state":
            since = int(query.get("since", ["0"])[0])
            with self.loop.lock:
                return dict(history=self.history.since(since), signal=self.signal, channels=self.channels,
                            code=self.code, types=TYPES, fs=FS)
        return {"error": "unknown"}

    def post(self, name, body):
        with self.loop.lock:
            if name == "signal":
                self.signal.update({k: float(v) for k, v in body.items() if k in self.signal})
            elif name == "channel":
                i = int(body["index"])
                for k in ("type", "window"):
                    if k in body:
                        self.channels[i][k] = int(body[k])
                for k in ("f1", "f2", "alpha"):
                    if k in body:
                        self.channels[i][k] = float(body[k])
            elif name == "spike":
                self.spike = float(body.get("value", 50))
            elif name == "reset":
                self.reset_pulse = 1
            elif name == "release":
                code = self.f(ID, 2, 0, None, 0, None, 0, None, 0)
                self.reset_pulse = 1
                return {"code": code}
            else:
                return {"error": "unknown"}
        return {"ok": True}


def create(path):
    return FilterSim(path)
