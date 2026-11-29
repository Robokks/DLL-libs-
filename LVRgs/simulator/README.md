# RGS Gear Shifter Simulator

`rgs_simulator.html` opens in any browser (no install). It contains the LVRgs block compiled to
WebAssembly from the same Rust source as the DLL, driving a simulated 3-axis robot.

- **2D gate pattern** (shift / select): gates, neutral lines, curves, planned path, commanded
  and actual position with trail.
- **3D view** (drag to rotate): X / Y / Z path and the gripper height.
- **Commands:** Auto (gear buttons) / Manual (set X / Y / Z), Start, Stop, Home, Operator ack,
  Fault reset, last range.
- **Fault injection:** block synchronizer (engage stalls with high torque → retry → engage
  failed), torque spike, slow drive, move lever by hand.
- **Probe:** state, location ID + text, interlock ID + text, time in location, step, positions,
  velocities, torque limit, retries; the DLL's event trace.
- Three gearbox presets: 6-speed type A (Y = shift), 12-speed with two ranges and curves,
  6-speed type B (X = shift).

Rebuild after a code change (from `LVRgs/`):

```
cargo build --release --lib --target wasm32-unknown-unknown
python simulator/build_simulator.py
```
