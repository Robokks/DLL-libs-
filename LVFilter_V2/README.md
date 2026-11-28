# LVFilter V2 — Method 1, engineering preview

## Release contents and verification status

- `bin/LVFilter_V2_C_x86.dll` and `bin/LVFilter_V2_C_x64.dll`: compiled native C compatibility builds. One export, `LVF_AutoFilter`; PE machine type and KERNEL32.dll imports verified, not executed on Windows. These do not require Python, .NET or a VC redistributable. They use Windows system heap APIs.
- `bin/libLVFilter_V2_C_linux_x64.so`: compiled and tested generic Linux x86-64 library. Only libc.so.6 required; highest observed GLIBC symbol version 2.2.5. Candidate for Intel NI Linux RT, not certified or tested on any NI target. Verify controller architecture, OS, LabVIEW RT version and ABI before use. Not a Phar Lap/VxWorks binary.
- `src/lib.rs`: independent Rust port with the same ABI and algorithms. **Not compiled or tested in this environment**: Rust toolchain absent, network DNS blocked. No external Cargo crates; Rust standard library / platform runtime dependencies still need binary inspection. Windows Rust build requests static CRT, not independently verified. Rust has no guarantee of better performance or zero crashes.
- `../.github/workflows/lvfilter-rust.yml` is a ready-to-run CI definition, not an executed workflow. It builds and tests Windows x86/x64 and generic Linux x64, not an NI-specific SDK build. The Rust project is now maintained in Robokks/DLL-libs-; CI builds are tracked in Actions.
- `tests/`: functional tests, sanitizer stress harness, benchmarks and actual C results. Python/SciPy are test-only. No Python dependency in the runtime.

## Single LabVIEW Call Library Function Node

Export (C calling convention / cdecl):

```
int32_t LVF_AutoFilter(uint32_t id, int32_t mode, int32_t reset,
    const double *input, int32_t input_len,
    const double *config, int32_t config_len,
    double *output, int32_t output_len);
```

| Order | Name | CLFN type | Pass as / direction |
|---:|---|---|---|
| return | status | Signed 32-bit integer | value |
| 1 | id | Unsigned 32-bit integer | value |
| 2 | mode | Signed 32-bit integer | value |
| 3 | reset | Signed 32-bit integer | value (0 or 1, convert Boolean explicitly) |
| 4 | input | 1D DBL array | Array Data Pointer, input |
| 5 | input_len | Signed 32-bit integer | value; Array Size(input) |
| 6 | config | 1D DBL array | Array Data Pointer, input |
| 7 | config_len | Signed 32-bit integer | value; Array Size(config) |
| 8 | output | 1D DBL array | Array Data Pointer, input/output; Initialize Array(DBL 0,N) before call |
| 9 | output_len | Signed 32-bit integer | value; Array Size(output) |

Use Run in any thread. Wire input, config, and output as distinct arrays, 8-byte aligned for DBLs. Never use Array Handle or pointer-to-handle. Empty arrays have length zero; pointers may be null for zero lengths only. Always derive actual lengths using Array Size, never a guessed constant. The output buffer is caller-owned, not resized by the DLL. The DLL retains only its own memory, never caller pointers. Do not unload or abort a native call while it is executing. Use a unique ID per independent stream; serialize calls to a single ID, or handle BUSY without silently dropping samples. A BUSY return does not advance filter history; missed samples change effective timing.

### Modes

| Mode | Purpose | Input len | Config len | Output len |
|---|---|---:|---:|---:|
| 0 | Initialize/configure | 0 | 6*N | 0 |
| 1 | Preconfigured processing (RT) | N | 0 | N |
| 2 | Release instance (idempotent) | 0 | 0 | 0 |
| 3 | Auto configure + process (Windows convenience) | N | 6*N | N |

`reset=1` clears the entire instance history immediately before processing (or in mode 0); use a one-call pulse. Mode 2 requires reset=0. IDs 1..256 on x86 and 1..1024 on x64. ID is a numeric slot, NOT a raw pointer. In mode 3, the first call creates/configures the slot; subsequent calls with identical configuration only process; any config or channel-count change transactionally creates a replacement and resets **all** channels in that instance. Invalid config preserves the previous instance. The first call after a restart with an existing ID should pulse reset. Use mode 2 once on normal loop exit. LabVIEW Abort cannot be detected reliably. Retained memory after Abort is bounded, but may preserve history. C compatibility builds clean up on normal library unload after callers stop; Rust Windows draft requires explicit mode 2 before unload (normal process exit reclaims memory). Never assume unload cleanup can run after an abnormal stop.

### Configuration array

Flat 1D DBL array: 6 fields per channel in order `[type, fs, f1, f2, window, alpha]`. Index 0..5 is channel 0, 6..11 is channel 1, etc. All fields finite; type and window must be exact integers. Use 0 for irrelevant fields. `fs` is actual **per-channel** sample rate; cutoff limits apply to IIR filters. Window 1..1,000,000, subject to memory caps. Alpha (0,1]. At 10 ms one sample/channel/call, fs=100 Hz. Normalized cutoff between 0.000001 and 0.499999 times fs; band filters require the same minimum separation. Fixed second-order IIR filters (low/high Butterworth, second-order band pass/stop, not fourth-order Butterworth bandpass). No resampling or timestamps.

