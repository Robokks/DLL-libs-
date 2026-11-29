# LVActuator DLL — Specification

**Version:** 1.4
**Status:** Approved and implemented in DLL version 1.3.0 (section 15 position sensor added in 1.1.0, section 16 momentary feedback in 1.2.0, common fault reset in 1.3.0, retry in 1.4.0). C names of all functions are in `lvactuator.h`.

---

## 1. Purpose

`LVActuator` is a native library (DLL / shared object) called from LabVIEW. It controls
**up to 256 hydraulic or pneumatic actuators** in one library. Each actuator is
identified by an **Actuator ID**, and the library keeps every actuator's settings,
timers and state internally.

## 2. Scope

| Item | Supported |
|---|---|
| Medium | Hydraulic, Pneumatic (same logic, different parameters) |
| Acting type | Single acting (spring return), Double acting |
| Feedback | None, 2 feedbacks (engaged / disengaged), 3 feedbacks (engaged / disengaged / mid) |
| Actuator count | 1–256, set in `Init(count)` (ID 0 to count−1) |
| Targets | Windows x86 / x64, Linux x64, NI Linux RT x64 and ARMv7 (hardware qualification pending) |

## 3. Commands

| Cmd | Name | Action |
|---|---|---|
| **-1** | No activity | Outputs OFF, current state forgotten, Task Over = TRUE |
| **0** | Disengage | Move to the disengaged position |
| **1** | Engage | Move to the engaged position |
| **2** | Mid | Move to the mid position (3-feedback actuators only) |

Any other value is rejected with error `INVALID_CMD`.

**A new command always takes over:** if a command arrives while another activity is
running, the running activity is cancelled (timers reset) and the new command
starts immediately.

A command starts an activity when its value **changes**. Repeating the same command
on the next loop does not restart the activity.

## 4. Output Behavior

### 4.1 Double acting actuator

| Cmd | Engage solenoid | Disengage solenoid |
|---|---|---|
| 1 Engage | ON for **Solenoid On-Time**, then OFF | OFF |
| 0 Disengage | OFF | ON for **Solenoid On-Time**, then OFF |
| 2 Mid | See 4.3 | See 4.3 |
| -1 | OFF | OFF |

The two solenoids are never ON at the same time.

### 4.2 Single acting actuator (spring return)

| Cmd | Solenoid |
|---|---|
| 1 Engage | ON **as long as cmd = 1** |
| 0 Disengage | OFF (the spring returns the actuator) |
| -1 | OFF |

Mid (cmd 2) is not valid for single acting actuators (error `CMD_NOT_SUPPORTED`).

### 4.3 Mid position (cmd 2, 3-feedback actuators)

The direction depends on the current position:

| Current position | Solenoid used | Solenoid turns OFF when |
|---|---|---|
| Disengaged | Engage solenoid ON | Mid feedback arrives, **or** feedback delay time expires (fault) |
| Engaged | Disengage solenoid ON | Mid feedback arrives, **or** feedback delay time expires (fault) |
| Mid | No action | Task Over = TRUE immediately |
| Unknown | No action | Do nothing, return error `POSITION_UNKNOWN` |

Solenoid On-Time does **not** apply to the mid command.

## 5. Feedback Modes

Configured **per actuator, per command** (0, 1, 2).

| Mode | Activity is completed when |
|---|---|
| **Bypass** | The time set as Solenoid On-Time has elapsed. Feedback is not checked. |
| **Feedback only** | The matching feedback signal becomes TRUE (completes immediately; the solenoid follows Solenoid On-Time). |
| **Feedback + Time** | The matching feedback signal is TRUE **and** the feedback delay time has elapsed. |

**Feedback + Time also works as the debounce** (engage and disengage only):
- The solenoid stays **ON for the full Feedback Delay Time**, even after the feedback arrives.
- At the end of the delay the feedback must still be TRUE: activity completed, solenoid OFF, Task Over = TRUE.
- If the feedback is FALSE at the end of the delay: feedback timeout fault (if Fault Enable is ON).
- A feedback that bounces during the delay is therefore not a fault. Only the state at the end counts.
- **Mid (cmd 2) does not use this:** the solenoid turns OFF as soon as the mid feedback arrives (section 4.3).

No separate debounce time is needed. In this mode **Solenoid On-Time is not used**; the solenoid follows Feedback Delay Time.

Matching feedback: Engage → engaged feedback, Disengage → disengaged feedback,
Mid → mid feedback.

**Feedback Delay Time:** maximum time to wait for the feedback. If the feedback has not
arrived when it expires, the activity has failed (see section 6).

