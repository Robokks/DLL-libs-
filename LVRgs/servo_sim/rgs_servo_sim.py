"""RGS 3-axis servo simulator over DataSocket.

Plays the three servo drives of the RGS (robotic gear shifter): reads the RGS command that the
LabVIEW host loop publishes on a DataSocket item, moves a simulated robot (``servo_model``) and
publishes actual position / torque on a feedback item. See README.md for the protocol.

Run::

    .venv\\Scripts\\python rgs_servo_sim.py                # free-running, 10 ms
    .venv\\Scripts\\python rgs_servo_sim.py --sync lockstep --start 122 145 0 --log run.csv
"""

from __future__ import annotations

import argparse
import csv
import queue
import sys
import time
from collections import deque
from dataclasses import dataclass
from pathlib import Path
from typing import IO, Deque, List, Optional, Sequence

import nwstreams as nw

from servo_model import (COMMAND_LEN, DEFAULT_START, PHASE_NAMES, Command, ServoModel, SimControl,
                         SimControlEdges, VelocityEstimator)

DBL_ARRAY = nw.Array(nw.DBL)
DEFAULT_COMMAND = "dstp://localhost/rgs/command"
DEFAULT_FEEDBACK = "dstp://localhost/rgs/feedback"
DEFAULT_SIM_CONTROL = "dstp://localhost/rgs/sim_control"
DEFAULT_HMI = "dstp://localhost/rgs/hmi"
DEFAULT_STATUS = "dstp://localhost/rgs/status"
DEFAULT_PATH = "dstp://localhost/rgs/path"
ITEM_NAMES = ("command", "feedback", "sim_control", "hmi", "status", "path")


def item_url(prefix: str, name: str) -> str:
    """``dstp://localhost/<prefix>/<name>``; the default prefix ``rgs`` gives the DEFAULT_* items."""
    return f"dstp://localhost/{prefix.strip('/')}/{name}"


@dataclass
class SimOptions:
    host: str = "127.0.0.1"
    port: int = 3015
    command: str = DEFAULT_COMMAND
    feedback: str = DEFAULT_FEEDBACK
    sim_control: Optional[str] = DEFAULT_SIM_CONTROL
    period_ms: float = 10.0
    sync: str = "free"  # "free" (own clock) or "lockstep" (one step per command sample)
    start: Sequence[float] = DEFAULT_START
    speed_pct: float = 100.0
    log: Optional[str] = None
    status: bool = True
    duration_s: Optional[float] = None
    web_port: Optional[int] = None  # None: no web UI
    web_bind: str = "127.0.0.1"
    hmi: str = DEFAULT_HMI
    status_item: str = DEFAULT_STATUS
    path_item: Optional[str] = DEFAULT_PATH  # planned path from the host; None: not read
    pulse_ms: float = 300.0
    dll: Optional[str] = None  # for the texts; default LVRgs/labview/lvrgs.dll
    config_json: Optional[str] = None  # position table; default reference_configs.json
    config_key: str = "machine"


def _enable_fine_timer() -> None:
    """Ask Windows for 1 ms timer resolution so the 10 ms loop period is held."""
    if sys.platform == "win32":
        try:
            import ctypes
            ctypes.windll.winmm.timeBeginPeriod(1)
        except (OSError, AttributeError):
            pass


def _as_array(value: object) -> Optional[List[float]]:
    """A received DataSocket value as a list of floats, or None if it is not a 1-D array."""
    if isinstance(value, (list, tuple)) and all(isinstance(x, (int, float)) for x in value):
        return [float(x) for x in value]
    return None


