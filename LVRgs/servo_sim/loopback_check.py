"""Live loopback check: a Python "fake LabVIEW" against the servo simulator through the real
DataSocket Server.

It writes command arrays to the command item and reads the feedback item, so the whole round
trip (fake host -> cwdss -> simulator -> cwdss -> fake host) is exercised.

* lockstep: the simulator steps once per command; every feedback must equal a local
  ``ServoModel`` fed the same commands (proves the data path) and the round trip time is measured.
* free: the simulator runs on its own 10 ms clock; measures the feedback rate / jitter and the
  command-to-effect latency (new target written -> first feedback moving toward it).

By default the simulator is started as a subprocess for each mode (``--no-spawn`` uses one
that is already running, which must then be in the matching --sync mode).
"""

from __future__ import annotations

import argparse
import statistics
import subprocess
import sys
import time
from typing import List, Optional

import nwstreams as nw

import proc_util

from rgs_servo_sim import DEFAULT_COMMAND, DEFAULT_FEEDBACK
from servo_model import Command, Feedback, ServoModel

DBL_ARRAY = nw.Array(nw.DBL)


def stats_ms(samples: List[float]) -> str:
    s = sorted(x * 1000 for x in samples)
    pick = lambda q: s[min(len(s) - 1, int(q * len(s)))]  # noqa: E731
    return (f"n={len(s)} min {s[0]:.3f} median {statistics.median(s):.3f} p95 {pick(0.95):.3f} "
            f"p99 {pick(0.99):.3f} max {s[-1]:.3f} ms")


def spawn(sync: str, period_ms: float, start: List[float]) -> subprocess.Popen:
    return proc_util.start("rgs_servo_sim.py", ["--quiet", "--sync", sync, "--period-ms", str(period_ms),
                                                "--start", *map(str, start)])


class FakeHost:
    def __init__(self, host: str, command: str, feedback: str) -> None:
        self.ds = nw.DataSocketClient(host)
        self.cmd_item = self.ds.open(command, mode=self.ds.MODE_WRITE)
        self.fb_item = self.ds.open(feedback)

    def write(self, cmd: Command) -> None:
        self.ds.write(self.cmd_item, cmd.to_array(), dtype=DBL_ARRAY)

    def read(self, timeout: float = 2.0) -> Feedback:
        while True:
            v = self.ds.read(self.fb_item, timeout=timeout)
            if isinstance(v, list) and len(v) >= 7:
                return Feedback.from_array(v)

    def flush(self) -> None:
        self.ds.drain(self.fb_item)

    def wait_first_feedback(self, timeout: float = 10.0) -> Feedback:
        end = time.perf_counter() + timeout
        while time.perf_counter() < end:
            try:
                return self.read(timeout=0.5)
            except TimeoutError:
                pass
        raise TimeoutError("no feedback from the simulator")

    def close(self) -> None:
        self.ds.close()


