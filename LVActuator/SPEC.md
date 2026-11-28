# LVActuator DLL — Specification

**Version:** 1.0
**Status:** Approved and implemented in DLL version 1.0.0. C names of all functions are in `lvactuator.h`.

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
| Targets | Windows x86 / x64, Linux x64 (NI Linux RT qualification pending) |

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
| Fault reset | Bool (rising edge clears that actuator's latched fault) |
| Interlock | Bool (TRUE = OK; FALSE = force solenoids OFF, see 14.1) |
| Permissive | Bool (TRUE = new commands allowed, see 14.1) |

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
| `Execute(time_ms, SystemHealth, Cmd[], EngagedFB[], DisengagedFB[], MidFB[], FaultReset[], Interlock[], Permissive[], Engage[], Disengage[], TaskOver[], SolenoidTimer[], FeedbackTimer[], Position[], TravelTime[], CycleCount[], FaultID[], CommandError[], FirstOutFaultID)` | Every loop | Run all configured actuators in one call; input and output arrays are indexed by Actuator ID, length = count. Unconfigured actuators output 0. |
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
| **Interlock = FALSE** | All solenoids of that actuator turn OFF immediately, the running activity is cancelled, Task Over = FALSE. Commands are ignored while FALSE. |
| Interlock back to TRUE | Actuator waits for the next command change |
| Interlock Latch = ON | The trip is also latched as fault n = 8 and needs a reset |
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
