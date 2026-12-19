# RGS Gear Shifter Simulator

`rgs_simulator.html` opens in any browser (no install). It contains the LVRgs block compiled to
WebAssembly from the same Rust source as the DLL, driving a simulated 3-axis robot.

- **2D gate pattern** (shift / select): gates, neutral lines, curves, planned path, commanded
  and actual position with trail.
- **3D view** (drag to rotate): X / Y / Z path and the gripper height.
- **Commands:** Auto (gear buttons) / Manual (set X / Y / Z), Start, Stop, Home, Operator ack,
  Fault reset, last range.
- **Three neutrals** (DLL 0.2.0): the gear buttons have one **N** and two toggles **Low** / **High**
  (both may be off). N alone = default neutral **N-D** (target range 2), N + Low = N-L (0),
  N + High = N-H (1). When a gear is picked the toggles show its table range and are locked, so
  the range sent always matches the table. Status shows `N (default)`, `N-L`, `N-H`; N-D is drawn
  violet and labelled `N-D` in the 2D and 3D views and named in the planned path (row 17).
- **Configuration editor:** the last table row `N-D` (enabled, X, Y, Z = config 289–292) and home
  mode "Default neutral N-D" (2: homing ends engaged at N-D). The configuration is 293 DBL.
- **Fault injection:** block synchronizer (engage stalls with high torque → retry → engage
  failed), torque spike, slow drive, move lever by hand.
- **Probe:** state, location ID + text, interlock ID + text, time in location, step, positions,
  velocities, torque limit, retries; the DLL's event trace.
- Gearbox presets: Machine (actual positions; N-D enabled, home mode 2), 6-speed type A
  (Y = shift), 12-speed with two ranges and curves, 6-speed type B (X = shift); the last three
  have N-D disabled (N without Low / High then gives fault 2).

**Machine preset N-D is a placeholder** (X 67.5, Y 140, Z 60: halfway between N-L and N-H, Z at
the Z software limit 60). Replace it with the measured position. The DLL rejects an enabled N-D
outside the software limits, so a Z of 85 (like N-L / N-H) needs a Z limit maximum ≥ 85.

Rebuild after a code change (from `LVRgs/`):

```
rustup target add wasm32-unknown-unknown     # once
cargo build --release --lib --target wasm32-unknown-unknown
python simulator/build_simulator.py
python ../testbench/make_sim_pages.py        # the test bench page is built from the same template
```
