"""RGS reference data for the web UI: DLL texts (cached per ID), output field names and the
gear position table of a reference configuration.

The texts come from the real DLL (``RGS_GetLocationText`` etc. need no ``RGS_Init``). If the
DLL can't be loaded (wrong bitness, missing file) the texts fall back to the plain ID.
"""

from __future__ import annotations

import ctypes as C
import json
import threading
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

LVRGS = Path(__file__).resolve().parents[1]
# The DLL built from this source tree (cargo build --release, 0.2.0+: default neutral N-D) when
# present, else the copy next to the LabVIEW code.
_BUILT_DLL = LVRGS / "target" / "release" / "lvrgs.dll"
DEFAULT_DLL = _BUILT_DLL if _BUILT_DLL.exists() else LVRGS / "labview" / "lvrgs.dll"
DEFAULT_CONFIGS = LVRGS / "labview" / "Tests" / "reference_configs.json"

# RgsOutputs, lvrgs.h order (28 DBL)
OUTPUT_FIELDS: List[str] = [
    "position_index", "step", "step_count", "pos_x", "pos_y", "pos_z", "vel_x", "vel_y", "vel_z",
    "tlim_x", "tlim_y", "tlim_z", "current_gear", "current_range", "busy", "in_position", "done",
    "home_done", "homed", "state", "fault_code", "retry_count", "total_retries", "phase", "location",
    "interlock", "location_time_ms", "last_event"]
OUTPUTS_LEN = len(OUTPUT_FIELDS)
assert OUTPUTS_LEN == 28

# HMI array (first 12 DBL of RgsInputs, lvrgs.h order)
HMI_FIELDS: List[str] = ["mode", "target_gear", "target_range", "set_x", "set_y", "set_z", "start",
                         "stop", "fault_reset", "home", "operator_ack", "last_range"]
HMI_LEN = len(HMI_FIELDS)
HMI_BUTTONS = ("start", "stop", "fault_reset", "home", "operator_ack")

RANGE_NAMES = {0: "low", 1: "high", 2: "default"}   # current_range 2 = at the default neutral N-D
STATE_NAMES = {0: "not homed", 1: "homing", 2: "wait operator", 3: "engaging Z", 4: "ready",
               5: "moving", 6: "fault"}
PHASE_NAMES = {0: "none", 1: "disengage", 2: "select", 3: "engage", 4: "homing", 5: "manual"}
ROW_NAMES = [str(i) for i in range(1, 13)] + ["R1", "R2", "N-L", "N-H"]
# Position index / path row 17 = the default neutral N-D (not a table row, config 289..292).
ROW_NEUTRAL_DEFAULT = 17
POSITION_NAMES = ROW_NAMES + ["N-D"]

ROW_DBL, ROWS = 15, 16
CONFIG_DBL = 293         # RgsConfig, DLL 0.2.0+
CONFIG_DBL_V1 = 289      # RgsConfig before the default neutral (offsets 0..288 unchanged)
OFS_HOME_MODE, OFS_NEUTRAL_DEFAULT = 285, 289
HOME_MODE_DEFAULT_NEUTRAL = 2

# PLACEHOLDER default neutral N-D of the "machine" reference configuration: NOT a measured value.
# X / Y halfway between N-L (115, 140) and N-H (20, 140); Z 60 = the Z software limit maximum of
# that configuration (the DLL rejects an enabled N-D outside the limits). Replace with the measured
# N-D position; a Z of 85 like N-L / N-H needs a Z limit maximum (offset 263) of at least 85.
MACHINE_NEUTRAL_DEFAULT = (67.5, 140.0, 60.0)


class RgsTexts:
    """Readable texts from the DLL, cached per (kind, ID). Thread-safe."""

    KINDS = {"location": "RGS_GetLocationText", "interlock": "RGS_GetInterlockText",
             "event": "RGS_GetEventText", "fault": "RGS_GetFaultText"}

    def __init__(self, dll_path: Optional[Path] = DEFAULT_DLL) -> None:
        self._cache: Dict[Tuple[str, int], str] = {}
        self._lock = threading.Lock()
        self.error: Optional[str] = None
        self._lib = None
        if dll_path is None:
            self.error = "no DLL"
            return
        try:
            lib = C.CDLL(str(dll_path))
            for kind, name in self.KINDS.items():
                fn = getattr(lib, name)
                fn.argtypes = [C.c_int32 if kind == "fault" else C.c_uint32, C.c_char_p, C.c_uint32]
                fn.restype = C.c_int32
            self._lib = lib
        except (OSError, AttributeError) as exc:
            self.error = f"{dll_path}: {exc}"

    @property
    def available(self) -> bool:
        return self._lib is not None

    def text(self, kind: str, ident: float) -> str:
        i = int(ident)
        key = (kind, i)
        with self._lock:
            if key in self._cache:
                return self._cache[key]
            if self._lib is None:
                value = ""
            else:
                buf = C.create_string_buffer(512)
                getattr(self._lib, self.KINDS[kind])(i, buf, 512)
                value = buf.value.decode("latin-1")
            self._cache[key] = value
            return value


