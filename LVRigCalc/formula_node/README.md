# LVRigCalc – Formula Node version

`rig_calc.formula.txt` is the LVRigCalc calculation for **one station** as LabVIEW
Formula Node code. Use it when you do not want a DLL. Its results are identical to
`LRC_Execute`: `check/check_formula.py` compiles the same text as C and compares it
with the DLL on 20 000 random cases (also run in CI).

## What LabVIEW does before the node

| DLL feature | In the Formula Node project |
|---|---|
| Moving average (`averaging_samples`) | Average speed / torque in LabVIEW (Mean PtByPt) before the node |
| SGB gear selection / auto-detect | Index the selected SGB gear's ratio and efficiencies into `sgb_i`, `eff_m`, `eff_u` (ratio 0 = no SGB) |
| Several stations | One Formula Node per station, or call it in a loop |

## Creating the node

1. Place a **Formula Node** (Programming ▸ Structures) on the block diagram.
2. Paste the content of `rig_calc.formula.txt`.
3. Right-click the border ▸ **Add Input** / **Add Output** for every terminal below,
   with exactly these names. All terminals are DBL; arrays are 1D DBL arrays.
4. Wire constants or the configuration cluster (unbundled) to the inputs.

Shaft index in every 8-element array: 0 IP, 1 OP, 2 MID, 3 FA_LH, 4 FA_RH,
5 RA_LH, 6 RA_RH, 7 PTO. For the AGB 4×4 rig (12) FA_LH is the front output and
RA_LH the rear output; for AGB 4×2 (11) OP is the output.

### Inputs

| Name | Type | Meaning |
|---|---|---|
| `rig_type` | DBL | 1–15 (SPEC.md section 3) |
| `pto` | DBL | 1 = PTO present (rig types 8–10 only) |
| `gear_count` | DBL | Entries used in `gears` (0–12) |
| `gears` | DBL[12] | Transmission gear ratios (reverse negative); back-to-back: transmission 1 |
| `gear_count2` | DBL | Back-to-back: entries used in `gears2` |
| `gears2` | DBL[12] | Back-to-back: gear table of transmission 2 |
| `downstream` | DBL | Axle × AGB ratio after the transmission, 0 = 1 |
| `exp_front`, `exp_rear`, `exp_pto` | DBL | Expected ratios, 0 = no check |
| `tol_pct` | DBL | Gear detection tolerance, % |
| `min_speed` | DBL | rpm below which ratios are not calculated |
| `min_power` | DBL | kW below which efficiency is not calculated |
| `mid_measured` | DBL | Back-to-back: 1 = MID speed measured |
| `b2b_ratio1` | DBL | Back-to-back: ratio of transmission 1 (MID speed = n_IP / ratio) |
| `agb_rear` | DBL | AGB 4×4 (rig 12, 15): rear power share with diff lock off, %, 0 = 70 |
| `split_tol` | DBL | AGB 4×4: allowed split deviation, % points, 0 = 5 |
| `diff_lock` | DBL | AGB 4×4: 1 = diff lock on (expected 50 / 50) |
| `speed` | DBL[8] | Measured speed, rpm (at the motor side of the SGB) |
| `mtq`, `rtq` | DBL[8] | Motor torque, RTS torque, Nm |
| `src` | DBL[8] | Torque source: 0 none, 1 RTS, 2 motor |
| `tsign`, `ssign` | DBL[8] | Torque sign, speed sign (±1) |
| `friction` | DBL[8] | Motor friction torque, Nm (motor torque source only) |
| `sgb_i` | DBL[8] | Selected SGB ratio, 0 = no SGB |
| `eff_m`, `eff_u` | DBL[8] | SGB efficiency power to motor / power to UUT |

### Outputs

| Name | Type | Meaning |
|---|---|---|
| `sh_tq`, `sh_n`, `sh_p` | DBL[8] | Shaft torque (Nm), speed (rpm), power (kW) at the UUT |
| `p_in`, `p_out`, `p_loss` | DBL | kW |
| `eff`, `eff_valid`, `eff_plaus` | DBL | Efficiency %, valid flag, plausible (0–100 %) flag |
| `flow` | DBL | 0 idle, 1 drive, 2 coast |
| `eff1`, `eff2`, `eff_est` | DBL | Back-to-back efficiencies, 1 = estimated (√η) |
| `ratio_valid`, `r_all` | DBL | Ratios valid flag, overall ratio |
| `gear`, `gear_err` | DBL | Detected gear (1..12, 0 = none), error % |
| `r_front`, `r_front_err`, `r_rear`, `r_rear_err`, `r_pto`, `r_pto_err` | DBL | Ratios and errors % |
| `dn_front`, `dn_rear` | DBL | Differential speed LH − RH, rpm |
| `spl_lf`, `spl_lr` | DBL | Left torque share front / rear, % |
| `spl_front` | DBL | Front power share, % |
| `p_pto`, `pto_share` | DBL | PTO power kW, % of input |
| `tq_ratio` | DBL | Sum output torque / input torque |
| `r_t1`, `r_t2` | DBL | Back-to-back: n_IP / n_MID, n_OP / n_MID |
| `gear2`, `gear2_err` | DBL | Back-to-back: detected gear of transmission 2, error % (`gear` = transmission 1) |
| `exp_split` | DBL | AGB 4×4: expected front power share, % |
| `split_err` | DBL | AGB 4×4: measured − expected front share, % points |
| `split_chk` | DBL | AGB 4×4: 0 not checked, 1 OK, 2 outside tolerance |

## Checking against the DLL

```
cargo build --release
python formula_node/check/check_formula.py target/release/liblvrigcalc.so 20000
```

The code is written in the C subset the Formula Node accepts (`float64` / `int32`
declarations, `for`, `if`, `?:`, `abs`, `sqrt`). It has not yet been pasted into a real
LabVIEW here; if LabVIEW reports a syntax error, the line number in the error points
into this file.
