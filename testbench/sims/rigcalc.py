"""RigCalc simulator: the page builds the configuration (272 DBL) and the shaft values;
the real LVRigCalc DLL calculates (LRC_Configure, LRC_SetDiffLock, LRC_Execute)."""

import ctypes as C
import math
import threading

PAGE = "sim_rigcalc.html"
CONFIG_DBL, RESULT_DBL, SHAFTS = 272, 36, 8


def number(value):
    """JSON value from the page -> float ("NaN" / "Infinity" strings allowed)."""
    return float(value) if value is not None else math.nan


def finite_or_none(value):
    return value if math.isfinite(value) else None


class RigCalcSim:
    def __init__(self, path):
        self.lib = lib = C.CDLL(path)
        d, u8 = C.POINTER(C.c_double), C.POINTER(C.c_uint8)
        lib.LRC_Configure.argtypes = [C.c_int32, d]  # config passed as a 272-DBL array
        lib.LRC_SetDiffLock.argtypes = [C.c_int32, C.c_int32]
        lib.LRC_Execute.argtypes = [C.c_int32, d, d, d, d, d, d, d, u8, u8, d]
        assert lib.LRC_Init(1) == 0
        self.lock = threading.Lock()
        a8 = C.c_double * SHAFTS
        self.speed, self.mtq, self.rtq, self.sgb = a8(), a8(), a8(), a8()
        self.tq, self.n, self.p = a8(), a8(), a8()
        self.src, self.used = (C.c_uint8 * SHAFTS)(), (C.c_uint8 * SHAFTS)()
        self.result = (C.c_double * RESULT_DBL)()

    def configure(self, config):
        array = (C.c_double * CONFIG_DBL)(*[number(v) for v in config])
        return self.lib.LRC_Configure(0, array)

    def get(self, name, query):
        return {"error": "unknown"}

    def post(self, name, body):
        with self.lock:
            if name == "configure_raw":
                return {"code": self.configure(body["config"])}
            if name != "execute":
                return {"error": "unknown"}
            if body.get("configure"):
                code = self.configure(body["config"])
                if code != 0:
                    return {"code": code, "where": "LRC_Configure"}
                self.lib.LRC_SetDiffLock(0, int(bool(body.get("diff_lock"))))
            for i in range(SHAFTS):
                self.speed[i] = number(body["speed"][i])
                self.mtq[i] = self.rtq[i] = number(body["torque"][i])
                self.sgb[i] = number(body["sgb"][i])
            code = self.lib.LRC_Execute(1, self.speed, self.mtq, self.rtq, self.sgb, self.tq, self.n,
                                        self.p, self.src, self.used, self.result)
            if code != 0:
                return {"code": code, "where": "LRC_Execute"}
            return {"code": 0, "raw": [finite_or_none(v) for v in self.result],
                    "tq": [finite_or_none(v) for v in self.tq], "n": [finite_or_none(v) for v in self.n],
                    "p": [finite_or_none(v) for v in self.p], "src": list(self.src), "sgbUsed": list(self.used)}


def create(path):
    return RigCalcSim(path)
