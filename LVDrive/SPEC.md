# LVDrive DLL: Specification

**Version:** 0.2 (draft for review)
**Reference:** ideas taken from an existing LabVIEW RT project (reference only, not copied), see `ANALYSIS_existing_RT.md`.
**Status:** Awaiting approval. No code is written until this spec is approved.

---

## 1. Purpose

`LVDrive` is a native library (DLL / shared object) called from LabVIEW. It runs
the **axis logic for SINAMICS drives** on PROFINET: operating modes, ramps, limits,
optional speed / torque / position control loops, the PROFIdrive drive state
machine, and the **telegram 1** and **telegram 111** process data words.

It is a separate library from `LVActuator`, with the same design rules: many axes by
ID, array inputs and outputs, one call per loop, independent faults per axis,
Windows x86 / x64, Linux x64 and NI Linux RT (x64, ARMv7).

## 2. Scope

| Item | Value |
|---|---|
| Drives | Siemens SINAMICS (S120, G120, V90 PN, ...) with PROFIdrive |
| Telegrams | Standard telegram 1 (speed), standard telegram 111 (EPos positioning), **free telegram** (configurable word / bit map) |
| Axes | 1–64 per engine, set in `Init(count)` |
| Loop time | 4–10 ms (LabVIEW timed loop) |
| Machine variants | A machine with 2, 3, 5 or 6 motors (or any count up to 64) is a **configuration**: `Init(count)` + one `Configure` per axis, e.g. from a recipe / config file per machine type |
| Axis types | **Vector** (speed / torque / position), **Servo** (EPos, e.g. V90 PN), **Speed only** (e.g. tilt, pump). The type restricts the allowed modes |
| PROFINET transport | **Not in the DLL.** LabVIEW moves the telegram words between the DLL arrays and the PROFINET interface (e.g. cRIO PROFINET module or PC card) |

## 3. Control source per axis (option C)

| Control source | DLL does | Drive does | Telegram |
|---|---|---|---|
| **Drive speed** | Modes, ramp, speed limit, state machine | Speed and torque loops | 1 |
| **Drive positioning (EPos)** | Mode handling, traversing task handshake, state machine | Position, speed and torque loops | 111 |
| **DLL position loop** | Position profile + position loop → speed setpoint, ramp, limits | Speed and torque loops | 1 |
| **DLL speed loop** | Ramp, limits, **speed PID → torque setpoint** | Torque (current) loop | Torque setpoint is an **output array** (see open point 1) |

**Timing limit:** with a 4–10 ms loop, a speed PID in the DLL is only suitable for
slow, high-inertia axes. Torque / current loops always stay in the drive. The
**torque PID** in the DLL is an **outer loop** (tension, force, load sharing on a
measured value), never a current loop.

## 4. Operating modes

Selected per axis by the `Mode[]` input; switching is **bumpless** (the new mode
starts from the actual value).

| Mode | Value | Setpoint path |
|---|---|---|
| Off | 0 | Drive disabled (OFF1), outputs 0 |
| Speed | 1 | Speed setpoint → **Ramp** → **Speed limit** → drive (telegram 1) or DLL speed PID |
| Torque | 2 | Torque setpoint → optional **Torque PID** (outer loop) → **Torque limit**; speed limit overrides (overspeed protection) |
| Position | 3 | Target / velocity / acc / dec → EPos (telegram 111) or DLL position loop |
| Jog | 4 | Jog + / jog − at jog speed (speed path) or EPos jog (telegram 111) |
| Homing | 5 | EPos homing (telegram 111 only) |

## 5. Ramp (ramp-function generator)

**Implemented in DLL 0.1.0** (`src/ramp.rs`, functions `LDR_Ramp*`). Implementation details beyond this section: tracking window limits only the side towards the target (never pulls the output forward); one step covers at most 1 s (no jump after a pause); a NaN / Inf set point holds the output (state 7).

| Setting | Unit | Meaning |
|---|---|---|
| Acceleration | rpm/s | Ramp-up rate |
| Deceleration | rpm/s | Ramp-down rate |
| Quick-stop deceleration | rpm/s | Used for OFF3 / quick stop |
| Jerk (S-curve) | rpm/s² | 0 = linear ramp |
| **Tracking source** | enum | **Setpoint**: classic ramp, independent of the actual speed. **Actual (fly catch)**: the ramp starts from the actual speed when enabled or when the mode changes, and its output is held within Tracking Window of the actual speed (no wind-up while the drive is at a torque limit) |
| Ramp time definition | enum | **Rate** (rpm/s), **Time for full range** (s from 0 to max), or **Time to target** (s to reach each new set point from the current value, as in the reference ramp) |
| Ramp limit | rpm/s | Maximum rate for "time to target" (small ramp times cannot create a step) |
| Tracking window | rpm | Allowed difference between ramp output and actual speed (Actual tracking) |

The same ramp block is used for the **torque setpoint** in torque mode (own ramp time).

Outputs: ramp output, ramp active, ramp held (tracking).

## 6. Limits

