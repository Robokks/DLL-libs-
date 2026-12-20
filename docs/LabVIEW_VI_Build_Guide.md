# LabVIEW VI Build Guide: wrapper VIs for the DLL-libs DLLs

**Audience:** a Claude Code session (or a developer) that builds the LabVIEW wrapper VIs
for the five DLLs in this repository.
**Rules:** this guide follows the NI LabVIEW Style Guidelines
(*LabVIEW Development Guidelines*, *LabVIEW Style Checklist*) and the NI rules for the
Call Library Function Node (CLFN). Where this guide and the NI guide differ, this guide
wins for this project.

---

## 0. Read this first (for Claude Code)

1. **Work in branch** `ccr-75be5d0b-f743el` of `Robokks/DLL-libs-`. Do not open a pull request
   unless the user asks.
2. **Source of truth for every function signature:**
   - the C header of each DLL (`LVActuator/lvactuator.h`, `LVDrive/lvdrive.h`,
     `LVFilter_V2/lvfilter_v2.h`, `LVRigCalc/lvrigcalc.h`); and
   - the Rust FFI files (`*/src/ffi.rs` or `src/lib.rs`).

   LVRgs has **no header yet**. Write `LVRgs/lvrgs.h` first (from `LVRgs/src/ffi.rs`
   and `LVRgs/tools/lvrgs_dll.py`) and only then start the VIs.
3. **Source of truth for array and cluster layouts** (field order and DBL offsets): the
   header, plus the Python ctypes wrappers that the tests use:
   - `LVRgs/tools/lvrgs_dll.py`
   - `LVActuator/simulator/lvactuator_dll.py`
   - `testbench/stress/*.py`

   They are tested, so copy offsets from them. Never guess an offset.
4. **Check before you build:** the `LVRigCalc/lvrigcalc.h` comment still says "rig types 1..12".
   The DLL supports 1..15 (`LVRigCalc/SPEC.md`). Fix the comment while you work.
