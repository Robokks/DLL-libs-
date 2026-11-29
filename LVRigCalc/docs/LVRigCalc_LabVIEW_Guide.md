# LVRigCalc LabVIEW Integration Guide

How to call the LVRigCalc DLL from LabVIEW on Windows and NI Linux RT: which files to use,
how to set up each Call Library Function Node, how to build the configuration, and how to
read the results. Behaviour and formulas are in `SPEC.md`; this guide covers the integration.

## 1. Overview

LVRigCalc calculates power, losses, efficiency, gear ratios, gear detection and torque /
power split for up to **16 test stations**, with **one DLL call per loop**. Each station is
one rig (rig type 1–15) with up to 8 shafts.

<!-- visual:dataflow -->

Things to know before you start:

- **Everything is DBL.** Configuration and results are plain DBL arrays (or clusters of
  DBL only). Whole numbers and flags are DBL too (1 = yes, 0 = no). There is no padding,
  so the same layout works on Windows 32 / 64-bit and NI Linux RT.
- **The DLL keeps the state.** Configuration and the averaging buffers live inside the DLL.
  LabVIEW only passes arrays.
- **No allocation in the loop.** `LRC_Execute` uses memory reserved by `LRC_Init`, so it
  is safe for a timed loop on RT.
- **Every function returns an error code** (I32, 0 = OK). See section 10.

## 2. Platforms and files

| LabVIEW target | File | Notes |
|---|---|---|
| Windows, LabVIEW 64-bit | `LVRigCalc_x64.dll` | No runtime installer needed |
| Windows, LabVIEW 32-bit | `LVRigCalc_x86.dll` | |
| Linux x64 and **NI Linux RT x64** (cRIO-903x/904x/905x, PXI, IC) | `libLVRigCalc_linux_x64.so` | glibc 2.17 or newer |
| **NI Linux RT ARM** (cRIO-906x, sbRIO, myRIO) | `libLVRigCalc_nilrt_armv7.so` | ARMv7 soft-float |

The files come from the GitHub release (one zip per platform), together with `lvrigcalc.h`,
`SPEC.md` and this guide.

**Library path in LabVIEW.** The file names differ per platform, so choose one of two ways:

- **Simple (recommended):** on each target, rename the file to `lvrigcalc.dll` (Windows) or
  `liblvrigcalc.so` (Linux), and enter `lvrigcalc.*` as the library name in every Call
  Library Function Node. LabVIEW replaces `*` with the platform's extension.
- **Path on the diagram:** keep the release names, tick **Specify path on diagram** in each
  node, and wire the path from one small VI (`LRC_LibraryPath.vi`) that picks the name with
  a **Conditional Disable Structure** on `TARGET_TYPE` / `TARGET_BITNESS`.

On Windows put the DLL next to the VIs (or the built EXE).

**NI Linux RT** controllers get the library from an installable `.ipk` package, from the
RT build specification, or by copying it: see section 12.

## 3. Call sequence

```
LRC_Init(count)                          once, count = number of stations (1..16)
LRC_Configure(id, config)                once per station (id 0..count-1)
LRC_SetDiffLock(id, locked)              rig 12 / 15 only, whenever the diff lock changes
┌─ loop ─────────────────────────────────────────────────────────────┐
│ read speeds and torques (DAQmx, Scan Engine, drive telegrams)       │
│ LRC_Execute(count, inputs..., outputs..., results)                  │
│ show / log results                                                  │
└─────────────────────────────────────────────────────────────────────┘
LRC_Close()                              once, when the application stops
```

Rules:

- Call `LRC_Execute` from **one loop only**. The functions are thread-safe (an internal lock),
  but averaging assumes one call per cycle.
- `LRC_Configure` can be called at any time, for example when the operator selects another
  rig. It clears that station's averaging buffer. The diff lock state is kept.
- A station that is not configured gives all-zero results with `configured` = 0.
- `LRC_Reset(id)` clears the averaging buffer only (for example after a gear change, so the
  average does not mix two gears).

## 4. Call Library Function Node settings

Set these on **every** node (right-click ▸ Configure):

| Setting | Value |
|---|---|
| Library name or path | See section 2 |
| Calling convention | **C** |
| Thread | **Run in any thread** (the DLL is thread-safe; keeps it out of the UI thread) |
| Return type | Numeric, **Signed 32-bit Integer** (error code) |
| Error checking | Default |

