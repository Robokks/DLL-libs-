"""Shared helper of the stress scripts: progress / result lines for the web app.

Each stress script prints JSON lines on stdout:
  {"type": "progress", "done": n, "total": N, "violations": v, "coverage": {...}}
  {"type": "result", ..., "examples": [first violations]}
"""

import json
import random
import sys
import time


class Stress:
    def __init__(self, name):
        args = sys.argv[1:]
        self.library = args[0]
        self.total = int(args[args.index("--cycles") + 1]) if "--cycles" in args else 100_000
        self.seed = int(args[args.index("--seed") + 1]) if "--seed" in args else 1
        self.random = random.Random(self.seed)
        self.name, self.done, self.violations, self.examples = name, 0, 0, []
        self.coverage, self.started, self.last_report = {}, time.time(), 0.0

    def hit(self, name, condition=True):
        """Counts how often a path of interest was reached."""
        self.coverage.setdefault(name, 0)
        if condition:
            self.coverage[name] += 1

    def check(self, condition, message):
        """Records an invariant violation (keeps the first 25 messages)."""
        if not condition:
            self.violations += 1
            if len(self.examples) < 25:
                self.examples.append(f"cycle {self.done}: {message}")
        return condition

    def step(self):
        self.done += 1
        if time.time() - self.last_report > 0.3:
            self.report("progress")

    def report(self, kind):
        self.last_report = time.time()
        line = {"type": kind, "done": self.done, "total": self.total, "violations": self.violations,
                "coverage": self.coverage, "seconds": round(time.time() - self.started, 2)}
        if kind == "result":
            line["examples"] = self.examples
            unreached = [k for k, v in self.coverage.items() if v == 0]
            line["unreached"] = unreached
            line["passed"] = self.violations == 0
            line["complete"] = not unreached
        print(json.dumps(line), flush=True)

    def finish(self):
        self.report("result")
