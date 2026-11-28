# LVActuator simulator

Test the DLL without hardware. The **real DLL** controls a **physical model**
of each actuator (piston, valve, spring, limit switches) in a closed loop:

```
        Cmd[], Interlock[] ...            Engage[], Disengage[]
 Operator ───────────────────►  LVActuator DLL  ──────────────────►  Plant model
 (dashboard / scenario)              ▲                                  │
                                     └──── EngagedFB[], DisengagedFB[], MidFB[] ◄┘
```

| File | Purpose |
|---|---|
| `lvactuator_dll.py` | Python wrapper of the DLL (ctypes), same calls as LabVIEW |
| `plant.py` | Actuator physics + fault injection. No dependencies, also used from LabVIEW |
| `simulator.py` | Closed loop: plant → DLL → plant, records every 10 ms cycle |
| `server.py` | Live HTML dashboard |
| `run_scenarios.py` | Automatic test scenarios → HTML report with timing diagrams |
| `web/` | Dashboard page, timing diagram renderer, shared style |
| [`LABVIEW_TESTING.md`](LABVIEW_TESTING.md) | How to test from LabVIEW |

Requirements: Python 3.9+, no extra packages. Build the DLL first:
`cargo build --release` in `LVActuator/`.

## 1. Live dashboard

```
python server.py
```
Open <http://localhost:8080>. Eight demo actuators (one of each kind, including an up/down conveyor with proximity sensors):

- Buttons for Disengage / Engage / Mid / No activity and Reset per actuator
- Interlock and Permissive switches, System health, Reset all, First-out fault
- **Inject plant fault**: jammed, slow (low pressure), stuck switch, broken solenoid, sticky valve (fails once, to see the retry)
- Animated cylinder, solenoid and switch lamps, timers, travel time, cycle count
- Two actuators with a **4-20 mA position sensor** (sensor only, and sensor + switches):
  sensor mA, actual position, speed, sensor faults; inject *sensor wire broken* or *sensor stuck*
- Live timing diagram of the selected actuator (last 15 s) and an event log

Options: `--port 8080`, `--library path/to/lvactuator.dll` (to test a Windows build).
Change the demo actuators in `DEMO_ACTUATORS` at the top of `server.py`.

## 2. Automatic scenarios + HTML report

```
python run_scenarios.py --report scenario_report.html
```

| Scenario | Checks |
|---|---|
| Engage and disengage | Pulse length, completion, travel time |
| Mid position | Mid from both ends, correct solenoid, stop at mid |
| Single acting | Solenoid held, Feedback + Time, spring return |
| Jammed actuator | Engage timeout fault, reset, recovery |
| Stuck switch | Multiple feedbacks fault |
| Actuator drifts | Position lost fault |
| Low pressure | Slow travel → timeout |
| Interlock | Solenoid OFF, latched fault 8 |
| Coil protection | Max solenoid ON time fault |
| Position sensor: engage and mid | Signals from the sensor, actual position, speed |
| Sensor wire broken | Sensor fault 1 (out of range) |
| Jam detected by the sensor | Sensor fault 2 (no movement), before the feedback timeout |
| Switch / sensor disagreement | Sensor fault 3 |
| Up/down conveyor: stop on the proximity edge | Momentary feedback: stop in the same cycle, coasting, latched position, mid, re-crossing a sensor |
| Conveyor: missed proximity sensor | Max run time stops the motor before the stopper |
| Sticky valve: retry succeeds | First attempt fails, retry works, retry warning set |
| Jammed with retries | Fault only after the last attempt |
| Conveyor start-up: mid search from above / below | Unknown position: search down, reverse at the bottom sensor, stop at mid |

The report shows PASS / FAIL per check and a timing diagram per scenario.
Exit code 1 when a check fails, so it also runs in CI. Add scenarios in
`build_scenarios()`.

## Plant model

- **Single acting**: solenoid ON → moves to engaged; OFF → spring returns.
- **Double acting, 2 feedbacks**: latching valve, a pulse moves the piston to the end.
- **Double acting, 3 feedbacks**: closed-centre valve, the piston moves only while a
  solenoid is ON (use Solenoid Mode "Hold until feedback").
- Limit switches: disengaged ≤ 2 %, engaged ≥ 98 %, mid 47–53 % of the stroke.
- Position sensor: 4–20 mA over the stroke with small noise (σ 0.2 %).
- **Up/down conveyor** (`plant="conveyor"`): motor runs only while an output is ON,
  small proximity sensors at 5 / 50 / 95 % (±0.5 %), coasts 1.5 % after the stop,
  stoppers at 0 / 100 %. Driving into a stopper shows **MOTOR OVERLOAD**.