Array parameters: Type **Array**, Data type as listed, Dimensions **1**, Array format
**Array Data Pointer**. Numbers passed by value: **Value**, not Pointer to Value.

### 4.1 `LRC_Init(count)`

| Parameter | Type | Pass | Notes |
|---|---|---|---|
| `count` | I32 | Value | Number of stations, 1–16 |

Calling it again re-creates everything (all stations unconfigured).

### 4.2 `LRC_Configure(id, config)`

| Parameter | Type | Pass | Notes |
|---|---|---|---|
| `id` | I32 | Value | Station 0 … count − 1 |
| `config` | DBL array of **272** | Array Data Pointer | Layout in section 5 |

Returns 4 (INVALID_CONFIG) when a setting is out of range. The station then keeps its
previous configuration.

### 4.3 `LRC_SetDiffLock(id, locked)`

| Parameter | Type | Pass | Notes |
|---|---|---|---|
| `id` | I32 | Value | Station |
| `locked` | I32 | Value | 0 = diff lock off, 1 = on |

Only used by rig 12 and 15 (AGB 4×4 split check). Call it when the diff lock changes, or
every cycle with the current state: it is cheap.

### 4.4 `LRC_Execute(...)`: once per loop

Shaft arrays have **count × 8** elements: element `station × 8 + shaft`, with the shaft
order of section 6.

| # | Parameter | Type | Direction | Contents |
|---|---|---|---|---|
| 1 | `count` | I32, Value | in | Must equal the `LRC_Init` count |
| 2 | `speed` | DBL array | in | Measured speed, rpm (motor side if an SGB is fitted) |
| 3 | `motor_torque` | DBL array | in | Drive torque, Nm (used when torque source = 2) |
| 4 | `rts_torque` | DBL array | in | Torque sensor, Nm (used when torque source = 1) |
| 5 | `sgb_gear` | DBL array | in | Engaged SGB gear 1–8, 0 = single ratio or auto-detect |
| 6 | `shaft_torque` | DBL array | out | Torque at the unit under test, Nm |
| 7 | `shaft_speed` | DBL array | out | Speed at the unit under test, rpm |
| 8 | `shaft_power` | DBL array | out | Power, kW |
| 9 | `shaft_source` | U8 array | out | Torque source used: 0 none, 1 RTS, 2 motor |
| 10 | `sgb_gear_used` | U8 array | out | SGB gear used, 0 = no SGB |
| 11 | `results` | DBL array of **count × 36** | out | Section 7 |

**Output arrays must be allocated by LabVIEW** before the call: wire
`Initialize Array` (count × 8, or count × 36 for results) to the input side of each output
terminal, and take the result from the output side. Allocate them once outside the loop
and keep them in shift registers, so the loop does not allocate either.

If a measurement is missing, pass **NaN**: the DLL marks that shaft not available and the
dependent results invalid, without NaN in the outputs.

### 4.5 `LRC_GetVersion`, `LRC_Reset`, `LRC_Close`

| Function | Parameters |
|---|---|
| `LRC_GetVersion(major, minor, patch)` | three U32, **Pointer to Value**. Works before `LRC_Init` |
| `LRC_Reset(id)` | I32 Value |
| `LRC_Close()` | none |

## 5. Configuration array (272 DBL per station)

Build it as a **1D DBL array of 272**. This is the same memory as the `LrcStationConfig`
cluster in `lvrigcalc.h`, and much easier to build in LabVIEW than a 272-element cluster:
start from a typedef'd constant array with the defaults, then use **Replace Array Subset**
for the values of each station.

### 5.1 Station settings (index 0–39)

