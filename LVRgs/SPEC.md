# LVRgs – Robotic Gear Shifter block (specification draft v0.2)

**Status:** draft v0.2 for approval (decisions of section 10 included). Nothing implemented yet.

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
| Z | Third axis (height); its move is divided equally over the path steps (section 5.3) |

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
| Target gear ID | 1–12, −1 R1, −2 R2, 0 neutral |
| Target range | 0 low / 1 high (for neutral; for a gear it must match the table, else fault) |
| Start | Rising edge starts the shift |
| Stop | Stops at the current position (velocity 0), shift aborted |
| Fault reset | Clears a latched fault |
| Actual X, Y, Z | Feedback from the servos, mm |
| Tolerance X, Y, Z | In-position window per axis, mm |
| Time | ms counter (roll-over safe), for the step timeout |

| Output | Meaning |
|---|---|
| Position index | Table row of the position being approached (1–16), 0 = intermediate point |
| Step / step count | Current step of the planned path and total steps |
| X, Y, Z position | Commanded target of the current step, mm |
| X, Y, Z velocity | Per axis, mm/s, so all axes arrive together (section 5.4) |
| Current gear ID / range | Last confirmed position (from table match), unknown = −99 |
| Busy, In position, Done | Status bits |
| Fault code | 0 none; invalid gear, gear disabled, range mismatch, step timeout, start position unknown |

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
- **Start position unknown** (actual position matches no table row within tolerance):
  setting **A (default): fault**, nothing moves; the operator jogs the robot to a gear or
  neutral. Setting **B: recovery**: move along the shift axis only, at the disengage
  speed, to the neutral line of the current select position, then continue normally.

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

A step is done when |actual − target| ≤ tolerance on all three axes. Not reached within
the step timeout → fault, outputs hold the last position, velocity 0.

## 6. Configuration (one cluster, all DBL)

Shift axis (0 = X, 1 = Y), 16 table rows (enabled, range, X, Y, Z, curve point count,
4 × curve X / Y, engage speed), neutral-to-neutral point count + 4 × X / Y, speeds of the
three phases, maximum speed per axis, step timeout, start-position behaviour (A / B).

## 7. Functions (concept)

`RGS_Init`, `RGS_Configure(config)`, `RGS_Execute(inputs…, outputs…)` once per loop,
`RGS_GetPath` (planned steps, for display), `RGS_Close`, `RGS_GetVersion`.

## 8. Faults (latched until fault reset)

Invalid gear ID, gear disabled, range mismatch, start position unknown, step timeout,
configuration invalid.

## 9. Formula Node version

Path calculation only (stateless): from current gear + target gear → list of steps
(index, X, Y, Z, velocity). LabVIEW steps through the list and checks in-position.

## 10. Decisions

1. Up to 4 curve points per gear: enough.
2. Start position unknown: setting, default A = fault (no movement); B = recovery along the
   shift axis to the neutral line.
3. Speeds: one common set (disengage, select, engage) plus optional engage speed per gear.
4. Positions only (no lever force / torque).
5. Neutral to neutral on a range change: straight line, optional up to 4 points.