| Block | Settings | Outputs |
|---|---|---|
| **Speed limit** | Max positive, max negative (asymmetric) in rpm | Limited setpoint, limit active (+/−) |
| **Torque limit** | Motoring limit, regenerating limit in Nm | Limited torque, limit active |

In torque mode the speed limit reduces the torque when the actual speed exceeds it
(overspeed protection). **Automatic limits:** when an axis is in torque mode the DLL
sets the speed limits sent to the drive to the configured torque-mode speed limit, and
in speed mode the torque limits to the configured values (both configurable per axis).

## 7. Controllers (DLL-side loops)

### 7.1 PID block (used for speed PID, torque PID, position loop)

Torque PID option (as on dyno test rigs): **feed-forward** from the set point with
separate gains for motoring (coast) and braking, plus a frictional torque offset.

| Setting | Meaning |
|---|---|
| Kp | Proportional gain |
| Ti | Integral time (0 = no I) |
| Td | Derivative time (0 = no D), on the actual value |
| D filter | Derivative filter time constant |
| Output min / max | Output limits |
| Feed-forward gain | Adds the setpoint derivative / reference (position → speed, speed → torque) |
| Anti-windup | Integrator clamped while the output (or the following limit block) is limited |
| Bumpless | On enable / mode change the integrator starts so the output equals the current value |

Discrete form with the real cycle time (from `time_ms`), roll-over safe.

### 7.2 Position loop (DLL position mode)

- Profile generator: target, velocity, acceleration, deceleration (trapezoid, optional jerk).
- P controller with velocity feed-forward → speed setpoint → speed limit.
- In-position window and time; following-error limit → fault.

## 8. PROFIdrive drive state machine

Standard PROFIdrive bits (SINAMICS):

**STW1 (control word 1, sent)**

| Bit | Meaning |
|---|---|
| 0 | ON / OFF1 |
| 1 | No coast stop (OFF2) |
| 2 | No quick stop (OFF3) |
| 3 | Enable operation |
| 4 | Enable ramp-function generator |
| 5 | Continue ramp-function generator |
| 6 | Enable setpoint |
| 7 | Acknowledge fault (rising edge) |
| 10 | Control by PLC |

**ZSW1 (status word 1, received)**

| Bit | Meaning |
|---|---|
| 0 | Ready to switch on |
| 1 | Ready to operate |
| 2 | Operation enabled |
| 3 | Fault present |
| 4 | No coast stop active |
| 5 | No quick stop active |
| 6 | Switching on inhibited |
| 7 | Warning present |
| 8 | Speed setpoint / actual deviation within tolerance |
| 9 | Control requested (drive accepts PLC control) |
| 10 | Speed / position reached |

**Sequence (Enable TRUE):** switching on inhibited → ready to switch on (OFF1 = 0,
OFF2 = OFF3 = 1) → switched on (ON) → operation enabled. The DLL sets STW1 step by
step from ZSW1 and reports the state:

| `DriveState[]` | Value |
|---|---|
| Not ready / no communication | 0 |
| Switching on inhibited | 1 |
| Ready to switch on | 2 |
| Switched on | 3 |
| Operation enabled | 4 |
| Quick stop active | 5 |
| Fault | 6 |

Each step must complete within **State Timeout** (setting), else fault.
`Enable = FALSE` → OFF1 (ramp down). `QuickStop` → OFF3. `CoastStop` → OFF2.
`FaultAck` (common rising edge, like LVActuator) → STW1 bit 7 pulse.

## 9. Telegrams

### 9.1 Telegram 1 (2 words each direction)

| Word | Sent (DLL → drive) | Received (drive → DLL) |
|---|---|---|
| 1 | STW1 | ZSW1 |
| 2 | NSOLL_A: speed setpoint, I16, 0x4000 = Reference Speed | NIST_A: actual speed, same scaling |

### 9.2 Telegram 111 (EPos, 12 words each direction)

Contains STW1 / ZSW1, positioning control and status words (POS_STW1/2,
POS_ZSW1/2), STW2 / ZSW2, override, MDI target position, velocity, acceleration
and deceleration, actual position (XIST_A), actual speed, fault and warning codes.

**The word positions are a mapping table inside the DLL** (one place in the code)
with a default for telegram 111. **The default must be verified against the
SINAMICS list manual for your firmware and the drive's p0922 / BICO
configuration before commissioning.** A configuration flag lets the table be
replaced from LabVIEW if a drive differs.

EPos handshake handled by the DLL: MDI positioning (absolute / relative), activate
traversing task (edge), jog, homing start, reject on fault, "target reached" and
"following error" from the status words.

### 9.3 Free telegram

For drives or PLC gateways with a customer-defined process data layout.
Per axis a **word map** (up to 12 words out, 12 in) assigns each word a signal and
scaling, and a **bit map** assigns the control / status word bits:

| Word content (examples) | Scaling |
|---|---|
| Control word | Bit map |
| Speed set point / actual | Counts per 100 % (e.g. 16384) |
| ± speed limit, ± torque limit | Counts per 100 % |
| Torque set point / actual | Counts per 100 % |
| Position / velocity (32-bit, two words) | LU |