class ServoSim:
    """DataSocket front end around a ``ServoModel``."""

    def __init__(self, opts: SimOptions, out: IO[str] = sys.stdout) -> None:
        self.opts = opts
        self.out = out
        self.model = ServoModel(position=list(opts.start), speed_factor=opts.speed_pct / 100.0)
        self.edges = SimControlEdges()
        self.cmd = Command()
        self.cmd_count = 0
        self.last_cmd_wall: Optional[float] = None
        self.client: Optional[nw.DataSocketClient] = None
        self.items: dict = {}
        self._warned_bad: set = set()
        self._log_file: Optional[IO[str]] = None
        self._log: Optional["csv._writer"] = None  # type: ignore[name-defined]
        self._last_status = 0.0
        self._t0 = time.perf_counter()
        self.web_actions: "queue.Queue[dict]" = queue.Queue()
        self.connected = False
        self.loop_ms: Deque[float] = deque(maxlen=200)  # step sizes of the last steps
        self.trail: Deque[List[float]] = deque(maxlen=600)
        self.act_vel = VelocityEstimator()
        self.hmi_link = None
        self.web = None
        self._web_config: dict = {}

    # -- connection -------------------------------------------------------------------------
    def connect(self) -> None:
        """Open the items; retries while the feedback item is held by another writer."""
        o = self.opts
        while True:
            client = nw.DataSocketClient(o.host, o.port)
            try:
                self.items["command"] = client.open(o.command)
                if o.sim_control:
                    self.items["sim_control"] = client.open(o.sim_control)
                self.items["feedback"] = client.open(o.feedback, mode=client.MODE_WRITE)
                self.client = client
                # The server pushes the item's current value right after open. It may be a stale
                # command from an earlier run, so it is discarded: only fresh writes count.
                time.sleep(0.05)
                client.drain(self.items["command"])
                self.connected = True
                return
            except nw.DataSocketItemBusy:
                client.close()
                self._say(f"feedback item {o.feedback} is held by another writer "
                          "(a LabVIEW DataSocket Read in mode 'Read' also holds it); retrying in 1 s")
                time.sleep(1.0)
            except nw.DataSocketAccessDenied:
                client.close()
                raise SystemExit(f"DataSocket server at {o.host} refused write access to "
                                 f"{o.feedback}: add this PC to its DefaultWriters")

    def close(self) -> None:
        if self.client is not None:
            self.client.close()
            self.client = None
        if self._log_file is not None:
            self._log_file.close()
            self._log_file = None

    # -- I/O helpers ------------------------------------------------------------------------
    def _say(self, text: str) -> None:
        self.out.write("\r" + text.ljust(100) + "\n")
        self.out.flush()

    def _publish(self) -> None:
        assert self.client is not None
        self.client.write(self.items["feedback"], self.model.feedback().to_array(), dtype=DBL_ARRAY)

    def _accept_command(self, value: object) -> bool:
        arr = _as_array(value)
        if arr is None or len(arr) < COMMAND_LEN:
            key = ("command", type(value).__name__, len(arr) if arr else 0)
            if key not in self._warned_bad:
                self._warned_bad.add(key)
                self._say(f"ignoring command value {value!r:.60}: need a 1-D DBL array of {COMMAND_LEN}")
            return False
        self.cmd = Command.from_array(arr)
        self.cmd_count += 1
        self.last_cmd_wall = time.perf_counter()
        return True

    def _apply_web_actions(self) -> None:
        while True:
            try:
                a = self.web_actions.get_nowait()
            except queue.Empty:
                return
            m = self.model
            if "speed_pct" in a:
                m.speed_factor = min(max(float(a["speed_pct"]), 0.0), 1000.0) / 100.0
            if "block_cycles" in a:
                m.blocked = max(0, int(a["block_cycles"]))
            if a.get("reset"):
                m.reset(a.get("start"))
                self.trail.clear()
                self.act_vel.reset()
            self._say(f"web sim control: {a}")

    def _poll_sim_control(self) -> None:
        self._apply_web_actions()
        if "sim_control" not in self.items or self.client is None:
            return
        for value in self.client.drain(self.items["sim_control"]):
            arr = _as_array(value)
            if not arr:
                continue  # an empty item reads as scalar 0
            for event in self.edges.apply(self.model, SimControl.from_array(arr)):
                self._say(f"sim_control: {event}")

    def _step(self, ms: float) -> None:
        self.model.step(self.cmd, ms)
        self.loop_ms.append(ms)
        self.act_vel.add(self.model.sim_time_ms, self.model.position)
        if not self.trail or max(abs(a - b) for a, b in zip(self.trail[-1], self.model.position)) > 0.5:
            self.trail.append(list(self.model.position))
        if self._log is not None:
            m = self.model
            self._log.writerow([f"{time.perf_counter() - self._t0:.4f}", f"{m.sim_time_ms:.1f}",
                                *self.cmd.to_array(), *m.position, *m.torque, int(m.stalled),
                                m.speed_factor, m.blocked])

    def _status(self, force: bool = False) -> None:
        now = time.perf_counter()
        if not self.opts.status or (not force and now - self._last_status < 0.2):
            return
        self._last_status = now
        m, c = self.model, self.cmd
        age = "never" if self.last_cmd_wall is None else f"{(now - self.last_cmd_wall) * 1e3:5.0f}ms"
        line = ("pos {:8.2f} {:8.2f} {:8.2f} | vel {:6.1f} {:6.1f} {:6.1f} | {:9s} | {} | "
                "spd {:3.0f}% | cmd#{} age {}").format(
            *m.position, *c.velocity, PHASE_NAMES.get(int(c.phase), f"?{c.phase:g}"),
            "STALLED" if m.stalled else "free   ", m.speed_factor * 100, self.cmd_count, age)
        self.out.write("\r" + line)
        self.out.flush()

    # -- web UI -----------------------------------------------------------------------------
    def _start_web(self) -> None:
        o = self.opts
        if o.web_port is None:
            return
        import rgs_info
        from hmi_link import HmiLink
        from web_server import WebServer
        texts = rgs_info.RgsTexts(Path(o.dll) if o.dll else rgs_info.DEFAULT_DLL)
        if not texts.available:
            self._say(f"DLL texts unavailable ({texts.error}); IDs are shown without text")
        cfg = rgs_info.load_config(Path(o.config_json) if o.config_json else rgs_info.DEFAULT_CONFIGS,
                                   o.config_key)
        self._web_config = {
            "table": rgs_info.position_table(cfg), "shift_axis": cfg[0], "config_key": o.config_key,
            "limit_min": cfg[258:261], "limit_max": cfg[261:264],
            "items": {"command": o.command, "feedback": o.feedback, "sim_control": o.sim_control,
                      "hmi": o.hmi, "status": o.status_item, "path": o.path_item},
            "server": f"{o.host}:{o.port}", "period_ms": o.period_ms, "sync": o.sync,
            "pulse_ms": o.pulse_ms, "texts": texts.available, "start": list(self.model.start)}
        self.hmi_link = HmiLink(o.host, o.port, o.hmi, o.status_item, o.pulse_ms, texts, path_item=o.path_item)
        self.hmi_link.start()
        self.web = WebServer(o.web_port, o.web_bind, self.snapshot, lambda: self._web_config,
                             self._on_hmi, self._on_sim)
        self.web.start()
        shown = "localhost" if o.web_bind in ("127.0.0.1", "0.0.0.0") else o.web_bind
        self._say(f"web UI on http://{shown}:{self.web.port}")

    def _on_hmi(self, body: dict) -> None:
        assert self.hmi_link is not None
        if "set" in body:
            if not isinstance(body["set"], dict):
                raise ValueError("'set' must be an object")
            self.hmi_link.set_fields({k: float(v) for k, v in body["set"].items()})
        if "press" in body:
            self.hmi_link.press(str(body["press"]))

    def _on_sim(self, body: dict) -> None:
        a: dict = {}
        if "speed_pct" in body:
            a["speed_pct"] = float(body["speed_pct"])
        if "block_cycles" in body:
            a["block_cycles"] = int(body["block_cycles"])
        if body.get("reset"):
            a["reset"] = True
            if body.get("start") is not None:
                st = [float(v) for v in body["start"]]
                if len(st) != 3:
                    raise ValueError("start needs 3 values")
                a["start"] = st
        if a:
            self.web_actions.put(a)

    def snapshot(self) -> dict:
        """State for the web UI (called from web threads; plain reads, fine for display)."""
        m, c, now = self.model, self.cmd, time.perf_counter()
        lm = list(self.loop_ms)
        sim = {"pos": list(m.position), "torque": list(m.torque), "stalled": m.stalled,
               "speed_pct": m.speed_factor * 100.0, "blocked": m.blocked, "sim_time_ms": m.sim_time_ms,
               "cmd": {"pos": list(c.position), "vel": list(c.velocity), "tlim": list(c.torque_limit),
                       "phase": c.phase},
               "act_vel": self.act_vel.velocity(),
               "cmd_count": self.cmd_count,
               "cmd_age_ms": None if self.last_cmd_wall is None else (now - self.last_cmd_wall) * 1000.0,
               "step_ms_avg": sum(lm) / len(lm) if lm else None, "step_ms_max": max(lm) if lm else None,
               "period_ms": self.opts.period_ms, "sync": self.opts.sync, "trail": list(self.trail)[-300:]}
        out = {"t": time.time(), "sim": sim, "ds_connected": self.connected}
        if self.hmi_link is not None:
            out["link"] = self.hmi_link.snapshot()
        return out

    # -- main loop --------------------------------------------------------------------------
    def run(self) -> None:
        o = self.opts
        _enable_fine_timer()
        if o.log:
            self._log_file = open(o.log, "w", newline="")
            self._log = csv.writer(self._log_file)
            self._log.writerow(["wall_s", "sim_ms", "cmd_x", "cmd_y", "cmd_z", "vel_x", "vel_y", "vel_z",
                                "tlim_x", "tlim_y", "tlim_z", "phase", "act_x", "act_y", "act_z",
                                "tq_x", "tq_y", "tq_z", "stalled", "speed_factor", "blocked"])
        self._start_web()
        self.connect()
        self._say(f"servo sim: {o.sync} @ {o.period_ms:g} ms, server {o.host}:{o.port}, "
                  f"command {o.command} -> feedback {o.feedback}"
                  + (f", control {o.sim_control}" if o.sim_control else ""))
        end = None if o.duration_s is None else time.perf_counter() + o.duration_s
        try:
            while end is None or time.perf_counter() < end:
                try:
                    if o.sync == "lockstep":
                        self._run_lockstep(end)
                    else:
                        self._run_free(end)
                    break
                except (ConnectionError, OSError) as exc:
                    self.connected = False
                    self._say(f"DataSocket connection lost ({exc}); reconnecting")
                    if self.client is not None:
                        self.client.close()
                        self.client = None
                    time.sleep(1.0)
                    self.connect()
        except KeyboardInterrupt:
            pass
        finally:
            self._status(force=True)
            self._say(f"stopped after {self.cmd_count} commands, sim time {self.model.sim_time_ms:.0f} ms")
            self.close()
            if self.web is not None:
                self.web.stop()
            if self.hmi_link is not None:
                self.hmi_link.stop()

    def _check(self) -> None:
        if self.client is None or self.client.closed.is_set():
            raise ConnectionError("server closed the connection")

    def _run_free(self, end: Optional[float]) -> None:
        """Own clock: every period take the newest command and step by the elapsed time."""
        period = self.opts.period_ms / 1000.0
        self._publish()
        last = time.perf_counter()
        deadline = last + period
        while end is None or time.perf_counter() < end:
            self._check()
            assert self.client is not None
            for value in self.client.drain(self.items["command"]):
                self._accept_command(value)
            self._poll_sim_control()
            now = time.perf_counter()
            elapsed_ms = min((now - last) * 1000.0, 5 * self.opts.period_ms)  # clamp after a stall
            last = now
            self._step(elapsed_ms)
            self._publish()
            self._status()
            deadline += period
            delay = deadline - time.perf_counter()
            if delay > 0:
                time.sleep(delay)
            elif delay < -5 * period:
                deadline = time.perf_counter()  # far behind: resynchronise instead of bursting

    def _run_lockstep(self, end: Optional[float]) -> None:
        """One model step of ``period_ms`` per command sample; feedback after each step."""
        self._publish()
        while end is None or time.perf_counter() < end:
            self._check()
            assert self.client is not None
            try:
                value = self.client.read(self.items["command"], timeout=0.2)
            except TimeoutError:  # nwstreams: no new value within timeout (not a lost link)
                self._check()
                self._poll_sim_control()
                self._status()
                continue
            self._poll_sim_control()
            if self._accept_command(value):
                self._step(self.opts.period_ms)
                self._publish()
            self._status()


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="RGS 3-axis servo simulator over DataSocket")
    p.add_argument("--host", default="127.0.0.1", help="DataSocket Server address (default 127.0.0.1)")
    p.add_argument("--port", type=int, default=3015)
    p.add_argument("--item-prefix", default="rgs", metavar="PREFIX",
                   help="default item names dstp://localhost/PREFIX/<name> (default rgs); "
                        "an explicit --*-item wins")
    p.add_argument("--command-item", help=f"default {DEFAULT_COMMAND}")
    p.add_argument("--feedback-item", help=f"default {DEFAULT_FEEDBACK}")
    p.add_argument("--control-item",
                   help=f"fault injection item, default {DEFAULT_SIM_CONTROL}; 'none' disables it")
    p.add_argument("--period-ms", type=float, default=10.0, help="loop period / step size (default 10)")
    p.add_argument("--sync", choices=("free", "lockstep"), default="free",
                   help="free: own clock, newest command each period (default); "
                        "lockstep: one step of --period-ms per command sample received")
    p.add_argument("--start", type=float, nargs=3, metavar=("X", "Y", "Z"), default=list(DEFAULT_START),
                   help="start position in mm (default 3 4 0)")
    p.add_argument("--speed-pct", type=float, default=100.0, help="drive speed, %% of command (default 100)")
    p.add_argument("--log", metavar="CSV", help="write every step to this CSV file")
    p.add_argument("--duration", type=float, metavar="S", help="stop after S seconds (default: run until Ctrl+C)")
    p.add_argument("--quiet", action="store_true", help="no status line")
    w = p.add_argument_group("web UI")
    w.add_argument("--web", type=int, metavar="PORT", help="serve the web UI on this port (e.g. 8080)")
    w.add_argument("--web-bind", default="127.0.0.1", help="address to listen on (0.0.0.0 for the LAN)")
    w.add_argument("--hmi-item", help=f"default {DEFAULT_HMI}")
    w.add_argument("--status-item", help=f"default {DEFAULT_STATUS}")
    w.add_argument("--path-item", help=f"planned path from the host, default {DEFAULT_PATH}; 'none' disables it")
    w.add_argument("--pulse-ms", type=float, default=300.0, help="button hold time, ms (default 300)")
    w.add_argument("--dll", help="lvrgs.dll for the texts (default LVRgs/labview/lvrgs.dll)")
    w.add_argument("--config-json", help="reference configs (default LVRgs/labview/Tests/reference_configs.json)")
    w.add_argument("--config-key", default="machine", help="key in that file (default machine)")
    return p


