# LVRigCalc DLL: Specification

**Version:** 1.0
**Status:** Approved and implemented in DLL version 0.2.0 (`src/`, header `lvrigcalc.h`). Section 12 lists the changes made while implementing.

---

## 1. Purpose

`LVRigCalc` is a native library (DLL / shared object) called from LabVIEW. It calculates
**power, losses, efficiency, gear ratios, gear detection and torque split** for
drivetrain test rigs. The **rig type is a configuration**: one function serves every rig
listed in section 3, and only the parameters that make sense for the selected rig are
calculated (section 7).

Same rules as the other DLLs in this repository: arrays, one call per loop, no memory
allocation per call, NaN-safe, error code on every call, Windows x86 / x64, Linux x64,
NI Linux RT x64 and ARMv7. A DLL was chosen over a Formula Node because one tested
calculation then covers all rig types and both platforms.

## 2. Shafts and sign convention

Every station has **8 shaft slots**, always in this order (index used in all arrays):

| Index | Shaft | Meaning |
|---|---|---|
| 0 | IP | Input (driving motor side of the unit under test, UUT) |
| 1 | OP | Transmission output (transmission and back-to-back rigs) |
| 2 | MID | Between the two transmissions (back-to-back only) |
| 3 | FA_LH | Front axle left |
| 4 | FA_RH | Front axle right |
| 5 | RA_LH | Rear axle left (also the left output of a single axle / transaxle) |
| 6 | RA_RH | Rear axle right (also the right output of a single axle / transaxle) |
| 7 | PTO | Power take-off |

Shafts not used by the selected rig are ignored and their outputs are 0.

**Sign convention:** power is positive when it flows **into the UUT at IP** and **out of
the UUT at every other shaft** (the drive direction). Each shaft has a sign setting (+1 /
−1) to map the measured sign of the drive to this convention.

**Units:** speed rpm, torque Nm, power kW, efficiency %, ratio without unit.

## 3. Rig types

| Rig type | Value | Motors | Shafts used |
|---|---|---|---|
| Transmission | 1 | 2 | IP, OP |
| Back-to-back (two transmissions) | 2 | 2 | IP, OP, (MID if an RTS is fitted) |
| Transmission with axle and slave gearbox | 3 | 3 | IP, RA_LH, RA_RH |
| Transaxle with slave gearbox | 4 | 3 | IP, RA_LH, RA_RH |
| Transaxle without slave gearbox | 5 | 3 | IP, RA_LH, RA_RH |
| Rear axle | 6 | 3 | IP (pinion), RA_LH, RA_RH |
| Front axle | 7 | 3 | IP (pinion), FA_LH, FA_RH |
| Transmission with front axle | 8 | 3 (+1 with PTO) | IP, FA_LH, FA_RH, (PTO) |
| Transmission with rear axle | 9 | 3 (+1 with PTO) | IP, RA_LH, RA_RH, (PTO) |
| Transmission with front and rear axle | 10 | **5** without PTO, **6** with PTO | IP, FA_LH, FA_RH, RA_LH, RA_RH, (PTO) |
| Transmission with AGB 4×2 | 11 | 2 | IP, OP (single AGB output) |
| Transmission with AGB 4×4 | 12 | 3 | IP, FA_LH (front AGB output), RA_LH (rear AGB output) |
| Transmission with AGB and front axle | 13 | 3 | IP, FA_LH, FA_RH |
| Transmission with AGB and rear axle | 14 | 3 | IP, RA_LH, RA_RH |
| Transmission with AGB, front and rear axle | 15 | 5 | IP, FA_LH, FA_RH, RA_LH, RA_RH |

**PTO present** is a separate setting (0 / 1) for rig types 8–10 (not for the AGB rigs 11–15). A slave gearbox (SGB)
can be configured on any shaft (section 4.2), so "with / without SGB" is a per-shaft
setting rather than a separate rig type.

## 4. Configuration per station

All configuration values are **DBL** (no padding, identical cluster layout on every
platform). Enumerations are whole numbers stored as DBL.

### 4.1 Station settings

