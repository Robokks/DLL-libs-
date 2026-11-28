# LVActuator DLL — Specification

**Version:** 0.1 (draft for review)
**Status:** Awaiting approval. No code is written until this spec is approved.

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
| Actuator count | 256 (ID 0–255) |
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
| Unknown / Mid | No action | Task Over = TRUE immediately if already at mid; otherwise error `POSITION_UNKNOWN` |

Solenoid On-Time does **not** apply to the mid command.

## 5. Feedback Modes

Configured **per actuator, per command** (0, 1, 2).

| Mode | Activity is completed when |
|---|---|
| **Bypass** | The time set as Solenoid On-Time has elapsed. Feedback is not checked. |
| **Feedback only** | The matching feedback signal becomes TRUE. |
| **Feedback + Time** | The matching feedback signal is TRUE **and** the feedback delay time has elapsed. |

Matching feedback: Engage → engaged feedback, Disengage → disengaged feedback,
Mid → mid feedback.

**Feedback Delay Time:** maximum time to wait for the feedback. If the feedback has not
arrived when it expires, the activity has failed (see section 6).

**Feedback Check Enable:** when disabled for a command, that command always behaves as
**Bypass**.

## 6. Faults

| Rule | Behavior |
|---|---|
| Trigger | Feedback not received within Feedback Delay Time |
| Fault enable ON | Fault is **latched**, all solenoid outputs for that ID turn **OFF**, Task Over = FALSE |
| Fault enable OFF | No fault raised, solenoid outputs turn **OFF**, Task Over stays **FALSE** |
| While faulted | The actuator **ignores all commands** until `Reset(ID)` |
| Reset | Clears the fault; the actuator waits for the next command change |
| Isolation | A fault on one actuator affects **only that actuator**. All other actuators keep running normally. |

Each fault reports which command caused it:

| Fault bit | Meaning |
|---|---|
| `FAULT_ENGAGE` | Engaged feedback not received in time |
| `FAULT_DISENGAGE` | Disengaged feedback not received in time |
| `FAULT_MID` | Mid feedback not received in time |

Fault Enable is configured **per actuator, per command** (0, 1, 2).

## 6A. System Health

`Execute` takes a **SystemHealth** input (Bool), common to all actuators.

| SystemHealth | Behavior |
|---|---|
| TRUE | All actuators run normally |
| FALSE | The DLL **does nothing**: commands are not processed, timers do not run, and outputs keep their previous values *(to confirm: or all solenoids OFF?)* |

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

## 9. Inputs and Outputs per Actuator (each loop)

**Inputs**

| Input | Type |
|---|---|
| Cmd | I8 (-1, 0, 1, 2) |
| Engaged feedback | Bool |
| Disengaged feedback | Bool |
| Mid feedback | Bool |

**Outputs: the DLL returns arrays, one element per Actuator ID (index = ID, length 256)**

| Output array | Element type | Meaning |
|---|---|---|
| Engage[] | Bool | Engage solenoid output |
| Disengage[] | Bool | Disengage solenoid output |
| TaskOver[] | Bool | Task Over feedback (section 7) |
| SolenoidTimer[] | U32 (ms) | **Remaining** solenoid on-time, counts down to 0 (0 when idle) |
| FeedbackTimer[] | U32 (ms) | **Remaining** feedback delay time, counts down to 0 (0 when idle) |
| Position[] | U8 | Current position: 0 = Unknown, 1 = Disengaged, 2 = Engaged, 3 = Mid, 4 = Moving |
| FaultID[] | U16 | Active fault, unique across all actuators (0 = no fault, see below) |

**Fault ID numbering: unique and incremental, based on the actuator number**

Each actuator owns 3 consecutive fault numbers:

```
FaultID = ID × 3 + n      n = 1 Engage timeout, 2 Disengage timeout, 3 Mid timeout
```

| Actuator ID | Engage timeout | Disengage timeout | Mid timeout |
|---|---|---|---|
| 0 | 1 | 2 | 3 |
| 1 | 4 | 5 | 6 |
| 2 | 7 | 8 | 9 |
| … | … | … | … |
| 255 | 766 | 767 | 768 |

FaultID = 0 means no fault. Range 0–768, so the element type is U16.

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
| `Init()` | Once at start | Create the library instance for 256 actuators |
| `Configure(ID, settings)` | Once per actuator | Set the type and per-command parameters |
| `Execute(time_ms, SystemHealth, Cmd[], EngagedFB[], DisengagedFB[], MidFB[], Engage[], Disengage[], TaskOver[], SolenoidTimer[], FeedbackTimer[], Position[], FaultID[])` | Every loop | Run all configured actuators in one call; input and output arrays are indexed by Actuator ID |
| `Reset(ID)` | On operator request | Clear a latched fault |
| `GetStatus(ID)` | Any time | Position, active fault, running timers |
| `Close()` | At shutdown | Release the library instance |

**Rules for every function**
- Returns an error code (0 = OK); never crashes into LabVIEW
- No memory allocation inside `Execute` (real-time safe)
- Time is passed in by LabVIEW, so tests are repeatable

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

## 13. Decisions and Open Points

**Decided**
- Fault Enable = OFF and feedback never arrives: solenoids OFF, no fault, Task Over stays FALSE.
- Hydraulic-specific inputs (pump / pressure OK): not in v1.
- LabVIEW wrapper VIs and cluster layout: not now.

**Open**
1. Mid command when the current position is unknown: do nothing and return `POSITION_UNKNOWN` (proposed)?
2. SystemHealth = FALSE: keep previous outputs, or turn all solenoids OFF?
