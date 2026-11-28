# Analysis of the existing LabVIEW RT vector / servo block

**Reference only:** ideas are taken into the LVDrive design; the project is not
reproduced and the missing VIs are not needed.

Source: the customer's LabVIEW RT project (`RT.zip`, LabVIEW 2016, 94 VIs). The VIs
themselves are **not** stored in this repository. Read with `lvkit` 0.8.12 /
`pylabview` (block diagrams rendered to images). `labview-mcp` needs LabVIEW on
Windows and could not run in the Linux build container.

## 1. Structure

`VECTOR DRIVE CONTROL.vi` (input: `RT_SCAN_TIME`, U32) runs once per RT cycle.
A stacked sequence (10 frames) handles one motor per frame:

| Frame / comment | Motor | Drive type |
|---|---|---|
| DRIVING MOTOR COMMAND (1st slave control word) | DRV MTR (driving / input motor) | Vector drive, speed / torque / position |
| LOADING MOTOR COMMAND (3rd slave control word) | LOADING (LNG) MTR | Vector drive, speed / torque / position |
| HOLT MOTOR COMMAND (2nd slave control word) | HOLT MOTOR | SINAMICS **V90** servo (EPos-style fields) |
| ENTRY TILT 90° MOTOR COMMAND | ENTRY TILT | Speed only |
| EXIT TILT 0° MOTOR COMMAND | EXIT TILT | Speed only |
| UUT PP MOTOR COMMAND | UUT pump motor | Speed + torque limit |
| (coupling servos) | DRV / LNG / lateral CPL-DECPL | Position (set position / velocity) |

Commands come from the host through `IP_VECTOR CMD FGV.vi` (cluster
`Vector_Cmd.ctl`); actual values come back from the drive arrays (actual speed,
torque, position, drive fault per motor). Outputs are written as byte arrays
`FB_WRITE_1 … FB_WRITE_5` ("Profibus Write").

## 2. Command cluster per motor (`Vector_Cmd.ctl`)

Vector motors (DRV MTR, LOADING MTR): `START`, `DIR`, `MODE` (speed / torque),
`POSITION MODE`, `SET SPEED`, `SPEED RAMP (s)`, `SET TORQ`, `TORQ RAMP (s)`,
`SET ANGLE`, actual angle / speed / torque.
HOLT (V90): `Drive_On`, `Drive_Direction`, `pos/speed`, `homing`, speed / torque set
points and ramp times, max speed / torque and their counts, gear ratio, set position.

## 3. Ramp: `REF_RAMP_V1.1.vi` (not included in the upload)

Inputs seen at the call site:

| Input | Meaning (from wiring) |
|---|---|
| Ramp_Ebl | Ramp on / off |
| **Fly_Catch_Ebl** | Start the ramp from the **actual (running) value** = "ramp based on feedback" |
| Running_Value | Actual speed / torque from the drive |
| Final Value | Set point |
| Ramp time | Ramp time in s (time for the full range) |
| Ramp Limit | 500 (step limit) |
| Scantime | RT scan time |
| MAX SPD/TRQ | 3000 rpm / 1400 (torque) full scale |
| MAX COUNT | 16384 counts = 100 % |

Output: ramped value (counts), used as speed or torque reference.

## 4. Command / telegram builder: `SERVO & VECTOR CMD.vi`, `LNG SERVO & VECTOR CMD.vi`

**This is a free telegram (customer-defined word map), not PROFIdrive STW1.**
11 output words per drive, PLC addresses PQW 378 … 398:

| Word | Content |
|---|---|
| 1 | Control word (bits below) |
| 2 | Positive speed limit |
| 3 | Negative speed limit |
| 4 | Positive torque limit |
| 5 | Set velocity (turret servo) |
| 6 | Set velocity (input driving servo) |
| 7–8 | Set position turret servo (32-bit) |
| 9–10 | Set position input driving servo (32-bit) |
| 11 | Negative torque limit |

Control word bits: 0 drive ON, 1 direction, 2 speed / torque (N/T) mode, 3 fault
acknowledge, 4 rectifier ON, 5 basic positioning enable, 6 home position, 7 jog
forward, 8 jog reverse, 10 write enable. (A second bit table on the same diagram
labels the servo variant: drive run, brake on, fault reset, jog, homing, index.)

Inputs: SYSTEM HLTH, DRIVE_RUN, DIRECTION, MODE, FAULT_RESET, RECTIFIER,
VECTOR/POS EBL, HOME POS, JOG FWD / REV, BLOWER, speed / torque references and
± limits, position and velocity references. Scaling: 16384 counts = 100 %.

**Torque mode limits** ("During Vector Mode Speed & Torque Limits Set"): when MODE =
torque, the speed limits and torque limits are computed from the references with
constants 8192 (50 %) and 12000; the LNG variant takes the limit from an `LMIT`
input ("10 % of max counts"). Exact formula needs the missing scaling VIs to confirm.

## 5. HOLT V90 servo command (`V90 HOLT SERVO FGV.vi`)

