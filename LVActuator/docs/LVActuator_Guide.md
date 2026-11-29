# LVActuator Guide: API Usage and LabVIEW Integration

DLL version **1.4.0**. Visual version of this guide: [`LVActuator_Guide.html`](LVActuator_Guide.html).
Behaviour reference: [`../SPEC.md`](../SPEC.md). C header: [`../lvactuator.h`](../lvactuator.h).
Code reference: generated API reference (`cargo doc`, shipped as `api-reference/` in each release).

---

## Contents

1. [What the DLL does](#1-what-the-dll-does)
2. [Platforms and files](#2-platforms-and-files)
3. [Call sequence](#3-call-sequence)
4. [API reference](#4-api-reference)
5. [Configuration clusters](#5-configuration-clusters)
6. [Codes: commands, positions, faults, errors](#6-codes)
7. [LabVIEW integration step by step](#7-labview-integration-step-by-step)
8. [Example configurations](#8-example-configurations)
9. [Deployment to NI Linux RT](#9-deployment-to-ni-linux-rt)
10. [Testing without hardware](#10-testing-without-hardware)
11. [Troubleshooting](#11-troubleshooting)
12. [Rules and limits](#12-rules-and-limits)

---

## 1. What the DLL does

`LVActuator` controls up to **256 hydraulic or pneumatic actuators** (cylinders,
valves, up/down conveyors) with **one call per loop**. For every actuator it:

- turns the solenoid / motor outputs ON and OFF for the commanded position
  (disengage, engage, mid);
- checks the feedback (limit switches, proximity sensors or an analog position sensor);
- reports Task Over, position, timers, travel time and cycle count;
- detects and latches faults (timeouts, mismatch, lost position, stuck switches, coil
  overload, sensor faults) and turns the outputs OFF;
- retries failed moves (optional) and protects drives against hitting the end stopper.

All actuators are independent: a fault on one never stops the others.

<!-- visual:architecture -->

## 2. Platforms and files

| LabVIEW target | File | Notes |
|---|---|---|
| Windows, LabVIEW 64-bit | `LVActuator_x64.dll` | No runtime installer needed (static C runtime) |
| Windows, LabVIEW 32-bit | `LVActuator_x86.dll` | |
| Linux x64 and **NI Linux RT x64** (cRIO-903x/904x/905x, PXI, IC) | `libLVActuator_linux_x64.so` | glibc 2.17 or newer |
| **NI Linux RT ARM** (cRIO-906x, sbRIO, myRIO) | `libLVActuator_nilrt_armv7.so` | ARMv7 soft-float, like NI's toolchain |

Every release also contains `lvactuator.h`, `SPEC.md`, this guide and the API reference.

## 3. Call sequence

```
LVA_Init(count)                                  once
LVA_Configure(id, config)          for every id  once   (or LVA_ConfigureSensor)
LVA_SetCycleCount(id, saved)       optional      once
┌─ loop (10–50 ms) ─────────────────────────────────────────────┐
│ read inputs (DI, AI) → build input arrays                     │
│ LVA_Execute(time_ms, health, fault_reset, count, ... )        │
│ write outputs (DO) ← output arrays → HMI / sequence logic     │
└───────────────────────────────────────────────────────────────┘
LVA_Reset(id) / LVA_ResetAll()     any time (operator)
LVA_Close()                                      once at shutdown
```

Rules:
- Call `LVA_Execute` from **one loop only**, every cycle, with the LabVIEW
  millisecond tick (`Tick Count (ms)`, U32). Roll-over after 49.7 days is handled.
- Arrays always have exactly `count` elements. **Index = actuator ID** (0 … count−1).
- Unconfigured IDs are allowed: their outputs stay 0.
- Every function returns an **I32 error code** (0 = OK, table in section 6.4).

<!-- visual:loop -->

## 4. API reference

### 4.1 `LVA_Init(count)`

| Parameter | Type | Meaning |
|---|---|---|
| `count` | I32 | Number of actuators, 1–256 |

Creates the engine. Calling it again replaces the engine (all configurations are lost).

### 4.2 `LVA_Configure(id, config)` / `LVA_ConfigureSensor(id, config, sensor)`

| Parameter | Type | Meaning |
|---|---|---|
| `id` | I32 | Actuator ID, 0 … count−1 |
| `config` | `LvaActuatorConfig` cluster, by pointer | Section 5.1 |
| `sensor` | `LvaSensorConfig` cluster, by pointer | Section 5.2 (`LVA_ConfigureSensor` only) |

Validates the settings (returns `INVALID_CONFIG` if a rule is broken) and restarts
the actuator. The cycle count and retry total are kept. `LVA_Configure` removes a
previously configured sensor.

### 4.3 `LVA_Execute` / `LVA_ExecuteSensor`: once per loop

**Scalar inputs**

| # | Parameter | Type | Meaning |
|---|---|---|---|
| 1 | `time_ms` | U32 | LabVIEW Tick Count (ms) |
| 2 | `system_health` | U8 (Bool) | FALSE: all outputs OFF, nothing processed |
| 3 | `fault_reset` | U8 (Bool) | **Common**: rising edge clears the faults and retry warnings of all actuators |
| 4 | `count` | I32 | Must equal `LVA_Init` count |

**Input arrays** (`count` elements each)

| # | Array | Type | Meaning |
|---|---|---|---|
| 5 | `command[]` | I8 | −1 no activity, 0 disengage, 1 engage, 2 mid |
| 6 | `engaged_feedback[]` | U8 (Bool) | Engaged limit switch / top proximity sensor |
| 7 | `disengaged_feedback[]` | U8 (Bool) | Disengaged limit switch / bottom proximity sensor |
| 8 | `mid_feedback[]` | U8 (Bool) | Mid limit switch / proximity sensor |
| 9 | `interlock[]` | **U16** | Interlock number: 0 = OK, 1–65535 = active, turns the outputs OFF immediately (DLL 2.0.0) |
| 10 | `permissive[]` | U8 (Bool) | TRUE = a new command may start |
| 10a | `position_raw[]` | SGL | **`LVA_ExecuteSensor` only**: analog sensor value (mA / V) |

**Output arrays** (`count` elements each, pre-allocated by the caller)

| # | Array | Type | Meaning |
|---|---|---|---|
| 11 | `engage[]` | U8 (Bool) | Engage solenoid / motor **up** output |
| 12 | `disengage[]` | U8 (Bool) | Disengage solenoid / motor **down** output |
| 13 | `task_over[]` | U8 (Bool) | TRUE = command completed |
| 14 | `solenoid_timer_ms[]` | U32 | Remaining solenoid pulse time (counts down) |
| 15 | `feedback_timer_ms[]` | U32 | Remaining feedback delay / maximum run time (counts down) |
| 16 | `position[]` | U8 | 0 Unknown, 1 Disengaged, 2 Engaged, 3 Mid, 4 Moving |
| 17 | `travel_time_ms[]` | U32 | Measured travel time of the last completed command |
| 18 | `cycle_count[]` | U32 | Completed engage commands |
| 19 | `fault_id[]` | U16 | 0 = no fault, otherwise `ID × 8 + n` (section 6.3) |
| 20 | `command_error[]` | U8 | Error of the last command, 0 = OK (section 6.4) |
| 21 | `retry_attempt[]` | U8 | 0 = first try, 1 = first retry, … |
| 22 | `retry_total[]` | U32 | All retries since start (maintenance) |
| 23 | `retry_warning[]` | U8 (Bool) | TRUE after any retry, until a fault reset |
| 23a | `actual_position_pct[]` | SGL | **`LVA_ExecuteSensor` only**: position in % |
| 23b | `speed_pct_per_s[]` | SGL | **`LVA_ExecuteSensor` only**: speed, + towards engaged |
| 23c | `sensor_fault[]` | U8 | **`LVA_ExecuteSensor` only**: 0 none, 1 out of range, 2 no movement, 3 disagreement |
| 24 | `first_out_fault_id` | U16, by pointer | First fault since everything was last OK |

`LVA_ExecuteSensor` works for actuators with and without sensor, so a project can use
it everywhere. Order in the call: `position_raw` after `permissive`; the three sensor
outputs after `retry_warning`; `first_out_fault_id` last.

<!-- visual:clfn -->

### 4.4 Other functions

| Function | Parameters | Purpose |
|---|---|---|
| `LVA_Reset(id)` | I32 | Clear one actuator's latched fault and retry warning |
| `LVA_ResetAll()` | — | Clear all latched faults and retry warnings |
| `LVA_GetStatus(id, *status)` | I32, `LvaStatus` cluster by pointer | Status of one actuator as of the last `LVA_Execute` (section 5.3) |
| `LVA_SetCycleCount(id, value)` | I32, U32 | Restore a saved cycle count after a restart |
| `LVA_SetSimulation(enabled)` | U8 | DLL generates the feedback itself (testing) |
| `LVA_GetVersion(*major, *minor, *patch)` | 3 × U32 by pointer | Works before `LVA_Init` |
| `LVA_Close()` | — | Release the engine |

## 5. Configuration clusters

All fields are 32-bit, so the clusters have **no padding** and the same layout on every
platform. Build each LabVIEW cluster with the fields **in exactly this order**.

### 5.1 `LvaActuatorConfig` (6 × U32 + 3 command clusters = 144 bytes)

| # | Field | Type | Values |
|---|---|---|---|
| 1 | `medium` | U32 | 0 Hydraulic, 1 Pneumatic (information only) |
| 2 | `acting_type` | U32 | 0 Single acting (spring return), 1 Double acting |
| 3 | `feedback_count` | U32 | 0, 2 or 3 (3 = mid position exists) |
| 4 | `max_solenoid_on_ms` | U32 | Coil protection, 0 = disabled |
| 5 | `fault_type_enable` | U32 | Bit mask: bit 0 = fault 1 … bit 7 = fault 8 (255 = all) |
| 6 | `interlock_latch` | U32 | 1 = interlock trip is latched as fault 8 |
| 7 | `commands[0]` | `LvaCommandSettings` | **Disengage** |
| 8 | `commands[1]` | `LvaCommandSettings` | **Engage** |
| 9 | `commands[2]` | `LvaCommandSettings` | **Mid** (ignored without mid position) |

**`LvaCommandSettings`** (10 × U32 = 40 bytes)

| # | Field | Values |
|---|---|---|
| 1 | `solenoid_on_time_ms` | Pulse length; also the Bypass completion time |
| 2 | `feedback_delay_ms` | Feedback timeout; maximum run time for Momentary |
| 3 | `feedback_mode` | 0 Bypass, 1 Feedback only, 2 Feedback + Time |
| 4 | `feedback_check_enable` | 0 = behaves as Bypass |
| 5 | `fault_enable` | 0 = no fault for this command |
| 6 | `solenoid_mode` | 0 Pulse, 1 Hold until feedback |
| 7 | `simulated_travel_ms` | Simulation mode only |
| 8 | `feedback_type` | 0 Continuous, 1 Momentary (proximity pulse) |
| 9 | `retry_count` | 0 … 10 extra attempts |
| 10 | `retry_delay_ms` | Pause with outputs OFF between attempts |

<!-- visual:cluster -->

### 5.2 `LvaSensorConfig` (14 fields = 56 bytes)

| # | Field | Type | Example |
|---|---|---|---|
| 1 | `feedback_source` | U32 | 0 switches, 1 sensor only, 2 sensor + switches (switches drive) |
| 2 | `raw_at_disengaged` | SGL | 4.0 (mA at 0 %) |
| 3 | `raw_at_engaged` | SGL | 20.0 (mA at 100 %); may be lower (reversed sensor) |
| 4 | `disengaged_limit_pct` | SGL | 2.0 |
| 5 | `engaged_limit_pct` | SGL | 98.0 |
| 6 | `mid_center_pct` | SGL | 50.0 |
| 7 | `mid_window_pct` | SGL | 3.0 |
| 8 | `range_low_pct` | SGL | −5.0 (below = out of range, e.g. broken wire) |
| 9 | `range_high_pct` | SGL | 105.0 |
| 10 | `out_of_range_delay_ms` | U32 | 200 |
| 11 | `no_movement_distance_pct` | SGL | 2.0 |
| 12 | `no_movement_time_ms` | U32 | 500 (0 = check off) |
| 13 | `disagreement_delay_ms` | U32 | 300 |
| 14 | `sensor_fault_enable` | U32 | 7 (bit 0 range, bit 1 movement, bit 2 disagreement) |

Derived signals have a fixed **1 % hysteresis** against sensor noise.

### 5.3 `LvaStatus` (11 × 32-bit, output of `LVA_GetStatus`)

`last_command` (I32), `position`, `task_over`, `engage`, `disengage`,
`solenoid_timer_ms`, `feedback_timer_ms`, `travel_time_ms`, `cycle_count`,
`fault_id`, `command_error` (all U32). Retry and sensor values are only in the
`LVA_Execute` output arrays.

## 6. Codes

### 6.1 Commands (`command[]`)

| Value | Command | Action |
|---|---|---|
| −1 | No activity | Outputs OFF, state forgotten, Task Over TRUE |
| 0 | Disengage | Move to the disengaged position (down) |
| 1 | Engage | Move to the engaged position (up) |
| 2 | Mid | Move to mid (3-position actuators) |

A command starts when the value **changes**. A new command always takes over a running one.

<!-- visual:states -->

### 6.2 Positions (`position[]`)

0 Unknown · 1 Disengaged · 2 Engaged · 3 Mid · 4 Moving

### 6.3 Faults (`fault_id[] = ID × 8 + n`)

| n | Fault | Retried |
|---|---|---|
| 1 | Engage timeout | Yes (not for Momentary) |
| 2 | Disengage timeout | Yes (not for Momentary) |
| 3 | Mid timeout | Yes (not for Momentary) |
| 4 | Multiple feedbacks | No |
| 5 | Feedback mismatch | No |
| 6 | Position lost | No |
| 7 | Max solenoid ON time | No |
| 8 | Interlock trip (with latch) | No |

Example: actuator 12, engage timeout → 12 × 8 + 1 = **97**. Decode:
`ID = (fault_id − 1) div 8`, `n = (fault_id − 1) mod 8 + 1`.

Sensor faults (`sensor_fault[]`): 1 out of range, 2 no movement (retried), 3 disagreement.

<!-- visual:faultdecoder -->

A fault is latched: outputs OFF, Task Over FALSE, commands ignored until reset
(`fault_reset` rising edge, `LVA_Reset`, `LVA_ResetAll`).

### 6.4 Error codes (function return value and `command_error[]`)

| Code | Name | Meaning |
|---|---|---|
| 0 | OK | |
| 1 | INVALID_ID | ID out of range or not configured |
| 2 | INVALID_CMD | Command not −1, 0, 1, 2 |
| 3 | CMD_NOT_SUPPORTED | e.g. Mid on a 2-position actuator |
| 4 | INVALID_CONFIG | A setting breaks a rule |
| 5 | POSITION_UNKNOWN | Mid with unknown position (Continuous feedback) |
| 6 | NULL_POINTER | An array / cluster was not wired |
| 7 | PERMISSIVE_MISSING | Command waiting for Permissive |
| 8 | ARRAY_SIZE | Array length ≠ count, or count outside 1–256 |
| 9 | NOT_INITIALIZED | `LVA_Init` not called |
| 10 | INTERNAL_ERROR | Unexpected error, caught inside the DLL |

## 7. LabVIEW integration step by step

### 7.1 Call Library Function Node (CLFN) settings, for every function

| Setting | Value |
|---|---|
| Library name or path | Path to the DLL / .so (see 7.6 for multi-target projects) |
| Calling convention | **C** |
| Thread | **Run in any thread** (the DLL is thread-safe) |
| Return type | Numeric, **Signed 32-bit Integer** |
| Error checking | Default |

### 7.2 Parameter types in the CLFN

| C type | CLFN parameter |
|---|---|
| `uint32_t` / `int32_t` value | Numeric, U32 / I32, **Pass: Value** |
| `uint8_t` value | Numeric, U8, Value |
| `const int8_t *` array | Array, Signed 8-bit, **Array Data Pointer** |
| `const uint8_t *` / `uint8_t *` array | Array, Unsigned 8-bit, Array Data Pointer |
| `uint16_t *` / `uint32_t *` array | Array, U16 / U32, Array Data Pointer |
| `float *` array | Array, 4-byte Single, Array Data Pointer |
| `uint16_t *first_out_fault_id` | Numeric, U16, **Pass: Pointer to Value** |
| Config / status cluster | **Adapt to Type**, **Handles by Value** → passes a pointer to the cluster data |

### 7.3 Initialization (before the loop)

1. `LVA_Init(count)`.
2. For each actuator: build the `LvaActuatorConfig` cluster (typically from a
   configuration file / array of clusters), call `LVA_Configure(id, config)` in a For
   Loop. Check the return value: a non-zero code means a wrong setting.
3. Optional: `LVA_SetCycleCount(id, saved_count)` from your saved data.
4. **Pre-allocate every output array** once with *Initialize Array* (`count`
   elements, correct type) and keep them in shift registers.

### 7.4 The control loop (Timed Loop or While Loop, 10–50 ms)

1. Read the digital inputs (feedback) and analog inputs (sensor).
2. Build the input arrays. LabVIEW Booleans: *Boolean To (0,1)* → *To Unsigned Byte
   Integer* to get U8 arrays.
3. Call `LVA_Execute` (or `LVA_ExecuteSensor`) with *Tick Count (ms)*, wire the
   pre-allocated output arrays into the left terminals, take the results from the
   right terminals and feed them back into the shift registers.
4. Outputs to Booleans: *Not Equal To 0?* on `engage[]` / `disengage[]` → digital outputs.
5. HMI / sequence: `task_over[]`, `position[]`, `fault_id[]`, timers, retry warning.
6. Convert a non-zero return value to a LabVIEW error cluster (e.g. custom code
   5000 + return code) and stop / alarm.

<!-- visual:timing -->

### 7.5 Shutdown

`LVA_Close()` after the loop. Save `cycle_count[]` / `retry_total[]` if you track them.

### 7.6 One project for Windows and NI Linux RT

Use a **Conditional Disable Structure** (symbol `TARGET_TYPE`) or a path constant per
target to select `LVActuator_x64.dll` (Windows) or `/usr/local/lib/liblvactuator.so`
(RT). Keep all CLFN calls in one small wrapper VI per function in a `.lvlib`, so the
library path is set in one place.

### 7.7 Good practice

- One actuator = one array index. Keep a table *ID → name / I/O channel*.
- Change the configuration only when the actuator is idle (it restarts the actuator).
- Show `fault_id`, `sensor_fault`, `retry_warning` on the HMI with the decoded text.
- `first_out_fault_id` shows the root cause when several actuators trip together.

## 8. Example configurations

| Actuator | Key settings |
|---|---|
| Pneumatic clamp, 2 limit switches | acting 1, feedback_count 2, engage/disengage: mode 1 (Feedback only), solenoid_mode 0 (Pulse), on 500 ms, delay 2000 ms, retry 2 / 500 ms |
| Spring return valve | acting 0, feedback_count 2, engage: mode 2 (Feedback + Time), delay 1500 ms |
| 3-position gate valve | acting 1, feedback_count 3, all commands mode 1, solenoid_mode 1 (Hold), delay 3000 ms |
| Up/down conveyor, proximity sensors | acting 1, feedback_count 3, all commands mode 1, solenoid_mode 1, **feedback_type 1 (Momentary)**, delay = normal travel + small margin (stopper protection) |
| Process valve with 4–20 mA sensor | `LVA_ConfigureSensor`, feedback_source 1, raw 4 / 20, limits 2 / 98 %, no_movement 2 % / 500 ms |
| Damper without feedback | acting 1, feedback_count 0, mode 0 (Bypass), on 1000 ms |

## 9. Deployment to NI Linux RT

1. Copy the `.so` to the controller, e.g. with WebDAV / SFTP to `/usr/local/lib/`.
2. Rename / link it as `liblvactuator.so` and run `ldconfig` (SSH).
3. In the CLFN, use `liblvactuator.so` (or the full path).
4. ARM controllers (cRIO-906x, sbRIO, myRIO): use `libLVActuator_nilrt_armv7.so`;
   x64 controllers: `libLVActuator_linux_x64.so`.
5. Real-time: `LVA_Execute` does not allocate memory, starts no threads and does no I/O.

## 10. Testing without hardware

| Method | How |
|---|---|
| DLL simulation mode | `LVA_SetSimulation(1)`: the DLL generates the feedback after `simulated_travel_ms` |
| Python plant model in LabVIEW | Python Node with `simulator/plant.py` (`labview_create`, `labview_step`, `labview_sensor_raw`, `labview_inject_fault`) |
| Python simulator + live HTML dashboard | `python simulator/server.py` → <http://localhost:8080> |
| Automatic scenarios + HTML report | `python simulator/run_scenarios.py` |

See `simulator/README.md` and `simulator/LABVIEW_TESTING.md`.

## 11. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Return code 8 (ARRAY_SIZE) | An array is not `count` long, or `count` ≠ `LVA_Init` count |
| Return code 6 (NULL_POINTER) | An array terminal is unwired / empty array passed |
| Return code 4 on Configure | A setting breaks a rule (SPEC.md section 11, 15.3, 16.1, 17.1) |
| Outputs never turn ON | `system_health` FALSE, an `interlock` number ≠ 0, actuator faulted, or command unchanged since start-up (a command must **change** to start) |
| `command_error` = 7 | `permissive[]` FALSE; the command starts when it turns TRUE |
| `command_error` = 5 | Mid with unknown position: send engage / disengage first (Momentary mid searches down automatically) |
| Fault 5 right after a move | Wrong wiring (engaged / disengaged swapped) or a sensor of another position |
| Fault 6 after completing | Feedback dropped. For proximity pulses use `feedback_type` 1 (Momentary) |
| Conveyor overruns the sensor | Sensor ON time shorter than 2 loop periods: faster loop or FPGA latch |
| LabVIEW crashes on the CLFN | Cluster field order / type differs from the header, or an output array not pre-allocated |

## 12. Rules and limits

- 256 actuators maximum; 3 positions maximum (disengage, mid, engage).
- Momentary (proximity) sensors must stay ON for **at least 2 loop periods**.
- The stop reaction time is up to **1 loop period** + output latency.
- The DLL is **not a safety function**: use hardwired limit switches / overload
  relays for stoppers and motors, and a safety system for personnel protection.