| Index | Setting | Default | Meaning |
|---|---|---|---|
| 0 | `rig_type` | — | 1–15 (section 8) |
| 1 | `pto_present` | 0 | 1 = PTO shaft used (rig 8–10 only) |
| 2 | `gear_count` | — | Entries used in the gear table, 0–12 |
| 3–14 | `gear_ratios[12]` | — | Transmission ratios (reverse negative). Back-to-back: transmission 1 |
| 15 | `downstream_ratio` | 0 = 1 | Ratio after the transmission (axle × AGB), for gear detection |
| 16 | `expected_front_ratio` | 0 | n_IP / front speed, 0 = no check |
| 17 | `expected_rear_ratio` | 0 | n_IP / rear speed, 0 = no check |
| 18 | `expected_pto_ratio` | 0 | n_IP / n_PTO, 0 = no check |
| 19 | `ratio_tolerance_pct` | 2 | Gear detection window, % (must be > 0) |
| 20 | `min_speed_rpm` | 50 | Below this speed ratios are not valid |
| 21 | `min_power_kw` | 0.5 | Below this input power efficiency is not valid |
| 22 | `averaging_samples` | 1 | Moving average 1–100 (1 = off) |
| 23 | `mid_speed_measured` | 0 | Back-to-back: 1 = MID speed sensor fitted |
| 24 | `b2b_first_ratio` | 0 | Back-to-back: ratio of transmission 1 when MID speed is not measured |
| 25 | `agb_rear_share_pct` | 0 = 70 | Rig 12 / 15: rear power share with diff lock off, % |
| 26 | `split_tolerance_pct` | 0 = 5 | Rig 12 / 15: allowed split deviation, % points |
| 27 | `gear_count_2` | 0 | Back-to-back: entries in gear table 2 |
| 28–39 | `gear_ratios_2[12]` | — | Back-to-back: gear table of transmission 2 |

### 5.2 Shaft settings (index 40 + shaft × 29 + offset)

| Offset | Setting | Default | Meaning |
|---|---|---|---|
| 0 | `torque_source` | 1 | 0 none, 1 RTS (torque sensor), 2 motor torque |
| 1 | `torque_sign` | 1 | +1 / −1: makes power positive in the drive direction |
| 2 | `speed_sign` | 1 | +1 / −1: rotation direction (reverse ratio negative) |
| 3 | `sgb_count` | 0 | SGB ratios: 0 = no SGB, 1 = single ratio, 2–8 = multi-ratio |
| 4–11 | `sgb_ratio[8]` | — | n_motor / n_UUT per SGB gear |
| 12–19 | `sgb_eff_to_motor[8]` | 1 | SGB efficiency when power flows UUT → motor (0.5–1) |
| 20–27 | `sgb_eff_to_uut[8]` | 1 | SGB efficiency when power flows motor → UUT (0.5–1) |
| 28 | `friction_torque` | 0 | Nm, subtracted from motor torque in the direction of rotation |

Example: the first SGB ratio of shaft RA_LH (shaft 5) is at 40 + 5 × 29 + 4 = **189**.

**Important:** `torque_sign` and `speed_sign` must be +1 or −1 on **all 8 shafts**, also
the ones the rig does not use. An array started from `Initialize Array` (all 0) is
rejected with INVALID_CONFIG. Start from a constant with the defaults of this table.
SGB efficiencies are checked only for the first `sgb_count` entries. Unused shafts are
otherwise ignored, and a shaft with source = 0 still gives its speed.

## 6. Shaft order

Every per-shaft array uses this order, 8 per station:

| Index | Shaft | Meaning |
|---|---|---|
| 0 | IP | Input (input motor) |
| 1 | OP | Output (single output: transmission, back-to-back, AGB 4×2) |
| 2 | MID | Back-to-back coupling shaft between the two transmissions |
| 3 | FA_LH | Front axle left (rig 12: front AGB output) |
| 4 | FA_RH | Front axle right |
| 5 | RA_LH | Rear axle left (rig 12: rear AGB output) |
| 6 | RA_RH | Rear axle right |
| 7 | PTO | Power take-off |

Index of a value: `station × 8 + shaft`. In LabVIEW, build one 2D array [station][8] and
**Reshape Array** it to 1D (row-major, which is what the DLL expects).

## 7. Results array (36 DBL per station)

Element `station × 36 + index`. Flags are 0 / 1.

