"""ctypes wrapper of the LVRgs DLL (robotic gear shifter): used by the ABI test,
the test bench and its stress test."""

import ctypes as C

SHAFT_Y = 1


class Row(C.Structure):
    _fields_ = [("enabled", C.c_double), ("range", C.c_double), ("x", C.c_double), ("y", C.c_double),
                ("z", C.c_double), ("curve_count", C.c_double), ("curve", C.c_double * 8),
                ("engage_speed", C.c_double)]


class Config(C.Structure):
    _fields_ = [("shift_axis", C.c_double), ("rows", Row * 16), ("neutral_curve_count", C.c_double),
                ("neutral_curve", C.c_double * 8)] + [(n, C.c_double) for n in (
                    "speed_disengage", "speed_select", "speed_engage")] + [
        ("max_speed", C.c_double * 3), ("step_timeout_ms", C.c_double), ("manual_speed", C.c_double),
        ("limit_min", C.c_double * 3), ("limit_max", C.c_double * 3), ("torque_limit", C.c_double * 15)] + [
        (n, C.c_double) for n in ("torque_filter_ms", "torque_unit", "retry_count", "retry_delay_ms",
                                   "retry_speed_pct", "manual_to_auto", "home_mode", "home_x", "home_y",
                                   "homing_speed", "neutral_default_enabled", "neutral_default_x",
                                   "neutral_default_y", "neutral_default_z")]


class Inputs(C.Structure):
    _fields_ = [("mode", C.c_double), ("target_gear", C.c_double), ("target_range", C.c_double),
                ("set_position", C.c_double * 3), ("start", C.c_double), ("stop", C.c_double),
                ("fault_reset", C.c_double), ("home", C.c_double), ("operator_ack", C.c_double),
                ("last_range", C.c_double), ("actual", C.c_double * 3), ("tolerance", C.c_double * 3),
                ("torque", C.c_double * 3)]


OUTPUT_FIELDS = ["position_index", "step", "step_count", "position", "velocity", "torque_limit",
                 "current_gear", "current_range", "busy", "in_position", "done", "home_done", "homed",
                 "state", "fault_code", "retry_count", "total_retries", "phase", "location",
                 "interlock", "location_time_ms", "last_event"]


class Outputs(C.Structure):
    _fields_ = [(n, C.c_double * 3 if n in ("position", "velocity", "torque_limit") else C.c_double)
                for n in OUTPUT_FIELDS]


def row(x, y, z, high=0, curve=(), engage=0.0):
    r = Row(enabled=1, range=high, x=x, y=y, z=z, curve_count=len(curve), engage_speed=engage)
    for i, (cx, cy) in enumerate(curve):
        r.curve[2 * i], r.curve[2 * i + 1] = cx, cy
    return r


def h_pattern_config():
    """6-speed + R1, shift = Y, neutral at Y 0, gear 1 short (20 mm), others 50 mm.
    Default neutral N-D disabled (neutral_default_enabled = 0)."""
    c = Config(shift_axis=SHAFT_Y, speed_disengage=100, speed_select=150, speed_engage=80,
               step_timeout_ms=1500, manual_speed=50, torque_filter_ms=50, retry_count=3,
               retry_delay_ms=300, retry_speed_pct=50, home_mode=1, homing_speed=40)
    for i, (x, y) in enumerate([(-40, 20), (-40, -50), (0, 50), (0, -50), (40, 50), (40, -50)]):
        c.rows[i] = row(x, y, 10)
    c.rows[12] = row(80, -50, 10)
    c.rows[14] = row(0, 0, 10)
    c.rows[15] = row(0, 5, 12, high=1)
    c.rows[6] = row(80, 50, 12, high=1)  # gear 7, high range
    for a in range(3):
        c.max_speed[a], c.limit_min[a], c.limit_max[a] = 200, -200, 200
    for i in range(15):
        c.torque_limit[i] = 80
    return c


class Rgs:
    def __init__(self, path):
        self.lib = C.CDLL(path)
        d = C.POINTER(C.c_double)
        for name, args in {
            "RGS_Init": [], "RGS_Close": [], "RGS_Configure": [C.c_uint32, C.POINTER(Config)],
            "RGS_Execute": [C.c_uint32, C.POINTER(Inputs), C.POINTER(Outputs)],
            "RGS_GetTrace": [d, C.c_uint32, C.POINTER(C.c_uint32)],
            "RGS_GetPath": [d, C.c_uint32, C.POINTER(C.c_uint32)],
            "RGS_GetVersion": [C.POINTER(C.c_uint32)] * 3,
        }.items():
            fn = getattr(self.lib, name)
            fn.argtypes, fn.restype = args, C.c_int32
        for name in ("RGS_GetLocationText", "RGS_GetInterlockText", "RGS_GetEventText"):
            fn = getattr(self.lib, name)
            fn.argtypes, fn.restype = [C.c_uint32, C.c_char_p, C.c_uint32], C.c_int32
        fn = self.lib.RGS_GetFaultText
        fn.argtypes, fn.restype = [C.c_int32, C.c_char_p, C.c_uint32], C.c_int32
        self.inputs, self.out, self.now = Inputs(), Outputs(), 0

    def version(self):
        v = [C.c_uint32() for _ in range(3)]
        self.lib.RGS_GetVersion(*[C.byref(x) for x in v])
        return tuple(x.value for x in v)

    def text(self, function, ident):
        buf = C.create_string_buffer(200)
        getattr(self.lib, function)(int(ident), buf, 200)
        return buf.value.decode()

    def start(self, config):
        assert self.lib.RGS_Init() == 0
        return self.lib.RGS_Configure(self.now, C.byref(config))

    def cycle(self, ms=10):
        self.now = (self.now + ms) & 0xFFFFFFFF
        code = self.lib.RGS_Execute(self.now, C.byref(self.inputs), C.byref(self.out))
        return code

    def path(self):
        """RGS_GetPath rows (x, y, z, phase, table row 1..16, 17 = N-D, 0); [] when idle."""
        buf, n = (C.c_double * (32 * 5))(), C.c_uint32()
        self.lib.RGS_GetPath(buf, 32, C.byref(n))
        return [tuple(buf[i * 5:i * 5 + 5]) for i in range(n.value)]

    def trace(self):
        buf, n = (C.c_double * (256 * 4))(), C.c_uint32()
        self.lib.RGS_GetTrace(buf, 256, C.byref(n))
        return [tuple(buf[i * 4:i * 4 + 4]) for i in range(n.value)]


class Robot:
    """Simulated 3-axis robot: follows the command at the commanded velocity."""

    def __init__(self, rgs, start=(3.0, 4.0, 0.0)):
        self.rgs, self.pos, self.blocked, self.speed = rgs, list(start), 0, 1.0
        for a in range(3):
            rgs.inputs.actual[a], rgs.inputs.tolerance[a] = self.pos[a], 0.2

    def step(self, ms=10, torque=10.0):
        out, inp = self.rgs.out, self.rgs.inputs
        engaging = out.phase == 3
        stalled = self.blocked > 0 and engaging
        if self.blocked > 0:
            self.blocked -= 1
        for a in range(3):
            s = out.velocity[a] * ms / 1000 * self.speed
            if not stalled:
                self.pos[a] += max(-s, min(s, out.position[a] - self.pos[a]))
            inp.actual[a] = self.pos[a]
            inp.torque[a] = 95.0 if stalled else torque
