"""Pure 3-axis servo model for the RGS (robotic gear shifter) servo simulator.

No I/O here: the DataSocket loop lives in ``rgs_servo_sim.py``. The model reproduces
``LVRgs/tools/lvrgs_dll.py`` class ``Robot`` exactly (same arithmetic, same order), which is
also the behaviour of ``Rig::cycle`` in ``LVRgs/tests/scenarios.rs`` apart from the stall
torque pattern (see README):

* each axis moves toward the commanded position by at most ``velocity * dt * speed_factor``;
* while ``blocked > 0`` and the RGS phase is engage (3) the axes are stalled (no motion) and
  every axis reports the stall torque (95); otherwise every axis reports the normal torque (10);
* ``blocked`` counts down by one every step, engaging or not (``Robot.blocked`` semantics).

Wire arrays (1-D DBL, see README "Protocol"):

* command  (10): cmd X, Y, Z, vel X, Y, Z, torque limit X, Y, Z, phase
* feedback (7):  actual X, Y, Z, torque X, Y, Z, sim time ms
* sim_control (6): speed factor %, block engage cycles, reset (edge), start X, Y, Z
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import List, Optional, Sequence, Tuple

AXES = 3
PHASE_NONE, PHASE_DISENGAGE, PHASE_SELECT, PHASE_ENGAGE, PHASE_HOMING, PHASE_MANUAL = range(6)
PHASE_NAMES = {0: "none", 1: "disengage", 2: "select", 3: "engage", 4: "homing", 5: "manual"}

COMMAND_LEN = 10
FEEDBACK_LEN = 7
SIM_CONTROL_LEN = 6

DEFAULT_START: Tuple[float, float, float] = (3.0, 4.0, 0.0)  # lvrgs_dll.Robot default
NORMAL_TORQUE = 10.0
STALL_TORQUE = 95.0

Vec3 = Tuple[float, float, float]


@dataclass(frozen=True)
class Command:
    """One RGS output sample as seen by the drives (RgsOutputs offsets 3-11 and 23)."""

    position: Vec3 = (0.0, 0.0, 0.0)
    velocity: Vec3 = (0.0, 0.0, 0.0)
    torque_limit: Vec3 = (0.0, 0.0, 0.0)
    phase: float = 0.0

    @classmethod
    def from_array(cls, values: Sequence[float]) -> "Command":
        """Build from the 10-element command array. Extra elements are ignored.

        Raises ``ValueError`` if the array is shorter than 10 elements.
        """
        v = [float(x) for x in values]
        if len(v) < COMMAND_LEN:
            raise ValueError(f"command array needs {COMMAND_LEN} elements, got {len(v)}")
        return cls((v[0], v[1], v[2]), (v[3], v[4], v[5]), (v[6], v[7], v[8]), v[9])

    def to_array(self) -> List[float]:
        return [*self.position, *self.velocity, *self.torque_limit, float(self.phase)]


@dataclass(frozen=True)
class Feedback:
    """What the drives report back (RgsInputs actual 12-14 and torque 18-20) plus sim time."""

    actual: Vec3
    torque: Vec3
    sim_time_ms: float
    stalled: bool = False

    def to_array(self) -> List[float]:
        return [*self.actual, *self.torque, float(self.sim_time_ms)]

    @classmethod
    def from_array(cls, values: Sequence[float]) -> "Feedback":
        v = [float(x) for x in values]
        if len(v) < FEEDBACK_LEN:
            raise ValueError(f"feedback array needs {FEEDBACK_LEN} elements, got {len(v)}")
        return cls((v[0], v[1], v[2]), (v[3], v[4], v[5]), v[6])


@dataclass(frozen=True)
class SimControl:
    """Fault injection / reset sample (sim_control item)."""

    speed_pct: float = 100.0
    block_cycles: float = 0.0
    reset: float = 0.0
    start: Vec3 = DEFAULT_START

    @classmethod
    def from_array(cls, values: Sequence[float]) -> "SimControl":
        """Missing trailing elements take their defaults, so ``[50]`` only sets the speed."""
        v = [float(x) for x in values]
        d = cls()
        get = lambda i, default: v[i] if len(v) > i else default  # noqa: E731
        return cls(get(0, d.speed_pct), get(1, d.block_cycles), get(2, d.reset),
                   (get(3, d.start[0]), get(4, d.start[1]), get(5, d.start[2])))

    def to_array(self) -> List[float]:
        return [self.speed_pct, self.block_cycles, self.reset, *self.start]


@dataclass
class ServoModel:
    """Three simulated servo axes following the RGS command.

    Attributes:
        position: actual position X, Y, Z in mm.
        speed_factor: fraction of the commanded velocity the drives achieve (1.0 = 100 %).
        blocked: remaining steps of the injected engage block (counts down every step).
        normal_torque / stall_torque: reported torque when moving freely / stalled.
        sim_time_ms: accumulated simulated time.
    """

    position: List[float] = field(default_factory=lambda: list(DEFAULT_START))
    speed_factor: float = 1.0
    blocked: int = 0
    normal_torque: float = NORMAL_TORQUE
    stall_torque: float = STALL_TORQUE
    sim_time_ms: float = 0.0
    torque: List[float] = field(default_factory=lambda: [NORMAL_TORQUE] * AXES)
    stalled: bool = False
    start: Vec3 = DEFAULT_START

    def __post_init__(self) -> None:
        self.position = [float(p) for p in self.position]
        self.start = (self.position[0], self.position[1], self.position[2])
        self.torque = [self.normal_torque] * AXES

    def reset(self, start: Optional[Sequence[float]] = None) -> None:
        """Move the axes to ``start`` (default: the original start), clear block and time."""
        s = self.start if start is None else (float(start[0]), float(start[1]), float(start[2]))
        self.start = (s[0], s[1], s[2])
        self.position = list(self.start)
        self.blocked, self.sim_time_ms, self.stalled = 0, 0.0, False
        self.torque = [self.normal_torque] * AXES

    def step(self, cmd: Command, ms: float = 10.0) -> Feedback:
        """Advance ``ms`` milliseconds toward ``cmd``; identical to ``lvrgs_dll.Robot.step``."""
        engaging = cmd.phase == PHASE_ENGAGE
        stalled = self.blocked > 0 and engaging
        if self.blocked > 0:
            self.blocked -= 1
        for a in range(AXES):
            s = cmd.velocity[a] * ms / 1000 * self.speed_factor
            if not stalled:
                self.position[a] += max(-s, min(s, cmd.position[a] - self.position[a]))
            self.torque[a] = self.stall_torque if stalled else self.normal_torque
        self.stalled = stalled
        self.sim_time_ms += ms
        return self.feedback()

    def feedback(self) -> Feedback:
        p, t = self.position, self.torque
        return Feedback((p[0], p[1], p[2]), (t[0], t[1], t[2]), self.sim_time_ms, self.stalled)


class SimControlEdges:
    """Turns successive sim_control samples into model actions.

    * speed %: applied on every sample (clamped to 0..1000 %);
    * block cycles: applied when the value changes (so an HMI that writes the same array
      repeatedly does not re-inject): N > 0 blocks the next N steps, 0 clears an active block;
      write 0 then N to inject N again;
    * reset: rising edge (0 -> non-zero) resets the model to start X, Y, Z.
    """

    def __init__(self) -> None:
        self._last_block = 0.0
        self._last_reset = 0.0

    def apply(self, model: ServoModel, ctl: SimControl) -> List[str]:
        """Apply ``ctl`` to ``model``; returns human-readable descriptions of what changed."""
        events: List[str] = []
        factor = min(max(ctl.speed_pct, 0.0), 1000.0) / 100.0
        if factor != model.speed_factor:
            model.speed_factor = factor
            events.append(f"speed {ctl.speed_pct:g} %")
        if ctl.reset != 0 and self._last_reset == 0:
            model.reset(ctl.start)
            events.append("reset to {:g} {:g} {:g}".format(*ctl.start))
        self._last_reset = ctl.reset
        if ctl.block_cycles != self._last_block:
            model.blocked = max(0, int(ctl.block_cycles))
            events.append(f"block engage {model.blocked} cycles" if model.blocked else "block cleared")
        self._last_block = ctl.block_cycles
        return events


class VelocityEstimator:
    """Actual axis velocity (mm/s) from successive feedback positions.

    ``(position_now - position_then) / (t_now - t_then)`` over the samples of the last
    ``window_ms`` of simulated time, so a single 10 ms step's jitter doesn't dominate. Before two
    samples exist the velocity is 0."""

    def __init__(self, window_ms: float = 50.0) -> None:
        self.window_ms = window_ms
        self.samples: List[Tuple[float, Tuple[float, ...]]] = []

    def reset(self) -> None:
        self.samples.clear()

    def add(self, t_ms: float, position: Sequence[float]) -> List[float]:
        if self.samples and t_ms <= self.samples[-1][0]:
            self.samples.clear()  # time went back: the model was reset
        self.samples.append((t_ms, tuple(position)))
        while len(self.samples) > 2 and t_ms - self.samples[1][0] >= self.window_ms:
            self.samples.pop(0)
        return self.velocity()

    def velocity(self) -> List[float]:
        if len(self.samples) < 2:
            return [0.0] * AXES
        (t0, p0), (t1, p1) = self.samples[0], self.samples[-1]
        dt = (t1 - t0) / 1000.0
        if dt <= 0:
            return [0.0] * AXES
        return [(b - a) / dt for a, b in zip(p0, p1)]