def resolve_items(a: argparse.Namespace) -> None:
    """Fill the item options left unset from ``--item-prefix``."""
    for name in ITEM_NAMES:
        attr = "control_item" if name == "sim_control" else f"{name}_item"
        if getattr(a, attr, "unset") is None:
            setattr(a, attr, item_url(a.item_prefix, name))


def main(argv: Optional[Sequence[str]] = None) -> int:
    a = build_parser().parse_args(argv)
    resolve_items(a)
    if a.period_ms <= 0:
        raise SystemExit("--period-ms must be > 0")
    opts = SimOptions(host=a.host, port=a.port, command=a.command_item, feedback=a.feedback_item,
                      sim_control=None if a.control_item.lower() == "none" else a.control_item,
                      path_item=None if a.path_item.lower() == "none" else a.path_item,
                      period_ms=a.period_ms, sync=a.sync, start=a.start, speed_pct=a.speed_pct,
                      log=a.log, status=not a.quiet, duration_s=a.duration, web_port=a.web,
                      web_bind=a.web_bind, hmi=a.hmi_item, status_item=a.status_item, pulse_ms=a.pulse_ms,
                      dll=a.dll, config_json=a.config_json, config_key=a.config_key)
    ServoSim(opts).run()
    return 0


if __name__ == "__main__":
    sys.exit(main())