Control word bit functions available for the map: drive ON, direction, speed / torque
mode, fault acknowledge, rectifier (line module) ON, positioning enable, home,
jog forward, jog reverse, write enable, brake release. Maps are set with
`SetTelegramMap(id, map)`; a project can store one preset per machine type.

### 9.4 Scaling settings per axis

| Setting | Meaning |
|---|---|
| Reference speed | rpm at 0x4000 (p2000) |
| Reference torque | Nm at 0x4000 (p2003), for torque outputs |
| Position unit | LU (length units, as in EPos); the DLL does not convert mm / degrees (open point 3) |

## 10. Inputs and outputs (`Execute`, one call per loop, arrays of `count`)

**Common inputs:** `time_ms` (U32), `system_health` (U8), `fault_reset` (U8, common rising edge), `count` (I32).

**Input arrays per axis**

| Array | Type | Meaning |
|---|---|---|
| Mode[] | U8 | 0 Off, 1 Speed, 2 Torque, 3 Position, 4 Jog, 5 Homing |
| Enable[] | U8 | Switch on / operate |
| QuickStop[] | U8 | OFF3 |
| SpeedSetpoint[] | SGL rpm | Speed mode |
| TorqueSetpoint[] | SGL Nm | Torque mode |
| TargetPosition[] | I32 LU | Position mode |
| Velocity[] | SGL | Position mode |
| Acceleration[], Deceleration[] | SGL | Position mode / ramp override (0 = configured value) |
| StartMove[] | U8 | Rising edge starts the traversing task |
| JogPlus[], JogMinus[] | U8 | Jog |
| ProcessActual[] | SGL | Measured value for the torque PID outer loop (e.g. tension) |
| ReceiveWords[] | U16, count × 12 | Telegram words received from the drive |

**Output arrays per axis**

| Array | Type | Meaning |
|---|---|---|
| SendWords[] | U16, count × 12 | Telegram words to send to the drive |
| DriveState[] | U8 | Section 8 |
| ActualSpeed[] | SGL rpm | From NIST |
| ActualPosition[] | I32 LU | Telegram 111 |
| RampOutput[] | SGL rpm | After ramp |
| SpeedCommand[] | SGL rpm | After speed limit (what is sent) |
| TorqueCommand[] | SGL Nm | DLL speed / torque loop output |
| SpeedLimitActive[], TorqueLimitActive[] | U8 | Limit flags |
| InPosition[] | U8 | Target reached |
| FollowingError[] | SGL LU | DLL position loop |
| FaultId[] | U16 | Unique per axis (ID × n + type, like LVActuator) |
| DriveFaultCode[], DriveWarningCode[] | U16 | From the drive (telegram 111) |

Telegram arrays have a fixed stride of 12 words per axis for both telegrams
(telegram 1 uses the first 2), so LabVIEW can use one array for every machine variant.

## 11. Faults (per axis, latched until reset, other axes unaffected)

| n | Fault |
|---|---|
| 1 | Drive fault (ZSW1 bit 3) |
| 2 | State timeout (drive did not reach the next state) |
| 3 | No control (ZSW1 bit 9 FALSE while enabled: drive not under PLC control / communication) |
| 4 | Following error (position) |
| 5 | Speed deviation (ZSW1 bit 8 FALSE longer than a time) |
| 6 | Traversing task rejected (EPos) |
| 7 | Invalid setpoint (NaN / out of range) |

On a fault: setpoints to 0, OFF1 (or OFF3, configurable), state Fault.
Invalid numbers (NaN, ±Inf) in any set point are replaced by 0 before scaling.

## 12. Functions (concept)

`Init(count)`, `Configure(id, axis settings)`, `Execute(...)`, `Reset(id)`,
`ResetAll()`, `GetStatus(id)`, `SetTelegramMap(...)`, `SetSimulation(on)`,
`GetVersion()`, `Close()`. Same error codes and rules as LVActuator (no crash, no
allocation per cycle, roll-over safe time).

## 13. Simulator and documentation

Same as LVActuator: a Python simulator with a **drive model** (PROFIdrive state
machine, speed loop with inertia, EPos positioning, faults to inject), a live HTML
dashboard (speed / torque / position plots), scenario tests with an HTML report,
and a LabVIEW integration guide with interactive diagrams.

## 14. Open points

1. **Torque setpoint transport for "DLL speed loop":** telegram 1 has no torque
   setpoint. Proposal: use the **free telegram** torque word when the DLL closes the
   speed loop; otherwise the DLL speed PID only corrects the speed setpoint. Confirm.
2. **Telegram 111 word map:** default to be checked against your SINAMICS list
   manual / Startdrive configuration (I will not hard-code an unverified layout).
3. **Units:** position in LU only, or should the DLL convert mm / degrees (gear,
   lead screw)?
4. **Homing and jog:** needed in the first version, or later?
5. **Load sharing / master-follower** between axes: not in scope (axes are
   independent per your answer); confirm.
