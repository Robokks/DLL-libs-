# DLL libraries for LabVIEW

Native libraries for Windows and NI Linux RT.

- `LVFilter_V2/`: Method 1 independent channel filter engine (engineering preview). Windows x86/x64 and generic Linux x64 builds via GitHub Actions. NI controller qualification pending.
- `LVActuator/`: Hydraulic / pneumatic actuator control for up to 256 actuators (single / double acting, 0 / 2 / 3 feedbacks). Windows x86/x64, Linux x64 and NI Linux RT (x64 and ARM) builds via GitHub Actions. NI controller qualification pending.
- `LVDrive/`: SINAMICS drive axis logic (modes, ramp, limits, speed / torque / position loops, PROFIdrive telegrams 1 and 111). Ramp block implemented (0.1.0); the rest is specified, not yet implemented.
- `LVRigCalc/`: Test rig calculations (power, efficiency, gear ratio, gear detection, torque split) for 12 drivetrain rig types. Specification draft, not implemented yet.
