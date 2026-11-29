"""HMI link: the web UI's connection to the LabVIEW host over DataSocket.

* writes ``rgs/hmi`` (12 DBL: the first 12 RgsInputs, lvrgs.h order) - LabVIEW copies it into
  the RGS inputs every cycle. Buttons are levels: a press holds 1 for ``pulse_ms`` then 0, the
  DLL detects the edges.
* reads ``rgs/status`` (28 DBL RgsOutputs) - LabVIEW writes it after every Execute.

Runs in its own thread with its own DataSocket connection, so neither a busy item nor a web
request can disturb the servo loop.
"""

from __future__ import annotations

import queue
import threading
import time
from typing import Dict, List, Optional

import nwstreams as nw

from rgs_info import HMI_BUTTONS, HMI_FIELDS, HMI_LEN, OUTPUTS_LEN, RgsTexts, decode_status

DBL_ARRAY = nw.Array(nw.DBL)


class HmiLink(threading.Thread):
    def __init__(self, host: str, port: int, hmi_item: str, status_item: str, pulse_ms: float = 300.0,
                 texts: Optional[RgsTexts] = None, period_s: float = 0.01) -> None:
        super().__init__(name="hmi-link", daemon=True)
        self.host, self.port = host, port
        self.hmi_item_url, self.status_item_url = hmi_item, status_item
        self.pulse_ms, self.texts, self.period_s = pulse_ms, texts, period_s
        self.hmi: List[float] = [0.0] * HMI_LEN
        self.actions: "queue.Queue[dict]" = queue.Queue()
        self._release: Dict[int, float] = {}
        self._dirty = True
        self._stop = threading.Event()
        self.lock = threading.Lock()
        self.connected = False
        self.hmi_ok = False
        self.error = ""
        self.status_raw: Optional[List[float]] = None
        self.status_time: Optional[float] = None
        self.status_count = 0
        self._rate_window: List[float] = []
        self.writes = 0

    # -- API for the web server (any thread) ------------------------------------------------
    def set_fields(self, fields: Dict[str, float]) -> None:
        self.actions.put({"set": fields})

    def press(self, button: str) -> None:
        if button not in HMI_BUTTONS:
            raise ValueError(f"unknown button {button!r}; one of {', '.join(HMI_BUTTONS)}")
        self.actions.put({"press": button})

    def stop(self) -> None:
        self._stop.set()

    def snapshot(self) -> dict:
        with self.lock:
            now = time.perf_counter()
            raw = self.status_raw
            age = None if self.status_time is None else (now - self.status_time) * 1000.0
            w = [t for t in self._rate_window if now - t < 1.0]
            status = decode_status(raw, self.texts) if raw else None
            return {"connected": self.connected, "hmi_ok": self.hmi_ok, "error": self.error,
                    "hmi": dict(zip(HMI_FIELDS, self.hmi)), "status": status,
                    "status_age_ms": age, "status_rate": float(len(w)), "status_count": self.status_count,
                    "labview_alive": age is not None and age < 500.0, "pulse_ms": self.pulse_ms}

    # -- thread -----------------------------------------------------------------------------
    def run(self) -> None:
        while not self._stop.is_set():
            client = None
            try:
                client = nw.DataSocketClient(self.host, self.port)
                status_item = client.open(self.status_item_url)
                with self.lock:
                    self.connected, self.error = True, ""
                hmi_item = self._open_hmi(client)
                self._dirty = True
                next_retry = time.perf_counter() + 2.0
                while not self._stop.is_set():
                    if client.closed.is_set():
                        raise ConnectionError("server closed the connection")
                    self._process_actions()
                    if hmi_item is None and time.perf_counter() > next_retry:
                        hmi_item = self._open_hmi(client)
                        next_retry = time.perf_counter() + 2.0
                    if hmi_item is not None and self._dirty:
                        with self.lock:
                            values = list(self.hmi)
                        client.write(hmi_item, values, dtype=DBL_ARRAY)
                        self._dirty = False
                        self.writes += 1
                    self._read_status(client, status_item)
                    time.sleep(self.period_s)
            except (ConnectionError, OSError) as exc:
                with self.lock:
                    self.connected, self.hmi_ok, self.error = False, False, f"DataSocket: {exc}"
                time.sleep(1.0)
            finally:
                if client is not None:
                    client.close()

    def _open_hmi(self, client: nw.DataSocketClient) -> Optional[str]:
        try:
            item = client.open(self.hmi_item_url, mode=client.MODE_WRITE)
            with self.lock:
                self.hmi_ok, self.error = True, ""
            return item
        except nw.DataSocketItemBusy:
            msg = f"{self.hmi_item_url} is held by another writer (or a LabVIEW reader opened in mode 'Read')"
        except nw.DataSocketAccessDenied:
            msg = f"{self.hmi_item_url}: write access denied by the DataSocket server"
        with self.lock:
            self.hmi_ok, self.error = False, msg
        return None

    def _process_actions(self) -> None:
        now = time.perf_counter()
        with self.lock:
            while True:
                try:
                    a = self.actions.get_nowait()
                except queue.Empty:
                    break
                for name, value in a.get("set", {}).items():
                    if name in HMI_FIELDS and name not in HMI_BUTTONS:
                        self.hmi[HMI_FIELDS.index(name)] = float(value)
                        self._dirty = True
                if "press" in a:
                    i = HMI_FIELDS.index(a["press"])
                    self.hmi[i] = 1.0
                    self._release[i] = now + self.pulse_ms / 1000.0
                    self._dirty = True
            for i, t in list(self._release.items()):
                if now >= t:
                    self.hmi[i] = 0.0
                    del self._release[i]
                    self._dirty = True

    def _read_status(self, client: nw.DataSocketClient, item: str) -> None:
        values = client.drain(item)
        now = time.perf_counter()
        for v in values:
            if isinstance(v, list) and len(v) >= OUTPUTS_LEN:
                with self.lock:
                    self.status_raw = [float(x) for x in v[:OUTPUTS_LEN]]
                    self.status_time = now
                    self.status_count += 1
                    self._rate_window.append(now)
        if len(self._rate_window) > 400:
            self._rate_window = [t for t in self._rate_window if now - t < 1.0]