| Index | Result | Unit |
|---|---|---|
| 0 | `power_in` | kW |
| 1 | `power_out` | kW (outputs + PTO) |
| 2 | `power_loss` | kW |
| 3 | `efficiency` | % |
| 4 | `efficiency_valid` | flag |
| 5 | `efficiency_plausible` | flag (0 when outside 0–100 %) |
| 6 | `flow_mode` | 0 idle, 1 drive, 2 coast |
| 7 | `efficiency_1` | % back-to-back transmission 1 |
| 8 | `efficiency_2` | % back-to-back transmission 2 |
| 9 | `efficiency_estimated` | flag (√η_total used) |
| 10 | `ratio_valid` | flag |
| 11 | `ratio_overall` | n_IP / mean output speed |
| 12 | `detected_gear` | gear table index 1–12, 0 = none (back-to-back: transmission 1) |
| 13 | `gear_ratio_error` | % |
| 14 | `ratio_front` | |
| 15 | `ratio_front_error` | % |
| 16 | `ratio_rear` | |
| 17 | `ratio_rear_error` | % |
| 18 | `ratio_pto` | |
| 19 | `ratio_pto_error` | % |
| 20 | `diff_speed_front` | rpm, LH − RH |
| 21 | `diff_speed_rear` | rpm, LH − RH |
| 22 | `split_left_front` | % left torque share |
| 23 | `split_left_rear` | % |
| 24 | `split_front` | % front power share |
| 25 | `pto_power` | kW |
| 26 | `pto_share` | % of input |
| 27 | `torque_ratio` | sum output torque / input torque |
| 28 | `ratio_t1` | back-to-back n_IP / n_MID |
| 29 | `ratio_t2` | back-to-back n_OP / n_MID |
| 30 | `detected_gear_2` | back-to-back transmission 2 gear |
| 31 | `gear_ratio_error_2` | % |
| 32 | `expected_split_front` | % (rig 12 / 15) |
| 33 | `split_error` | % points |
| 34 | `split_check` | 0 not checked, 1 OK, 2 outside tolerance |
| 35 | `configured` | flag |

Tip: **Reshape Array** the results to 2D [count][36], then **Index Array** a row per station
and unbundle it with a typedef'd cluster of 36 DBL (**Array To Cluster**, size 36) whose
element names match this table.

Which results apply to which rig type: `SPEC.md` section 7. Results that do not apply
are 0.

## 8. Rig types and shafts

| Rig | Name | Motors | Shafts to wire |
|---|---|---|---|
| 1 | Transmission | 2 | IP, OP |
| 2 | Back-to-back | 2 (+ MID sensors) | IP, MID, OP |
| 3 | Transmission with axle and SGB | 3 | IP, RA_LH, RA_RH |
| 4 | Transaxle with SGB | 3 | IP, RA_LH, RA_RH |
| 5 | Transaxle without SGB | 3 | IP, RA_LH, RA_RH |
| 6 | Rear axle | 3 | IP, RA_LH, RA_RH |
| 7 | Front axle | 3 | IP, FA_LH, FA_RH |
| 8 | Transmission with front axle | 3 (+1 PTO) | IP, FA_LH, FA_RH, (PTO) |
| 9 | Transmission with rear axle | 3 (+1 PTO) | IP, RA_LH, RA_RH, (PTO) |
| 10 | Transmission with front and rear axle | 5 (+1 PTO) | IP, FA_LH, FA_RH, RA_LH, RA_RH, (PTO) |
| 11 | Transmission with AGB 4×2 | 2 | IP, OP |
| 12 | Transmission with AGB 4×4 | 3 | IP, FA_LH (front output), RA_LH (rear output) |
| 13 | Transmission with AGB and front axle | 3 | IP, FA_LH, FA_RH |
| 14 | Transmission with AGB and rear axle | 3 | IP, RA_LH, RA_RH |
| 15 | Transmission with AGB, front and rear axle | 5 | IP, FA_LH, FA_RH, RA_LH, RA_RH |

PTO is allowed on rig 8–10 only; on other rigs `pto_present` = 1 is rejected.

## 9. Example configurations

### 9.1 Transmission (rig 1), torque sensors

| Index | Value |
|---|---|
| 0 rig_type | 1 |
| 2 gear_count | 7 |
| 3–9 gear_ratios | 12, 8, 4, 2.8, 1.5, 1, −10 |
| 19 / 20 / 21 / 22 | 2, 50, 0.5, 1 |
| Shafts IP, OP | source 1, signs 1 |

Inputs every cycle: `speed[0]`, `rts_torque[0]` (IP) and `speed[1]`, `rts_torque[1]` (OP).

### 9.2 Back-to-back (rig 2), coupled output to output

Input motor → transmission 1 → MID (torque sensor + speed sensor) → output of
transmission 2 → its input → output motor.

