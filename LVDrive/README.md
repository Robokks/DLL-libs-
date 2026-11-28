# LVDrive

Drive axis blocks for LabVIEW, built step by step from [`SPEC.md`](SPEC.md).

| Block | Status |
|---|---|
| **Ramp block** (SPEC section 5) | **Implemented** (version 0.1.0) |
| Limits, PID, modes, PROFIdrive state machine, telegrams 1 / 111 / free | Specified, not yet implemented |

Platforms and build: same as LVActuator: Windows x86 / x64, Linux x64,
NI Linux RT x64 and ARMv7 (glibc 2.17+), built and tested by
`.github/workflows/lvdrive-rust.yml`.

## Ramp block

A ramp-function generator for speed or torque set points. One engine holds up
to **256 ramp channels** (e.g. a speed and a torque ramp per axis) and runs
them all with one call per loop.

| Feature | Setting |
|---|---|
| Ramp time as a **rate** (units/s), **time for full range** (s for `max_value`), or **time to target** (s for every set point change) | `ramp_time_mode`, `acceleration`, `deceleration` |
| Acceleration while the magnitude rises, deceleration while it falls; a zero crossing decelerates to 0 first | |
| **S-curve** (jerk limit), stops exactly at the target | `jerk` (0 = linear) |
| Rate limit for every mode | `rate_limit` (0 = none) |
| **Quick stop** to 0 | `quick_stop_rate` |
| **Fly catch**: start from the actual value on enable, or on a sync edge | `fly_catch`, `sync[]` input |
| **Tracking window**: never run more than N ahead of a drive that cannot follow | `tracking_window` |
| Scaled drive output: value / `max_value` × `max_count` (e.g. 16384), clamped, NaN-safe | `max_value`, `max_count` |
| Hold, bypass (ramp disabled = output follows the set point), NaN set point = output held | inputs |

### Functions (`lvdrive.h`)

| Order | Function | Notes |
|---|---|---|
| 1 | `LDR_RampInit(count)` | 1–256 channels |
| 2 | `LDR_RampConfigure(id, config)` | `LdrRampConfig` = cluster of **10 DBL** (no padding on any platform). Reconfiguring keeps the current output |
| – | `LDR_RampPreset(id, value)` | Set the output, e.g. after a restart |
| 3 | `LDR_RampExecute(...)` | Every loop, arrays of `count` elements, index = channel |
| last | `LDR_RampClose()` | |

`LDR_RampExecute` parameters:

| Parameter | LabVIEW type | Meaning |
|---|---|---|
| `time_ms` | U32 | Tick Count (ms); roll-over handled; one step covers at most 1 s |
| `count` | I32 | Number of channels |
| `setpoint[]`, `actual[]` | DBL arrays | Set point, actual value (feedback) |
| `enable[]`, `quick_stop[]`, `hold[]`, `sync[]` | U8 (Boolean) arrays | Ramp inputs |
| `value[]` | DBL array (output) | Ramped value |
| `counts[]` | I16 array (output) | Ramped value in drive counts |
| `ramp_over[]` | U8 array (output) | Target reached |
| `state[]` | U8 array (output) | 0 reached, 1 accelerating, 2 decelerating, 3 quick stop, 4 held, 5 tracking, 6 bypass, 7 invalid set point |
| `rate[]` | DBL array (output) | Rate of change, units/s |

Call Library Function Node: calling convention C, run in any thread, arrays as
*Array Data Pointer* (outputs pre-allocated), the config cluster as *Adapt to
Type*. Every function returns an I32 error code (0 = OK).

### See it

```
cargo build --release
python tools/ramp_report.py          # writes ramp_report.html: profiles from the real DLL
```

### Tests

```
cargo test                            # 26 tests incl. 3000 random ramps in release
python tests/test_api.py target/release/liblvdrive.so
```