| Type | Filter | Active fields |
|---:|---|---|
| 0 | Bypass | None |
| 1 | Low pass | fs, f1 |
| 2 | High pass | fs, f1 |
| 3 | Band pass | fs, f1, f2 |
| 4 | Moving average | window |
| 5 | Cumulative average | None |
| 6 | Exponential moving average | alpha |
| 7 | Band stop | fs, f1, f2 |
| 8 | Moving RMS | window |

Example four independent channels at 100 Hz: speed lowpass 5 Hz, torque moving average 10, pressure cumulative mean, vibration bandpass 2–20 Hz.

```
input = [1500, 250, 12.5, 0.8]
config = [1,100,5,0,0,0, 4,0,0,0,10,0, 5,0,0,0,0,0, 3,100,2,20,0,0]
output = [0,0,0,0]
id=1, mode=3, reset=0, input_len=4, config_len=24, output_len=4
```

On first call expected output `[1500,250,12.5,0]`. Lowpass/bandstop first output equals input; highpass/bandpass start at zero (steady DC initial condition). Moving averages/RMS use available samples during warmup. Cumulative mean persists until reset. A valid input value must have abs <= 1e150; NaN/Inf rejected.

### Windows and RT integration

Windows: mode 3 in the 10 ms loop; mode 2 on normal stop. Configuration is compared on every call; allocations only on create/change/release. Reconfiguration is not bounded by the steady-state time budget.

NI Linux RT: mode 0 before Timed Loop; mode 1 inside at 10 ms; mode 2 after Timed Loop. Preallocate LabVIEW arrays; avoid changing size or config inside the loop. No allocation, disk/network calls, sleep or intentional blocking lock in steady-state mode 1. The per-slot lock is a try-lock (immediately returns BUSY if occupied). Rust std implementation and Linux scheduler still require target timing qualification; cannot promise hard real-time deadlines. Generic .so may need rebuilding against matching NI SDK/sysroot. Deploy to the controller using the appropriate NI method and configure CLFN path to target library. For Phar Lap ETS or VxWorks a different build is necessary.

### Error codes (I32)

| Code | Meaning |
|---:|---|
| 0 | Success |
| -1 | Invalid ID, mode, reset, pointer, alignment, or overlapping output |
| -2 | Invalid array sizes |
| -3 | Reserved (legacy channel error) |
| -4 | Invalid filter configuration |
| -5 | Allocation failure |
| -6 | Invalid sample |
| -7 | Memory limit / counter overflow |
| -8 | Busy, same ID or memory reservation contention |
| -9 | RT instance missing or size differs |
| -10 | Internal failure / Rust panic or poisoned instance |

Outputs must be considered invalid on ANY nonzero status, including panic, and never used for closed-loop control. Typical validation failures leave output unchanged. No guarantee output is unchanged on internal failure. Do not use filtering to mask safety limits or interlocks. Raw array pointer correctness is still the LabVIEW caller's responsibility: neither C nor Rust can reliably validate arbitrary pointer memory or catch OS access violations.

### Memory / safety

4,096 channels per instance; x86 32 MiB per instance / 128 MiB total; x64 64 MiB per instance / 512 MiB total. These are accounted allocation payload limits, not exact process RSS; allocator overhead, registry, other process memory excluded. Old and new instance allocations both count during transaction; reconfiguration may return limit until space is available. Memory remains stable in steady state. Same-ID calls never block waiting on another same-ID caller. Distinct IDs independently process; configuration uses bounded atomic accounting. Filter operations O(N), ring updates O(1) per channel. C compatibility uses freestanding Windows cross-compile without stack protector; review and actual Windows testing required before production. Rust safe core reduces internal memory safety risks; C ABI remains unsafe and panic containment does not catch access violations or all out-of-memory conditions. No background threads. No hard RT guarantee.

### Build and verify

C: `bash compat/build.sh` (Clang, lld-link, GCC on Linux). Rust Windows: `build_rust_windows.ps1` with Rust and MSVC Build Tools installed (no Visual Studio IDE necessary). Generic Linux Rust: `cargo build --release --target x86_64-unknown-linux-gnu`. For NI RT rebuild with compatible toolchain/sysroot and confirm glibc symbols. For 32-bit/ARM targets use matching ABI/toolchain; no ARM binary provided.

`python tests/test_api.py bin/libLVFilter_V2_C_linux_x64.so` (SciPy optional). `gcc -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -DSTRESS_ONLY -no-pie -pthread tests/stress.c compat/auto.c -lm -o stress && ASAN_OPTIONS=detect_leaks=1 ./stress`.

Benchmarks: `gcc -O3 -pthread tests/stress.c -Lbin -l:libLVFilter_V2_C_linux_x64.so -Wl,-rpath,'$ORIGIN/bin' -o bench && ./bench`.

Testing performed: C generic Linux 10 API tests including SciPy low/high pass; 80,000 create/release cycles and 1,280,000 process calls with 8 independent threads under ASan/UBSan; benchmark on shared Intel Xeon Platinum 8573C environment (not PXI hardware). Also retained benchmark taken concurrently with stress: observed mode 3 maximum >10 ms at 4096 channels, demonstrating scheduling jitter. No 72-hour wall-clock endurance, 1 billion calls, actual LabVIEW, Windows execution, NI RT, Rust runtime, or C-vs-Rust performance comparison has been completed. Engineering preview, not a production-qualified release.