**Feedback Check Enable:** when disabled for a command, that command always behaves as
**Bypass**.

## 6. Faults

### 6.1 Fault types

| Fault | Condition |
|---|---|
| **Feedback timeout** | The commanded feedback has not arrived within Feedback Delay Time |
| **Multiple feedbacks** | More than one feedback is TRUE at the same time (e.g. engaged and disengaged together) |
| **Feedback mismatch** | A feedback for a different position is received than the one commanded (e.g. cmd 1 Engage, but the disengaged or mid feedback arrives) |
| **Position lost** | After Task Over, the feedback of the reached position drops and no other feedback comes within Feedback Delay Time |

**Mismatch rule:** the feedback that was already TRUE when the command started (the start position) is not a mismatch. A mismatch is raised when a feedback **other than** the commanded one **becomes** TRUE during the activity, or when, after Task Over, the position changes to a different feedback without a new command.

### 6.2 Fault enable condition

All fault types are generated **only if Fault Enable is ON** for the active command of that actuator. With Fault Enable OFF, no fault is generated (see 6.3).

### 6.3 Fault behavior

| Rule | Behavior |
|---|---|
| Fault enable ON | Fault is **latched**, all solenoid outputs for that ID turn **OFF**, Task Over = FALSE |
| Fault enable OFF, feedback timeout | No fault raised, solenoid outputs turn **OFF**, Task Over stays **FALSE** |
| Fault enable OFF, multiple / mismatch / position lost | Ignored, activity continues; Position[] shows Unknown when no feedback is TRUE |
| While faulted | The actuator **ignores all commands** until `Reset(ID)` |
| Reset | Clears the fault; the actuator waits for the next command change |
| Isolation | A fault on one actuator affects **only that actuator**. All other actuators keep running normally. |

Fault Enable is configured **per actuator, per command** (0, 1, 2). Fault numbers are listed in section 9.

## 6A. System Health

`Execute` takes a **SystemHealth** input (Bool), common to all actuators.

| SystemHealth | Behavior |
|---|---|
| TRUE | All actuators run normally |
| FALSE | The DLL **does nothing**: commands are not processed, timers do not run, and **all solenoid outputs turn OFF** |
| Back to TRUE | A running activity was cancelled (Task Over = FALSE); each actuator waits for the next command change, like after an interlock |

## 7. Task Over Bit

| Situation | Task Over |
|---|---|
| Activity running | FALSE |
| Activity completed | TRUE |
| Fault | FALSE (fault bit set) |
| Cmd = -1 | TRUE |

## 8. Configuration per Actuator ID

### 8.1 General

| Parameter | Type | Values |
|---|---|---|
| Actuator ID | U8 | 0–255 |
| Medium | Enum | Hydraulic, Pneumatic |
| Acting type | Enum | Single, Double |
| Feedback count | Enum | 0, 2, 3 |

### 8.2 Per command (separate values for cmd 0, 1 and 2)

| Parameter | Type | Unit | Notes |
|---|---|---|---|
| Solenoid On-Time | U32 | ms | Pulse length (double acting, cmd 0 / 1) |
| Feedback Delay Time | U32 | ms | Timeout for feedback |
| Feedback Mode | Enum | — | Bypass, Feedback only, Feedback + Time |
| Feedback Check Enable | Bool | — | OFF = Bypass |
| Fault Enable | Bool | — | OFF = no fault latched |
| Solenoid Mode | Enum | — | Pulse (default) or Hold until feedback (double acting, see 14.2) |

### 8.3 Extended settings per actuator

| Parameter | Type | Unit | Notes |
|---|---|---|---|
| Max Solenoid ON Time | U32 | ms | 0 = disabled (see 14.3) |
| Fault Type Enable | U8 bitmask | — | One bit per fault type n = 1–8, default all ON (see 14.4) |
| Interlock Latch | Bool | — | ON = interlock trip is latched as a fault (see 14.1) |
| Simulated Travel Time | U32 | ms | Per command, used only in simulation mode (see 14.8) |

## 9. Inputs and Outputs per Actuator (each loop)

**Inputs**

| Input | Type |
|---|---|
| Cmd | I8 (-1, 0, 1, 2) |
| Engaged feedback | Bool |
| Disengaged feedback | Bool |
| Mid feedback | Bool |
| Interlock | U16 interlock number (0 = OK; 1–65535 = active, force solenoids OFF, see 14.1) |
| Permissive | Bool (TRUE = new commands allowed, see 14.1) |

