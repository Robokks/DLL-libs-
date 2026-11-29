# LVRgs – Robotic Gear Shifter block (specification v1.0)

**Status:** v1.0, all questions answered (section 10). Implementation in progress.

## 1. Purpose

A robot with three servo axes (X, Y, Z) shifts the gear lever of a transmission under test.
LabVIEW gives the **target gear** (gear ID + range); the block plans the path from the
current gear through neutral to the target gear, and every cycle outputs the **position
index, X/Y/Z position and X/Y/Z velocity** for the servo drives, checking each step
against the actual positions.

One robot per DLL instance. Delivered as a **DLL** (Windows, Linux, NI Linux RT) and as a
**Formula Node** (path calculation only, see section 9).

## 2. Axes

| Setting | Meaning |
|---|---|
| Shift axis | Axis that moves the lever **into / out of** gear: X or Y (rig setting) |
| Select axis | Axis that moves **across the gate**: the other one of X / Y |
| Z | Gripper axis: **Z = 0 = lifted** (lever free), table Z = engaged on the lever. Its move is divided equally over the path steps (section 5.3) |

Type A gearbox: Y = shift, X = select. Type B: X = shift, Y = select.

## 3. Position table

One row per position, **16 rows**:

| Row | Gear ID | Position |
|---|---|---|
| 1–12 | 1 … 12 | Forward gears (as many as the gearbox has) |
| 13 | −1 | Reverse R1 |
| 14 | −2 | Reverse R2 (optional) |
| 15 | 0 + low range | Neutral low (N-L) |
| 16 | 0 + high range | Neutral high (N-H) |

Each row:

| Field | Meaning |
|---|---|
| Enabled | 0 / 1 (gear exists on this gearbox) |
| Range | 0 = low, 1 = high (fixed per gear, e.g. 1–5 low, 6–12 high) |
| X, Y, Z | Engaged position, mm |
| Curve points (0–4) | Optional intermediate X, Y points between the gate neutral and the engaged position, for curved paths |
| Engage speed | Optional per gear, mm/s; 0 = common engage speed |

**Gate neutral point** of a gear = its select coordinate, the shift coordinate of the
neutral of its range, and that neutral's Z. So opposite gears in one gate (e.g. 1 and 2)
share a gate neutral point, and **different lengths** (1 → N 20 mm, N → 2 50 mm) follow
directly from the table positions.

## 4. Inputs and outputs per cycle

| Input | Meaning |
|---|---|
| Mode | 0 = Auto (gear ID based), 1 = Manual (set positions) |
| Target gear ID | Auto: 1–12, −1 R1, −2 R2, 0 neutral |
| Target range | 0 low / 1 high (for neutral; for a gear it must match the table, else fault) |
| Set X, Y, Z | Manual: target position, mm |
| Start | Rising edge starts the shift (Auto) or the move to the set position (Manual) |
| Stop | Stops at the current position (velocity 0), shift aborted |
| Fault reset | Clears a latched fault |
| Home | Rising edge starts homing (section 5.6), e.g. after power down or manual movement |
| Operator ack | Operator confirms the lever is in neutral by hand (homing step 4) |
| Last range | Range before power down (0 low / 1 high), kept by LabVIEW (file / retain) |
| Actual X, Y, Z | Feedback from the servos, mm |
| Tolerance X, Y, Z | In-position window per axis, mm |
| Actual torque X, Y, Z | From the servo drives, in % of rated torque **or** Nm: the limits must use the same unit (unit setting for display) |
| Time | ms counter (roll-over safe), for the step timeout |

| Output | Meaning |
|---|---|
| Position index | Table row of the position being approached (1–16), 0 = intermediate point |
| Step / step count | Current step of the planned path and total steps |
| X, Y, Z position | Commanded target of the current step, mm |
| X, Y, Z velocity | Per axis, mm/s, so all axes arrive together (section 5.4) |
| Torque limit X, Y, Z | Per axis for the drives, % (section 5.8) |
| Retry count / total retries | Retries of the current shift / since configuration |
| Current gear ID / range | Last confirmed position (from table match), unknown = −99 |
| Busy, In position, Done | Status bits |
| Home done | Homing steps 1–2 finished: waiting for the operator to set neutral and acknowledge |
| Homed | Homing complete; gear commands are accepted |
| State | 0 not homed, 1 homing, 2 waiting for operator, 3 engaging Z, 4 ready, 5 shifting, 6 fault |
| Fault code | 0 none; invalid gear, gear disabled, range mismatch, step timeout, homing required |

## 5. Path planning

### 5.1 Sequence

