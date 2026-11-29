# LVActuator

Native library (DLL / .so) for LabVIEW that controls up to **256 hydraulic or
pneumatic actuators** with one call per loop: single or double acting,
0 / 2 / 3 feedbacks, engage / disengage / mid.

- **Guide: API usage and LabVIEW integration**: [`docs/LVActuator_Guide.md`](docs/LVActuator_Guide.md),
  visual / interactive version [`docs/LVActuator_Guide.html`](docs/LVActuator_Guide.html)
  (open in a browser; rebuild with `python docs/build_guide.py` after editing the Markdown)
- Behaviour: [`SPEC.md`](SPEC.md) (section numbers are referenced in the code)
- Code reference: `cargo doc --open` (shipped as `api-reference/` in each release);
  every public item is documented (`#![deny(missing_docs)]`)
- C interface: [`lvactuator.h`](lvactuator.h)

## Builds

| Platform | File | Notes |
|---|---|---|
| Windows x64 (LabVIEW 64-bit) | `LVActuator_x64.dll` | Static C runtime, no redistributable needed |
| Windows x86 (LabVIEW 32-bit) | `LVActuator_x86.dll` | Static C runtime |
| Linux x64 and **NI Linux RT x64** (cRIO-903x/904x/905x, PXI, IC) | `libLVActuator_linux_x64.so` | Needs only glibc 2.17 or newer |
| **NI Linux RT ARM** (cRIO-906x, sbRIO, myRIO) | `libLVActuator_nilrt_armv7.so` | ARMv7, soft-float calling convention like NI's toolchain; glibc 2.4+ |

Built and tested by GitHub Actions (`.github/workflows/lvactuator-rust.yml`):
the ARM build runs all Rust tests under QEMU emulation. Not yet qualified on
real NI hardware.

**Momentary feedback (up/down conveyors, small proximity sensors):** set
`feedback_type = 1` per command; the output stops in the cycle the sensor is
seen and the position is latched. The sensor must stay ON for at least 2 loop
periods (SPEC.md section 16).

**Retry (SPEC.md section 17):** `retry_count` / `retry_delay_ms` per command.
Timeouts and no-movement are retried in the same direction; wiring / sensor
faults never are. Outputs `retry_attempt[]` (U8), `retry_total[]` (U32) and
`retry_warning[]` (U8) follow `command_error[]` in `LVA_Execute` /
`LVA_ExecuteSensor`. `LvaCommandSettings` is **40 bytes since 1.4.0**.

**Real-time notes:** `LVA_Execute` does not allocate memory, uses no threads
and does no I/O; one uncontended mutex lock per call. Call it from a single
timed loop.

**Deploying to NI Linux RT:** copy the `.so` to the target, e.g.
`/usr/local/lib/`, run `ldconfig`, and in the Call Library Function Node use
the library name `liblvactuator.so` (or the full path).

## Using it from LabVIEW

Use one **Call Library Function Node** per function, calling convention **C**.

| Order | Function | Notes |
|---|---|---|
| 1 | `LVA_Init(count)` | Once. `count` = number of actuators (1–256) |
| 2 | `LVA_Configure(id, config)` | Once per actuator. `config` = cluster matching `LvaActuatorConfig` (all U32), passed by pointer |
| 3 | `LVA_Execute(...)` | Every loop iteration. All arrays have `count` elements, index = actuator ID |
| 2 / 3 | `LVA_ConfigureSensor` / `LVA_ExecuteSensor` | Instead of `LVA_Configure` / `LVA_Execute` for actuators with an analog **position sensor** (SPEC.md section 15). `LVA_ExecuteSensor` also works for actuators without a sensor. |
| – | `LVA_Reset` / `LVA_ResetAll` | Operator fault reset |
| – | `LVA_GetStatus`, `LVA_SetCycleCount`, `LVA_SetSimulation`, `LVA_GetVersion` | As needed |
| last | `LVA_Close()` | At shutdown |

`LVA_Execute` parameter types:

| Parameter | LabVIEW type | Pass as |
|---|---|---|
| `time_ms` | U32 (Tick Count ms) | Value |
| `system_health` | U8 (Boolean) | Value |
| `fault_reset` | U8 (Boolean) | Value. Common: rising edge resets all actuators (since 1.3.0) |
| `count` | I32 | Value |
| `command` | I8 array | Array data pointer |
| feedback, permissive | U8 (Boolean) arrays | Array data pointer |
| interlock | U16 array: interlock number, 0 = OK | Array data pointer |
| `engage`, `disengage`, `task_over`, `position`, `command_error` | U8 arrays | Array data pointer (pre-allocated, `count` elements) |
| timers, `travel_time_ms`, `cycle_count` | U32 arrays | Array data pointer (pre-allocated) |
| `fault_id` | U16 array | Array data pointer (pre-allocated) |
| `first_out_fault_id` | U16 | Pointer to value |

`LVA_ExecuteSensor` adds `position_raw` (SGL array, mA / V) after `permissive`,
and `actual_position_pct`, `speed_pct_per_s` (SGL arrays) and `sensor_fault`
(U8 array) after `command_error`. The sensor settings cluster `LvaSensorConfig`
mixes SGL and U32 fields, all 32-bit.

Every function returns an I32 error code (0 = OK, see `lvactuator.h`).

## Simulator and HTML dashboard

`simulator/` tests the DLL without hardware: the real DLL drives a physical
model of each actuator. It has a live HTML dashboard (`python simulator/server.py`),
automatic scenarios with an HTML timing-diagram report
(`python simulator/run_scenarios.py`) and a LabVIEW testing guide.
See [`simulator/README.md`](simulator/README.md).

## Source structure

| File | Purpose |
|---|---|
| `src/types.rs` | Commands, positions, feedback, fault types, enums |
| `src/config.rs` | Configuration layout and validation |
| `src/timer.rs` | Roll-over safe millisecond timer |
| `src/actuator.rs` | State machine of one actuator (processing order at the top of the file) |
| `src/sensor.rs` | Position sensor: scaling, derived signals, speed, sensor faults |
| `src/engine.rs` | All actuators, executed with one call; no allocation per cycle |
| `src/ffi.rs` | Functions exported to LabVIEW; the only `unsafe` code; panics are caught |
| `src/error.rs` | Error codes |
| `tests/scenarios.rs` | One test per rule of SPEC.md |
| `tests/test_api.py` | Loads the built library and tests the C interface |

## Build and test locally

```
cargo test                                   # scenario + unit tests
cargo build --release
python tests/test_api.py target/release/liblvactuator.so   # or lvactuator.dll
```
