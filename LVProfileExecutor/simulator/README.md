# Native browser simulator
No LabVIEW or hardware connection. Python is the simulator host only, not a dependency of the DLL.
Build from LVProfileExecutor: cargo build --release.
Run: python simulator/server.py --library target/release/LVProfileExecutor.dll
Linux: target/release/libLVProfileExecutor.so. Python architecture must match library.
Open http://127.0.0.1:8765. Optional import: pip install openpyxl xlrd.
Steps worksheet headers match Step in the C header; dwell_hr/dwell_min alternatively accepted.
Tests: python simulator/test_sim.py --library <path> --endurance 1000000.
Configuration and checkpoint IO are host-side. The virtual mechanical model currently supports series gearboxes; the native power API supports arbitrary boundaries. Native checkpoint rejects active override. Virtual endurance does not establish real wall-clock endurance or RT safety. Do not connect to machinery.

Virtual rig: configurable motor/load dynamics and independent PID, gear-specific ratio maps, mechanical and sensor fault injection, profile generator with six patterns and CSV/XLSX export. The virtual topology is series only; native boundaries are arbitrary. Reduced-order synthetic plant, not physical qualification. One million virtual calls in CI (not completed steps or wall-clock endurance).

## RLD profiles
RLD tab accepts CSV/XLS/XLSX with mapped timestamp, shaft RPM, Nm and integer gear columns. Synthetic demo, recorded or resampled conversion, signed torque, scaling, repeat count, gap validation, gear-change retention and native profile validation. 4096 step cap; 50 ms resampling multiples. Step conversion uses time deltas as ramps, zero dwell, and adds handshake overhead. Exact time-scheduled replay is not implemented; no road-speed/force conversion without vehicle parameters. XLS/XLSX require xlrd/openpyxl.

## Portable Windows executable
The x64 GitHub Actions job bundles the native Rust DLL, web UI and Python/spreadsheet runtime into LVProfileSimulator.exe using PyInstaller. The EXE automatically opens the local browser at http://127.0.0.1:8765. No Python or LabVIEW installation required. Close the console to stop. Session files persist under %LOCALAPPDATA%/LVProfileSimulator/session, independent of the EXE location. Replace the existing EXE with newer releases; no installer or versioned install folder. Use --no-browser, --port or --folder to customize. Release is an engineering preview for offline simulation only.
