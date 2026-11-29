"""Helpers to start and stop the simulator / stand-in as child processes (used by the checks).

On Windows a venv's python.exe is a launcher that starts the real interpreter as a child, so
``Popen.terminate()`` would leave that child running; ``stop()`` kills the whole tree.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Sequence

HERE = Path(__file__).resolve().parent


def start(script: str, args: Sequence[str]) -> subprocess.Popen:
    """Run ``script`` (in this folder) with this interpreter; stdout/stderr go to a temp file."""
    log = tempfile.TemporaryFile()
    proc = subprocess.Popen([sys.executable, str(HERE / script), *args], cwd=HERE,
                            stdout=log, stderr=subprocess.STDOUT)
    proc.log = log  # type: ignore[attr-defined]
    return proc


def stop(proc: subprocess.Popen) -> str:
    """Kill ``proc`` and its children; returns what it printed."""
    if proc.poll() is None:
        if sys.platform == "win32":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], capture_output=True)
        else:
            proc.terminate()
        try:
            proc.wait(5)
        except subprocess.TimeoutExpired:
            proc.kill()
    log = proc.log  # type: ignore[attr-defined]
    log.seek(0)
    text = log.read().decode(errors="replace")
    log.close()
    return text
