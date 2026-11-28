# Graph Report - DLL-libs-  (2026-11-28)

## Corpus Check
- 52 files · ~62,612 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 3)

## Summary
- 962 nodes · 2127 edges · 47 communities (40 shown, 7 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 106 edges (avg confidence: 0.87)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Actuator Scenario Tests
- Python DLL Wrapper & ABI Tests
- Ramp Block Tests
- Integration Guide & Visuals
- LVFilter Engine
- Actuator Config & Feedback Modes
- LVDrive CI Workflow
- LVFilter CI Workflow
- LabVIEW Plant Functions
- Plant Model (cylinder/conveyor)
- Actuator Engine & Errors
- Actuator Stress Test
- Position Sensor
- Actuator State Machine
- Actuator C Interface
- Solenoid Drive & Activity
- Simulator Scenarios
- Ramp Algorithm
- Python Config Structures
- LVDrive C Interface
- Dashboard Server
- Feedback & Simulated Feedback
- LVDrive Error Codes
- Guide HTML Builder
- Drive Spec & RT Reference
- Command Handling
- Ramp Profile Report
- LVActuator CI Workflow
- Ramp Engine (multi-channel)
- Execute Call Sequence
- CI Step Definitions
- CI Build Matrix
- Libraries & Platforms
- Engine Input/Output Arrays
- Roll-over Safe Timer
- Actuator Positions
- Ramp States
- CI Triggers
- Scenario Builder
- Ramp Execute API
- CI Toolchain Setup
- Ramp Time Modes
- LVActuator Package
- LVDrive Package
- LVFilter Package

## God Nodes (most connected - your core abstractions)
1. `config()` - 60 edges
2. `Actuator` - 45 edges
3. `ErrorCode` - 39 edges
4. `Target` - 32 edges
5. `Feedback` - 30 edges
6. `rate_config()` - 27 edges
7. `Simulator` - 26 edges
8. `Rig` - 23 edges
9. `ErrorCode` - 23 edges
10. `Engine` - 20 edges

## Surprising Connections (you probably didn't know these)
- `Platform builds (Windows x86/x64, Linux x64, NI Linux RT x64/ARMv7)` --implements--> `build`  [INFERRED]
  LVActuator/README.md → .github/workflows/lvactuator-rust.yml
- `Automatic scenarios with HTML report` --implements--> `Scenario`  [INFERRED]
  LVActuator/simulator/README.md → LVActuator/simulator/run_scenarios.py
- `Commands -1/0/1/2 (no activity, disengage, engage, mid)` --implements--> `plan_drive()`  [INFERRED]
  LVActuator/SPEC.md → LVActuator/src/actuator.rs
- `Analog position sensor (section 15)` --implements--> `SensorState`  [INFERRED]
  LVActuator/SPEC.md → LVActuator/src/sensor.rs
- `LVDrive library` --references--> `LVDrive specification`  [INFERRED]
  README.md → LVDrive/SPEC.md

## Import Cycles
- 1-file cycle: `LVActuator/src/timer.rs -> LVActuator/src/timer.rs`

## Hyperedges (group relationships)
- **Actuator protection functions** — lvactuator_spec_interlock_permissive, lvactuator_spec_coil_protection, lvactuator_spec_system_health, lvactuator_spec_momentary_feedback, lvactuator_spec_retry [INFERRED 0.85]
- **Set point chain: ramp, limits, PID** — lvdrive_spec_ramp, lvdrive_spec_limits, lvdrive_spec_pid, lvdrive_spec_operating_modes [EXTRACTED 1.00]
- **Shared LabVIEW DLL contract (CLFN, error codes, no allocation per cycle)** — lvfilter_v2_readme_lvf_autofilter, lvactuator_docs_lvactuator_guide_clfn_settings, lvdrive_readme_ramp_block, lvactuator_readme_platform_builds [INFERRED 0.85]

## Communities (47 total, 7 thin omitted)

### Community 0 - "Actuator Scenario Tests"
Cohesion: 0.06
Nodes (103): ALL_FAULT_TYPES, api_errors(), broken_wire_raises_out_of_range_after_delay(), BYPASS, bypass_completes_after_on_time_without_feedback(), command(), command_present_at_startup_waits_for_a_change(), common_fault_reset_clears_all_actuators() (+95 more)

### Community 1 - "Python DLL Wrapper & ABI Tests"
Cohesion: 0.05
Nodes (14): describe_fault(), LVActuatorDll, Simulator, ActuatorConfig, ApiTests, Arrays, CommandSettings, double_acting_config() (+6 more)

### Community 2 - "Ramp Block Tests"
Cohesion: 0.15
Nodes (34): close(), counts_are_clamped_to_max_count(), CYCLE_MS, deceleration_rate_applies_towards_zero(), disabled_ramp_passes_the_setpoint_through(), engine_reconfigure_keeps_the_output(), fly_catch_starts_from_the_actual_value_on_enable(), FULL_RANGE (+26 more)

### Community 3 - "Integration Guide & Visuals"
Cohesion: 0.05
Nodes (27): Cluster byte map, Fault ID decoder, Interactive Call Library Function Node, Actuator state machine diagram, Call Library Function Node settings, LVActuator guide: API usage and LabVIEW integration, Interactive integration guide (HTML), Troubleshooting table (+19 more)

### Community 4 - "LVFilter Engine"
Cohesion: 0.07
Nodes (26): ARG, BUSY, Channel, CLEANUP, CONFIG, COUNT, exact(), Instance (+18 more)

### Community 5 - "Actuator Config & Feedback Modes"
Cohesion: 0.08
Nodes (31): ActuatorConfig, CommandSettings, LvaActuatorConfig, LvaCommandSettings, MAX_RETRY_COUNT, parse_bool(), UNUSED_COMMAND, validate_command() (+23 more)

### Community 6 - "LVDrive CI Workflow"
Cohesion: 0.05
Nodes (38): defaults, permissions, runs-on, steps, strategy, run, GH_TOKEN, RUSTDOCFLAGS (+30 more)

### Community 7 - "LVFilter CI Workflow"
Cohesion: 0.05
Nodes (37): defaults, permissions, runs-on, steps, strategy, run, GH_TOKEN, file (+29 more)

### Community 8 - "LabVIEW Plant Functions"
Cohesion: 0.11
Nodes (11): Testing from LabVIEW: simulation mode, Python Node, pure LabVIEW plant, apply_fault(), labview_create(), labview_inject_fault(), labview_sensor_raw(), labview_step(), call(), config() (+3 more)

### Community 9 - "Plant Model (cylinder/conveyor)"
Cohesion: 0.10
Nodes (10): ActuatorPlant, ConveyorPlant, Plant model: cylinder, 3-position valve, conveyor, Automatic scenarios with HTML report, Live HTML dashboard, digitalPath(), drawTiming(), escapeText() (+2 more)

### Community 10 - "Actuator Engine & Errors"
Cohesion: 0.11
Nodes (14): Engine, ErrorCode, ArraySize, CommandNotSupported, InternalError, InvalidCommand, InvalidConfig, InvalidId (+6 more)

### Community 11 - "Actuator Stress Test"
Cohesion: 0.16
Nodes (15): ACTUATORS, Arrays, check_invariants(), CYCLES, DEFAULT_SCENARIOS, garbage_configurations_never_panic(), is_momentary_drive(), Moment (+7 more)

### Community 12 - "Position Sensor"
Cohesion: 0.12
Nodes (15): ExpectedMotion, FeedbackSource, SensorAndSwitches, SensorOnly, SwitchesOnly, LvaSensorConfig, SensorConfig, SensorFault (+7 more)

### Community 14 - "Actuator C Interface"
Cohesion: 0.22
Nodes (16): ENGINE, guarded(), lock_engine(), LVA_Close(), LVA_Configure(), LVA_ConfigureSensor(), LVA_GetStatus(), LVA_GetVersion() (+8 more)

### Community 15 - "Solenoid Drive & Activity"
Cohesion: 0.14
Nodes (14): Activity, Drive, Held, Off, Pulse, UntilFeedback, has_unexpected_feedback(), plan_drive() (+6 more)

### Community 16 - "Simulator Scenarios"
Cohesion: 0.18
Nodes (14): build_report(), build_scenarios(), conveyor(), conveyor_at(), retry_cylinder(), sensor_valve(), command(), double_acting() (+6 more)

### Community 17 - "Ramp Algorithm"
Cohesion: 0.17
Nodes (7): REF_RAMP_V1.1 ramp algorithm (reference), LdrRampConfig, MAX_STEP_S, moves_away_from_zero(), Ramp, RampConfig, RampInputs

### Community 18 - "Python Config Structures"
Cohesion: 0.15
Nodes (7): ActuatorConfig, CommandSettings, default_library_path(), DllError, make_config(), make_sensor_config(), SensorConfig

### Community 19 - "LVDrive C Interface"
Cohesion: 0.22
Nodes (10): guarded(), LDR_GetVersion(), LDR_RampClose(), LDR_RampConfigure(), LDR_RampInit(), LDR_RampPreset(), lock_ramps(), RAMPS (+2 more)

### Community 20 - "Dashboard Server"
Cohesion: 0.15
Nodes (6): main(), make_handler(), do_GET(), do_POST(), send(), SimulationThread

### Community 21 - "Feedback & Simulated Feedback"
Cohesion: 0.18
Nodes (7): SimulatedFeedback, Feedback, Target, .ALL, Disengage, Engage, Mid

### Community 22 - "LVDrive Error Codes"
Cohesion: 0.15
Nodes (10): ErrorCode, ArraySize, InternalError, InvalidConfig, InvalidId, NotInitialized, NullPointer, Ok (+2 more)

### Community 23 - "Guide HTML Builder"
Cohesion: 0.35
Nodes (7): build(), inline(), link(), load_visuals(), markdown_to_html(), slug(), table()

### Community 24 - "Drive Spec & RT Reference"
Cohesion: 0.18
Nodes (10): Customer 11-word free telegram (PQW 378-398), Reference LabVIEW RT project (AL-RT, reference only), Torque PID with coast / brake feed-forward (reference), Axis types: vector, servo, speed only, Speed and torque limits, Operating modes: speed, torque, position, jog, homing, PID block with feed-forward, PROFIdrive state machine (STW1 / ZSW1) (+2 more)

### Community 25 - "Command Handling"
Cohesion: 0.26
Nodes (5): ActuatorInputs, ActuatorOutputs, CycleContext, ActuatorStatus, MAX_ACTUATORS

### Community 26 - "Ramp Profile Report"
Cohesion: 0.31
Nodes (6): base(), load(), main(), plot(), RampConfig, run_case()

### Community 27 - "LVActuator CI Workflow"
Cohesion: 0.20
Nodes (10): defaults, permissions, runs-on, run, jobs, build, name, permissions (+2 more)

### Community 28 - "Ramp Engine (multi-channel)"
Cohesion: 0.27
Nodes (4): MAX_CHANNELS, RampInputArrays, RampOutputArrays, RampOutputs

### Community 29 - "Execute Call Sequence"
Cohesion: 0.24
Nodes (8): Call sequence Init / Configure / Execute / Close, execute(), ExecutePointers, input_array(), LVA_Execute(), LVA_ExecuteSensor(), output_array(), SensorPointers

### Community 30 - "CI Step Definitions"
Cohesion: 0.22
Nodes (9): steps, GH_TOKEN, RUSTDOCFLAGS, env, if, name, run, shell (+1 more)

### Community 31 - "CI Build Matrix"
Cohesion: 0.22
Nodes (9): strategy, file, os, output, python_arch, target, include, fail-fast (+1 more)

### Community 32 - "Libraries & Platforms"
Cohesion: 0.22
Nodes (8): Deployment to NI Linux RT, Filter types (IIR low/high/band, moving average, EMA, RMS), LVF_AutoFilter export, Per-instance and total memory limits, DLL libraries for LabVIEW, LVActuator library, LVDrive library, LVFilter_V2 library

### Community 33 - "Engine Input/Output Arrays"
Cohesion: 0.31
Nodes (3): ExecuteInputs, ExecuteOutputs, SensorOutputs

### Community 34 - "Roll-over Safe Timer"
Cohesion: 0.33
Nodes (3): counts_down_and_expires(), survives_tick_roll_over(), Timer

### Community 35 - "Actuator Positions"
Cohesion: 0.25
Nodes (6): Position, Disengaged, Engaged, Mid, Moving, Unknown

### Community 36 - "Ramp States"
Cohesion: 0.22
Nodes (9): RampState, Accelerating, Bypass, Decelerating, Held, InvalidSetpoint, QuickStop, Reached (+1 more)

### Community 37 - "CI Triggers"
Cohesion: 0.33
Nodes (6): on, pull_request, push, workflow_dispatch, paths, paths

### Community 39 - "Ramp Execute API"
Cohesion: 0.50
Nodes (3): input_array(), LDR_RampExecute(), output_array()

### Community 40 - "CI Toolchain Setup"
Cohesion: 0.50
Nodes (4): with, architecture, python-version, targets

### Community 41 - "Ramp Time Modes"
Cohesion: 0.50
Nodes (4): RampTimeMode, FullRange, Rate, TimeToTarget

## Knowledge Gaps
- **89 isolated node(s):** `lvactuator`, `Timeout`, `NoMovement`, `Engage`, `Disengage` (+84 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 311 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Actuator` connect `Actuator State Machine` to `Roll-over Safe Timer`, `Integration Guide & Visuals`, `Actuator Positions`, `Actuator Engine & Errors`, `Position Sensor`, `Solenoid Drive & Activity`, `Feedback & Simulated Feedback`, `Command Handling`?**
  _High betweenness centrality (0.265) - this node is a cross-community bridge._
- **What connects `lvactuator`, `Timeout`, `NoMovement` to the rest of the system?**
  _89 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actuator Scenario Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.0647419072615923 - nodes in this community are weakly interconnected._
- **Why does `LVActuator specification` connect `Integration Guide & Visuals` to `Libraries & Platforms`, `Actuator Config & Feedback Modes`, `LabVIEW Plant Functions`, `Actuator State Machine`, `Execute Call Sequence`?**
  _High betweenness centrality (0.262) - this node is a cross-community bridge._
- **Should `Python DLL Wrapper & ABI Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.05109218807848945 - nodes in this community are weakly interconnected._
- **Why does `DLL simulation mode` connect `LabVIEW Plant Functions` to `Integration Guide & Visuals`, `Actuator C Interface`?**
  _High betweenness centrality (0.207) - this node is a cross-community bridge._
- **Should `Ramp Block Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.14747474747474748 - nodes in this community are weakly interconnected._