| Setting | Default | Meaning |
|---|---|---|
| Rig type | — | 1–15 (section 3) |
| PTO present | 0 | 1 = PTO shaft used |
| Gear table count | 0 | Number of UUT gears in the gear table (0–12) |
| Gear table ratios [12] | 0 | Expected overall UUT ratio per gear (reverse = negative) |
| Expected axle ratio | 0 | Axle / final drive ratio, 0 = no check |
| Expected front AGB ratio | 0 | AGB / transfer ratio to the front axle, 0 = no check |
| Expected rear AGB ratio | 0 | AGB / transfer ratio to the rear axle, 0 = no check |
| Expected PTO ratio | 0 | 0 = no check |
| Ratio tolerance | 2 % | Gear detection and ratio alarm window |
| Minimum speed | 50 rpm | Below this, ratios are not valid |
| Minimum power | 0.5 kW | Below this input power, efficiency is not valid |
| Averaging samples | 1 | Moving average of torque and speed, 1 = off (max 100) |
| AGB rear share (diff lock off) | 70 % | Rig 12, 15: expected rear share of the output power; 0 = 70 |
| Split tolerance | 5 % points | Rig 12, 15: allowed deviation of the measured split; 0 = 5 |

### 4.2 Shaft settings (8 per station)

| Setting | Default | Meaning |
|---|---|---|
| Torque source | Motor | 0 = Not available, 1 = RTS (rotary torque sensor), 2 = Motor (drive) torque |
| Sign | +1 | +1 / −1, maps the measured sign to the convention (section 2) |
| SGB gear count | 0 | 0 = no SGB on this shaft; 1 = single ratio; up to 8 |
| SGB ratios [8] | — | i_SGB = n_motor / n_UUT for each SGB gear |
| SGB efficiency drive [8] | 1.0 | SGB efficiency when power flows UUT → motor (0.5–1.0) |
| SGB efficiency coast [8] | 1.0 | SGB efficiency when power flows motor → UUT |
| Friction torque offset | 0 Nm | Subtracted from motor torque (losses of bearings / couplings) |

A single-ratio SGB uses entry 0. The **selected SGB gear** is an input (section 5); with
the input set to 0 the DLL **detects** the SGB gear from the speeds where possible.

## 5. Inputs per cycle

Arrays of `stations × 8` DBL (shaft order of section 2), plus per-station values:

| Input | Type | Meaning |
|---|---|---|
| `time_ms` | U32 | LabVIEW tick |
| `count` | I32 | Number of stations |
| `speed[]` | DBL, stations × 8 | Shaft speed at the measuring point (rpm). With an SGB: motor speed |
| `motor_torque[]` | DBL, stations × 8 | Drive torque (Nm) |
| `rts_torque[]` | DBL, stations × 8 | RTS torque (Nm), used where the source is RTS |
| `sgb_gear[]` | DBL, stations × 8 | Selected SGB gear (1–8), 0 = auto / single ratio |

## 6. Calculations

### 6.1 Torque at the UUT

1. Select the torque by source: RTS, motor torque, or not available.
2. Motor torque: subtract the friction offset (in the direction of rotation).
3. Apply the sign.
4. SGB on the shaft (motor side → UUT side):
   - speed: n_UUT = n_motor / i_SGB
   - torque, **power UUT → motor** (drive): T_UUT = T_motor × i_SGB / η_drive
   - torque, **power motor → UUT** (coast): T_UUT = T_motor × i_SGB × η_coast

   An RTS between the SGB and the UUT already measures the UUT torque: no SGB torque
   correction, speed correction only.

### 6.2 Power

P [kW] = T_UUT [Nm] × n_UUT [rpm] × 2π / 60 / 1000

- P_in = P(IP); P_out = sum of P of the output shafts used by the rig.
- P_loss = P_in − P_out.

### 6.3 Power flow mode

| Mode | Value | Condition |
|---|---|---|
| Idle | 0 | \|P_in\| < minimum power |
| Drive | 1 | P_in ≥ minimum power (power flows input → outputs) |
| Coast / brake | 2 | P_in ≤ −minimum power (power flows outputs → input) |

### 6.4 Efficiency

| Mode | Formula |
|---|---|
| Drive | η = P_out / P_in × 100 % |
| Coast / brake | η = P_in / P_out × 100 % (both negative: ratio of magnitudes) |
| Idle | Not valid (output 0, valid flag 0) |

Efficiency is also **not valid** when any shaft used by the calculation has torque source
"not available". Values are reported unclamped (a value above 100 % shows a measurement
or configuration problem) with a plausibility flag when outside 0–100 %.

**Path efficiencies** (rigs with front and rear outputs): front path η = P_front / (P_in
× front share), not calculated without a torque measurement between transmission and
AGB; instead the DLL reports the **power split** (6.6). Only overall efficiency is exact
for rigs without intermediate torque measurement.

### 6.5 Back-to-back rig (type 2)

