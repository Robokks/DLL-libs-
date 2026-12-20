# RGS array map: Inputs (21 DBL), Outputs (28 DBL), Config (293 DBL)

Index definitions of the flat DBL arrays that `RGS Execute Arrays.vi` and `RGS Configure.vi`
pass to the DLL. Source of truth: `LVRgs/lvrgs.h` (`RgsInputs`, `RgsOutputs`, `RgsConfig`).
Every value is a DBL. Flags are 0 / 1. Indexes are zero-based (LabVIEW Index Array).

Typed access: `RGS Inputs.ctl` / `RGS Outputs.ctl` / `RGS Config.ctl` (library folder
Controls); `RGS Pack Inputs.vi`, `RGS Unpack Outputs.vi` and `RGS Pack Config.vi` convert
between the typedefs and these arrays.

## Inputs array: 21 DBL (`RgsInputs`, written every cycle)

| Index | Field (C) | Typedef element | Unit / values | Note |
|---|---|---|---|---|
| 0 | `mode` | Mode | 0 Auto, 1 Manual | |
| 1 | `target_gear` | Target Gear | 1..12, -1 R1, -2 R2, 0 neutral | enum index mapped by Pack Inputs |
| 2 | `target_range` | Target Range | 0 Low, 1 High, 2 Default | `RGS Target Range.ctl`. Gear N (0): 0 = N-L, 1 = N-H, 2 = default neutral N-D (fault 2 when N-D is disabled). A gear: 0 / 1 must match its table range (else fault 3), 2 = take the table range |
| 3 | `set_position[0]` | Manual Set Position X | mm | Manual mode only |
| 4 | `set_position[1]` | Manual Set Position Y | mm | Manual mode only |
| 5 | `set_position[2]` | Manual Set Position Z | mm | Manual mode only |
| 6 | `start` | Start | 0 / 1 level | rising edge starts a shift (Auto) or a move (Manual) |
| 7 | `stop` | Stop | 0 / 1 level | 1 = abort motion, velocity 0 |
| 8 | `fault_reset` | Fault Reset | 0 / 1 level | rising edge clears a latched fault |
| 9 | `home` | Home | 0 / 1 level | rising edge starts homing |
| 10 | `operator_ack` | Operator Ack | 0 / 1 level | rising edge: operator confirms lever in neutral |
| 11 | `last_range` | Last Range Before Power Down | 0 Low, 1 High (never 2) | used by homing mode "last-range neutral" |
| 12 | `actual[0]` | Actual Position X | mm | from the X servo drive |
| 13 | `actual[1]` | Actual Position Y | mm | from the Y servo drive |
| 14 | `actual[2]` | Actual Position Z | mm | from the Z servo drive |
| 15 | `tolerance[0]` | Tolerance X | mm | in-position window, e.g. 0.2 |
| 16 | `tolerance[1]` | Tolerance Y | mm | |
| 17 | `tolerance[2]` | Tolerance Z | mm | |
| 18 | `torque[0]` | Actual Torque X | % or Nm (as the limits) | from the X drive |
| 19 | `torque[1]` | Actual Torque Y | % or Nm | |
| 20 | `torque[2]` | Actual Torque Z | % or Nm | |

Pass **levels** on 6..10. The DLL detects the edges itself, so do not add edge detection in LabVIEW.

## Outputs array: 28 DBL (`RgsOutputs`, written by the DLL every cycle)

| Index | Field (C) | Typedef element | Unit / values | Note |
|---|---|---|---|---|
| 0 | `position_index` | Position Index | 1..16 table row being approached, 17 = default neutral N-D, 0 intermediate point | |
| 1 | `step` | Step | 1.. current step, 0 idle | highlight row of the planned path |
| 2 | `step_count` | Step Count | steps of the current motion | |
| 3 | `position[0]` | Commanded Position X | mm | target for the X drive |
| 4 | `position[1]` | Commanded Position Y | mm | |
| 5 | `position[2]` | Commanded Position Z | mm | |
| 6 | `velocity[0]` | Velocity X | mm/s | velocity for the X drive |
| 7 | `velocity[1]` | Velocity Y | mm/s | |
| 8 | `velocity[2]` | Velocity Z | mm/s | |
| 9 | `torque_limit[0]` | Torque Limit X | % or Nm | for the X drive |
| 10 | `torque_limit[1]` | Torque Limit Y | % or Nm | |
| 11 | `torque_limit[2]` | Torque Limit Z | % or Nm | |
| 12 | `current_gear` | Current Gear | 1..12, -1 R1, -2 R2, 0 N (any neutral), **-99 unknown** | |
| 13 | `current_range` | Current Range | 0 Low, 1 High, 2 at the default neutral N-D (gear 0), **-1 unknown** | with gear 0: 0 = N-L, 1 = N-H, 2 = N-D |
| 14 | `busy` | Busy | 0 / 1 | motion active |
| 15 | `in_position` | In Position | 0 / 1 | actual within tolerance of commanded |
| 16 | `done` | Done | 0 / 1 | last shift / move finished |
| 17 | `home_done` | Home Done | 0 / 1 | homing steps 1-2 finished, waiting for the operator |
| 18 | `homed` | Homed | 0 / 1 | homing complete |
| 19 | `state` | State | 0 Not Homed, 1 Homing, 2 Waiting For Operator, 3 Engaging Z, 4 Ready, 5 Moving, 6 Fault | `RGS State.ctl` |
| 20 | `fault_code` | Fault Code | 0 none, 1..10 (table below) | text: `RGS Get Fault Text.vi` |
| 21 | `retry_count` | Retry Count | retries of the current shift | |
| 22 | `total_retries` | Total Retries | retries since configuration | |
| 23 | `phase` | Phase | 0 None, 1 Disengage, 2 Select, 3 Engage, 4 Homing, 5 Manual | `RGS Phase.ctl` |
| 24 | `location` | Location ID | diagnostics (SPEC.md 11.1) | text: `RGS Get Location Text.vi` |
| 25 | `interlock` | Interlock ID | diagnostics (SPEC.md 11.2), 0 none | text: `RGS Get Interlock Text.vi` |
| 26 | `location_time_ms` | Time In Location | ms | |
| 27 | `last_event` | Last Event ID | diagnostics (SPEC.md 11.3) | text: `RGS Get Event Text.vi` |

