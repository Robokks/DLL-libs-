# Testing the DLL from LabVIEW

Three ways, from simplest to most realistic. LabVIEW VIs are binary files and
are not stored in this repository; the steps below describe how to build them.

## Option A: DLL simulation mode (no extra software)

The DLL generates the feedback itself (SPEC.md section 14.8).

1. `LVA_Init(count)` and `LVA_Configure(id, config)` as usual. Set
   `simulated_travel_ms` in each command's settings (e.g. 1000).
2. Call `LVA_SetSimulation(1)` once.
3. Run your normal loop with `LVA_Execute`. The feedback input arrays are
   ignored; wire arrays of zeros of length `count`.
4. To test a timeout fault, set `simulated_travel_ms` longer than `feedback_delay_ms`.

Good for testing your LabVIEW application logic and HMI. It does not model
stuck switches or spring return.

## Option B: Python plant model through the Python Node (LabVIEW 2018 or later)

Uses the same physical model as the Python simulator (`plant.py`), including
fault injection.

**Setup**
- Install 64-bit or 32-bit Python matching your LabVIEW bitness, in a version
  your LabVIEW release supports for the Python Node.
- Copy `plant.py` next to your test VI.

**Block diagram**

```
Open Python Session ─┐
                     ├─ Python Node: plant.py / labview_create(count, double_acting, travel_ms, feedback_count)
                     │
  While loop (10 ms) ┼─ LVA_Execute(time, health, count, Cmd[], EngFB[], DisFB[], MidFB[], ...)
                     │        │ Engage[], Disengage[]
                     │        ▼
                     ├─ Python Node: plant.py / labview_step(dt_ms, Engage[], Disengage[])
                     │        │ returns 2D array [Disengaged[], Engaged[], Mid[]]
                     │        ▼
                     │   Index Array → shift registers → next LVA_Execute feedback inputs
                     │
                     └─ (button) Python Node: labview_inject_fault(id, "jam", 1)
Close Python Session
```

| Python function | Inputs | Output |
|---|---|---|
| `labview_create` | count (I32), double_acting (I32 0/1), travel_time_ms (DBL), feedback_count (I32) | count (I32) |
| `labview_step` | dt_ms (DBL), engage (U8 array), disengage (U8 array) | 2D I32 array: rows disengaged, engaged, mid |
| `labview_sensor_raw` | – | DBL array: position sensor mA per actuator, for `LVA_ExecuteSensor` |
| `labview_inject_fault` | actuator_id (I32), fault (string), value (DBL) | 0 |

Fault names: `jam`, `slow` (value = factor), `stuck_engaged`, `stuck_disengaged`,
`stuck_mid` (value 1 = stuck ON, 0 = stuck OFF), `broken_engage`,
`broken_disengage`, `sensor_broken`, `sensor_stuck`, `clear`.

For actuators with a position sensor, use `LVA_ConfigureSensor` /
`LVA_ExecuteSensor` and wire `labview_sensor_raw()` (converted to SGL) to
`position_raw`.

Convert the I32 feedback rows to U8 arrays before wiring them to `LVA_Execute`.
Use the same `dt_ms` as your loop period.

## Option C: pure LabVIEW plant (no Python)

Re-create the plant model in LabVIEW, one element per actuator, using
shift registers for `stroke_percent` and `direction`:

```
speed     = 100 / travel_time_ms                       (% per ms)
direction = single acting : +1 if Engage else -1
            double acting : +1 if Engage, -1 if Disengage,
                            0 if no solenoid and 3 feedbacks, else unchanged
stroke    = clamp(stroke + direction * speed * dt_ms, 0, 100)
            (double acting: direction = 0 when an end is reached)

DisengagedFB = stroke <= 2
EngagedFB    = stroke >= 98
MidFB        = feedback_count = 3 AND |stroke - 50| <= 3
```

## Checking results

Compare your LabVIEW run with the Python report: `python run_scenarios.py`
writes `scenario_report.html` with the expected timing for each scenario.
Use the same configuration values in LabVIEW and the waveforms should match.