| Case | Result |
|---|---|
| MID torque available (RTS) | η₁ = P_MID / P_in, η₂ = P_OUT / P_MID (drive; inverted in coast), each transmission separately |
| MID not available | η_total = P_OUT / P_IN; per transmission η ≈ √η_total (assumes both transmissions are equal; flagged as estimated) |

**Layout:** input motor → T1 input … T1 output ══ MID (RTS + speed sensor) ══ T2 output …
T2 input → output motor. The transmissions are coupled **output to output**; T2 runs
with power flowing from its output to its input.

MID speed = measured (`mid_speed_measured` = 1), else n_IP / `b2b_first_ratio`.

| Output | Formula | Gear table |
|---|---|---|
| `ratio_t1`, `detected_gear`, `gear_ratio_error` | n_IP / n_MID | `gear_ratios` (transmission 1) |
| `ratio_t2`, `detected_gear_2`, `gear_ratio_error_2` | n_OP / n_MID | `gear_ratios_2` (transmission 2) |
| `ratio_overall` | n_IP / n_OP = i₁ / i₂ (information only) | — |

The two transmissions may have different gear tables and run in different gears.
Ratios are not calculated when |n_MID| is below the minimum speed.

### 6.6 Ratios, gear detection, split

| Output | Formula |
|---|---|
| Ratio per output shaft | i = n_IP / n_shaft (UUT side speeds) |
| Axle ratio | i_axle = n_IP / ((n_LH + n_RH) / 2) for the axle used |
| Overall ratio (4×4) | n_IP / mean of all four wheel shafts |
| Front / rear AGB ratio | n_IP / mean front, n_IP / mean rear |
| PTO ratio | n_IP / n_PTO |
| **Detected gear** | Gear table entry whose ratio is within ± tolerance of the measured overall ratio; 0 = none (neutral / slipping / shifting), −1 = reverse entry |
| Ratio error % | (i_measured − i_expected) / i_expected × 100 for each configured expected ratio (detected gear, axle, AGB, PTO) |
| Ratio valid | All speeds involved ≥ minimum speed |
| Differential speed | n_LH − n_RH per axle (rpm) |
| Torque split | Left / right % per axle, front / rear % (4×4), PTO % of P_in |
| Torque ratio | T_out_total / T_IP, compared with the speed ratio |
| SGB gear detection | When `sgb_gear` = 0 on a multi-ratio SGB: the SGB gear whose ratio makes the UUT-side speed match the expected ratio best |

Reverse rotation keeps its sign: a reverse gear shows a negative ratio.

### 6.7 AGB 4×4 power split and diff lock (rig 12, 15)

The power split happens **in the AGB**, between its front and rear output (not at the
axles). Through the AGB, torque × ratio and speed ÷ ratio, so the power is kept apart
from losses. The expected split depends on the diff lock (run-time input,
`LRC_SetDiffLock(station, 0 / 1)`):

| Diff lock | Expected front / rear power share |
|---|---|
| On | 50 % / 50 % |
| Off | (100 − rear share) / rear share, default 30 % / 70 % |

Measured front share = P_front / (P_front + P_rear) × 100 (`split_front`; rig 12: FA_LH
vs RA_LH, rig 15: FA_LH + FA_RH vs RA_LH + RA_RH). Outputs: `expected_split_front`,
`split_error` = measured − expected (% points), `split_check` 0 = not checked (outputs
missing, idle, or no output power), 1 = within the tolerance, 2 = outside.

### 6.8 Validity and safety of the numbers

- NaN / ±Inf inputs make the affected outputs 0 with the matching valid flag 0.
- No division when a divisor is below the minimum speed / power.
- Averaging over N samples is applied to speed and torque before all calculations.
- Inertia correction (J × dω/dt) is **planned for a later version**.

## 7. Output parameters by rig type

✔ = calculated, — = not applicable (output 0). "E" = estimated (√η_total).