**Common inputs (one value for all actuators)**

| Input | Type | Meaning |
|---|---|---|
| SystemHealth | Bool | Section 6A |
| FaultReset | Bool | Rising edge clears the latched faults of **all** actuators (since 1.3.0; was an array). Single actuator: `Reset(ID)` |

**Outputs: the DLL returns arrays, one element per Actuator ID (index = ID, length 256)**

| Output array | Element type | Meaning |
|---|---|---|
| Engage[] | Bool | Engage solenoid output |
| Disengage[] | Bool | Disengage solenoid output |
| TaskOver[] | Bool | Task Over feedback (section 7) |
| SolenoidTimer[] | U32 (ms) | **Remaining** solenoid on-time, counts down to 0 (0 when idle) |
| FeedbackTimer[] | U32 (ms) | **Remaining** feedback delay time, counts down to 0 (0 when idle) |
| Position[] | U8 | Current position: 0 = Unknown, 1 = Disengaged, 2 = Engaged, 3 = Mid, 4 = Moving |
| TravelTime[] | U32 (ms) | Measured time from command start to feedback of the last completed activity (0 in Bypass mode) |
| CycleCount[] | U32 | Completed engage activities (see 14.5) |
| CommandError[] | U8 | Error of the last command for this actuator (error code, 0 = OK), e.g. PERMISSIVE_MISSING, POSITION_UNKNOWN |
| FaultID[] | U16 | Active fault, unique across all actuators (0 = no fault, see below) |

**Fault ID numbering: unique and incremental, based on the actuator number**

Each actuator owns 8 consecutive fault numbers:

```
FaultID = ID × 8 + n
n = 1 Engage timeout
    2 Disengage timeout
    3 Mid timeout
    4 Multiple feedbacks
    5 Feedback mismatch
    6 Position lost
    7 Max solenoid ON time exceeded
    8 Interlock trip (only if Interlock Latch = ON)
```

| Actuator ID | 1 Eng TO | 2 Dis TO | 3 Mid TO | 4 Multi FB | 5 Mismatch | 6 Pos lost | 7 Max ON | 8 Interlock |
|---|---|---|---|---|---|---|---|---|
| 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| 1 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 |
| 2 | 17 | 18 | 19 | 20 | 21 | 22 | 23 | 24 |
| … | … | … | … | … | … | … | … | … |
| 255 | 2041 | 2042 | 2043 | 2044 | 2045 | 2046 | 2047 | 2048 |

FaultID = 0 means no fault. Range 0–2048, element type U16. If several faults occur in the same cycle, the first one detected (lowest n) is latched.

## 10. Timing Diagrams

### 10.1 Engage, double acting, Feedback only — success

```
Cmd          ___/‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾   (0 → 1)
Engage sol.  ___/‾‾‾‾‾‾‾‾‾\____________   ON for Solenoid On-Time
Engaged FB   __________/‾‾‾‾‾‾‾‾‾‾‾‾‾‾
Task Over    ‾‾‾\______/‾‾‾‾‾‾‾‾‾‾‾‾‾‾   TRUE when feedback arrives
Fault        __________________________
```

### 10.2 Engage, Feedback only — timeout

```
Cmd          ___/‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾
Engage sol.  ___/‾‾‾‾‾‾‾‾‾\____________
Engaged FB   __________________________   never arrives
Task Over    ‾‾‾\______________________
Fault        _______________/‾‾‾‾‾‾‾‾‾   at Feedback Delay Time, latched
                 |<-- FB delay -->|
```

### 10.3 Mid from disengaged

```
Cmd          ___/‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾   (0 → 2)
Engage sol.  ___/‾‾‾‾‾‾‾‾‾‾\___________   ON until mid feedback
Mid FB       ______________/‾‾‾‾‾‾‾‾‾‾
Task Over    ‾‾‾\__________/‾‾‾‾‾‾‾‾‾‾
```

### 10.4 Single acting

```
Cmd          ___/‾‾‾‾‾‾‾‾‾‾‾\__________   1 ... 0
Solenoid     ___/‾‾‾‾‾‾‾‾‾‾‾\__________   ON as long as cmd = 1
```

## 11. DLL Functions (concept)