| Index | Value |
|---|---|
| 0 rig_type | 2 |
| 2, 3–14 | gear table of transmission 1 |
| 23 mid_speed_measured | 1 |
| 27, 28–39 | gear table of transmission 2 |
| Shaft MID (2) | source 1 (RTS) |

Results: `ratio_t1` / `detected_gear` (transmission 1), `ratio_t2` / `detected_gear_2`
(transmission 2), `efficiency_1`, `efficiency_2`. The two transmissions may be in
different gears.

### 9.3 Motor torque with a slave gearbox

For a wheel motor with a two-ratio SGB (1.0 and 3.0) and no torque sensor, on shaft RA_LH (5):

| Index | Value |
|---|---|
| 185 torque_source | 2 (motor) |
| 188 sgb_count | 2 |
| 189, 190 sgb_ratio | 1.0, 3.0 |
| 197, 198 sgb_eff_to_motor | 0.97, 0.97 |
| 205, 206 sgb_eff_to_uut | 0.96, 0.96 |
| 213 friction_torque | motor friction, Nm |

Every cycle: `sgb_gear[5]` = engaged SGB gear (1 or 2) from the PLC, or 0 to let the DLL
detect it from the speed ratio.

### 9.4 AGB 4×4 (rig 12) with diff lock

Front AGB output on FA_LH (3), rear AGB output on RA_LH (5). Leave index 25 / 26 at 0 for
70 % rear and ±5 % points, or set your AGB's values. Call `LRC_SetDiffLock(id, 1)` when the
diff lock is engaged. Read `split_front`, `expected_split_front`, `split_error` and
`split_check` (results 24, 32–34).

## 10. Error codes

| Code | Name | Cause | Fix |
|---|---|---|---|
| 0 | OK | | |
| 1 | INVALID_ID | Station id outside 0 … count − 1, or `LRC_Reset` of an unconfigured station | Check the id |
| 4 | INVALID_CONFIG | A setting out of range: rig type, gear count, ratio 0, tolerance ≤ 0, PTO on rig 11–15, SGB efficiency outside 0.5–1, a sign not ±1 (also on unused shafts: a zero-filled array fails), diff lock not 0 / 1 | Check the configuration array against section 5 |
| 6 | NULL_POINTER | An array not wired or empty | Wire every array |
| 8 | ARRAY_SIZE | `count` differs from `LRC_Init`, an array has the wrong length, or count outside 1–16 | Size arrays count × 8 and count × 36 |
| 9 | NOT_INITIALIZED | Called before `LRC_Init` or after `LRC_Close` | Call `LRC_Init` first |
| 10 | INTERNAL | Unexpected internal error (caught; LabVIEW keeps running) | Report it with the inputs |

LabVIEW errors when loading the VI: **7** or **13** mean the library file was not found or
is for the wrong platform (32 / 64-bit, x64 / ARM).

## 11. Recommended VI structure

| VI | Contents |
|---|---|
| `LRC_LibraryPath.vi` | Conditional Disable Structure returning the library path per target |
| `LRC_Init.vi`, `LRC_Close.vi` | One node each, error code → error cluster |
| `LRC_Configure.vi` | Typedef'd station settings cluster (with named elements) → 272-DBL array → node |
| `LRC_Execute.vi` | Preallocated arrays in shift registers; returns results as an array of typedef'd 36-DBL clusters |
| `LRC_ErrorCode.vi` | Converts the I32 code to a LabVIEW error cluster with the names of section 10 |

Keep the node calls inside these small VIs, so the rest of the application never sees
pointers or indexes.

## 12. NI Linux RT: install and call

### 12.1 Which package

| Controller | Package (GitHub release) | opkg architecture |
|---|---|---|
| cRIO-903x / 904x / 905x, PXI RT, IC (x64) | `lvrigcalc_<version>_core2-64.ipk` | `core2-64` |
| cRIO-906x, sbRIO, myRIO (ARMv7) | `lvrigcalc_<version>_cortexa9-vfpv3.ipk` | `cortexa9-vfpv3` |

Each package installs **`/usr/local/lib/liblvrigcalc.so`** and runs `ldconfig` after install
and removal, so LabVIEW finds the library by name.

### 12.2 Install with opkg (recommended)

1. Enable **SSH** on the controller (NI MAX ▸ the target ▸ System Settings ▸ Enable Secure
   Shell Server), and copy the `.ipk` to it, e.g. `scp lvrigcalc_0.2.0_core2-64.ipk admin@<ip>:/tmp/`.
