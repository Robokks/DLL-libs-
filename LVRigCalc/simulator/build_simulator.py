"""Builds rig_simulator.html: the simulator page with the LVRigCalc WebAssembly
module embedded, so the page runs the same Rust code as the DLL.

Usage (from LVRigCalc/):
    cargo build --release --lib --target wasm32-unknown-unknown
    python simulator/build_simulator.py [--out simulator/rig_simulator.html]
"""

import argparse
import base64
import os

HERE = os.path.dirname(os.path.abspath(__file__))
WASM = os.path.join(HERE, "..", "target", "wasm32-unknown-unknown", "release", "lvrigcalc.wasm")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=os.path.join(HERE, "rig_simulator.html"))
    args = parser.parse_args()
    with open(os.path.join(HERE, "simulator_template.html"), encoding="utf-8") as file:
        page = file.read()
    with open(WASM, "rb") as file:
        module = base64.b64encode(file.read()).decode("ascii")
    page = page.replace("__WASM_BASE64__", module)
    with open(args.out, "w", encoding="utf-8") as file:
        file.write(page)
    print(f"Simulator written to {os.path.abspath(args.out)} ({len(page) // 1024} KB)")


if __name__ == "__main__":
    main()