| Function | When | Purpose |
|---|---|---|
| `Init(count)` | Once at start | Create the library instance for `count` actuators (1–256) |
| `Configure(ID, settings)` | Once per actuator | Set the type and per-command parameters |
| `Execute(time_ms, SystemHealth, FaultReset, Cmd[], EngagedFB[], DisengagedFB[], MidFB[], Interlock[], Permissive[], Engage[], Disengage[], TaskOver[], SolenoidTimer[], FeedbackTimer[], Position[], TravelTime[], CycleCount[], FaultID[], CommandError[], FirstOutFaultID)` | Every loop | Run all configured actuators in one call; input and output arrays are indexed by Actuator ID, length = count. Unconfigured actuators output 0. |
| `Reset(ID)` | On operator request | Clear a latched fault |
| `ResetAll()` | On operator request | Clear latched faults on all actuators |
| `GetVersion()` | Any time | Return the DLL version (e.g. 1.0.0) |
| `SetCycleCount(ID, value)` | At start | Restore a saved cycle count |
| `SetSimulation(on)` | Any time | Turn simulation mode on/off for all actuators |
| `GetStatus(ID)` | Any time | Outputs of one actuator as of the last `Execute` |
| `Close()` | At shutdown | Release the library instance |

**Rules for every function**
- Returns an error code (0 = OK); never crashes into LabVIEW
- No memory allocation inside `Execute` (real-time safe)
- Time is passed in by LabVIEW, so tests are repeatable
- **Timer wrap-around:** the U32 ms time input may roll over (about every 49.7 days); all timers use wrap-safe subtraction and keep working
- **Start-up position:** on the first `Execute` after `Configure`, the DLL reads the feedback and sets Position[] (Disengaged / Engaged / Mid, or Unknown), so mid works immediately. No outputs are driven until a command change.
- **Config validation:** `Configure` rejects invalid settings with `INVALID_CONFIG`, for example:
  - Feedback mode Feedback only / Feedback + Time with feedback count 0
  - Mid settings on a single acting or 2-feedback actuator
  - Solenoid On-Time = 0 for a double acting command in Bypass / Feedback only mode
  - Feedback Delay Time = 0 when feedback is checked

## 12. Error Codes

| Code | Name | Meaning |
|---|---|---|
| 0 | OK | — |
| 1 | INVALID_ID | ID outside 0–255 or not configured |
| 2 | INVALID_CMD | Cmd not in -1, 0, 1, 2 |
| 3 | CMD_NOT_SUPPORTED | e.g. Mid on a single acting or 2-feedback actuator |
| 4 | INVALID_CONFIG | Parameter out of range |
| 5 | POSITION_UNKNOWN | Mid requested with unknown current position |
| 6 | NULL_POINTER | Null buffer passed from LabVIEW |
| 7 | PERMISSIVE_MISSING | Command change while Permissive = FALSE |
| 8 | ARRAY_SIZE | Array length does not match `count`, or `Init` count outside 1–256 |
| 9 | NOT_INITIALIZED | `Init` has not been called |
| 10 | INTERNAL_ERROR | Unexpected internal error; caught, LabVIEW is not affected |

## 14. Extended Features

### 14.1 Interlock and permissive (inputs per actuator)

| Input | Behavior |
|---|---|
| **Interlock = number ≠ 0** (DLL 2.0.0) | Interlock input is a **U16 interlock number** per actuator: 0 = OK, 1–65535 = the number of the interlock condition that is active (built in LabVIEW, e.g. the first active condition). All solenoids of that actuator turn OFF immediately, the running activity is cancelled, Task Over = FALSE. Commands are ignored while ≠ 0. The number is shown as **interlock source** (LVA_GetProbe) and written to the trace. |
| Interlock back to 0 | Actuator waits for the next command change |
| Interlock Latch = ON | The trip is also latched as fault n = 8 and needs a reset. The interlock source keeps **the number that caused the trip** until the fault reset (a reset while System Health is FALSE is ignored, 6A). |
| **Permissive = FALSE** | A new command is not started (error `PERMISSIVE_MISSING`). A running activity continues. |

### 14.2 Solenoid mode: Pulse or Hold (double acting)

| Mode | Behavior |
|---|---|
| Pulse | As section 4.1 (ON for Solenoid On-Time) |
| Hold until feedback | Solenoid stays ON until the commanded feedback arrives, or until the feedback timeout (fault) |

Feedback + Time mode is unchanged (solenoid ON for the full Feedback Delay Time). Not valid with feedback count 0 (`INVALID_CONFIG`).

### 14.3 Max solenoid ON time (coil protection)

If any solenoid of an actuator is ON continuously longer than Max Solenoid ON Time, it turns OFF and fault n = 7 is raised. Applies to single acting (cmd 1 held) and double acting. 0 = disabled.

### 14.4 Fault enable per fault type