Fields: FWD, REV, SYSTEM HLTH, DRIVE_RUN, BRAKE ON, FAULT_RESET, HOME POS, JOG FWD /
REV, SPEED MODE, INDEX ON, POSITION REF, VELOCITY REF, SPEED REF, TORQ REF,
**Override %** (50), **MDI ACC %**, MDI DEC %. These are EPos (telegram 111) concepts.

## 6. Other blocks

- `Telegram Scaling.vi`: raw × gain + offset → calibration table (`SCALING.vi`,
  `Calib_Details`) → × invert option.
- `Leakage Mtr Ramp.vi`: for test ID 4, holds the motor at the ramped speed while
  the pressure is within ±10 of the set pressure (system setting 43), else uses the
  set speed directly.
- `pi contol.vi`, `RH_TORQ_PID.vi`: speed / torque PI(D) (not included in the upload).

## 7. VIs not included in the upload (not needed: reference only)

`REF_RAMP_V1.1.vi`, `RH_TORQ_PID.vi`, `pi contol.vi`, `SERVO_REF_SCALING.vi`,
`VECTOR COMMAND.vi`, `Pos Mode Cond.vi`, `OnChange_rt.vi`, `DriveOffDelay.vi`,
`INT16-UINT8(DW).vi`, `SCALING.vi`, and the motor FGVs (`DRIVING_MOTOR_FGV.vi`,
`LH_MOTOR_FGV.vi`, `DRV COUP_MOTOR_FGV.vi`, `DRV LATERAL_MOTOR_FGV.vi`,
`LNG COUPL_MOTOR_FGV.vi`, `ENTRY TILT_MOTOR_FGV.vi`, `EXIT TILT_MOTOR_FGV.vi`,
`PP_MOTOR_FGV.vi`, `V90 HOLT SERVO FGV.vi`).

## 8. Consequences for the LVDrive specification

1. Add a **free telegram** with a configurable word map (this project's 11-word map
   as the first preset) next to telegrams 1 and 111.
2. Ramp: implement **Fly catch** (start from the actual value) as the "Actual"
   tracking source; ramp time defined for the full range (MAX SPD/TRQ), scaled to
   16384 counts.
3. Control word: support the customer's bit map (drive ON, direction, N/T mode,
   fault ack, rectifier ON, basic positioning, home, jog, write enable) as a
   configurable bit map.
4. Torque mode must set the speed limits (and torque limits) automatically.
5. Per-motor profile: a machine variant = list of motors with their type
   (vector / V90 servo / speed-only) and telegram.

## 9. Full project AL-RT (GitHub `Robokks/AL-RT`, reference only)

Two variants: `Dashboard_RT` and `Dashboard_RT_WITHOUT PID` (1024 VIs, Hilscher
PROFINET card, NI RT). Application: axle / gearbox test rig with a driving (IP)
motor and dyno motors FA LH / FA RH / RA LH / RA RH / PTO.

**Vector block library** (`Support/Sub VI/VECTOR BLOCK`): `VECTOR_BLOCK.vi`,
`REF_RAMP_V1.1.vi`, `Ramp Rate Limit.vi`, `Zero_Move.vi`, `TORQUE DIR.vi`,
`VECTOR_COMMAND_BUILD.vi` (one command cluster per motor → byte array FBO),
`RAMP CHECK.vi`, `DRIVE_HEALTH_READ.vi`, `IP/LH/RH ST REF.vi`.

**Control strategies** in `VECTOR_BLOCK.vi`:
- 0, OP torque control: IP motor in speed mode, output dynos in torque mode.
- 1, IP torque control: IP motor in torque mode (torque PID), output dynos in speed mode;
  output torque = IP torque × UUT gear ratio, axle torque = output torque / 2.
- Separate run / pause conditions; speed ramp and torque ramp per motor.

**Ramp `REF_RAMP_V1.1.vi`** (read from the converted block diagram):
1. On a set point change: with Fly catch, the ramp value is first set to the actual
   (running) value. Rate = (final − current) / ramp time, coerced to ± Ramp Limit.
   Ramp time is therefore the **time to reach the new set point**.
2. Every scan: value += rate × scan time, stopping exactly at the final value; Ramp
   Over = TRUE when reached.
3. Ramp disabled: output = final value immediately.
4. Output scaling: value / MAX SPD-TRQ × MAX COUNT, coerced to ± MAX COUNT; NaN or
   ±Inf → 0 (`Zero_Move`), then I16.

**Helpers:** `TORQUE DIR` negates the torque when the speed is positive (dyno load
direction); `Ramp Rate Limit` coerces a rate to ± limit (0 / NaN → 1).

**Torque PIDs** (`PID/IP_, LH_, RH_, FA_*, RA_*, PTO_TORQ_PID.vi`): PID with
feed-forward; parameters include frictional torque, coast / brake mode efficiency,
base / coast / brake feed-forward gain, PID enable, PID output limit, load-on rpm;
full scale (e.g. 31500 / 50000) → I16 drive reference.
