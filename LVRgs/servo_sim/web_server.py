"""Web UI server (standard library only): static page + JSON API + Server-Sent Events.

Endpoints
* ``GET  /``             the page (``static/index.html``); ``/static/...`` its files
* ``GET  /api/config``   position table of the configuration, item names, settings
* ``GET  /api/state``    one snapshot (simulator, HMI, LabVIEW status, connection)
* ``GET  /api/stream``   the same snapshot pushed as SSE (``text/event-stream``) every ``stream_ms``
* ``POST /api/hmi``      ``{"set": {"mode": 0, "target_gear": 3, ...}, "press": "start"}``
* ``POST /api/sim``      ``{"speed_pct": 50, "block_cycles": 200, "reset": true, "start": [x, y, z]}``
"""

from __future__ import annotations

import json
import mimetypes
import sys
import threading
import time
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Callable, Optional

STATIC = Path(__file__).resolve().parent / "static"


class WebServer:
    def __init__(self, port: int, bind: str, get_state: Callable[[], dict], get_config: Callable[[], dict],
                 on_hmi: Callable[[dict], None], on_sim: Callable[[dict], None], stream_ms: float = 50.0) -> None:
        self.get_state, self.get_config, self.on_hmi, self.on_sim = get_state, get_config, on_hmi, on_sim
        self.stream_s = stream_ms / 1000.0
        self.stopping = threading.Event()
        outer = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, fmt: str, *args: object) -> None:  # quiet
                pass

            def _send(self, code: int, body: bytes, ctype: str) -> None:
                self.send_response(code)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body)

            def _json(self, obj: object, code: int = 200) -> None:
                self._send(code, json.dumps(obj).encode(), "application/json")

            def do_GET(self) -> None:  # noqa: N802
                path = self.path.split("?", 1)[0]
                if path == "/api/state":
                    return self._json(outer.get_state())
                if path == "/api/config":
                    return self._json(outer.get_config())
                if path == "/api/stream":
                    return self._stream()
                rel = "index.html" if path in ("/", "/index.html") else path.removeprefix("/static/")
                f = (STATIC / rel).resolve()
                if STATIC not in f.parents or not f.is_file():
                    return self._send(404, b"not found", "text/plain")
                ctype = mimetypes.guess_type(f.name)[0] or "application/octet-stream"
                if ctype.startswith("text/") or ctype.endswith("javascript"):
                    ctype += "; charset=utf-8"
                self._send(200, f.read_bytes(), ctype)

            def do_POST(self) -> None:  # noqa: N802
                try:
                    n = int(self.headers.get("Content-Length") or 0)
                    body = json.loads(self.rfile.read(n) or b"{}")
                    if not isinstance(body, dict):
                        raise ValueError("JSON object expected")
                    if self.path == "/api/hmi":
                        outer.on_hmi(body)
                    elif self.path == "/api/sim":
                        outer.on_sim(body)
                    else:
                        return self._json({"error": "not found"}, 404)
                    self._json({"ok": True})
                except (ValueError, TypeError, KeyError) as exc:
                    self._json({"ok": False, "error": str(exc)}, HTTPStatus.BAD_REQUEST)

            def _stream(self) -> None:
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Cache-Control", "no-store")
                self.send_header("Connection", "close")
                self.end_headers()
                self.close_connection = True
                try:
                    while not outer.stopping.is_set():
                        self.wfile.write(b"data: " + json.dumps(outer.get_state()).encode() + b"\n\n")
                        self.wfile.flush()
                        time.sleep(outer.stream_s)
                except (ConnectionError, OSError):
                    pass

        class Server(ThreadingHTTPServer):
            # On Windows SO_REUSEADDR lets a second server bind a port that is already in use
            # (requests then go to either one); bind exclusively so a conflict fails loudly.
            allow_reuse_address = sys.platform != "win32"

        self.httpd = Server((bind, port), Handler)
        self.httpd.daemon_threads = True
        self.thread: Optional[threading.Thread] = None

    @property
    def port(self) -> int:
        return self.httpd.server_address[1]

    def start(self) -> None:
        self.thread = threading.Thread(target=self.httpd.serve_forever, name="web", daemon=True)
        self.thread.start()

    def stop(self) -> None:
        self.stopping.set()
        self.httpd.shutdown()
        self.httpd.server_close()