A fault is generated only if **both** are ON:
- Fault Enable for the active command (section 8.2), **and**
- the Fault Type Enable bit for that fault type (section 8.3).

### 14.5 Cycle counter

CycleCount[] increments by 1 each time an **engage** activity completes. The DLL does not store it on disk; LabVIEW saves it and restores it with `SetCycleCount(ID, value)` at start.

### 14.6 First-out fault

`FirstOutFaultID` (U16, scalar output) holds the **first** fault that occurred since the last time no faults were active. It shows the root cause when many actuators trip together. It clears when all faults have been reset.

### 14.7 Configurable actuator count

`Init(count)` sets the number of actuators (1–256). All input and output arrays have length `count`. Fault ID numbering stays `ID × 8 + n`.

### 14.8 Simulation mode

With `SetSimulation(TRUE)`, the DLL ignores the feedback input arrays and generates the feedback itself: the commanded feedback becomes TRUE after the Simulated Travel Time for that command and the previous feedback goes FALSE. All other logic (timers, faults, Task Over) works as normal, so LabVIEW code can be tested without hardware. Simulated Travel Time longer than Feedback Delay Time produces a timeout fault, which can be used to test fault handling.

## 15. Position Sensor (DLL 1.1.0)

Actuators can have an analog **position sensor** (e.g. 4–20 mA or 0–10 V
transmitter). It is supported in the **same DLL** through **two additional
functions**. All existing functions stay unchanged.

### 15.1 Functions

| Function | Purpose |
|---|---|
| `ConfigureSensor(ID, settings, sensor settings)` | Same as `Configure`, plus the sensor settings (15.3) |
| `ExecuteSensor(...)` | Same as `Execute`, plus the sensor input and outputs (15.6). Can be used for all actuators, with or without sensor. |

`Init`, `Reset`, `ResetAll`, `GetStatus`, `SetCycleCount`, `SetSimulation`,
`GetVersion` and `Close` are shared. Calling `Configure` on an actuator removes
its sensor settings. Actuators without a sensor ignore `PositionRaw[]`.

### 15.2 Feedback source (per actuator)

| Source | Logic uses | Sensor used for |
|---|---|---|
| 0 Switches only | Limit switches (as sections 1–14) | Nothing (sensor ignored) |
| 1 Sensor only | Signals derived from the sensor (15.4) | Logic, display, sensor faults |
| 2 Sensor + switches | **Limit switches** (primary) | Display, sensor faults and switch/sensor disagreement check |

With source 1 or 2, Feedback count must be 2 or 3 (3 = mid position exists).

### 15.3 Sensor settings

All values are 32-bit: SGL (float) for analog values, U32 for the others.

| Parameter | Type | Example | Notes |
|---|---|---|---|
| Feedback Source | U32 | 1 | 0, 1 or 2 (15.2) |
| Raw at Disengaged | SGL | 4.0 | Raw value (mA / V) at 0 % stroke |
| Raw at Engaged | SGL | 20.0 | Raw value at 100 % stroke. May be lower than Raw at Disengaged (reversed sensor). Must differ. |
| Disengaged Limit | SGL % | 2.0 | Disengaged signal TRUE at or below this |
| Engaged Limit | SGL % | 98.0 | Engaged signal TRUE at or above this |
| Mid Center | SGL % | 50.0 | 3-position actuators only |
| Mid Window | SGL % | 3.0 | Mid signal TRUE within Mid Center ± Mid Window |
| Range Low | SGL % | -5.0 | Below this: sensor out of range (e.g. broken wire < 3.6 mA) |
| Range High | SGL % | 105.0 | Above this: sensor out of range |
| Out of Range Delay | U32 ms | 200 | Out of range must last this long before the fault |
| No Movement Distance | SGL % | 2.0 | Minimum movement expected ... |
| No Movement Time | U32 ms | 500 | ... within this time while a solenoid is ON. 0 = check disabled |
| Disagreement Delay | U32 ms | 300 | Source 2: switches and sensor must disagree this long before the fault |
| Sensor Fault Enable | U32 mask | 7 | Bit 0 out of range, bit 1 no movement, bit 2 disagreement |

**Validation (`INVALID_CONFIG`):** Raw at Disengaged = Raw at Engaged;
0 ≤ Disengaged Limit < Engaged Limit ≤ 100; for 3-position actuators the mid
window must lie between the two limits; Range Low < 0 and Range High > 100;
Feedback Source 1 or 2 with Feedback count 0.

### 15.4 Position and derived signals

