"""Tests of the web-side helpers (no DataSocket needed)."""

import pytest

import rgs_info


def test_machine_table():
    rows = rgs_info.position_table(rgs_info.load_config())
    names = [r["name"] for r in rows]
    assert names == ["1", "2", "3", "4", "5", "6", "7", "8", "R1", "R2", "N-L", "N-H", "N-D"]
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


def test_machine_default_neutral_placeholder():
    """289-DBL machine entry padded to 293: placeholder N-D enabled, home mode 2."""
    cfg = rgs_info.load_config()
    assert len(cfg) == rgs_info.CONFIG_DBL == 293
    assert cfg[289:293] == [1.0, *rgs_info.MACHINE_NEUTRAL_DEFAULT] and cfg[285] == 2
    assert cfg[263] >= cfg[292]  # N-D Z inside the Z software limit, else RGS_Configure rejects it
    nd = rgs_info.position_table(cfg)[-1]
    assert (nd["name"], nd["row"], nd["range"], nd["gear_id"], nd["neutral"]) == ("N-D", 17, 2, 0, True)


def test_other_keys_keep_default_neutral_disabled():
    cfg = rgs_info.load_config(key="h_pattern")
    assert len(cfg) == 293 and cfg[289:293] == [0.0, 0.0, 0.0, 0.0]
    assert "N-D" not in [r["name"] for r in rgs_info.position_table(cfg)]


def test_machine_config_accepted_by_dll():
    import ctypes as C
    import sys
    sys.path.insert(0, str(rgs_info.LVRGS / "tools"))
    import lvrgs_dll
    try:
        rgs = lvrgs_dll.Rgs(str(rgs_info.DEFAULT_DLL))
    except OSError as exc:
        pytest.skip(str(exc))
    if rgs.version() < (0, 2, 0):
        pytest.skip(f"{rgs_info.DEFAULT_DLL} is {rgs.version()}, the default neutral needs 0.2.0")
    cfg = rgs_info.load_config()
    assert rgs.start(lvrgs_dll.Config.from_buffer_copy((C.c_double * 293)(*cfg))) == 0


def test_range_text():
    raw = [0.0] * 28
    raw[13] = 2
    assert rgs_info.decode_status(raw)["range_text"] == "default"
