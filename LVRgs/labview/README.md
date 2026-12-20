# LVRgs LabVIEW wrapper VIs

LabVIEW wrapper library for the robotic gear shifter DLL (`lvrgs.dll`).
Specification: `docs/LabVIEW_VI_Build_Guide.md` (section 0A). C header: `../lvrgs.h`.

**Saved in LabVIEW 2026 (64-bit).** A port to LabVIEW 2016 follows later.
Target: Windows. NI Linux RT comes later.

## Status

| Step | Item | State |
|---|---|---|
| 1 | `../lvrgs.h` | done: compiles as C11/C++ (x64, x86), 293 / 21 / 28 DBL (DLL 0.2.0: 289 + default neutral N-D) |
| 2 | `RGS Get Version.vi` | done: reads 0.1.0 from the DLL in LabVIEW 2026 x64 |
| 3 | `RGS Error Converter.vi`, Get Text VIs + polymorphic `RGS Get Text.vi` | done: texts read from the DLL; tested by the user in LabVIEW 2026 |
| 4 | typedefs + `RGS Pack Config.vi`, `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi`, `RGS Default Config.vi` | done: Pack Config equals the machine preset and `h_pattern_config()` in all 289 elements; IO test passes |
| 5 | `RGS Init.vi`, `RGS Configure.vi`, `RGS Close.vi` | done: test against the DLL passes (5009 before Init, 0 with the default config, 5004 with select speed 0, Close runs on an incoming error) |
| 6 | `RGS Execute Arrays.vi`, `RGS Execute.vi` | built: test against the DLL passes (5009 before Init, 5008 for 20/27 elements with no DLL call, Not Homed / gear -99 at start, 97 cycles equal to Python within 1e-9); waiting for the user test |
| 7 | `RGS Get Trace.vi`, `RGS Get Path.vi` | built: test against the DLL passes (5009 before Init, path in the middle of the gear-1 shift (3 rows) and full trace (11 rows) equal to Python with max difference 0, Count 0 when idle, Max Rows 3 returns the 3 oldest events); waiting for the user test |
| 8 | `Examples/RGS Host Example.vi` + 9 `RGS Example ...` subVIs | built: Internal Model run (Home, Ack, gear 1, gear 7 High: Ready, no fault, loop 9-10 ms, 0 late) and DataSocket run with the Python simulator and web console (home+ack 2.4 s, shifts 1 / 7 / R1 in 1.9 / 3.7 / 6.4 s, no fault, status 99-100/s); waiting for the user test |
| 9 | `Tests/RGS Unit Test.vi` + `Tests/Unit Cases/` (13 case VIs, 5 helpers) | built: 13/13 cases of `tests/test_api.py` pass against the DLL through the public VIs; cases 02-12 run closed loop (operator inputs from `unit_test_reference.json`, robot model in LabVIEW) and equal the Python run with max difference 0 over outputs, inputs, robot positions and trace; test_errors' NULL-pointer step (DLL 6) is replaced by a wrong array length (5008); negative controls fail as expected; waiting for the user test |

## Library `LVRgs.lvlib`

| Folder | VI | DLL function | Notes |
|---|---|---|---|
| Public | `RGS Get Version.vi` | `RGS_GetVersion` | works without RGS Init; proves the DLL loads with the right bitness |
| Public | `RGS Get Text.vi` | (polymorphic) | instances Location, Interlock, Event, Fault, Error |
| Public | `RGS Get Location Text.vi` | `RGS_GetLocationText` | ID from output Location ID (SPEC.md 11.1) |
| Public | `RGS Get Interlock Text.vi` | `RGS_GetInterlockText` | ID from output Interlock ID (SPEC.md 11.2) |
| Public | `RGS Get Event Text.vi` | `RGS_GetEventText` | ID from output Last Event ID (SPEC.md 11.3) |
| Public | `RGS Get Fault Text.vi` | `RGS_GetFaultText` | code from output Fault Code (SPEC.md 8) |
| Public | `RGS Get Error Text.vi` | `RGS_GetErrorText` | any RGS return code |
| Private | `RGS Error Converter.vi` | `RGS_GetErrorText` | DLL code to LabVIEW error 5000 + code; source "<calling VI>: <DLL text>" |

