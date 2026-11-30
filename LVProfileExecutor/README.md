# LVProfileExecutor — engineering preview 0.1.0

**Not production-ready. Do not connect to real hardware.** Existing LVFilter project is unchanged.
Four independent cyclic C ABI functions: profile, shutdown, gear ratio and power/efficiency.
Nominal 50 ms host cycle; use monotonic milliseconds. No file I/O or allocation in cyclic calls.
Initialize/destroy opaque profile and shutdown handles outside the loop. Never call the same handle
concurrently. Host must serialize command ownership and implement independent safety protection.
All pointers must be aligned, valid, nonoverlapping and sized as documented; no Rust/LabVIEW array
descriptor crossing the ABI. C header uses native C alignment; verify sizeof/offset on each target.
Use unsigned 32-bit 0/1 instead of native LabVIEW Boolean in ABI. Return 0 means call accepted,
not hardware success. Negative returns denote invalid pointer/count; outputs invalid on error.
Array length maximum 4096; output buffers caller-owned and same length as corresponding input.
Handle use-after-free, arbitrary invalid pointers and aliasing cannot be detected by Rust.

## Preview interface
Profile create accepts prevalidated Step array and Config, unique nonzero request seed (host must
reserve nonoverlapping ID ranges across runs). Block IDs contiguous, repeat count consistent;
block zero means outside a block. Command IDs strictly increasing per handle.
Commands: 1 fresh, 2 stop, 3 pause (hold during ramp/dwell only), 4 in-memory resume/continue,
5 skip, 6 jump (target step ID), 7 manual checkpoint request. Request kinds: 1 interlock,
2 drive ON, 3 drive OFF, 4 gear shift, 5 ramp. ACK requires matching kind and ID and ack_ok=1.
Profile state IDs: 0 idle,1 prep,2 interlock,3 drive,4 unload,5 shift RPM,6 off,7 shift,
8 ramp,9 dwell,10 pause,11 stopped,12 complete,13 error. Host retains continuous safety interlocks
and must verify actual gear and drive state, including safe shifting while drive off.
Profile stop relinquishes setpoint validity; LabVIEW arbitrates shutdown separately.
Shutdown states 0 idle,1 torque unload,2 speed reduction,3 drive off,4 completed,5 error.
Shutdown uses actual feedback and tolerance stabilization, external emergency overrides.
Power boundary port direction +1 means positive signed shaft power entering boundary, -1 means
leaving; point direction corrects sensor orientation. Reverse flow classified by signed power.
No clamping of efficiency; zero/low power or invalid points mark efficiency invalid.

## Remaining before V1.0
XLS/XLSX import; full limits/gear ID validation; disk tracker and atomic recovery; history and
manual checkpoint acknowledgement; persistent continue; override; independent internal ramp;
separate speed/torque ramp completion counters (preview counts external combined phase transitions);
event logs, statistics, timing/latency instrumentation, full simulation, drive/gear timeouts,
continuous handshake/fault policy, independent ramp outputs, energy and averaging, rig config mapping,
LabVIEW CLFN wrapper and target-specific ABI tests. Complete step and shutdown feedback edge cases,
CI benchmarks, memory endurance, and actual NI hardware qualification remain mandatory.
The preview must not be used to control machinery.

## Build
cargo test --release
cargo build --release
CI builds and tests on Windows x86/x64 and generic Linux x64. Linux build is not NI RT qualification.
