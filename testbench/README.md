# DLL Test Bench

Offline web app that tests **all LabVIEW DLLs from Python**, through the same C interface
LabVIEW uses. Standard Python only: no install, no internet.

| Library | Condition tests | Stress test | Simulator |
|---|---|---|---|
| LVActuator | `LVActuator/tests/test_api.py` | `stress/actuator.py`: 32 actuators, plant, random commands / interlock / health / stuck valves | — (own Python dashboard in `LVActuator/simulator`) |
| LVDrive (ramp) | `LVDrive/tests/test_api.py` | `stress/drive.py`: 64 channels, all ramp modes, NaN set points, sync, fly catch | — |
| LVRigCalc | `LVRigCalc/tests/test_api.py` | `stress/rigcalc.py`: 16 stations, all 15 rig types, SGB, NaN / Inf measurements | ✓ |
| LVRgs (gear shifter) | `LVRgs/tests/test_api.py` | `stress/rgs.py`: robot + random operator, blocking, manual, stop, homing | ✓ (2D / 3D) |
| LVFilter_V2 | `LVFilter_V2/tests/test_api.py` | `stress/filter.py`: 64 IDs, all filter types, bad inputs, reconfiguration | — |

## Run

**Windows:** double-click `run_testbench.bat` (Python 3.8+ from python.org).
**Linux:** `./run_testbench.sh`. Then open <http://localhost:8765>.

Use **64-bit Python** for the x64 DLLs (LabVIEW 64-bit) and **32-bit Python** for the x86 DLLs
(LabVIEW 32-bit): a process can only load DLLs of its own bitness, exactly like LabVIEW.

## Where the DLLs come from

1. `bin/windows-x64/*_x64.dll`, `bin/windows-x86/*_x86.dll`: prebuilt Windows DLLs
   (cross-compiled, standard Windows system DLLs only, no runtime installer).
2. Otherwise `<library>/target/release/` after `cargo build --release` on this machine.

The page shows the path and version of every library it loaded.

## What "passed" means

- **Condition tests**: defined situations with expected results, run in their own process.
- **Stress test**: random cycles through the real DLL; every cycle checks the safety rules
  (e.g. no actuator output while interlocked or faulted, no NaN outputs, power balance,
  robot velocity within limits). Passed = **0 violations** and **every listed path reached**
  (coverage chips). The seed makes a run repeatable.

When everything passes here, test in LabVIEW.