```
Position % = (Raw - Raw at Disengaged) / (Raw at Engaged - Raw at Disengaged) x 100
```

| Derived signal | TRUE when |
|---|---|
| Disengaged | Position ≤ Disengaged Limit |
| Engaged | Position ≥ Engaged Limit |
| Mid (3-position only) | \|Position − Mid Center\| ≤ Mid Window |

**Hysteresis:** a derived signal that is TRUE stays TRUE until the position
leaves its limit by more than **1 %** (e.g. Engaged turns ON at 98 % and OFF
below 97 %). Without it, sensor noise makes the signal flicker when the
actuator stops right at a limit (closed-centre valve held until feedback).

While the sensor is out of range, all derived signals are FALSE and
Position[] shows Unknown. With source 1 the derived signals replace the limit
switch inputs, so all rules of sections 3–14 (feedback modes, timeouts,
mismatch, position lost, Task Over) apply unchanged.

### 15.5 Sensor faults

Reported in the new `SensorFault[]` output array. **FaultID numbering (section 9)
does not change.**

| SensorFault | Name | Condition |
|---|---|---|
| 0 | None | — |
| 1 | Out of range | Position outside Range Low … Range High for Out of Range Delay |
| 2 | No movement | During an activity, a solenoid is ON and the position moves less than No Movement Distance within No Movement Time (detects a jam before the feedback timeout) |
| 3 | Disagreement | Source 2 only: a limit switch and the matching derived signal differ for Disagreement Delay |

Behavior: same as other faults (section 6.3): **latched**, all solenoids of that
actuator **OFF**, Task Over FALSE, commands ignored until `Reset(ID)` /
`ResetAll` / fault reset input. Generated only if the bit in Sensor Fault Enable
is ON. Only that actuator is affected. `FirstOutFaultID` covers section 9 faults
only.

### 15.6 Additional inputs and outputs of `ExecuteSensor`

| Array | Direction | Type | Meaning |
|---|---|---|---|
| PositionRaw[] | Input | SGL | Raw sensor value (mA / V) |
| ActualPosition[] | Output | SGL % | Scaled position (0 when no sensor) |
| Speed[] | Output | SGL %/s | Position change per second, averaged over about 100 ms (+ toward engaged) |
| SensorFault[] | Output | U8 | Sensor fault code (15.5) |

New error code: none required (`INVALID_CONFIG`, `ARRAY_SIZE` and
`NULL_POINTER` cover the new functions).

### 15.7 Simulator

The plant model gets a sensor output (configurable range, noise) and new
injectable faults: sensor broken wire (out of range) and sensor stuck. The
dashboard shows Actual Position and Speed; new scenarios cover each sensor
fault.

### 15.8 Decisions

- Same DLL, separate functions; existing functions and FaultID numbering unchanged.
- Feedback source configurable per actuator: switches, sensor, or both with disagreement check.
- No setpoint positioning (only disengage / engage / mid). Can be added later as another function.
- Scaling from raw mA / V is done by the DLL.

## 16. Momentary Feedback (DLL 1.2.0)

For drives where the feedback is only a **short pulse**: e.g. an up/down
conveyor or lift with small **proximity sensors**. The carrier passes the
sensor, the output must stop **immediately** on the sensor edge, and the
carrier may **coast** past the sensor afterwards (normal). If the output is not
stopped, the carrier hits the mechanical stopper and overloads the motor.

### 16.1 Setting: Feedback Type (per command: disengage, engage, mid)

| Feedback Type | Value | Behavior |
|---|---|---|
| Continuous | 0 (default) | Feedback stays ON while at the position (sections 3–15) |
| Momentary | 1 | Stop on the sensor edge, then remember the position (16.2) |

New field `feedback_type` (U32) at the end of each command's settings.
**Note:** this makes `LvaCommandSettings` 32 bytes (was 28); update the
LabVIEW cluster.

**Validation (`INVALID_CONFIG`)**, Momentary requires:
- double acting (the two outputs drive the motor up / down);
- Feedback Check enabled and Feedback Mode = Feedback only;
- Solenoid Mode = Hold until feedback (engage / disengage; mid always holds).

### 16.2 Behavior

1. The output stays **ON until the target sensor turns ON**, and turns **OFF in
   the same cycle** the sensor is seen. Task Over = TRUE in the same cycle.
2. **Position is latched**: Position[] keeps showing the reached position after
   the sensor turns OFF (coasting). The **position lost** check is not used.
3. If the target sensor is already ON when the command starts, the command
   completes immediately and the output is **never switched ON**.
