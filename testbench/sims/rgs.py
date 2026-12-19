"""Gear shifter simulator: the real LVRgs DLL runs every 10 ms in the test bench with a
3-axis robot model (like the LabVIEW loop). The page sends the configuration (gearbox
preset, 293 DBL incl. the default neutral N-D at 289..292) and the operator inputs (target
range 0 low / 1 high / 2 default: gear 0 + range 2 = N-D), and draws what this module returns."""

import ctypes as C
import math
import random

from . import Loop

PAGE = "sim_rgs.html"
CFG, IN, OUT = 293, 21, 28
O_POS, O_VEL, O_PHASE, O_LOC, O_IL, O_FAULT, O_EV = 3, 6, 23, 24, 25, 20, 27
TEXT_FUNCTIONS = ("RGS_GetLocationText", "RGS_GetInterlockText", "RGS_GetEventText", "RGS_GetFaultText")


class RgsSim:
    def __init__(self, path):
        self.lib = lib = C.CDLL(path)
        d = C.POINTER(C.c_double)
        lib.RGS_Configure.argtypes = [C.c_uint32, d]
        lib.RGS_Execute.argtypes = [C.c_uint32, d, d]
        lib.RGS_GetPath.argtypes = lib.RGS_GetTrace.argtypes = [d, C.c_uint32, C.POINTER(C.c_uint32)]
        for name in TEXT_FUNCTIONS:
            getattr(lib, name).argtypes = [C.c_int32, C.c_char_p, C.c_uint32]
        self.inp, self.out = (C.c_double * IN)(), (C.c_double * OUT)()
        self.path_buf, self.trace_buf = (C.c_double * (32 * 5))(), (C.c_double * (256 * 4))()
        self.count = C.c_uint32()
        self.text_cache = {}
        self.now, self.cycle, self.configured, self.error = 1000, 0, False, ""
        self.ui = dict(mode=0, target_gear=0, target_range=0, set=[0, 0, 0], stop=0, last_range=0,
                       drive_speed=100, sim_speed=1.0)
        self.pulses = dict(start=0, home=0, ack=0, reset=0)
        self.robot, self.trail, self.block_ms, self.spike_ms = [0.0, 0.0, 0.0], [], 0, 0
        self.random, self.speed_acc = random.Random(1), 0.0
        self.loop = Loop(self.tick, 10)
        self.loop.start()

    def text(self, function, ident):
        key = f"{function}{int(ident)}"
        if key not in self.text_cache:
            buffer = C.create_string_buffer(200)
            getattr(self.lib, function)(int(ident), buffer, 200)
            self.text_cache[key] = buffer.value.decode()
        return key, self.text_cache[key]

    def configure(self, config, start):
        assert self.lib.RGS_Init() == 0
        code = self.lib.RGS_Configure(self.now, (C.c_double * CFG)(*config))
        self.configured = code == 0
        self.error = "" if code == 0 else f"RGS_Configure returned {code} (INVALID_CONFIG)"
        self.robot, self.trail = [float(v) for v in start], []
        self.block_ms = self.spike_ms = 0
        return code

    def tick(self):
        # Simulation speed: several DLL cycles per 10 ms tick (e.g. 4x), or fewer.
        self.speed_acc += float(self.ui["sim_speed"])
        while self.speed_acc >= 1.0:
            self.speed_acc -= 1.0
            self.step()

    def step(self):
        if not self.configured:
            return
        self.now = (self.now + 10) & 0xFFFFFFFF
        self.cycle += 1
        ui, i = self.ui, self.inp
        blocked = self.block_ms > 0 and self.out[O_PHASE] == 3
        values = [ui["mode"], ui["target_gear"], ui["target_range"], *ui["set"],
                  int(self.pulses["start"] > 0), ui["stop"], int(self.pulses["reset"] > 0),
                  int(self.pulses["home"] > 0), int(self.pulses["ack"] > 0), ui["last_range"],
                  *self.robot, 0.2, 0.2, 0.2]
        values += ([20, 97, 15] if blocked or self.spike_ms > 0 else
                   [8 + self.random.random() * 6, 10 + self.random.random() * 8, 5])
        for k, v in enumerate(values):
            i[k] = float(v)
        for name in self.pulses:
            self.pulses[name] = max(0, self.pulses[name] - 1)
        self.lib.RGS_Execute(self.now, i, self.out)
        # Robot model: follows the commanded position at the commanded velocity.
        drive = float(ui["drive_speed"]) / 100
        if not blocked:
            for a in range(3):
                step = self.out[O_VEL + a] * 0.01 * drive
                self.robot[a] += max(-step, min(step, self.out[O_POS + a] - self.robot[a]))
        self.block_ms = max(0, self.block_ms - 10)
        self.spike_ms = max(0, self.spike_ms - 10)
        if self.cycle % 3 == 0:
            self.trail.append(list(self.robot))
            del self.trail[:-400]

    def state(self):
        out = [v if math.isfinite(v) else None for v in self.out]
        texts = dict([self.text("RGS_GetLocationText", self.out[O_LOC]),
                      self.text("RGS_GetInterlockText", self.out[O_IL]),
                      self.text("RGS_GetFaultText", self.out[O_FAULT]),
                      self.text("RGS_GetEventText", self.out[O_EV])])
        self.lib.RGS_GetPath(self.path_buf, 32, C.byref(self.count))
        path = [list(self.path_buf[k * 5:k * 5 + 5]) for k in range(self.count.value)]
        self.lib.RGS_GetTrace(self.trace_buf, 256, C.byref(self.count))
        n = self.count.value
        trace = []
        for k in range(n - 1, max(-1, n - 41), -1):
            ms, loc, ev, value = self.trace_buf[k * 4:k * 4 + 4]
            trace.append(dict(ms=ms, loc=loc, ev=ev, value=value,
                              loc_text=self.text("RGS_GetLocationText", loc)[1],
                              ev_text=self.text("RGS_GetEventText", ev)[1]))
        return dict(out=out, robot=self.robot, trail=self.trail[-400:], path=path, trace=trace,
                    trace_count=n, texts=texts, cycle=self.cycle, error=self.error)

    def get(self, name, query):
        if name == "state":
            with self.loop.lock:
                return self.state()
        return {"error": "unknown"}

    def post(self, name, body):
        with self.loop.lock:
            if name == "configure":
                return {"code": self.configure(body["config"], body.get("start", [0, 0, 0])), "error": self.error}
            if name == "inputs":
                for k, v in body.items():
                    if k in self.ui:
                        self.ui[k] = v
                return self.state()
            if name == "pulse" and body.get("name") in self.pulses:
                self.pulses[body["name"]] = 3
            elif name == "block":
                self.block_ms = 20000
            elif name == "spike":
                self.spike_ms = 300
            elif name == "nudge":
                self.robot[0] += 9
                self.robot[1] -= 7
            else:
                return {"error": "unknown"}
        return {"ok": True}


def create(path):
    return RgsSim(path)