5. **Target:** LabVIEW **2016** (the user's version), Windows x64 and x86, and NI Linux RT
   (`.so` from the `.ipk` packages). Save every VI for LabVIEW 2016.
6. **How to create a VI file:** this container has no LabVIEW. Generate the VIs with the
   pylabview XML round trip that made `LVRigCalc/labview/LRC_GetErrorText.vi`:
   - extract the VI to XML;
   - edit the heap: `extFunc` node, `libPath`, `nodeName`, `funcTD`, LIbd link table;
   - rebuild the VI.

   Read `LVRigCalc/labview/README.md` for that flow. **Build one VI, give it to the user
   to test in LabVIEW 2016, and wait for the result before you generate the rest.**
   `LRC_GetErrorText.vi` is still waiting for that test.
7. **Testing order** (the user's rule):
   1. Python plus the web test bench (`testbench/`).
   2. LabVIEW.

   Stress tests run in the web test bench only. A VI is done only when the user confirms
   that it runs in LabVIEW.

---

## 0A. FIRST DELIVERABLE: LVRgs (build this before any other library)

The user wants **RGS first**. Build the other libraries only when the user confirms that
the RGS VIs work in LabVIEW.

### Build order

Build each step, hand it to the user, and get their OK before the next one.

| # | Item | Done when |
|---|---|---|
| 1 | `LVRgs/lvrgs.h`: C header from `src/ffi.rs`, `src/config.rs` and `src/machine.rs`, written in the style of `lvrigcalc.h` | Compiles as C, and the sizes match: config 293 (DLL 0.2.0; 289 before), inputs 21, outputs 28 DBL |
| 2 | `RGS Get Version.vi` | The user sees v0.1.0 in LabVIEW 2016 (x64 and x86). This proves that the CLFN, the path and the bitness work. |
| 3 | `RGS Error Converter.vi` + `RGS Get Text.vi` (polymorphic) | Texts appear for error, fault, location, interlock and event IDs |
| 4 | Typedefs `RGS Gear Row.ctl`, `RGS Config.ctl`, `RGS Inputs.ctl`, `RGS Outputs.ctl` + `RGS Pack Config.vi`, `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi` | The packed array equals `tools/lvrgs_dll.py` `h_pattern_config()` and the "Machine (actual positions)" preset, element by element |
| 5 | `RGS Init.vi`, `RGS Configure.vi`, `RGS Close.vi` | Configure returns 0 with the machine preset, and 4 with select speed 0 |
| 6 | `RGS Execute.vi` (preallocated clone, no allocation) | A 10 ms loop runs with no buffer allocations in the loop |
| 7 | `RGS Get Trace.vi` (rows × 4), `RGS Get Path.vi` (rows × 5) | They match the trace and path tables of the web simulator |
| 8 | `RGS Host Example.vi`, with a simple robot model in the loop (robot moves towards the commanded position at the commanded velocity, as in `tests/scenarios.rs` `Rig::cycle`) | Home → ack → shift 1 → 7 → R1 with no fault; fault-reset cases as in SPEC section 8 |
| 9 | `RGS Unit Test.vi` | It repeats the 13 cases of `tests/test_api.py` |
| 10 | `RGS RT Example.vi` + `.ipk` note | The user tests it on the cRIO |

### Exported functions (all return I32, 0 = OK)

| Function | Parameters (CLFN types) |
|---|---|
| `RGS_Init()` | none |
| `RGS_Configure(time_ms, config)` | U32 value; DBL array data pointer [293] |
| `RGS_Execute(time_ms, inputs, outputs)` | U32 value; DBL array [21]; DBL array [28] (preallocated) |
| `RGS_GetTrace(buffer, rows, count)` | DBL array [rows×4]; U32 value; U32 pointer |
| `RGS_GetPath(buffer, rows, count)` | DBL array [rows×5]; U32 value; U32 pointer |
| `RGS_GetLocationText / InterlockText / EventText(id, buf, size)` | U32; C string (min 512); U32 = 512 |
| `RGS_GetFaultText / ErrorText(code, buf, size)` | I32; C string (min 512); U32 = 512 |
| `RGS_GetVersion(major, minor, patch)` | 3 × U32 pointer |
| `RGS_Close()` | none |

DLL return codes:
- 4 = invalid config
- 6 = null pointer
- 9 = not initialized
- 10 = internal error

A wrong array length is caught in the wrapper before the CLFN call and gives LabVIEW
error 5008. The DLL never sees it.

### Inputs: 21 DBL (index: field)

```
0 mode (0 Auto, 1 Manual)      1 target gear (1..12, -1 R1, -2 R2, 0 neutral)
2 target range (0 low, 1 high) 3-5 manual set position X,Y,Z mm
6 start (edge)                 7 stop (level)       8 fault reset (edge)
9 home (edge)                  10 operator ack (edge)
11 last range before power down (0/1)
12-14 actual X,Y,Z mm          15-17 tolerance X,Y,Z mm   18-20 torque X,Y,Z
```

Pass levels only. The DLL detects the edges itself.

### Outputs: 28 DBL

```
0 position index (row 1..16, 0 = intermediate)  1 step  2 step count
3-5 commanded X,Y,Z mm   6-8 velocity X,Y,Z mm/s   9-11 torque limit X,Y,Z
12 current gear (-99 unknown)  13 current range (-1 unknown)
14 busy  15 in position  16 done  17 home done  18 homed
19 state (0 not homed,1 homing,2 wait operator,3 engaging Z,4 ready,5 moving,6 fault)
20 fault code  21 retry count  22 total retries
23 phase (0 none,1 disengage,2 select,3 engage,4 homing,5 manual)
24 location ID  25 interlock ID  26 time in location ms  27 last event ID
```

Fault codes:

| Code | Fault |
|---|---|
| 1 | invalid gear |
| 2 | gear disabled |
| 3 | range mismatch |
| 4 | homing required |
| 5 | step timeout |
| 6 | outside limits |
| 7 | disengage failed |
| 8 | select failed |
| 9 | engage failed |
| 10 | torque blocked |

### Configuration: 293 DBL (DLL 0.2.0; offsets 0–288 as in the 289-DBL version 0.1)

**Gear rows (offsets 0–240):**
- **0:** shift axis (0 = X, select = Y; 1 = Y, select = X).
- **1–240:** 16 rows × 15 DBL, in row order 1..12, R1, R2, N-L, N-H. Each row is:
  - `enabled`, `range (0/1)`, `X`, `Y`, `Z`, `curve count (0..4)`;
  - `curve x0,y0..x3,y3` (8 DBL);
  - `engage speed` (0 = common speed).

**Neutral curve and speeds (offsets 241–257):**
- **241:** neutral curve count; **242–249:** neutral curve points (N-L → N-H).
- **250–252:** speed disengage, select, engage.
- **253–255:** max speed X, Y, Z.
- **256:** step timeout (ms); **257:** manual speed.

**Limits and torque (offsets 258–280):**
- **258–260:** limit min X, Y, Z; **261–263:** limit max X, Y, Z.
- **264–278:** torque limit, 5 phases × 3 axes, in phase order disengage, select, engage,
  homing, manual.
- **279:** torque filter (ms); **280:** torque unit (0 = %, 1 = Nm).

**Retry and homing (offsets 281–288):**
- **281:** retry count; **282:** retry delay (ms); **283:** retry speed (%).
- **284:** Manual → Auto (0 = homing, 1 = match).
- **285:** home mode (0 = home XY, 1 = last-range neutral, 2 = default neutral N-D).
- **286:** home X; **287:** home Y; **288:** homing speed.

**Default neutral N-D (offsets 289–292, DLL 0.2.0):**
- **289:** enabled (1 = N-D exists; selected with target gear 0 + target range 2); **290–292:** N-D X, Y, Z
  (any finite position). At N-D the outputs read current gear 0, current range 2; position index / Get Path row 17.

Check these offsets against `src/config.rs` (`RgsConfig`) and `tools/lvrgs_dll.py`
before you use them. If they differ, the code wins: fix this table.

### RGS typedef design (what the LabVIEW user sees)

- **`RGS Gear Row.ctl`:**
  - `Enabled` (Bool), `Range` (enum Low/High), `Position (mm)` (cluster X, Y, Z);
  - `Curve Points` (1D array of cluster X, Y, max 4: the Pack VI pads with zeros and sets
    the count);
  - `Engage Speed (mm/s)`.
- **`RGS Config.ctl`:**
  - `Shift Axis` (enum X/Y);
  - `Gear Table` (fixed 16-element array of Gear Row, with the label list 1..12, R1, R2,
    N-L, N-H shown beside it);
  - `Neutral Curve`;
  - `Speeds (mm/s)`, `Max Speed (mm/s)`;
  - `Step Timeout (ms)`, `Manual Speed`, `Soft Limits`;
  - `Torque Limits` (5×3: a 2D array, or a cluster of 5 phase clusters);
  - `Torque Filter (ms)`, `Torque Unit` (enum);
  - `Retry` (cluster: Count, Delay ms, Speed %);
  - `Manual To Auto` (enum), `Homing` (cluster: Mode enum, Home X, Home Y, Speed).
- **`RGS Inputs.ctl`:** `Mode` (enum), `Target Gear` (enum 1..12, R1, R2, N mapped to
  1..12, -1, -2, 0), and the remaining inputs.
- **`RGS Outputs.ctl`:** `State` and `Phase` as enums (typedef), plus the fields above.
- **Enums:** every enum is a typedef. Its numeric values must equal the DLL values.

**Default config constant:** the "Machine (actual positions)" preset from
`LVRgs/simulator/rgs_template.html`. Copy the numbers from there. Do not re-enter them
from screenshots.

---

## 1. Project layout (NI: one library per component)

Use one LabVIEW library (`.lvlib`) per DLL, so every VI gets a namespace and there are no
cross-link name clashes.

```
<DLL folder>/labview/
  LVRgs.lvlib                    library (namespace "LVRgs")
    Public/                      VIs that users drop on diagrams
      RGS Init.vi
      RGS Configure.vi
      RGS Execute.vi
      RGS Close.vi
      RGS Get Trace.vi
      RGS Get Path.vi
      RGS Get Text.vi            polymorphic: Location / Interlock / Event / Fault / Error
      RGS Get Version.vi
      LVRgs.mnu                  palette
    Private/                     marked Private in the .lvlib
      RGS Library Path.vi        returns the path of the DLL/.so (section 3.2)
      RGS Error Converter.vi     DLL code → LabVIEW error cluster
      RGS Pack Config.vi         typedef cluster → DBL array
      RGS Unpack Outputs.vi      DBL array → typedef cluster
    Controls/                    type definitions (.ctl)
      RGS Config.ctl
      RGS Inputs.ctl
      RGS Outputs.ctl
      RGS Gear Row.ctl
    Examples/
      RGS Host Example.vi
      RGS RT Example.vi
    Tests/
      RGS Unit Test.vi           returns pass/fail plus a report string
```

Use the same tree for each library, with its prefix:

| DLL | Library | VI prefix | Functions |
|---|---|---|---|
| LVActuator | `LVActuator.lvlib` | `LVA` | Init, Configure, ConfigureSensor, Execute, ExecuteSensor, Reset, ResetAll, GetStatus, GetProbe, GetTrace, text functions, SetCycleCount, SetSimulation, GetVersion, Close |
| LVDrive | `LVDrive.lvlib` | `LDR` | RampInit, RampConfigure, RampExecute, RampPreset, GetVersion, RampClose |
| LVFilter_V2 | `LVFilter.lvlib` | `LVF` | AutoFilter |
| LVRigCalc | `LVRigCalc.lvlib` | `LRC` | Init, Configure, Execute, Reset, SetDiffLock, GetErrorText, GetVersion, Close |
| LVRgs | `LVRgs.lvlib` | `RGS` | as in the tree above |

**One wrapper VI per exported function.** No business logic goes in a wrapper: it holds
the CLFN, the parameter checks and the error conversion only.

---

## 2. Naming (NI style)

- **File names:** words with spaces in Title Case, with the library prefix: `RGS Execute.vi`.
  No abbreviations beyond the prefix.
- **Controls and indicators:** plain words, with the unit in brackets: `Time (ms)`,
  `Velocity (mm/s)`, `Torque limit (%)`. Booleans name the TRUE state: `Homed`, `Busy`.
- **Error terminals:** always `error in (no error)` and `error out`.
- **Reference-like inputs:** `Station ID`, `Actuator ID`.
- **Type definitions:** `<Prefix> <Name>.ctl`. Every cluster that crosses a VI boundary is
  a strict or plain typedef. Never use a bare cluster.

---

## 3. Call Library Function Node rules

### 3.1 Settings for every CLFN

| Setting | Value | Why |
|---|---|---|
| Calling convention | **C** | The DLLs export `extern "C"` (cdecl). On x86, *stdcall* would corrupt the stack. |
| Thread | **Run in any thread** (reentrant) | Each DLL keeps its state behind its own mutex and is thread-safe. Never use the UI thread: it ruins RT determinism. |
| Error checking | **Default** | Do not use *Maximum* in a deployed build. Use it for debugging only. |
| Function name | exact export name, e.g. `RGS_Execute` | Case-sensitive. |
| Return type | Numeric **I32**: the DLL error code | Every function returns 0 for OK. |
| Callbacks | none | |

### 3.2 Library path, the same for Windows and RT

Set the library name to **`lvrgs.*`** (and `lvactuator.*`, and so on). LabVIEW swaps `*`
for `dll` on Windows and `so` on Linux RT.

Fill the name in **with the path specified on the diagram** turned off, so that the
application builder and RT deployment include the library.

On RT, the `.ipk` installs the `.so` to `/usr/local/lib`, so the plain name resolves there.

Do not hard-code `C:\...` paths. If a path really must be computed, put it in the private
`<Prefix> Library Path.vi` and nowhere else.

**Bitness:** the 32-bit and 64-bit DLLs have the same file name. Ship the one that matches
the LabVIEW bitness, as the test bench does (`testbench/bin/windows-x64`, `windows-x86`).

### 3.3 Parameter types

| C type | CLFN parameter | Notes |
|---|---|---|
| `uint32_t time_ms` | Numeric U32, Value | Wire **Tick Count (ms)** directly. The DLLs handle roll-over. |
| `int32_t id`, `count` | Numeric I32, Value | |
| `uint8_t` flag | Numeric U8, Value | LabVIEW Boolean → `Boolean To (0,1)` → `To Unsigned Byte`. Do not pass a LabVIEW Boolean as U8. |
| `const double* config` (all-DBL struct) | **Array**, 8-byte Double, 1 dimension, **Array Data Pointer** | Pack the typedef cluster into a DBL array of the **exact** size (section 4). |
| `double* outputs` | Array, DBL, Array Data Pointer | Preallocate with `Initialize Array` to the exact size, and wire the same array to the output terminal. |
| `const uint8_t*` / `const uint16_t*` / `const int8_t*` per-channel arrays | Array of U8 / U16 / I8, Array Data Pointer | Length must equal `count`. |
| `uint32_t* major` | Numeric U32, **Pointer to Value** | |
| `char* buffer, uint32_t size` | String, **C String Pointer**, minimum size **512**; size = constant 512 | Wire an empty string in. |

**The DLL never owns LabVIEW memory.** LabVIEW allocates every output buffer, and the DLL
only fills it. Never use *Handles* or *Pointers to Handles* for these DLLs.

### 3.4 Why the structs are passed as DBL arrays

LabVIEW clusters that hold arrays store handles, not inline data. The C structs hold fixed
arrays: the gear rows in RGS, and the 12 gear ratios in LRC. So a cluster with
*Adapt to Type* does **not** match the C layout.

That is why every struct in this project is "all DBL, `#[repr(C)]`": it is passed as a flat
DBL array. The sizes are:

| Struct | DBL count | Source |
|---|---|---|
| RGS config | 293 | `LVRgs/src/config.rs`, `tools/lvrgs_dll.py` |
| RGS inputs | 21 | `LVRgs/src/machine.rs` (`RgsInputs`) |
| RGS outputs | 28 | `RgsOutputs` |
| LRC station config | 272 | `lvrigcalc.h` |
| LRC result | 36 | `lvrigcalc.h` |
| LVA / LDR configs | see headers | |

**Check the length in the wrapper before the CLFN call.** If `Array Size ≠ expected`, return
error 5008 (section 5) and do not call the DLL.

---

## 4. Typedef ↔ DBL array (Pack / Unpack VIs)

- Users see **typedef clusters** with named, unit-labelled fields. A typedef can be
  hierarchical, e.g. `RGS Config.ctl` holds `Gear Rows` (an array of `RGS Gear Row.ctl`)
  and `Speeds (mm/s)`.
- The private `<Prefix> Pack <Name>.vi` builds the flat DBL array in the **exact header
  order**:
  - Booleans become 0/1; enums become their numeric value.
  - Fixed-size arrays are padded or truncated to their C size (e.g. curve points to 4,
    gear ratios to 12).
- `<Prefix> Unpack <Name>.vi` does the reverse for outputs.
- Put the C offset of each element in its label description ("offset 17").
- Test every Pack VI against the Python wrapper: build the same configuration in both and
  compare the arrays element by element. Put this check in `Tests/`.
- No Pack or Unpack runs inside a time-critical loop if it can be avoided. Pack the
  configuration once, at configure time. For `Execute`, keep the input and output DBL
  arrays in shift registers and use `Replace Array Subset`, so nothing is allocated per
  cycle (the DLLs allocate nothing either).

---

## 5. Error handling (NI style)

- Every wrapper VI has `error in (no error)` and `error out`, on the bottom-left and
  bottom-right terminals of the connector pane.
- The whole body sits inside a **Case structure on `error in`**. On error, skip the DLL
  call and pass the error through. Exception: `Close` VIs run even on an error and merge
  the errors.
- The DLL return code goes through `<Prefix> Error Converter.vi`:
  - 0 means no error.
  - Otherwise the status is TRUE, with code **5000 + DLL code** (range 5000–5999,
    reserved for this project).
  - The source is `"<VI name>: <text from <Prefix>_GetErrorText>"`.
- Store the codes in an **error code file** `DLLLibs-errors.txt` (in `<LabVIEW>\user.lib\errors`),
  so that Explain Error works.
- **Faults and interlocks are not LabVIEW errors.** RGS fault codes, interlock IDs and
  actuator interlocks are process states. Return them as numeric outputs (and as text via
  the `Get Text` VIs), never through `error out`. Only a failed DLL call is a LabVIEW error.

---

## 6. Connector pane, icon and documentation

- **Connector pane 4-2-2-4.** Inputs go on the left, outputs on the right:
  - **ID** (or `Time (ms)`) on the top-left;
  - the main input cluster on the left-middle;
  - the main output on the right-middle;
  - error in and error out on the bottom corners.

  Mark terminals as **Required** (ID, config, inputs), **Recommended** or **Optional**.
- **Icon:** a library banner across the top in the library colour (RGS blue, LRC green,
  LVA orange, LDR purple, LVF grey) with the prefix text, and the function word below in
  small fonts (`Init`, `Exec`, `Cfg`, `Close`). Use the icon template from the library.
  No text-only default icons.
- **Documentation:**
  - Every VI has a **VI Description** (*File › VI Properties › Documentation*) with:
    purpose, DLL function name, inputs and outputs with units, error codes, and whether
    it is safe in a time-critical loop.
  - Every control has a **Description** and a tip strip.
- **Front panel:**
  - Controls are on the left and indicators on the right, aligned and without overlap.
  - Use default system colours and the system font.
  - Default values are sensible (e.g. tolerance 0.2 mm).
  - The panel fits a 1280×800 screen.

---

## 7. Block diagram style (NI Style Checklist)

- Data flows **left to right**; error wires run along the bottom; there are no wires
  behind structures and no hidden objects.
- The diagram fits **one screen**. If it does not, make a subVI.
- There are no wire bends that you can remove, and no crossing wires where you can avoid
  them. Label the long wires.
- **Free labels** explain the non-obvious parts (e.g. "array size must be 293: C layout").
- **Execution order comes from data flow only.** Do not use sequence structures (and never
  stacked sequences); use the error wire.
- There are no local or global variables in the wrappers.
- Constants that need a name (sizes, buffer length 512) are **typedef enums or labelled
  constants**, not bare numbers.
- Run **VI Analyzer** with the NI default tests before delivery and fix every
  high-priority result.

---

## 8. Execution, RT and performance

- **Wrapper VI properties:**
  - **Reentrant: Preallocated clone** for `Execute`; non-reentrant for `Init`, `Configure`
    and `Close`.
  - Debugging is disabled in the deployed build.
  - Priority: normal. The caller's timed loop sets the priority.
- **Calling order:** `Init` → `Configure` → loop{`Execute`} → `Close`. `Close` must run
  on every exit path, so wire it after the loop with the merged error.
- **RT time-critical loop** (Timed Loop or a 1 ms loop):
  - no Pack or Unpack, no string functions, no `Get Text`, no Build Array;
  - only `Execute`, with preallocated arrays in shift registers.
  - Send the diagnostics (trace, path, texts) to a normal-priority loop through an RT FIFO.
- **Time input:** `Tick Count (ms)` on the host; on RT, the `ms` timer of the Timed Loop
  (`Iteration timing → Global start/elapsed`) or `Tick Count`. Pass U32 without
  conversion. Do not compute differences in LabVIEW: the DLL handles them.
- **RT deployment:**
  - install the `.ipk` (`*/packaging/build_ipk.py`) with `opkg install` on the target, or
    through NI MAX;
  - core2-64 for cRIO-904x/905x and PXI;
  - cortexa9-vfpv3 for the older ARM cRIO/sbRIO.

---

## 9. Per-library notes

**LVRgs**
- `RGS Execute.vi` inputs: `Time (ms)`, `RGS Inputs` (typedef, 21 DBL). Outputs:
  `RGS Outputs` (28 DBL), error.
- Probe outputs: location ID, interlock ID, time in location (ms), last event.
- The inputs typedef needs **Actual X/Y/Z** and **Torque X/Y/Z** from the servo drives
  every cycle. Start, Home, Operator ack and Fault reset are **edges**, so the wrapper
  passes the level and the DLL detects the edge. Do not add edge detection in LabVIEW.
- Fault-reset behaviour (`SPEC.md` section 8):
  - shifter still on the path: Ready, and the next shift goes via neutral;
  - shifter moved: homing is required.
  - Events 82 and 83 show which case happened.
- `RGS Get Path.vi` and `RGS Get Trace.vi` are for the HMI loop only.

**LVRigCalc**
- `LRC Execute.vi` takes per-shaft arrays of `count × 8` DBL (shaft slots 0–7, see
  `LRC_SHAFT_*`) and returns one 36-DBL result per station.
- The diff lock goes through `LRC Set Diff Lock.vi`. Only rigs 12 and 15 use it (AGB
  split: 50/50 when locked, rear share setting when unlocked).
- There is also a Formula Node version: `LVRigCalc/formula_node/`. Use it where a DLL is
  not wanted. It must give the same results as the DLL (the `check/` folder proves this
  for 20,000 cases).

**LVActuator**
- `Execute` works on channel arrays of length `count`.
- **Interlock is a U16 interlock number per channel (0 = OK)**, not a Boolean.
- `LVA Get Probe.vi` returns location, interlock, time in location and interlock source
  for each channel.

**LVDrive**
- `Execute` works on ramp arrays.
- `counts` is I16, clamped to ±max count.
- Quick stop, hold and sync are U8 arrays.

**LVFilter_V2**
- There is a single function, `LVF_AutoFilter`. Its return type is void in the Rust
  source, so set the CLFN return type to **void** and check the header first.
- `config` is a DBL array with its length in `cn`.
- The output array must be preallocated with length `on`.

---

## 10. Examples (required for each library)

- **`<Prefix> Host Example.vi`:**
  - a while loop at 10 ms with a stop button;
  - Init/Configure before the loop, Execute inside, Close after it;
  - a front panel with the main outputs and the probe;
  - texts are read through `Get Text` when an ID changes.
- **`<Prefix> RT Example.vi`:** a Timed Loop for Execute, plus a normal loop for the HMI
  and diagnostics, linked by an RT FIFO.
- Each example uses the same default configuration as the web simulator preset (for RGS:
  "Machine (actual positions)"), so that the results can be compared side by side with the
  test bench.

---

## 11. Test and acceptance checklist (per VI)

1. It opens in LabVIEW 2016 with no broken arrow and no missing-library dialog
   (both x86 and x64).
2. The CLFN settings match section 3, and VI Analyzer shows no high-priority issue.
3. The Pack VI output equals the Python wrapper output element by element.
4. The unit-test VI reproduces the matching Python test, with the same inputs and outputs
   within 1e-9:
   - `LVRgs/tests/test_api.py`
   - the condition tests in `testbench/`
5. Error path: a wrong array size gives error 5008 with a clear source; `error in` = TRUE
   skips the call.
6. The example runs for 10 minutes on the host with no memory growth (Task Manager / Profile
   › Show Buffer Allocations: none inside the loop).
7. On RT: deploy, run the RT example, and check the loop timing (no late iterations at 1 ms).
8. The user confirms the result. Then commit, with the VI and its test in the same commit.

---

## 12. Delivery

- Commit the VIs under `<DLL folder>/labview/`, saved for **LabVIEW 2016**.
- Add a VI Package (`.vip`) or a zip with `user.lib` layout later, only when the user asks.
- Update `<DLL folder>/labview/README.md`:
  - the VI list;
  - the CLFN settings table;
  - how to install the DLL (Windows: next to the VI or in the system path; RT: `.ipk`).
- Commit messages describe what changed and why.
- Do not put model names in commits or files.