def lockstep_check(host: FakeHost, cycles: int, period_ms: float, start: List[float]) -> bool:
    time.sleep(0.3)
    host.flush()
    model = ServoModel(position=list(start))
    rtts, worst = [], 0.0
    targets = [(50.0, -30.0, 20.0), (-20.0, 60.0, 0.0), (0.0, 0.0, 10.0)]
    for i in range(cycles):
        cmd = Command(targets[(i // 150) % 3], (120.0, 150.0, 80.0), (85.0, 85.0, 85.0), float(1 + (i // 150) % 3))
        expect = model.step(cmd, period_ms)
        t0 = time.perf_counter()
        host.write(cmd)
        fb = host.read()
        while fb.sim_time_ms < expect.sim_time_ms and i == 0:
            fb = host.read()  # skip the simulator's start-up publish (sim time 0) or a stale value
        rtts.append(time.perf_counter() - t0)
        worst = max(worst, max(abs(a - b) for a, b in zip(fb.actual, expect.actual)))
        if fb.sim_time_ms != expect.sim_time_ms:
            print(f"  cycle {i}: sim time {fb.sim_time_ms} != expected {expect.sim_time_ms}")
            return False
    print(f"  lockstep round trip (write command -> feedback received): {stats_ms(rtts)}")
    print(f"  max |actual - local model| over {cycles} cycles: {worst:.3g} mm")
    print(f"  max closed-loop rate if the host waits for feedback: {1 / statistics.median(rtts):.0f} cycles/s")
    return worst <= 1e-9


def free_check(host: FakeHost, seconds: float, period_ms: float) -> bool:
    time.sleep(0.3)
    host.flush()
    fb = host.read()
    pos = fb.actual[0]
    # 1) feedback rate and period jitter while holding still
    t_end, arrivals, sims = time.perf_counter() + seconds / 2, [], []
    host.write(Command((pos, fb.actual[1], fb.actual[2]), (0.0, 0.0, 0.0)))
    while time.perf_counter() < t_end:
        f = host.read()
        arrivals.append(time.perf_counter())
        sims.append(f.sim_time_ms)
    gaps = [b - a for a, b in zip(arrivals, arrivals[1:])]
    rate = len(arrivals) / (arrivals[-1] - arrivals[0])
    print(f"  feedback rate {rate:.1f}/s (expected {1000 / period_ms:.0f}/s); interval {stats_ms(gaps)}")
    sim_dt = [b - a for a, b in zip(sims, sims[1:])]
    print(f"  sim step dt: median {statistics.median(sim_dt):.2f} ms, max {max(sim_dt):.2f} ms")
    # 2) command-to-effect latency
    lat: List[float] = []
    direction = 1.0
    deadline = time.perf_counter() + seconds / 2
    while time.perf_counter() < deadline:
        f = host.read()
        x0 = f.actual[0]
        target = x0 + direction * 1000.0
        host.write(Command((target, f.actual[1], f.actual[2]), (100.0, 0.0, 0.0), phase=2))
        t0 = time.perf_counter()
        while True:
            f = host.read()
            if (f.actual[0] - x0) * direction > 1e-6:
                lat.append(time.perf_counter() - t0)
                break
        host.write(Command(f.actual, (0.0, 0.0, 0.0)))  # hold
        time.sleep(0.03)
        host.flush()
        direction = -direction
    print(f"  command-to-effect latency (new target written -> first feedback moving): {stats_ms(lat)}")
    return rate > 0.8 * 1000 / period_ms and statistics.median(lat) < 3 * period_ms / 1000


def main(argv: Optional[List[str]] = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--mode", choices=("lockstep", "free", "both"), default="both")
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--command-item", default=DEFAULT_COMMAND)
    p.add_argument("--feedback-item", default=DEFAULT_FEEDBACK)
    p.add_argument("--period-ms", type=float, default=10.0)
    p.add_argument("--cycles", type=int, default=2000, help="lockstep cycles (default 2000)")
    p.add_argument("--seconds", type=float, default=8.0, help="free-mode duration (default 8)")
    p.add_argument("--no-spawn", action="store_true", help="use an already running simulator")
    a = p.parse_args(argv)
    start = [3.0, 4.0, 0.0]
    ok = True
    for mode in (["lockstep", "free"] if a.mode == "both" else [a.mode]):
        print(f"[{mode}]")
        proc = None if a.no_spawn else spawn(mode, a.period_ms, start)
        host, good = None, False
        try:
            host = FakeHost(a.host, a.command_item, a.feedback_item)
            host.wait_first_feedback()
            if mode == "lockstep":
                good = lockstep_check(host, a.cycles, a.period_ms, start)
            else:
                good = free_check(host, a.seconds, a.period_ms)
            print(f"  -> {'PASS' if good else 'FAIL'}")
            ok &= good
        finally:
            if host:
                host.close()
            if proc:
                text = proc_util.stop(proc).strip()
                if not good:
                    print("  simulator output:", text[-800:])
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
