"""Stress test of the LVActuator DLL through its C interface.

32 actuators with random configurations, a simple valve / cylinder plant, random
commands, interlock numbers (0 = OK), permissive, system health, fault reset and stuck
valves. Every cycle checks: no output while unhealthy / interlocked / faulted, the probe
reports the active interlock number (or the latched one), never both
solenoids ON, fault IDs belong to their actuator, positions and probe IDs valid.

Usage: python actuator.py <library> [--cycles N] [--seed S]
"""

import ctypes as C
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import Stress  # noqa: E402

N = 32


class Command(C.Structure):
    _fields_ = [(n, C.c_uint32) for n in (
        "solenoid_on_time_ms", "feedback_delay_ms", "feedback_mode", "feedback_check_enable",
        "fault_enable", "solenoid_mode", "simulated_travel_ms", "feedback_type", "retry_count",
        "retry_delay_ms")]


class Config(C.Structure):
    _fields_ = [(n, C.c_uint32) for n in (
        "medium", "acting_type", "feedback_count", "max_solenoid_on_ms", "fault_type_enable",
        "interlock_latch")] + [("commands", Command * 3)]


def main():
    s = Stress("actuator")
    lib = C.CDLL(s.library)
    u8, u32, u16 = C.c_uint8 * N, C.c_uint32 * N, C.c_uint16 * N
    lib.LVA_Init.argtypes = [C.c_int32]
    lib.LVA_Configure.argtypes = [C.c_int32, C.POINTER(Config)]
    r = s.random

    def random_config():
        c = Config(medium=r.choice([0, 1]), acting_type=r.choice([0, 1, 1]), feedback_count=2,
                   max_solenoid_on_ms=r.choice([0, 0, 3000]), fault_type_enable=0xFF,
                   interlock_latch=r.choice([0, 0, 1]))
        for k in range(3):
            mode = r.choice([0, 1, 2])
            c.commands[k] = Command(r.choice([200, 500]), r.choice([800, 2000]), mode,
                                    int(mode != 0), 1, r.choice([0, 1]) if mode else 0, 300, 0,
                                    r.choice([0, 0, 1, 2]), r.choice([0, 200]))
        return c

    assert lib.LVA_Init(N) == 0
    for i in range(N):
        assert lib.LVA_Configure(i, C.byref(random_config())) == 0
    command = (C.c_int8 * N)(*([-1] * N))
    engaged, disengaged, mid = u8(), u8(*([1] * N)), u8()
    interlock, permissive = (C.c_uint16 * N)(), u8(*([1] * N))  # interlock number, 0 = OK
    source = (C.c_uint16 * N)()
    latch = [0] * N
    engage, disengage, task_over, position, error, retry, warning = (u8() for _ in range(7))
    sol, fb, travel, cycles, retry_total = (u32() for _ in range(5))
    fault, first_out = u16(), C.c_uint16()
    location, il, time_ms = u32(), u32(), u32()
    stroke = [0.0] * N          # plant: 0 disengaged .. 1 engaged
    stuck = [0] * N             # plant fault: valve stuck for n cycles
    healthy, now = 1, 0
    for k in ("engage on", "task over", "fault", "retry", "interlock off", "unhealthy",
              "probe 12xx", "probe 2001", "interlock source shown"):
        s.hit(k, False)

    while s.done < s.total:
        now = (now + 10) & 0xFFFFFFFF
        # Random operator / plant events.
        reset = int(r.random() < 0.004)
        if r.random() < 0.001:
            healthy = 1 - healthy
        for i in range(N):
            if r.random() < 0.01:
                command[i] = r.choice([-1, 0, 1, 1, 0])
            if r.random() < 0.002:
                interlock[i] = 0 if interlock[i] else r.choice([1, 17, 300, 65535])
            if r.random() < 0.003:
                permissive[i] = 1 - permissive[i]
            if r.random() < 0.0005:
                stuck[i] = r.randint(50, 400)
        code = lib.LVA_Execute(now, healthy, reset, N, command, engaged, disengaged, mid,
                               interlock, permissive, engage, disengage, task_over, sol, fb,
                               position, travel, cycles, fault, error, retry, retry_total,
                               warning, C.byref(first_out))
        s.check(code == 0, f"LVA_Execute returned {code}")
        lib.LVA_GetProbe(N, location, il, time_ms, source)

        for i in range(N):
            e, d = engage[i], disengage[i]
            s.check(e in (0, 1) and d in (0, 1), f"actuator {i}: output not 0/1")
            s.check(not (e and d), f"actuator {i}: both solenoids ON")
            if not healthy:
                s.check(not e and not d, f"actuator {i}: output ON while unhealthy")
                s.check(location[i] == 20, f"actuator {i}: probe {location[i]} while unhealthy")
            if interlock[i]:
                s.check(not e and not d, f"actuator {i}: output ON with interlock {interlock[i]}")
            # Interlock source: the latched number while its fault (8) is active, else the input.
            if reset and healthy:
                # Fault reset clears the latch (ignored while unhealthy, SPEC 6A);
                # an interlock still active latches again.
                latch[i] = 0
            if fault[i] and fault[i] % 8 == 0:
                latch[i] = latch[i] or interlock[i]
            elif not fault[i]:
                latch[i] = 0
            expected = latch[i] if fault[i] and fault[i] % 8 == 0 and latch[i] else interlock[i]
            if healthy:
                s.check(source[i] == expected, f"actuator {i}: interlock source {source[i]}, expected {expected}")
            s.hit("interlock source shown", interlock[i] != 0 and source[i] == interlock[i])
            if fault[i]:
                s.check((fault[i] - 1) // 8 == i, f"actuator {i}: fault ID {fault[i]} not its own")
                s.check(not e and not d, f"actuator {i}: output ON while faulted")
            s.check(position[i] <= 4, f"actuator {i}: position {position[i]}")
            loc = location[i]
            known = loc in (1, 10, 20, 30, 40, 50, 2001, 2002) or (
                1101 <= loc <= 1306 and 1 <= loc % 100 <= 6)
            s.check(known, f"actuator {i}: unknown location {loc}")
            s.check(il[i] <= 10, f"actuator {i}: interlock ID {il[i]}")
            s.hit("engage on", e)
            s.hit("task over", task_over[i])
            s.hit("fault", fault[i] != 0)
            s.hit("retry", retry[i] > 0)
            s.hit("interlock off", interlock[i] != 0)
            s.hit("unhealthy", not healthy)
            s.hit("probe 12xx", 1200 < loc < 1300)
            s.hit("probe 2001", loc == 2001)

            # Plant: the cylinder moves while its solenoid is ON (unless stuck).
            if stuck[i]:
                stuck[i] -= 1
            elif e:
                stroke[i] = min(1.0, stroke[i] + 0.05)
            elif d:
                stroke[i] = max(0.0, stroke[i] - 0.05)
            engaged[i], disengaged[i] = int(stroke[i] >= 1.0), int(stroke[i] <= 0.0)
        s.step()
    lib.LVA_Close()
    s.finish()


if __name__ == "__main__":
    main()