```
current gear ──► its gate neutral ──► [own neutral ──► other neutral] ──► target gate neutral ──► target gear
                  (disengage)          (only on a range change)             (select)               (engage)
```

- **Same gate** (e.g. 1 → 2): no select move: disengage → engage through the shared gate
  neutral.
- **Range change** (target range ≠ current range): the path passes through the current
  neutral and then the other neutral (N-L ↔ N-H): a straight line, or through up to 4
  optional neutral-to-neutral points (configuration).
- **Curve points** are followed in order on engage and in reverse order on disengage.
- **Not homed** (after power-up, power down or a fault that loses the position): gear
  commands are rejected with fault "homing required"; nothing moves until homing
  (section 5.6) is done.

### 5.2 Phases and speeds

| Phase | Speed setting |
|---|---|
| Disengage (gear → gate neutral) | mm/s |
| Select (across the gate, neutral changes) | mm/s |
| Engage (gate neutral → gear) | mm/s; a gear's own engage speed replaces it when set |

### 5.3 Z movement

When the Z of the start and end of a phase differ, the Z change is **divided equally**
over the steps of that phase (each curve point / step gets the same Z increment).

### 5.4 Velocity

For each step: time T = longest axis distance ÷ phase speed (also limited by each axis'
maximum speed); velocity per axis = that axis' distance ÷ T. All axes arrive together
(straight line in X/Y/Z). Acceleration is left to the servo drive.

### 5.5 Step done

A step is done when |actual − target| ≤ tolerance on all three axes. Allowed time per step
= **expected move time** (distance ÷ velocity) **+ step timeout** (margin), so long slow
moves do not time out. Not reached in time → retry (Auto) or fault.

### 5.6 Homing (after power down or manual movement)

| Step | Robot | Signal |
|---|---|---|
| 1 | **Z moves to 0** (gripper lifted, lever free); X, Y stand still | Home = 1 starts it |
| 2 | **X, Y move to the home position**: the configured home X / Y, or the neutral X / Y of the last range (setting) | |
| 3 | Stops | **Home done = 1** (ack to the PC) |
| 4 | Operator moves the gear lever to neutral by hand and acknowledges | **Operator ack** input |
| 5 | X, Y move to the neutral X / Y of the last range (if not there yet), then **Z moves down to the neutral Z**: the gripper engages the lever | |
| 6 | Current position = neutral of the last range | **Homed = 1**, ready for gear commands |

Homing speed: its own setting (slow). Each homing step uses the step timeout and the
in-position tolerances; a timeout gives a fault and homing must be restarted. Stop aborts
homing (state = not homed).

### 5.7 Auto / Manual

| Mode | Movement |
|---|---|
| Auto | Gear ID + range → planned path (sections 5.1–5.5) |
| Manual | Set X / Y / Z → one straight move to that position at the manual speed, all axes arriving together |

- Manual: no gear path or gear checks; the set position must be inside the software
  limits (min / max per axis), otherwise fault "outside limits" and no movement.
- A mode change is accepted only when not busy (robot standing still).
- Manual → Auto (setting): **A (default)** homing always required; **B** if the actual
  position matches a table position (gear or neutral) within the tolerances, that becomes
  the current gear, otherwise homing required.
- Homing (5.6) and Stop work in both modes.

### 5.8 Torque limit

- Output: torque limit per axis for the drives, configured **per phase** (disengage,
  select, engage, homing, manual), %.
- Monitoring: an axis whose actual torque stays above its limit longer than the
  **torque filter time** (e.g. 50 ms) makes the step **blocked** (e.g. synchronizer not
  letting the gear in).

### 5.9 Retry

On a blocked step or a step timeout in Auto:

1. Stop (velocity 0).
2. Move back to the start point of the phase (engage: gate neutral point; disengage: the
   engaged position; select: the gate neutral it started from).
3. Wait the **retry delay** (e.g. 500 ms).
4. Repeat the phase, at **retry speed %** of the phase speed (e.g. 50 %).
5. After **retry count** retries (default 3, 0 = no retry): fault "engage failed" /
   "disengage failed" / "select failed"; the robot stays at the start point of the phase.

Retry count of the current shift and the total since configuration are outputs. Manual
and homing moves are not retried (fault directly).

## 6. Configuration (one cluster, all DBL)

Shift axis (0 = X, 1 = Y), 16 table rows (enabled, range, X, Y, Z, curve point count,
4 × curve X / Y, engage speed), neutral-to-neutral point count + 4 × X / Y, speeds of the
three phases, maximum speed per axis, step timeout, manual speed, software limits
min / max per axis, torque limit per axis and phase, torque filter time, retry count,
retry delay, retry speed %, manual → auto mode (A / B), homing: home X / Y, home mode
(fixed home position / last-range neutral), homing speed.