Faults and interlocks are **outputs**, never LabVIEW errors.

### Fault codes (output 20)

| Code | Fault |
|---|---|
| 0 | No fault |
| 1 | Invalid gear ID |
| 2 | Gear not enabled in the table (also N + range 2 with the default neutral N-D disabled) |
| 3 | Target range does not match the gear's range |
| 4 | Homing required |
| 5 | Step not reached within the step timeout |
| 6 | Manual position outside the software limits |
| 7 | Disengage failed after all retries |
| 8 | Select failed after all retries |
| 9 | Engage failed after all retries |
| 10 | Torque above the limit |

## Config array: 293 DBL (`RgsConfig`, passed once by `RGS Configure.vi`)

DLL 0.2.0 appended the default neutral N-D at 289..292; offsets 0..288 are unchanged from the 289-DBL version 0.1.

| Index | Field | Unit / values |
|---|---|---|
| 0 | `shift_axis` | 0 = X (select Y), 1 = Y (select X) |
| 1..240 | `rows[16]`, 15 DBL each | row r (0-based) starts at 1 + 15·r; order 1..12, R1, R2, N-L, N-H |
| 241 | `neutral_curve_count` | 0..4 |
| 242..249 | `neutral_curve` | x0, y0 .. x3, y3, mm (N-L → N-H) |
| 250 | `speed_disengage` | mm/s |
| 251 | `speed_select` | mm/s |
| 252 | `speed_engage` | mm/s (common engage speed) |
| 253..255 | `max_speed` X, Y, Z | mm/s |
| 256 | `step_timeout_ms` | ms |
| 257 | `manual_speed` | mm/s |
| 258..260 | `limit_min` X, Y, Z | mm |
| 261..263 | `limit_max` X, Y, Z | mm |
| 264..278 | `torque_limit` | index 264 + 3·phase + axis; phases disengage, select, engage, homing, manual; 0 = not monitored |
| 279 | `torque_filter_ms` | ms |
| 280 | `torque_unit` | 0 %, 1 Nm (display only) |
| 281 | `retry_count` | 0..10 |
| 282 | `retry_delay_ms` | ms |
| 283 | `retry_speed_pct` | 1..100 % |
| 284 | `manual_to_auto` | 0 homing required, 1 continue from a matched row |
| 285 | `home_mode` | 0 home X / Y, 1 neutral of the last range, 2 default neutral N-D (needs 289 = 1) |
| 286 | `home_x` | mm |
| 287 | `home_y` | mm |
| 288 | `homing_speed` | mm/s |
| 289 | `neutral_default_enabled` | 1 = default neutral N-D exists (gear 0 + target range 2) |
| 290 | `neutral_default_x` | N-D X, mm (any finite value) |
| 291 | `neutral_default_y` | N-D Y, mm |
| 292 | `neutral_default_z` | N-D Z, gripper engaged, mm |

### One gear row: 15 DBL (offset inside the row)

| Offset | Field | Unit / values |
|---|---|---|
| 0 | `enabled` | 1 = position exists |
| 1 | `range` | 0 Low, 1 High |
| 2, 3, 4 | `x`, `y`, `z` | engaged position, mm |
| 5 | `curve_count` | 0..4 |
| 6..13 | `curve` | x0, y0 .. x3, y3, mm, from the gate neutral towards the gear |
| 14 | `engage_speed` | mm/s, 0 = common engage speed |

Row index r (0-based): 0..11 = gears 1..12, 12 = R1, 13 = R2, 14 = N-L, 15 = N-H.
Example: gear 1 X is config[1 + 15·0 + 2] = config[3]; R1 Z is config[1 + 15·12 + 4] = config[185].

## Diagnostics arrays

| VI | Array | Columns |
|---|---|---|
| `RGS Get Trace.vi` | count × 4 | time (ms), location ID, event ID, value (oldest first; max 256 rows) |
| `RGS Get Path.vi` | count × 5 | x, y, z (mm), phase (0 start point, 1..5 as output 23), table row (1..16, 17 = default neutral N-D, or 0); max 19 rows |

## DataSocket items (Host Example and servo simulator)

| Item | Direction | Length | Content |
|---|---|---|---|
| `rgs/hmi` | web → LabVIEW | 12 | Inputs 0..11 |
| `rgs/feedback` | simulator → LabVIEW | 7 | actual X, Y, Z (→ Inputs 12..14), torque X, Y, Z (→ Inputs 18..20), sim time ms |
| `rgs/command` | LabVIEW → simulator | 10 | Outputs 3..11 (commanded position, velocity, torque limit) + Output 23 (phase) |
| `rgs/status` | LabVIEW → web | 28 | Outputs 0..27 |
| `rgs/path` | LabVIEW → web | 1 + 5·count | count, then count rows of x, y, z, phase, row (Get Path) |
| `rgs/sim_control` | web/CLI → simulator | up to 6 | speed %, block engage cycles, reset (edge), start X, Y, Z |

Inputs 15..17 (tolerance) are a constant 0.2 mm in the Host Example.