def load_config(path: Path = DEFAULT_CONFIGS, key: str = "machine") -> List[float]:
    """293-DBL RgsConfig array from the reference configuration file.

    A 293-value entry is used as it is. A 289-value entry (before the default neutral) is padded:
    ``machine`` gets the placeholder N-D ``MACHINE_NEUTRAL_DEFAULT``, enabled, with home mode 2
    (homing ends at N-D); every other key gets N-D disabled and keeps its home mode."""
    values = [float(v) for v in json.loads(Path(path).read_text())[key]]
    if len(values) == CONFIG_DBL_V1:
        if key == "machine":
            values += [1.0, *MACHINE_NEUTRAL_DEFAULT]
            values[OFS_HOME_MODE] = float(HOME_MODE_DEFAULT_NEUTRAL)
        else:
            values += [0.0, 0.0, 0.0, 0.0]
    if len(values) != CONFIG_DBL:
        raise ValueError(f"{path} [{key}]: expected {CONFIG_DBL} (or {CONFIG_DBL_V1}) values, got {len(values)}")
    return values


def position_table(config: Sequence[float]) -> List[dict]:
    """Enabled positions of an RgsConfig array: name, row (1..16, 17 = N-D), range, x, y, z, curve.

    The default neutral N-D (config 289..292) is listed last when enabled: row 17, range 2."""
    rows = []
    for r in range(ROWS):
        b = 1 + r * ROW_DBL
        enabled, rng, x, y, z, count = config[b:b + 6]
        if not enabled:
            continue
        n = int(count)
        curve = [[config[b + 6 + 2 * k], config[b + 7 + 2 * k]] for k in range(n)]
        rows.append({"name": ROW_NAMES[r], "row": r + 1, "range": int(rng), "x": x, "y": y, "z": z,
                     "curve": curve, "neutral": r >= 14, "gear_id": gear_id(r)})
    if len(config) >= CONFIG_DBL and config[OFS_NEUTRAL_DEFAULT]:
        x, y, z = config[OFS_NEUTRAL_DEFAULT + 1:OFS_NEUTRAL_DEFAULT + 4]
        rows.append({"name": "N-D", "row": ROW_NEUTRAL_DEFAULT, "range": 2, "x": x, "y": y, "z": z,
                     "curve": [], "neutral": True, "gear_id": 0})
    return rows


def gear_id(row_index: int) -> int:
    """Target gear ID for a zero-based table row: 1..12, R1 -1, R2 -2, neutrals 0."""
    if row_index < 12:
        return row_index + 1
    return {12: -1, 13: -2}.get(row_index, 0)


def decode_status(values: Sequence[float], texts: Optional[RgsTexts] = None) -> dict:
    """28-DBL RgsOutputs array as a dict, with names/texts for the IDs."""
    d = {name: float(v) for name, v in zip(OUTPUT_FIELDS, values)}
    d["state_text"] = STATE_NAMES.get(int(d["state"]), str(d["state"]))
    d["range_text"] = RANGE_NAMES.get(int(d["current_range"]), "unknown")
    d["phase_text"] = PHASE_NAMES.get(int(d["phase"]), str(d["phase"]))
    if texts is not None:
        d["fault_text"] = texts.text("fault", d["fault_code"])
        d["location_text"] = texts.text("location", d["location"])
        d["interlock_text"] = texts.text("interlock", d["interlock"])
        d["event_text"] = texts.text("event", d["last_event"])
    return d


# ---------------------------------------------------------------------------- planned path
# rgs/path item: [count, x0, y0, z0, phase0, row0, x1, ...] = 1 + 5 * count DBL, [0] when idle.
# Row 0 is the start point (phase 0, row 0); rows 1.. are the steps, as RGS_GetPath returns them.
PATH_ROW_DBL = 5
MAX_PATH_ROWS = 19  # start + MAX_STEPS (18, LVRgs/src/planner.rs)
PATH_PHASE_LABELS = {1: "Disengage", 2: "Select", 3: "Engage", 4: "Homing", 5: "Manual"}


def encode_path(rows: Sequence[Sequence[float]]) -> List[float]:
    """Rows of (x, y, z, phase, row) as the flat rgs/path array."""
    out = [float(len(rows))]
    for r in rows:
        out.extend(float(v) for v in r[:PATH_ROW_DBL])
    return out


def parse_path(values: object) -> Optional[List[List[float]]]:
    """The rgs/path array as rows [x, y, z, phase, row]; [] for an idle [0]; None if malformed.

    Extra trailing elements are ignored (a host may write a fixed-size buffer)."""
    if not isinstance(values, (list, tuple)) or not values:
        return None
    try:
        v = [float(x) for x in values]
    except (TypeError, ValueError):
        return None
    n = v[0]
    if n != int(n) or not 0 <= n <= MAX_PATH_ROWS or len(v) < 1 + PATH_ROW_DBL * int(n):
        return None
    n = int(n)
    return [v[1 + PATH_ROW_DBL * k:1 + PATH_ROW_DBL * (k + 1)] for k in range(n)]


def path_position_name(row: float) -> str:
    """Position number 1..17 as its name (1..12, R1, R2, N-L, N-H, 17 N-D); "–" for 0 / unknown."""
    r = int(row)
    return POSITION_NAMES[r - 1] if 1 <= r <= ROW_NEUTRAL_DEFAULT else "–"


def fmt1(v: float) -> str:
    """One decimal, without a "-0.0"."""
    s = f"{v:.1f}"
    return "0.0" if s == "-0.0" else s


def path_table_rows(rows: Sequence[Sequence[float]]) -> List[dict]:
    """Display rows of the PLANNED PATH table: #, Phase, Position, X, Y, Z (1 decimal)."""
    out = []
    for i, (x, y, z, phase, row) in enumerate(r[:PATH_ROW_DBL] for r in rows):
        out.append({"i": i, "label": "start" if i == 0 else str(i),
                    "phase": PATH_PHASE_LABELS.get(int(phase), "–"),
                    "position": path_position_name(row),
                    "x": fmt1(x), "y": fmt1(y), "z": fmt1(z), "xyz": [x, y, z]})
    return out
