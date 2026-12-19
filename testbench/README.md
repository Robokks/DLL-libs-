# DLL Test Bench

Offline web app that tests **all LabVIEW DLLs from Python**, through the same C interface
LabVIEW uses. Standard Python only: no install, no internet.

| Library | Condition tests | Stress test | Simulator |
|---|---|---|---|
| LVActuator | `LVActuator/tests/test_api.py` | `stress/actuator.py`: 32 actuators, plant, random commands / interlock / health / stuck valves | — (own Python dashboard in `LVActuator/simulator`) |
| LVDrive (ramp) | `LVDrive/tests/test_api.py` | `stress/drive.py`: 64 channels, all ramp modes, NaN set points, sync, fly catch | — |
| LVRigCalc | `LVRigCalc/tests/test_api.py` | `stress/rigcalc.py`: 16 stations, all 15 rig types, SGB, NaN / Inf measurements | ✓ |
| LVRgs (gear shifter) | `LVRgs/tests/test_api.py` | `stress/rgs.py`: robot + random operator, blocking, manual, stop, homing to the default neutral N-D, target range 0 / 1 / 2 | ✓ (2D / 3D, N + Low / High) |
| LVFilter_V2 | `LVFilter_V2/tests/test_api.py` | `stress/filter.py`: 64 IDs, all filter types, bad inputs, reconfiguration | — |

## Simulators (all five, on the real DLL)

Click **Open simulator ↗** on a card (or open `http://localhost:8765/sim/<library>/`).
Every simulator calls the **real DLL loaded by the test bench** (ctypes); the page only
shows values and sends commands. The DLL path and version are shown on each page.

| Simulator | What runs in the test bench | You can |
|---|---|---|
| Actuator (`/sim/actuator/`) | LVActuator, 10 ms loop, 8 actuator types with plant model | command, interlock **number**, permissive, health, plant faults; see probe (location, reason, interlock source) |
| Ramp (`/sim/drive/`) | LVDrive, 10 ms loop, drive model | set point (incl. NaN), enable, quick stop, hold, sync, preset, all ramp settings; live chart |
| Filter (`/sim/filter/`) | LVFilter_V2, 100 Hz, 4 channels | signal generator (sines, noise, step, spike); filter type and settings per channel; live chart |
| RigCalc (`/sim/rigcalc/`) | LVRigCalc (LRC_Configure / Execute per change) | rig type, conditions, shafts, SGB; live run; 31-condition suite |
| Gear shifter (`/sim/rgs/`) | LVRgs, 10 ms loop, 3-axis robot model | home / ack / gears / auto / manual / stop, block synchronizer, torque spike; 2D gate + 3D view, probe, trace |

`make_sim_pages.py` builds the RigCalc and gear shifter pages from their standalone
simulator templates, replacing the in-page calculation by calls to the DLL.

## Run

**Windows:** double-click `run_testbench.bat` (Python 3.8+ from python.org).
**Linux:** `./run_testbench.sh`. Then open <http://localhost:8765>.

Use **64-bit Python** for the x64 DLLs (LabVIEW 64-bit) and **32-bit Python** for the x86 DLLs
(LabVIEW 32-bit): a process can only load DLLs of its own bitness, exactly like LabVIEW.

## Standalone exe (no Python on the test PCs)

On **one** Windows PC with Python, double-click **`build_exe.bat`**. It installs PyInstaller and
builds `testbench\dist\DLLTestBench_x64.exe` (with 64-bit Python) or `DLLTestBench_x86.exe`
(with 32-bit Python). The exe contains the web app, all tests, the stress tests, the
simulators and the DLLs.

Copy the exe to any test PC and double-click it: a console window shows the loaded DLLs and
the browser opens <http://localhost:8765>. Close the console window to stop it.

**Testing newer DLLs with the same exe:** put them in a `bin\windows-x64` (or `windows-x86`)
folder next to the exe, with the release names (`LVActuator_x64.dll`, ...). They are used
instead of the bundled ones; the page shows which file was loaded.

`build_exe.sh` builds the same bundle on Linux (used to check the exe logic).

## Built on GitHub

Workflow `.github/workflows/testbench-windows.yml` (on every push to `main` / `ccr-*` that
changes a library or the test bench, or by hand: Actions → *Windows DLLs and test bench
exe* → Run workflow) builds the five DLLs with MSVC for x64 and x86, runs all condition
tests and a 20 000-cycle stress test per DLL, builds `DLLTestBench_x64.exe` /
`DLLTestBench_x86.exe`, runs every condition test through the exe, and publishes
`LVTestBench_windows_x64.zip` / `_x86.zip` (exe, DLLs, headers) on the prerelease
**testbench-&lt;commit&gt;** (GitHub → Releases) and as a workflow artifact.

## Where the DLLs come from

1. `bin/windows-x64/*_x64.dll`, `bin/windows-x86/*_x86.dll`: prebuilt Windows DLLs
   (cross-compiled, standard Windows system DLLs only, no runtime installer).
2. Otherwise `<library>/target/release/` after `cargo build --release` on this machine.

The page shows the path and version of every library it loaded.

## What "passed" means

- **Condition tests**: defined situations with expected results, run in their own process.
- **Stress test**: random cycles through the real DLL; every cycle checks the safety rules
  (e.g. no actuator output while interlocked or faulted, no NaN outputs, power balance,
  robot velocity within limits). Passed = **0 violations**; complete = **every listed path reached**
  (coverage chips). With too few cycles some rare situations are not reached: the result
shows "passed · coverage incomplete"; run more cycles (100 000 or more). The seed makes
a run repeatable.

When everything passes here, test in LabVIEW.
