# LVRigCalc Rig Simulator

`rig_simulator.html` opens in any browser, with no install. It contains the LVRigCalc
calculation compiled to WebAssembly from the same Rust source as the DLL, so the
results are the DLL's results.

- **Condition builder:** drive / coast / idle, gear, input speed and torque, UUT
  efficiency, front / rear and left / right split, PTO share, sensor faults (NaN). It
  generates consistent measured values for every shaft, including SGB and sign handling.
- **Shafts:** edit speed, torque, torque source, signs, friction, SGB ratios
  (none / single / multiple), SGB gear (auto or fixed) and SGB efficiencies.
- **Live run:** calls the DLL every cycle with noisy inputs; use "Averaging samples".
- **Test suite:** 29 conditions over all 15 rig types with expected results.

Rebuild after a code change (from `LVRigCalc/`):

```
cargo build --release --lib --target wasm32-unknown-unknown
python simulator/build_simulator.py
```
