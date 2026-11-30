# LVRgs LabVIEW wrapper VIs

LabVIEW wrapper library for the robotic gear shifter DLL (`lvrgs.dll`).
Specification: `docs/LabVIEW_VI_Build_Guide.md` (section 0A). C header: `../lvrgs.h`.

**Saved in LabVIEW 2026 (64-bit).** A port to LabVIEW 2016 follows later.
Target: Windows. NI Linux RT comes later.

## Status

| Step | Item | State |
|---|---|---|
| 1 | `../lvrgs.h` | done: compiles as C11/C++ (x64, x86), 289 / 21 / 28 DBL |
| 2 | `RGS Get Version.vi` | done: reads 0.1.0 from the DLL in LabVIEW 2026 x64 |
| 3 | `RGS Error Converter.vi`, Get Text VIs + polymorphic `RGS Get Text.vi` | done: texts read from the DLL; tested by the user in LabVIEW 2026 |
| 4 | typedefs + `RGS Pack Config.vi`, `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi`, `RGS Default Config.vi` | done: Pack Config equals the machine preset and `h_pattern_config()` in all 289 elements; IO test passes |
| 5 | `RGS Init.vi`, `RGS Configure.vi`, `RGS Close.vi` | done: test against the DLL passes (5009 before Init, 0 with the default config, 5004 with select speed 0, Close runs on an incoming error) |
| 6 | `RGS Execute Arrays.vi`, `RGS Execute.vi` | built: test against the DLL passes (5009 before Init, 5008 for 20/27 elements with no DLL call, Not Homed / gear -99 at start, 97 cycles equal to Python within 1e-9); waiting for the user test |
| 7 | `RGS Get Trace.vi`, `RGS Get Path.vi` | built: test against the DLL passes (5009 before Init, path in the middle of the gear-1 shift (3 rows) and full trace (11 rows) equal to Python with max difference 0, Count 0 when idle, Max Rows 3 returns the 3 oldest events); waiting for the user test |
| 8-9 | Host Example, Unit Test | not started |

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
| Public | `RGS Configure.vi` | `RGS_Configure` | packs RGS Config to 289 DBL (5008 if not 289), invalid config gives 5004; homing needed afterwards |
| Public | `RGS Close.vi` | `RGS_Close` | runs even on an incoming error; merges errors |
| Public | `RGS Execute Arrays.vi` | `RGS_Execute` | time-critical core: 21 / 28 DBL, the caller's 28-DBL buffer is written in place (5008 if a size is wrong, no DLL call); preallocated clone |
| Public | `RGS Execute.vi` | `RGS_Execute` | typed version (RGS Inputs / RGS Outputs) for host and HMI loops; packs and unpacks each cycle; preallocated clone with its own buffer |
| Public | `RGS Get Trace.vi` | `RGS_GetTrace` | event trace, oldest first: Count x 4 DBL (Time (ms), Location ID, Event ID, Value); Max Rows default 256 = the DLL ring buffer; a smaller Max Rows returns the OLDEST events; HMI loop only (allocates) |
| Public | `RGS Get Path.vi` | `RGS_GetPath` | planned path of the running motion: Count x 5 DBL (X, Y, Z mm, Phase 0 start / 1 disengage / 2 select / 3 engage / 4 homing / 5 manual, Table Row 1..16 or 0); row 0 = start point; Count 0 when idle; Max Rows default 19 = start + 18 steps (MAX_STEPS); HMI loop only |
| Public | `RGS Default Config.vi` | - | the "Machine (actual positions)" preset of the web simulator |
| Private | `RGS Pack Config.vi`, `RGS Pack Gear Row.vi` | - | `RGS Config.ctl` to 289 DBL (lvrgs.h order) |
| Private | `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi` | - | 21 / 28 DBL; wrong length gives error 5008 |
| Tests | `RGS Pack Config Test.vi`, `RGS Pack IO Test.vi` | - | compare with `Tests/reference_configs.json` and fixed arrays |
| Tests | `RGS Execute Test.vi`, `RGS Execute Replay.vi` | - | replays `Tests/execute_reference.json` (made by `Tests/make_execute_reference.py` with `tools/lvrgs_dll.py`) and compares all 28 outputs per cycle |
| Tests | `RGS Trace Path Test.vi`, `RGS Trace Path Replay.vi`, `RGS Test Max Difference.vi` | - | replays `Tests/trace_path_reference.json` (made by `Tests/make_trace_path_reference.py`) and compares Get Path at the mid-shift cycle and Get Trace at the end element by element; idle path and Max Rows 3 cases |
| Controls | `RGS Config.ctl`, `RGS Gear Row.ctl`, `RGS Inputs.ctl`, `RGS Outputs.ctl` and 9 enums | - | every element's description gives its C offset |

The Get Text VIs are for the HMI loop only (string work), not for time-critical loops.
Enum values equal the DLL values, except `RGS Target Gear` (items 1..12, R1, R2, N): Pack maps it to the IDs 1..12, -1, -2, 0.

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