4. **Feedback Delay Time = maximum run time.** If the sensor edge is missed
   (sensor broken, pulse too short), the output turns OFF and the timeout fault
   is raised when the delay expires. Set it slightly above the normal travel
   time so the drive stops **before reaching the stopper**.
5. Mid uses the latched position to choose the direction (section 4.3); with
   an unknown position it searches, going down first (16.3).
6. Still active: multiple feedbacks fault, mismatch (another position's sensor
   turns ON during travel or after completion; the mid sensor passed between
   the end positions is not a mismatch), interlock, coil protection.
7. The sensor of the position being **left** is not a mismatch: after coasting
   past it, the carrier crosses it again when it reverses.

### 16.3 Mid search at start-up

After power-up the carrier may stand between sensors, so the position is
Unknown. For an actuator whose **mid command is Momentary**, a Mid command with
an unknown position (or while moving) **searches for mid, going down first**:

| Carrier was | What happens |
|---|---|
| Above mid | Runs down, stops on the mid sensor edge |
| Below mid | Runs down, reaches the bottom sensor first, **reverses up** in the same cycle and stops on the mid sensor edge |

- The bottom sensor seen during the search is not a mismatch.
- Feedback Delay Time (max run time) applies to each direction: it restarts when the search reverses.
- With Continuous mid feedback, Mid with an unknown position still returns `POSITION_UNKNOWN` (section 4.3).

### 16.4 Loop time requirement

The DLL sees the sensor only once per LabVIEW loop. The sensor must stay ON
for **at least 2 loop periods** at full speed:

| Loop period | Minimum sensor ON time |
|---|---|
| 10 ms | 20 ms |
| 50 ms | 100 ms |

Stop delay after the sensor turns ON: at most 1 loop period + output latency.
If the sensor ON time is shorter, read the sensor on FPGA / with a hardware
latch, or slow down before the position. **The DLL is not a safety function**:
protect the stopper and motor with hardwired limit switches or an overload relay.

## 17. Retry (DLL 1.4.0)

When a move fails, the DLL can try again automatically before raising the
fault (sticky valve, short pressure drop, slow start).

### 17.1 Settings (per command: disengage, engage, mid)

| Setting | Type | Example | Meaning |
|---|---|---|---|
| Retry Count | U32 | 2 | Extra attempts before the fault. 0 = no retry. Maximum 10. |
| Retry Delay | U32 ms | 500 | Pause with outputs OFF between attempts |

New fields `retry_count` and `retry_delay_ms` at the end of each command's
settings. **`LvaCommandSettings` is 40 bytes since 1.4.0** (was 32).

### 17.2 What is retried

| Failure | Retried |
|---|---|
| Feedback timeout (engage / disengage / mid) | **Yes**, except for Momentary commands (17.3) |
| No movement (position sensor, sensor fault 2) | **Yes** |
| Multiple feedbacks, mismatch, position lost, interlock, max solenoid ON time, sensor out of range, disagreement | **No**: immediate fault (wiring / sensor problem, repeating could cause damage) |

### 17.3 Momentary commands

A **timeout is not retried** for Momentary commands: after a missed end sensor
the carrier is already near the stopper, and running again in the same
direction would hit it. A no-movement failure (carrier did not move) is retried.

### 17.4 Behavior

```
attempt 1 -- fails --> outputs OFF -- Retry Delay --> attempt 2 -- fails --> ... --> last attempt fails --> FAULT
                                                           '-- feedback OK --> Task Over (no fault)
```

1. Every retry repeats the **same direction** with the full timing of a new
   attempt (solenoid on-time, feedback delay / max run time).
2. During the retry delay: outputs OFF, Task Over FALSE, Position Moving. If the
   commanded feedback arrives during the delay, the command completes.
3. Mismatch and multiple-feedback checks stay active during all attempts.
4. A new command, interlock, a fault or System Health FALSE cancels the retries.
5. The fault after the last attempt is the normal fault (section 6 / 15.5).

### 17.5 Outputs (`Execute` and `ExecuteSensor`, after `CommandError[]`)

| Array | Type | Meaning |
|---|---|---|
| RetryAttempt[] | U8 | Attempt of the current / last command: 0 = first try, 1 = first retry, ... |
| RetryTotal[] | U32 | Total retries since start (maintenance: a valve that needs retries is wearing out) |
| RetryWarning[] | U8 (Bool) | TRUE after any retry; stays TRUE until a fault reset (`FaultReset`, `Reset(ID)`, `ResetAll`) |

## 13. Decisions and Open Points

