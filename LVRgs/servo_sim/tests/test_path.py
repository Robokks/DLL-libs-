"""Planned path (rgs/path) parser, table formatting and keep-last behaviour; actual velocity."""

import pytest

import rgs_info
from hmi_link import PathState
from rgs_servo_sim import build_parser, resolve_items
from servo_model import VelocityEstimator

# An illustrative path in the RGS_GetPath row layout: x, y, z, phase (0 start), table row (0 none).
ROWS = [[94.0, 145.0, 0.0, 0.0, 0.0],
        [94.0, 145.0, 0.0, 2.0, 0.0],
        [36.0, 145.0, 0.0, 2.0, 0.0],
        [36.04, 85.95, -12.0, 3.0, 1.0]]


def test_encode_parse_round_trip():
    arr = rgs_info.encode_path(ROWS)
    assert len(arr) == 1 + 5 * len(ROWS) and arr[0] == 4
    assert rgs_info.parse_path(arr) == ROWS


def test_parse_idle_and_malformed():
    assert rgs_info.parse_path([0.0]) == []
    assert rgs_info.parse_path([0]) == []
    assert rgs_info.parse_path([]) is None
    assert rgs_info.parse_path(0.0) is None            # an empty DataSocket item reads as scalar 0
    assert rgs_info.parse_path([2.0, 1, 2, 3, 4, 5]) is None  # count says 2 rows, only 1 present
    assert rgs_info.parse_path([1.5, 1, 2, 3, 4, 5]) is None  # count not an integer
    assert rgs_info.parse_path([20.0] + [0.0] * 100) is None  # more than start + 18 steps
    assert rgs_info.parse_path(["a"]) is None
    # a fixed-size host buffer: trailing elements beyond 1 + 5 * count are ignored
    assert rgs_info.parse_path([1.0, 1, 2, 3, 0, 0, 9, 9, 9]) == [[1.0, 2.0, 3.0, 0.0, 0.0]]


def test_table_rows():
    rows = rgs_info.path_table_rows(ROWS)
    cells = [(r["label"], r["phase"], r["position"], r["x"], r["y"], r["z"]) for r in rows]
    assert cells == [("start", "–", "–", "94.0", "145.0", "0.0"),
                     ("1", "Select", "–", "94.0", "145.0", "0.0"),
                     ("2", "Select", "–", "36.0", "145.0", "0.0"),
                     ("3", "Engage", "1", "36.0", "86.0", "-12.0")]
    assert rows[3]["xyz"] == [36.04, 85.95, -12.0]


@pytest.mark.parametrize("phase,text", [(0, "–"), (1, "Disengage"), (2, "Select"), (3, "Engage"),
                                        (4, "Homing"), (5, "Manual"), (9, "–")])
def test_phase_names(phase, text):
    assert rgs_info.path_table_rows([[0, 0, 0, phase, 0]])[0]["phase"] == text


@pytest.mark.parametrize("row,name", [(0, "–"), (1, "1"), (12, "12"), (13, "R1"), (14, "R2"),
                                      (15, "N-L"), (16, "N-H"), (17, "N-D"), (18, "–")])
def test_position_names(row, name):
    assert rgs_info.path_position_name(row) == name


def test_no_negative_zero():
    r = rgs_info.path_table_rows([[-0.0, -0.04, 1.25, 1, 1]])[0]
    assert (r["x"], r["y"]) == ("0.0", "0.0")


def test_path_state_keeps_last_path():
    p = PathState()
    assert p.snapshot(0.0)["steps"] == 0 and p.snapshot(0.0)["age_ms"] is None
    assert p.update(rgs_info.encode_path(ROWS), 1.0)
    snap = p.snapshot(1.0)
    assert (snap["steps"], snap["live"], snap["seq"]) == (3, True, 1)
    p.update(rgs_info.encode_path(ROWS), 1.1)          # the same path again: no new sequence
    assert p.seq == 1
    p.update([0.0], 1.2)                               # move ended: path stays, not live
    snap = p.snapshot(1.2)
    assert (snap["steps"], snap["live"], len(snap["rows"])) == (3, False, 4)
    assert not p.update([3.0, 1.0], 1.3) and p.bad == 1  # malformed: ignored
    assert p.snapshot(1.3)["steps"] == 3
    p.update(rgs_info.encode_path(ROWS[:2]), 1.4)       # a new path replaces it
    assert (p.seq, p.live, p.snapshot(1.4)["steps"]) == (2, True, 1)


def test_velocity_estimator():
    v = VelocityEstimator(window_ms=50.0)
    assert v.velocity() == [0.0, 0.0, 0.0]
    for k in range(20):  # X at 100 mm/s, Y at -20 mm/s, Z still; 10 ms steps
        out = v.add(10.0 * k, [k * 1.0, -k * 0.2, 5.0])
    assert out == pytest.approx([100.0, -20.0, 0.0])
    assert v.samples[-1][0] - v.samples[0][0] == pytest.approx(50.0)  # window kept to 50 ms
    v.add(0.0, [0.0, 0.0, 0.0])                         # time went back (model reset)
    assert v.velocity() == [0.0, 0.0, 0.0]


def test_item_prefix():
    a = build_parser().parse_args(["--item-prefix", "rgs_t", "--status-item", "dstp://h/x"])
    resolve_items(a)
    assert a.command_item == "dstp://localhost/rgs_t/command"
    assert a.control_item == "dstp://localhost/rgs_t/sim_control"
    assert a.path_item == "dstp://localhost/rgs_t/path"
    assert a.status_item == "dstp://h/x"
    a = build_parser().parse_args([])
    resolve_items(a)
    assert (a.hmi_item, a.path_item) == ("dstp://localhost/rgs/hmi", "dstp://localhost/rgs/path")
