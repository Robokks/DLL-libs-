"""Interactive simulators of the test bench. Every simulator calls the real DLL
(found by libraries.locate) through ctypes; the browser page only shows values and
sends commands.

Each simulator module provides:
    PAGE                       file name of its page in testbench/web/
    create(path) -> object     created on first use with the DLL path
    object.get(name, query)    GET  /sim/<key>/api/<name>  -> JSON-able
    object.post(name, body)    POST /sim/<key>/api/<name>  -> JSON-able
"""

import threading
import time


class Loop(threading.Thread):
    """Calls `step()` every `cycle_ms` in real time (like a LabVIEW timed loop)."""

    def __init__(self, step, cycle_ms):
        super().__init__(daemon=True)
        self.step, self.cycle_ms = step, cycle_ms
        self.lock = threading.Lock()
        self.paused = False

    def run(self):
        period = self.cycle_ms / 1000
        next_time = time.monotonic()
        while True:
            if not self.paused:
                with self.lock:
                    self.step()
            next_time += period
            delay = next_time - time.monotonic()
            if delay < -1:  # fell far behind (PC busy): do not try to catch up
                next_time = time.monotonic()
            time.sleep(max(0.0, delay))


class Ring:
    """Fixed-length history of samples (dicts) for charts."""

    def __init__(self, length):
        self.length, self.items, self.counter = length, [], 0

    def add(self, item):
        self.counter += 1
        item["n"] = self.counter
        self.items.append(item)
        del self.items[:-self.length]

    def since(self, n):
        return [i for i in self.items if i["n"] > n]