| Output | 1 Trans | 2 B2B | 3 Trans+axle+SGB | 4 Transaxle+SGB | 5 Transaxle | 6 Rear axle | 7 Front axle | 8 Trans+FA | 9 Trans+RA | 10 Trans+FA+RA | 11 AGB 4×2 | 12 AGB 4×4 | 13 AGB+FA | 14 AGB+RA | 15 AGB+FA+RA |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Shaft torque / speed / power (used shafts) | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| Torque source per shaft | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| P_in, P_out, P_loss | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| Overall efficiency, power flow mode | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| Efficiency transmission 1 / 2 | — | ✔ / E | — | — | — | — | — | — | — | — | — | — | — | — | — |
| Overall ratio + detected gear + ratio error | ✔ | ✔ (each) | ✔ | ✔ | ✔ | — | — | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| Axle ratio + error | — | — | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ (front, rear) | — | — | ✔ (front) | ✔ (rear) | ✔ (front, rear) |
| Front / rear AGB ratio + error | — | — | — | — | — | — | — | — | — | — | — | ✔ | — | — | — |
| Differential speed LH − RH | — | — | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ (both axles) | — | — | ✔ | ✔ | ✔ (both axles) |
| Torque split left / right | — | — | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | — | — | ✔ | ✔ | ✔ |
| Torque / power split front / rear | — | — | — | — | — | — | — | — | — | ✔ | — | ✔ | — | — | ✔ |
| AGB split check (expected, error, OK) | — | — | — | — | — | — | — | — | — | — | — | ✔ | — | — | ✔ |
| PTO power, % of input, PTO ratio | — | — | — | — | — | — | — | PTO | PTO | PTO | — | — | — | — | — |
| SGB gear used / detected | per shaft with SGB, all rig types | | | | | | | | | | | |

"PTO" = only when PTO present = 1.

**Output arrays** (per station unless noted):

| Output | Type |
|---|---|
| `shaft_torque[]`, `shaft_speed[]`, `shaft_power[]` | DBL, stations × 8 (UUT side) |
| `shaft_source[]` | U8, stations × 8 (0 none, 1 RTS, 2 motor) |
| `sgb_gear_used[]` | U8, stations × 8 |
| `power_in`, `power_out`, `power_loss` | DBL |
| `efficiency`, `efficiency_valid`, `flow_mode` | DBL, U8, U8 |
| `efficiency_1`, `efficiency_2`, `efficiency_estimated` | DBL, DBL, U8 (back-to-back) |
| `overall_ratio`, `detected_gear`, `gear_ratio_error` | DBL, I8, DBL |
| `axle_ratio_front`, `axle_ratio_rear`, `axle_ratio_error_front`, `axle_ratio_error_rear` | DBL |
| `agb_ratio_front`, `agb_ratio_rear` + errors | DBL |
| `pto_ratio`, `pto_power`, `pto_share` | DBL |
| `diff_speed_front`, `diff_speed_rear` | DBL |
| `split_left_front`, `split_left_rear`, `split_front` | DBL (%) |
| `ratio_valid` | U8 |

## 8. Worked examples

**Transmission (type 1), drive.** IP 2000 rpm, 300 Nm (RTS); OP 500 rpm, 1150 Nm (RTS).
P_in = 300 × 2000 × 2π / 60 / 1000 = **62.83 kW**; P_out = 1150 × 500 × 2π/60/1000 =
**60.21 kW**; P_loss = 2.62 kW; η = **95.83 %**; ratio = 2000 / 500 = **4.00** → detected
gear = the table entry within 4.00 ± 2 %.

**Back-to-back (type 2), no MID RTS.** P_in = 50.00 kW, P_out = 45.125 kW → η_total =
**90.25 %**, each transmission ≈ √0.9025 = **95.0 %** (estimated flag set).

**Rear axle (type 6) with SGB on each wheel, motor torque, drive.** SGB i = 3.0,
η_drive = 0.97. Wheel motors 1500 rpm, 200 Nm → UUT side 500 rpm, T = 200 × 3 / 0.97 =
**618.6 Nm**, P = **32.39 kW** each. Pinion IP 2000 rpm, 330 Nm → P_in = **69.12 kW**.
P_out = 64.78 kW, η = **93.7 %**, axle ratio = 2000 / 500 = **4.00**, differential
speed 0, split left 50 %.

**Transmission with AGB 4×4 (type 12, 3 motors).** IP 2000 rpm, 400 Nm; front output
(FA_LH) 250 rpm, 1100 Nm; rear output (RA_LH) 250 rpm, 1900 Nm. Overall ratio 8.0
(gear 4.0 × AGB 2.0); front / rear AGB ratio 8.0 each; front power share
1100 / 3000 = 36.7 %; torque ratio 3000 / 400 = 7.5.

## 9. Functions (concept)

| Function | Purpose |
|---|---|
| `LRC_Init(stations)` | 1–16 stations |
| `LRC_Configure(station, config)` | Rig type and settings (DBL cluster) |
| `LRC_Execute(count, speed[], motor_torque[], rts_torque[], sgb_gear[], shaft_torque[], shaft_speed[], shaft_power[], shaft_source[], sgb_gear_used[], results[])` | Every loop: inputs of section 5, outputs of section 7 |
| `LRC_Reset(station)` | Clear averaging buffers |
| `LRC_SetDiffLock(station, locked)` | AGB 4×4 diff lock 0 = off, 1 = on (kept over Configure) |
| `LRC_GetVersion`, `LRC_Close` | |

