"""Unit tests of the pure servo model (no DataSocket needed)."""

import random
import sys
from pathlib import Path

import pytest

from servo_model import (COMMAND_LEN, DEFAULT_START, Command, Feedback, ServoModel, SimControl,
                         SimControlEdges)

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import lvrgs_dll  # noqa: E402  (reference Robot; only ctypes structures are used, no DLL load)


class FakeRgs:
    """Just enough of lvrgs_dll.Rgs for Robot: .out and .inputs structures."""

    def __init__(self):
        self.out, self.inputs = lvrgs_dll.Outputs(), lvrgs_dll.Inputs()

    def set(self, cmd: Command):
        for a in range(3):
            self.out.position[a] = cmd.position[a]
            self.out.velocity[a] = cmd.velocity[a]
            self.out.torque_limit[a] = cmd.torque_limit[a]
        self.out.phase = cmd.phase


def scripted_commands(n=3000, seed=7):
    """Piecewise-constant random targets/velocities over every phase, including zero velocity."""
    rng = random.Random(seed)
    cmds = []
    while len(cmds) < n:
        c = Command(tuple(rng.uniform(-200, 200) for _ in range(3)),
                    tuple(rng.choice([0.0, 30.0, 80.0, 150.0, 250.0, rng.uniform(0, 300)]) for _ in range(3)),
                    (85.0, 85.0, 85.0), float(rng.randrange(6)))
        cmds += [c] * rng.randrange(1, 120)
    return cmds[:n]


@pytest.mark.parametrize("speed", [1.0, 0.5, 0.37])
def test_equivalent_to_reference_robot(speed):
    rgs = FakeRgs()
    robot = lvrgs_dll.Robot(rgs)
    robot.speed = speed
    model = ServoModel(speed_factor=speed)
    for i, cmd in enumerate(scripted_commands()):
        if i in (500, 1700):  # engage blocks injected mid-run
            robot.blocked = model.blocked = 150
        rgs.set(cmd)
        robot.step()
        fb = model.step(cmd, 10)
        for a in range(3):
            assert abs(fb.actual[a] - rgs.inputs.actual[a]) <= 1e-9, (i, a)
            assert fb.torque[a] == rgs.inputs.torque[a], (i, a)
        assert model.blocked == robot.blocked


def test_default_start_matches_robot():
    assert DEFAULT_START == (3.0, 4.0, 0.0)
    assert ServoModel().feedback().actual == DEFAULT_START


def test_start_position_and_reset():
    m = ServoModel(position=[122.0, 145.0, 0.0])
    assert m.feedback().actual == (122.0, 145.0, 0.0)
    m.step(Command((0, 0, 0), (100, 100, 100)), 10)
    assert m.position != [122.0, 145.0, 0.0]
    m.reset()
    assert m.position == [122.0, 145.0, 0.0] and m.sim_time_ms == 0
    m.reset((1, 2, 3))
    assert m.position == [1.0, 2.0, 3.0]


def test_moves_at_commanded_velocity_and_stops_on_target():
    m = ServoModel(position=[0.0, 0.0, 0.0])
    cmd = Command((10.0, -5.0, 0.0), (100.0, 100.0, 100.0), phase=2)
    m.step(cmd, 10)
    assert m.position == pytest.approx([1.0, -1.0, 0.0])
    for _ in range(20):
        m.step(cmd, 10)
    assert m.position == pytest.approx([10.0, -5.0, 0.0])
    assert m.torque == [10.0, 10.0, 10.0] and not m.stalled
    assert m.sim_time_ms == 210


def test_speed_factor_halves_the_step():
    m = ServoModel(position=[0.0, 0.0, 0.0], speed_factor=0.5)
    m.step(Command((100.0, 0, 0), (80.0, 0, 0), phase=3), 10)
    assert m.position[0] == pytest.approx(0.4)


def test_blocked_engage_stalls_with_torque_95():
    m = ServoModel(position=[0.0, 0.0, 0.0])
    m.blocked = 3
    engage = Command((0.0, 0.0, 50.0), (0.0, 0.0, 80.0), phase=3)
    for _ in range(3):
        fb = m.step(engage, 10)
        assert fb.stalled and fb.torque == (95.0, 95.0, 95.0) and fb.actual[2] == 0.0
    fb = m.step(engage, 10)
    assert not fb.stalled and fb.torque == (10.0, 10.0, 10.0) and fb.actual[2] == pytest.approx(0.8)


def test_block_counts_down_outside_engage_too():
    m = ServoModel(position=[0.0, 0.0, 0.0])
    m.blocked = 2
    sel = Command((10.0, 0, 0), (100.0, 0, 0), phase=2)
    assert not m.step(sel, 10).stalled and m.blocked == 1  # moves freely while selecting
    assert m.position[0] == pytest.approx(1.0)


def test_arrays_round_trip():
    arr = [1, 2, 3, 4, 5, 6, 7, 8, 9, 3]
    c = Command.from_array(arr)
    assert c.to_array() == [float(x) for x in arr] and c.phase == 3
    assert Command.from_array(arr + [99]).to_array() == c.to_array()  # extras ignored
    with pytest.raises(ValueError):
        Command.from_array(arr[:COMMAND_LEN - 1])
    fb = Feedback((1, 2, 3), (10, 10, 95), 40)
    assert Feedback.from_array(fb.to_array()).to_array() == [1, 2, 3, 10, 10, 95, 40]
    assert SimControl.from_array([50]).to_array() == [50, 0, 0, *DEFAULT_START]


def test_sim_control_edges():
    m, e = ServoModel(position=[0.0, 0.0, 0.0]), SimControlEdges()
    assert e.apply(m, SimControl(speed_pct=50)) == ["speed 50 %"] and m.speed_factor == 0.5
    e.apply(m, SimControl(speed_pct=50, block_cycles=40))
    assert m.blocked == 40
    m.blocked = 0
    e.apply(m, SimControl(speed_pct=50, block_cycles=40))  # same value again: no re-injection
    assert m.blocked == 0
    e.apply(m, SimControl(speed_pct=50, block_cycles=0))
    e.apply(m, SimControl(speed_pct=50, block_cycles=40))
    assert m.blocked == 40
    e.apply(m, SimControl(speed_pct=50, block_cycles=0))  # change to 0 clears an active block
    assert m.blocked == 0
    m.step(Command((5, 5, 5), (100, 100, 100), phase=2), 10)
    e.apply(m, SimControl(speed_pct=100, reset=1, start=(7, 8, 9)))
    assert m.position == [7.0, 8.0, 9.0] and m.blocked == 0 and m.speed_factor == 1.0
    m.step(Command((0, 0, 0), (100, 100, 100)), 10)
    e.apply(m, SimControl(reset=1, start=(7, 8, 9)))  # still 1: no edge
    assert m.position != [7.0, 8.0, 9.0]
