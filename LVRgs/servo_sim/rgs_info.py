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
DEFAULT_DLL = LVRGS / "labview" / "lvrgs.dll"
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

STATE_NAMES = {0: "not homed", 1: "homing", 2: "wait operator", 3: "engaging Z", 4: "ready",
               5: "moving", 6: "fault"}
PHASE_NAMES = {0: "none", 1: "disengage", 2: "select", 3: "engage", 4: "homing", 5: "manual"}
ROW_NAMES = [str(i) for i in range(1, 13)] + ["R1", "R2", "N-L", "N-H"]

ROW_DBL, ROWS = 15, 16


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
    """289-DBL RgsConfig array from the reference configuration file."""
    values = json.loads(Path(path).read_text())[key]
    if len(values) != 289:
        raise ValueError(f"{path} [{key}]: expected 289 values, got {len(values)}")
    return [float(v) for v in values]


def position_table(config: Sequence[float]) -> List[dict]:
    """Enabled table rows of an RgsConfig array: name, row (1..16), range, x, y, z, curve."""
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
    d["phase_text"] = PHASE_NAMES.get(int(d["phase"]), str(d["phase"]))
    if texts is not None:
        d["fault_text"] = texts.text("fault", d["fault_code"])
        d["location_text"] = texts.text("location", d["location"])
        d["interlock_text"] = texts.text("interlock", d["interlock"])
        d["event_text"] = texts.text("event", d["last_event"])
    return d