## 7. Functions (concept)

`RGS_Init`, `RGS_Configure(config)`, `RGS_Execute(inputs…, outputs…)` once per loop,
`RGS_GetPath` (planned steps, for display), `RGS_Close`, `RGS_GetVersion`.

## 8. Faults (latched until fault reset)

Invalid gear ID, gear disabled, range mismatch, homing required, step timeout,
outside limits (manual), engage / disengage / select failed (after retries),
configuration invalid.

**Fault reset (Auto)** decides from the actual position:

| Lever after the fault | Result |
|---|---|
| On a table position (gear or neutral, within tolerance) | Ready, that gear is current |
| Where the faulted shift left it (within tolerance of the fault position) | Ready, gear unknown; the next shift first goes back to neutral (disengage from that lane), then selects and engages; event 82 |
| Moved since the fault, or homing was running | Not homed: homing required (interlock 20) |

**Position watch:** while idle in Auto and homed, the lever must stay within the
tolerance of the position the DLL left it at. If any axis leaves it (lever pushed by
hand, servo off), Homed = 0 at once and event 83 (value = axis 1..3) is logged.

## 9. Formula Node version

Path calculation only (stateless): from current gear + target gear → list of steps
(index, X, Y, Z, velocity). LabVIEW steps through the list and checks in-position.

## 10. Decisions

1. Up to 4 curve points per gear: enough.
2. Unknown position (power down, manual movement): homing procedure of section 5.6;
   gear commands need Homed = 1.
3. Speeds: one common set (disengage, select, engage) plus optional engage speed per gear.
4. ~~Positions only~~: replaced by decision 7.
5. Neutral to neutral on a range change: straight line, optional up to 4 points.
6. Auto / Manual mode (section 5.7); Manual → Auto: homing (A, default) or position match (B).
7. Torque limit per axis and phase (5.8) and retry (5.9). This replaces "positions only" (decision 4).
8. Torque unit % or Nm (limits in the same unit). Retry for all phases; count, delay and
   speed configurable (defaults 3, 500 ms, 50 %).

## 11. Diagnostics (probe points, interlock IDs, trace)

Every cycle the output cluster shows **where the DLL is** and **what blocks it**:

| Output | Meaning |
|---|---|
| Location ID | Code point being executed / waited at (table below) |
| Interlock ID | Condition currently blocking progress, 0 = none |
| Time in location, ms | Time since the location last changed (stuck detection) |
| Last event ID | Last event written to the trace |

### 11.1 Location IDs

| ID | Location |
|---|---|
| 0001 | Not configured |
| 0010 | Not homed, idle |
| 0020 | Ready, idle (Auto) |
| 0021 | Ready, idle (Manual) |
| 0030 | Fault latched |
| 0040 | Stopped |
| 1101 | Homing 1: Z to 0 |
| 1102 | Homing 2: X / Y to home |
| 1103 | Homing 3: waiting for operator (lever to neutral + ack) |
| 1104 | Homing 4: X / Y to neutral of the last range |
| 1105 | Homing 5: Z down, engaging the lever |
| 21nn | Auto: disengage, step nn |
| 22nn | Auto: select, step nn |
| 23nn | Auto: engage, step nn |
| 2501 | Retry: returning to the phase start point |
| 2502 | Retry: waiting for the retry delay |
| 3001 | Manual move |

### 11.2 Interlock IDs

| ID | Reason |
|---|---|
| 1 / 2 / 3 | X / Y / Z not in position |
| 11 / 12 / 13 | X / Y / Z torque above limit (filter running) |
| 20 | Not homed |
| 21 | Waiting for operator ack |
| 22 | Waiting for the retry delay |
| 30 | Start ignored: busy |
| 31 | Mode change ignored: busy |
| 32 | Stop active |
| 40 | Fault latched: waiting for fault reset |

### 11.3 Trace

Ring buffer of the last **256 events** in the DLL: time (ms), location ID, event ID, value.
Read with `RGS_GetTrace(buffer, size, count)`; newest last. Events: start accepted /
rejected, step reached, step timeout, torque blocked, retry started, phase failed, homing
steps, operator ack, mode change, stop, fault, fault reset, configuration.

### 11.4 Texts

`RGS_GetLocationText`, `RGS_GetInterlockText`, `RGS_GetEventText`, `RGS_GetFaultText`
return readable text for the HMI.
