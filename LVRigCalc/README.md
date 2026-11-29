# LVRigCalc

Drivetrain test rig calculations for LabVIEW: **power, losses, efficiency, gear
ratios, gear detection, torque / power split**, for 15 rig types (transmission,
back-to-back, transaxle, front / rear axle, transmission with axles, AGB 4×2 / 4×4, transmission + AGB with front / rear / both axles,
with or without PTO and slave gearboxes). Specification: [`SPEC.md`](SPEC.md).

**LabVIEW integration:** [`docs/LVRigCalc_LabVIEW_Guide.md`](docs/LVRigCalc_LabVIEW_Guide.md)
(HTML version next to it). Simulator: [`simulator/`](simulator/README.md).

No DLL wanted? [`formula_node/`](formula_node/README.md) has the same calculation as
LabVIEW Formula Node code, checked identical to the DLL.

The rig type is a configuration: one call calculates up to 16 stations, and each
station outputs only the parameters its rig type has (SPEC section 7).

## Functions (`lvrigcalc.h`)

| Order | Function | Notes |
|---|---|---|
| 1 | `LRC_Init(count)` | 1–16 stations |
| 2 | `LRC_Configure(id, config)` | `LrcStationConfig`: cluster of 272 DBL (rig type, gear table, ratios, thresholds, 8 shaft settings) |
| 3 | `LRC_Execute(...)` | Every loop |
| – | `LRC_Reset(id)` | Clear the averaging buffer |
| – | `LRC_SetDiffLock(id, locked)` | AGB 4×4 (rig 12, 15): diff lock 0 off (expected 30 / 70 front / rear), 1 on (50 / 50) |
| last | `LRC_Close()` | |

`LRC_Execute` arrays: inputs `speed[]`, `motor_torque[]`, `rts_torque[]`, `sgb_gear[]`
(DBL, stations × 8 in shaft order IP, OP, MID, FA_LH, FA_RH, RA_LH, RA_RH, PTO);
outputs `shaft_torque[]`, `shaft_speed[]`, `shaft_power[]` (DBL), `shaft_source[]`,
`sgb_gear_used[]` (U8), and `results[]`: one `LrcResult` cluster of 36 DBL per
station (power in / out / loss, efficiency + valid / plausible flags, power flow
mode, back-to-back efficiencies, overall / front / rear / PTO ratios with errors,
detected gear, differential speeds, torque and power split, PTO share, torque ratio).

Call Library Function Node: C calling convention, run in any thread, arrays as
*Array Data Pointer* (pre-allocate outputs), clusters as *Adapt to Type*.

## See it

```
cargo build --release
python tools/rig_report.py     # rig_report.html: every rig type, example point, its output parameters
```

## Stress test

`cargo test --release --test stress -- --nocapture` runs 100 000 cycles over 16 stations with
every rig type: random and abusive inputs (NaN, ±inf, 1e300), reconfiguration, rejected
configurations, resets and diff lock changes during the run, with every output checked each
cycle. It also checks that `LRC_Execute` never allocates, that results are deterministic,
that averaging converges, the C interface from 6 threads at once, and the execute time
(about 10 µs for 16 stations with averaging 100).

## Tests

```
cargo test                     # worked examples per rig type, rules, 20,000 random cases
python tests/test_api.py target/release/liblvrigcalc.so
```