**Decided**
- Fault Enable = OFF and feedback never arrives: solenoids OFF, no fault, Task Over stays FALSE.
- Hydraulic-specific inputs (pump / pressure OK): not in v1.
- LabVIEW wrapper VIs and cluster layout: not now.

- Mid command with unknown position: do nothing and return `POSITION_UNKNOWN`.
- SystemHealth = FALSE: all solenoids OFF, nothing processed.
- Fault types: timeout, multiple feedbacks, feedback mismatch, position lost, all gated by Fault Enable.
- Feedback only completes on feedback; Feedback + Time keeps the solenoid ON for the full delay (debounce), Solenoid On-Time not used; not for mid.
- Added: position lost fault, config validation, start-up position, timer wrap-around, ResetAll + fault reset input, TravelTime[] output, GetVersion().
- Added (section 14): interlock/permissive, hold-until-feedback option, max solenoid ON time, fault enable per fault type, cycle counter, first-out fault, configurable actuator count, simulation mode.

- Command errors per actuator are returned in the `CommandError[]` output array; the return value of `Execute` only reports call errors.
- While travelling between disengaged and engaged on a 3-feedback actuator, the mid feedback is not a mismatch (the actuator passes through mid).
- After an interlock, a max solenoid ON trip, a timeout or system health FALSE, the reached position is no longer monitored (a single acting actuator springs back).

**Open**
- None.

## 18. Diagnostics: probe points and trace (DLL 1.5.0)

`LVA_Execute` is unchanged. After it, `LVA_GetProbe` returns for every actuator **where
it is in the cycle logic** (location ID), **what blocks it** (interlock ID) and **how
long it has been there** (ms). `LVA_GetTrace` returns the last 1024 events of all
actuators. Text functions give readable names for the HMI.

### 18.1 Location IDs

| ID | Location |
|---|---|
| 0001 | Not configured |
| 0010 | Idle, no command yet |
| 0020 | System not healthy: outputs OFF |
| 0030 | Fault latched: commands ignored |
| 0040 | Interlock active: solenoids forced OFF |
| 0050 | Waiting for a command change (start-up, after reset or interlock) |
| 1T01 | Command T: solenoid pulse running |
| 1T02 | Command T: solenoid ON until feedback |
| 1T03 | Command T: solenoid held (single acting) |
| 1T04 | Command T: solenoid OFF, waiting for feedback |
| 1T05 | Command T: retry pause |
| 1T06 | Command T: mid search, going down |
| 2001 | Task over: monitoring the position |
| 2002 | Position feedback lost: timer running |

T = 1 disengage, 2 engage, 3 mid (e.g. 1201 = engage, pulse running).

### 18.2 Interlock IDs

| ID | Reason |
|---|---|
| 0 | None |
| 1 | Interlock active (number in interlock source) |
| 2 | Permissive missing at the command change |
| 3 | System not healthy |
| 4 | Fault latched: waiting for fault reset |
| 5 | Waiting for a command change |
| 6 | Waiting for the target feedback |
| 7 | Retry pause |
| 8 | Last command invalid |
| 9 | Command not supported by this actuator type |
| 10 | Position unknown for this command |

### 18.3 Trace

Rows of 5 DBL: time (ms), actuator ID, location ID, event ID, value. Events: 1 command
changed (value = command), 2 location changed (value = location), 3 task over (value =
position), 4 fault raised (value = fault ID), 5 fault cleared, 6 retry started (value =
attempt), 7 command error (value = error code), 8 interlock reason changed (value =
reason ID), 9 interlock source changed (value = interlock number, 0 = cleared).

`LVA_GetProbe` also returns **interlock source** (U16 per actuator): the interlock number
that stops the actuator, or the latched one while fault 8 is active (DLL 2.0.0).

**Stuck detection:** an actuator whose time in location keeps growing in a 1xxx location
shows exactly which step it waits in, and the interlock ID says why.


## 19. Interlock number (DLL 2.0.0, breaking change)

- `interlock[]` in `LVA_Execute` / `LVA_ExecuteSensor` is now a **U16 array of interlock
  numbers**: 0 = OK, 1–65535 = active (was U8, TRUE = OK). In LabVIEW: change the array to
  U16 and wire 0 for OK (old code that wired 1 for OK would now trip interlock 1).
- `LVA_GetProbe` has a fifth array, **interlock_source** (U16): the interlock number that
  stops each actuator, or the latched one while fault 8 is active (until fault reset).
- Trace event 9 "interlock source" (value = interlock number, 0 = cleared), with the
  actuator ID and time.