Error codes as in the other DLLs (INVALID_ID, INVALID_CONFIG, NULL_POINTER,
ARRAY_SIZE, NOT_INITIALIZED, INTERNAL_ERROR).

## 10. Defaults chosen (confirm or change)

1. SGB efficiency per direction (drive / coast), optionally per SGB gear; default 1.0.
2. Coast / brake efficiency = P_in / P_out (ratio of magnitudes).
3. Gear detection tolerance ±2 %, minimum speed 50 rpm, minimum power 0.5 kW.
4. Friction torque offset for motor torque now; inertia correction later.
5. Several stations per call (1–16).
6. Path efficiencies between transmission and axles are not calculated without an
   intermediate torque measurement; the power split is reported instead.

## 12. Changes made while implementing (version 1.0)

1. **Gear detection with axles:** the gear table holds the **transmission** ratios. A
   new setting **downstream ratio** (axle × AGB after the transmission, 0 = 1) is
   multiplied in for detection: detected gear = table entry with
   |n_IP / n_out − gear × downstream| within the tolerance.
2. **Ratio outputs** are named by where they are measured: `ratio_overall` (n_IP / mean
   of all rig outputs), `ratio_front`, `ratio_rear`, `ratio_pto`, each with an error
   against `expected_front_ratio`, `expected_rear_ratio`, `expected_pto_ratio`
   (these replace "expected axle / AGB ratio"). `detected_gear` is the gear table index
   1..12 (0 = none); a reverse gear is a table entry with a negative ratio.
3. **Two signs per shaft:** `torque_sign` sets the power direction, `speed_sign` the
   rotation direction (reverse ratio negative). Power = torque_sign × measured torque ×
   measured speed.
4. **SGB efficiencies by power direction:** `sgb_eff_to_motor` (power UUT → motor) and
   `sgb_eff_to_uut` (power motor → UUT), per SGB gear.
5. **Back-to-back MID speed:** `mid_speed_measured` = 1 uses the MID speed input,
   otherwise `b2b_first_ratio` (n_IP / ratio of transmission 1); without either the
   per-transmission efficiency is estimated (√η_total).
6. **Clusters:** station configuration = 257 DBL (2056 bytes); results = one cluster of
   29 DBL per station (`LrcResult`, flags 0 / 1). Shaft outputs are arrays of
   stations × 8.
7. **Efficiency plausibility flag** when the value is outside 0–100 %.
8. **Version 0.2.0 – AGB rigs:** AGB 4×2 (type 11) is a 2-motor rig (IP, OP = single
   AGB output); AGB 4×4 (type 12) is a 3-motor rig (IP, FA_LH = front output, RA_LH =
   rear output). No PTO on either (configuration rejected). Type 12 reports front / rear
   ratio and front power share; no wheel differential speed or left / right split.
9. **Rig types 13–15 (version 0.2.0):** transmission with AGB and front axle (3 motors),
   with AGB and rear axle (3 motors), with AGB, front and rear axle (5 motors). No PTO.
   Same shafts and outputs as 8 / 9 / 10; set the downstream ratio to AGB × axle.
10. **Formula Node version** (`formula_node/`): the same calculation for one station
   without the DLL, checked identical to the DLL on 20 000 random cases.
11. **AGB 4×4 split check (section 6.7):** station configuration grows to 259 DBL
   (`agb_rear_share_pct`, `split_tolerance_pct` after `b2b_first_ratio`); results to
   32 DBL (`expected_split_front`, `split_error`, `split_check` before `configured`);
   new function `LRC_SetDiffLock`.
12. **Back-to-back output to output (section 6.5):** gear per transmission from n_IP / n_MID
   and n_OP / n_MID with separate gear tables. Station configuration 272 DBL
   (`gear_count_2`, `gear_ratios_2[12]` after `split_tolerance_pct`); results 36 DBL
   (`ratio_t1`, `ratio_t2`, `detected_gear_2`, `gear_ratio_error_2` after `torque_ratio`).

## 11. Testing

Rust tests with the worked examples of section 8 for every rig type, a randomized test
(power balance, sign handling, no NaN, no division by small numbers), C interface tests,
and an HTML report showing all output parameters per rig type for a set of example
operating points.