| Public | `RGS Init.vi` | `RGS_Init` | creates the block; calling again clears everything |
| Public | `RGS Configure.vi` | `RGS_Configure` | packs RGS Config to 293 DBL (5008 if not 293), invalid config gives 5004 (e.g. home mode Default Neutral with N-D disabled); homing needed afterwards |
| Public | `RGS Close.vi` | `RGS_Close` | runs even on an incoming error; merges errors |
| Public | `RGS Execute Arrays.vi` | `RGS_Execute` | time-critical core: 21 / 28 DBL, the caller's 28-DBL buffer is written in place (5008 if a size is wrong, no DLL call); preallocated clone |
| Public | `RGS Execute.vi` | `RGS_Execute` | typed version (RGS Inputs / RGS Outputs) for host and HMI loops; packs and unpacks each cycle; preallocated clone with its own buffer |
| Public | `RGS Get Trace.vi` | `RGS_GetTrace` | event trace, oldest first: Count x 4 DBL (Time (ms), Location ID, Event ID, Value); Max Rows default 256 = the DLL ring buffer; a smaller Max Rows returns the OLDEST events; HMI loop only (allocates) |
| Public | `RGS Get Path.vi` | `RGS_GetPath` | planned path of the running motion: Count x 5 DBL (X, Y, Z mm, Phase 0 start / 1 disengage / 2 select / 3 engage / 4 homing / 5 manual, Table Row 1..16, 17 = default neutral N-D, or 0); row 0 = start point; Count 0 when idle; Max Rows default 19 = start + 18 steps (MAX_STEPS); HMI loop only |
| Public | `RGS Default Config.vi` | - | the "Machine (actual positions)" preset of the web simulator, with the default neutral N-D enabled at X 67.5 Y 140 Z 85 and home mode Default Neutral (= `machine_nd` in `Tests/reference_configs.json`); the preset is the default value of its front-panel control |
| Private | `RGS Pack Config.vi`, `RGS Pack Gear Row.vi` | - | `RGS Config.ctl` to 293 DBL (lvrgs.h order; 289..292 = Default Neutral Enabled, X, Y, Z) |
| Private | `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi` | - | 21 / 28 DBL; wrong length gives error 5008 |
| Tests | `RGS Pack Config Test.vi`, `RGS Pack IO Test.vi` | - | compare with `Tests/reference_configs.json` (`machine_nd` = RGS Default Config.vi, `h_pattern`; 293 DBL) and fixed arrays |
| Tests | `RGS Test Machine Config.vi` | - | RGS Default Config.vi with N-D disabled and home mode Last-Range Neutral = `machine` of `reference_configs.json`; used by the Execute and Trace Path tests so their references stay as they were |
| Tests | `RGS Default Neutral Test.vi` | - | default neutral N-D (DLL 0.2.0): Init, Configure (RGS Default Config.vi), then RGS Execute Replay.vi over the five `Tests/default_neutral_reference_<n>.json` segments made by `Tests/make_default_neutral_reference.py` (home + ack ends at N-D: gear 0 / range 2; N + Low = N-L; gear 1; N alone = N-D; gear 7 via N-H); every cycle equal to Python (max difference 0) and gear / range checked after each segment |
| Tests | `RGS Execute Test.vi`, `RGS Execute Replay.vi` | - | replays `Tests/execute_reference.json` (made by `Tests/make_execute_reference.py` with `tools/lvrgs_dll.py`) and compares all 28 outputs per cycle |
| Tests | `RGS Trace Path Test.vi`, `RGS Trace Path Replay.vi`, `RGS Test Max Difference.vi` | - | replays `Tests/trace_path_reference.json` (made by `Tests/make_trace_path_reference.py`) and compares Get Path at the mid-shift cycle and Get Trace at the end element by element; idle path and Max Rows 3 cases |
| Tests | `RGS Unit Test.vi` | - | step 9: runs the 13 cases of `tests/test_api.py` in order (one subVI each, `Tests/Unit Cases/RGS Unit Case NN ....vi`); Passed, Report (one line per case: `NN test_name: PASS/FAIL detail`), Cases Passed / Cases Total; each case does its own Init / Close and reports and clears its own error |
| Tests | `RGS Unit Replay.vi`, `RGS Unit Robot Step.vi`, `RGS Unit H-Pattern Config.vi` | - | replay of one case of `Tests/unit_test_reference.json` (made by `Tests/make_unit_test_reference.py`, which RUNS the test methods of `tests/test_api.py` with recording hooks): h_pattern_config, RGS Execute Arrays per cycle with the recorded operator inputs, robot feedback from `RGS Unit Robot Step.vi` (bit-exact copy of `tools/lvrgs_dll.py` Robot.step incl. blocked engage; `RGS Example Robot Model.vi` rounds differently and has no blocking), RGS Get Trace, RGS Close; max difference to Python over outputs, inputs, robot positions and trace |
| Tests | `RGS Unit Check Values.vi`, `RGS Unit Report Line.vi` | - | the assertions of a test as a table (`Name;Assertion;out/robot;Index;=/>=;Expected;Tolerance`, expected values copied from `tests/test_api.py`) checked at the cycle of each Python assertion; the case's report line |
| Examples | `RGS Host Example.vi` | - | top-level host loop (step 8): Init, Configure, 10 ms loop with RGS Execute Arrays, Close on every exit path; servo by the internal robot model or by the Python simulator over DataSocket |
| Examples | `RGS Example Robot Model.vi` | - | robot model: each axis moves toward the command at the commanded velocity, torque 10 (as `tools/lvrgs_dll.py` Robot); state = 7-DBL feedback array |
| Examples | `RGS Example Panel HMI.vi` | - | panel controls to the 12-DBL HMI array (RgsInputs 0-11, rgs/hmi layout); buttons as levels |
| Examples | `RGS Example Build Inputs.vi` | - | HMI and feedback into the 21-DBL inputs with Replace Array Subset; First Feedback Received |
| Examples | `RGS Example Loop Timing.vi` | - | loop period, late iterations (> 15 ms), dt for the model |
| Examples | `RGS Example Command.vi` | - | rgs/command = RgsOutputs 3-11 + 23 (10 DBL) |
| Examples | `RGS Example Display.vi` | - | HMI update every 10th cycle: Status Texts, Trail, Get Path while busy, XYZ Plot; returns the path (Path, Count x 5) for the path table and rgs/path |
| Examples | `RGS Example Path Table.vi` | - | PLANNED PATH table as in the web test bench: header + one row per path row (#, Phase, Position, X/Y/Z mm, 1 decimal; row 0 = start, phases 1..5 Disengage/Select/Engage/Homing/Manual, positions 1..12, R1, R2, N-L, N-H, N-D (row 17), `–` for 0), Steps Text (`3 STEPS`, `(last)` while kept, `NO PATH`), Highlight Row (Step + 1, -1 if none); keeps the last non-empty path in an uninitialized shift register (not reentrant) until a new path arrives |
| Examples | `RGS Example Axes Table.vi` | - | AXES table, rows X/Y/Z: Commanded (outputs 3-5, %.2f), Actual (inputs 12-14, %.2f), Velocity (outputs 6-8, %.1f), Torque (inputs 18-20, %.0f), Torque Limit (outputs 9-11, %.0f) |
| Examples | `RGS Example Status Texts.vi` | - | Unpack Outputs; fault/interlock/location/event texts via RGS Get Text only when the ID changes; gear as text (gear 0: N-L, N-H or "N (default)" by Current Range) |
| Examples | `RGS Example Range Buttons.vi` | - | front-panel Low / High toggle buttons: N + Low = N-L (range 0), N + High = N-H (1), N alone = N-D (2); exclusive; N after a gear releases both; a gear sends its table range and greys the buttons; writes HMI element 2 |
| Examples | `RGS Example Add Default Neutral.vi` | - | appends the default neutral N-D of RGS Config as row 16 of the gear points (NaN when disabled) |
| Examples | `RGS Example Trail.vi`, `RGS Example XYZ Plot.vi` | - | fixed-size circular trail (200 x 3, NaN = empty); X-Y and Y-Z graphs with gear table, planned path, trail, commanded, actual and the default neutral N-D (plot 5, from row 16 of the gear points) |
| Controls | `RGS Config.ctl`, `RGS Gear Row.ctl`, `RGS Inputs.ctl`, `RGS Outputs.ctl` and 9 enums | - | every element's description gives its C offset |

The Get Text VIs are for the HMI loop only (string work), not for time-critical loops.
Enum values equal the DLL values, except `RGS Target Gear` (items 1..12, R1, R2, N): Pack maps it to the IDs 1..12, -1, -2, 0. `RGS Target Range.ctl` (Low, High, Default) is the target range of RGS Inputs; `RGS Range.ctl` (Low, High) stays for the gear rows and Last Range Before Power Down; `RGS Home Mode.ctl` has Default Neutral = 2.

## Host example (`Examples/RGS Host Example.vi`)

Put a copy of `lvrgs.dll` (x64) in `Examples/` too (gitignored).

* **Internal Model** (no Python): set Servo Source = Internal Model and Run. Home, then Operator Ack,
  then Target Gear and Start. Homing ends at the default neutral N-D (Status Texts "N (default)"). With N, the toggle buttons
  Low / High beside Target Gear choose N-L / N-H; neither = N-D. With a gear the buttons show its table range (greyed) and
  that range is sent. Gear 7 and 8 are High range in the Machine preset.
* **DataSocket (Python servo sim)**: start `cwdss.exe`, then the simulator and web console
  (`LVRgs/servo_sim`: `.venv\Scripts\python rgs_servo_sim.py --web 8780`, http://localhost:8780), then
  run the VI with Servo Source = DataSocket (Python servo sim). HMI Source = Web (rgs/hmi) lets the web
  console operate the RGS; Front Panel uses this panel. The web badge shows the host alive at ~100/s.
* Panel tables (updated with the HMI part, every 10th cycle): **Planned Path** (RGS Example Path Table.vi; the
  last path stays after the move until a new one arrives; the row of the current step gets a light-blue cell
  background through a Planned Path property node (Active Cell + Cell Background Color), written only when the
  step changes) with **Steps**, and **Axes** (RGS Example Axes Table.vi: commanded position, velocity and torque
  limit from the outputs; actual position and torque as fed into RGS Execute, i.e. from the robot model or
  rgs/feedback).
* DataSocket mode also writes **`<URL prefix>path`** (dstp://localhost/rgs/path, opened in mode Write like
  rgs/command, closed after the loop) every 10th cycle: 1-D DBL `[count, x0, y0, z0, phase0, row0, x1, ...]`
  (1 + 5 x count DBL) from RGS Get Path while Busy, `[0]` when idle. The web console keeps the last path.
* Loop: While Loop + Wait Until Next ms Multiple (10 ms); the timer value is the RGS Execute time.
  Inputs (21 DBL) and outputs (28 DBL) stay in shift registers; Execute is skipped until the first
  feedback. Readers open in mode Read, writers in mode Write (a later Python writer is not refused).
* Buttons are levels (Switch Until Released); the DLL detects the edges. Stop is Latch When Released.
* Stop or any error ends the loop; the five DataSocket connections are closed, their errors merged with the
  loop error, and RGS Close runs on every exit path.

## Call Library Function node settings (every node)

| Setting | Value |
|---|---|
| Library name | `lvrgs.*` (path not specified on the diagram) |
| Calling convention | C |
| Thread | Run in any thread |
| Return type | Numeric I32 (DLL error code, 0 = OK) |
| Text buffers | String, C String Pointer, minimum size 512; size = 512 |
| Version numbers | Numeric U32, Pointer to Value |
| Trace / path buffer | Array, 8-byte Double, 1 dimension, Array Data Pointer (Max Rows x 4 / x 5, made with Initialize Array); rows = U32 value; count = U32, Pointer to Value |

## Installing the DLL (Windows)

Rename the release DLL that matches the LabVIEW bitness, `LVRgs_x64.dll` or `LVRgs_x86.dll`,
to **`lvrgs.dll`**. LabVIEW finds it when it sits **next to the VI that contains the node, or next
to the top-level VI**. A DLL in a parent folder alone is not found. For testing in the editor,
put a copy in `Public\`, `Public\Get Text\` and `Private\`. The DLL is gitignored and never committed.
Use a DLL built from commit 41d8190 or later: older DLLs return "Unknown event" for events 82/83.
The 293-DBL configuration (default neutral N-D) needs DLL 0.2.0 or later (`LVRgs/target/release/lvrgs.dll`, commit 30a1dc1 and a329fc1); RGS Get Version.vi reads 0.2.0.

## Errors

- A failed DLL call returns a LabVIEW error **5000 + DLL code**: 5004 invalid config, 5006 null
  pointer, 5009 not initialized, 5010 internal.
- An incoming error skips the DLL call and passes through unchanged.
- RGS faults and interlocks are **outputs**, never LabVIEW errors.

## How the VIs are made

The LabVIEW scripting tools used here cannot create a Call Library Function node from text. Each
wrapper is therefore generated with a typed placeholder subVI (`Private\CLFN Stubs\`, one per DLL
function, with the exact C prototype in its description). `tools\CLFN Injector\` then replaces each
placeholder with a configured node through VI Scripting and keeps every wire (see its README).
The placeholders and the injector are development tools and are not part of the library.
`build-contract.json` holds the connector panes (pattern 4-2-2-4) that the VIs were checked against.
