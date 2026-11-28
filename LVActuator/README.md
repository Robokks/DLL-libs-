# LVActuator

Native library (DLL / .so) for LabVIEW that controls up to **256 hydraulic or
pneumatic actuators** with one call per loop: single or double acting,
0 / 2 / 3 feedbacks, engage / disengage / mid.

- Behaviour: [`SPEC.md`](SPEC.md) (section numbers are referenced in the code)
- C interface: [`lvactuator.h`](lvactuator.h)

## Builds

| Platform | File |
|---|---|
| Windows x64 | `LVActuator_x64.dll` |
| Windows x86 | `LVActuator_x86.dll` |
| Linux x64 | `libLVActuator_linux_x64.so` |

Built and tested by GitHub Actions (`.github/workflows/lvactuator-rust.yml`).
NI Linux RT and LabVIEW qualification is pending.

## Using it from LabVIEW

Use one **Call Library Function Node** per function, calling convention **C**.

| Order | Function | Notes |
|---|---|---|
| 1 | `LVA_Init(count)` | Once. `count` = number of actuators (1–256) |
| 2 | `LVA_Configure(id, config)` | Once per actuator. `config` = cluster matching `LvaActuatorConfig` (all U32), passed by pointer |
| 3 | `LVA_Execute(...)` | Every loop iteration. All arrays have `count` elements, index = actuator ID |
| – | `LVA_Reset` / `LVA_ResetAll` | Operator fault reset |
| – | `LVA_GetStatus`, `LVA_SetCycleCount`, `LVA_SetSimulation`, `LVA_GetVersion` | As needed |
| last | `LVA_Close()` | At shutdown |

`LVA_Execute` parameter types:

| Parameter | LabVIEW type | Pass as |
|---|---|---|
| `time_ms` | U32 (Tick Count ms) | Value |
| `system_health` | U8 (Boolean) | Value |
| `count` | I32 | Value |
| `command` | I8 array | Array data pointer |
| feedback, reset, interlock, permissive | U8 (Boolean) arrays | Array data pointer |
| `engage`, `disengage`, `task_over`, `position`, `command_error` | U8 arrays | Array data pointer (pre-allocated, `count` elements) |
| timers, `travel_time_ms`, `cycle_count` | U32 arrays | Array data pointer (pre-allocated) |
| `fault_id` | U16 array | Array data pointer (pre-allocated) |
| `first_out_fault_id` | U16 | Pointer to value |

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