2. Log in over SSH as `admin` and install:

```
opkg install /tmp/lvrigcalc_0.2.0_core2-64.ipk
opkg list-installed | grep lvrigcalc      # check the version
ls -l /usr/local/lib/liblvrigcalc.so
```

3. Update: `opkg install` the newer package (or `opkg upgrade` from a feed). Remove:
   `opkg remove lvrigcalc`.
4. Many controllers: put the `.ipk` files in a folder, run `opkg-make-index` (or
   `opkg-utils`) there to create a feed, and add it to the controllers with
   `opkg` / SystemLink.

If opkg reports an incompatible architecture, the package is for the other controller family
(x64 vs ARM); check `uname -m` on the controller (`x86_64` or `armv7l`).

### 12.3 Without opkg

- **Copy:** SFTP the release `.so` to `/usr/local/lib/liblvrigcalc.so`, then run `ldconfig`
  over SSH (or reboot).
- **RT build specification:** add the `.so` to the project under the RT target; in the
  **Real-Time Application** build spec put it in **Always Included**, add the destination
  `/usr/local/lib`, and set the file to that destination in **Source File Settings**.
  **Run as startup** then deploys it together with `startup.rtexe`.
- **LabVIEW Package build spec** (LabVIEW 2020 and newer): builds an NI package with the
  RT application and the `.so`, installed from NI MAX or SystemLink.

### 12.4 Calling it in the RT code

- Put the VIs under the **RT target** in the project. Only code running on the controller
  can call the `.so`; the host PC cannot.
- Call Library Function Node library name: `/usr/local/lib/liblvrigcalc.so` (or
  `liblvrigcalc.*`), calling convention **C**, **Run in any thread**.
- `LRC_Init` and `LRC_Configure` before the loop (they allocate). In the loop only
  `LRC_Execute` (and `LRC_SetDiffLock` when needed): it does not allocate, so it suits a
  **Timed Loop**.
- Create the output arrays before the loop and keep them in shift registers.
- No front-panel indicators in the timed loop: send the results to the host with a
  network stream, network-published shared variable or RT FIFO.
- Check on the target: `LRC_GetVersion` returns the installed version. LabVIEW error 7 or
  13 when loading means the file is missing or for the other architecture.

## 13. Timing and RT notes

- One `LRC_Execute` for 16 stations takes microseconds; it fits any loop from 1 ms up.
- Averaging is per call: with a 10 ms loop, `averaging_samples` = 50 averages 0.5 s.
- After a gear change, call `LRC_Reset(id)` so the average starts fresh.
- On RT, call `LRC_Init` and `LRC_Configure` before the timed loop starts. They allocate
  memory; `LRC_Execute` does not.
- Pass NaN for a broken sensor instead of 0: 0 is a valid measurement and gives wrong
  efficiency, NaN marks the result invalid.

## 14. Without a DLL: Formula Node

`formula_node/rig_calc.formula.txt` is the same calculation for one station as LabVIEW
Formula Node code, checked identical to the DLL on 20 000 random cases. It has no
averaging and no SGB gear detection (do those in LabVIEW). Terminal list and setup:
`formula_node/README.md`.

## 15. Testing before the rig is ready

- **Simulator** (`simulator/rig_simulator.html`, opens in a browser): the same code as the
  DLL. Build a condition (gear, speed, torque, efficiency, splits, faults), copy the
  shaft values it generates into your LabVIEW test VI and compare the results.
- **Python** (`tools/lvrigcalc_dll.py`): loads the real DLL / .so, for scripted checks
  on the target.

## 16. Integration checklist

1. Right file for the target (32 / 64-bit, x64 / ARM), found by LabVIEW (no error 7 / 13).
2. Every node: C calling convention, any thread, I32 return.
3. `LRC_GetVersion` returns the expected version.
4. Configuration array has 272 elements per call; `LRC_Configure` returns 0.
5. Arrays sized count × 8 and count × 36, preallocated outside the loop.
6. Shaft order IP, OP, MID, FA_LH, FA_RH, RA_LH, RA_RH, PTO.
7. Signs checked: in drive, `power_in` and the output powers are positive.
8. One test point compared with the simulator.
9. `LRC_Close` on shutdown.
