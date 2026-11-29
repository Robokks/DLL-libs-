"""Tests of the web-side helpers (no DataSocket needed)."""

import pytest

import rgs_info


def test_machine_table():
    rows = rgs_info.position_table(rgs_info.load_config())
    names = [r["name"] for r in rows]
    assert names == ["1", "2", "3", "4", "5", "6", "7", "8", "R1", "R2", "N-L", "N-H"]
    r1 = rows[names.index("R1")]
    assert (r1["gear_id"], r1["x"], r1["y"], r1["z"], r1["range"]) == (-1, 138.0, 268.0, 130.0, 0)
    assert rows[names.index("7")]["range"] == 1 and rows[names.index("N-H")]["neutral"]


def test_decode_status_and_texts():
    texts = rgs_info.RgsTexts()
    if not texts.available:
        pytest.skip(texts.error)
    raw = [0.0] * 28
    raw[19], raw[20], raw[23], raw[25] = 6, 9, 3, 40
    d = rgs_info.decode_status(raw, texts)
    assert d["state_text"] == "fault" and d["phase_text"] == "engage"
    assert d["fault_text"] == "Engage failed after all retries"
    assert d["interlock_text"].startswith("Fault latched")
    assert texts.text("fault", 9) is texts.text("fault", 9)  # cached


def test_hmi_layout_matches_inputs_header():
    assert rgs_info.HMI_LEN == 12 and rgs_info.HMI_FIELDS[0] == "mode" and rgs_info.HMI_FIELDS[-1] == "last_range"
    assert rgs_info.OUTPUT_FIELDS[23] == "phase" and rgs_info.OUTPUT_FIELDS[3] == "pos_x"
