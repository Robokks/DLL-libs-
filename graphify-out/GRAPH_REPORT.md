# Graph Report - DLL-libs-  (2026-11-29)

## Corpus Check
- 52 files · ~62,612 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 3)

## Summary
- 965 nodes · 2165 edges · 39 communities (31 shown, 8 thin omitted)
- Extraction: 94% EXTRACTED · 6% INFERRED · 0% AMBIGUOUS · INFERRED: 138 edges (avg confidence: 0.89)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Actuator Scenario Tests
- Actuator Engine
- Actuator ABI Tests
- LVFilter Engine
- Integration Guide & Visuals
- Ramp Block Tests
- Plant Model (cylinder/conveyor)
- LVActuator CI Pipeline
- LVDrive CI Workflow
- LVFilter CI Workflow
- Actuator Config & Feedback Modes
- Actuator State Machine
- Position Sensor
- Actuator Stress Test
- Solenoid Drive & Activity
- Simulator Core
- Simulator Scenarios
- Python DLL Wrapper
- LVDrive C Interface
- Dashboard Server
- Feedback & Simulated Feedback
- Ramp Engine (multi-channel)
- Python Config Structures
- Drive Spec & RT Reference
- Ramp Algorithm
- Guide HTML Builder
- Ramp Profile Report
- LVDrive Error Codes
- Ramp Configuration
- Roll-over Safe Timer
- Actuator Positions
- Ramp States
- Scenario Builder
- Commands
- LVActuator Package
- LVDrive Package
- LVFilter Package

## God Nodes (most connected - your core abstractions)
1. `config()` - 60 edges
2. `Actuator` - 46 edges
3. `ErrorCode` - 39 edges
4. `Target` - 32 edges
5. `Feedback` - 30 edges
6. `Simulator` - 27 edges
7. `rate_config()` - 27 edges
8. `Rig` - 23 edges
9. `ErrorCode` - 23 edges
10. `Engine` - 21 edges

## Surprising Connections (you probably didn't know these)
- `Ramp block (LVDrive DLL)` --implements--> `LdrRampConfig`  [INFERRED]
  README.md → LVDrive/lvdrive.h
- `Platform builds (Windows x86/x64, Linux x64, NI Linux RT x64/ARMv7)` --implements--> `build`  [INFERRED]
  LVActuator/README.md → .github/workflows/lvactuator-rust.yml
- `Actuator block (LVActuator DLL)` --references--> `build`  [INFERRED]
  README.md → .github/workflows/lvactuator-rust.yml
- `Ramp block (LVDrive DLL)` --references--> `build`  [INFERRED]
  README.md → .github/workflows/lvdrive-rust.yml
- `Filter block (LVFilter_V2 DLL)` --references--> `build`  [INFERRED]
  README.md → .github/workflows/lvfilter-rust.yml

## Import Cycles
- 1-file cycle: `LVActuator/src/timer.rs -> LVActuator/src/timer.rs`

## Hyperedges (group relationships)
- **Actuator protection functions** — lvactuator_spec_interlock_permissive, lvactuator_spec_coil_protection, lvactuator_spec_system_health, lvactuator_spec_momentary_feedback, lvactuator_spec_retry [INFERRED 0.85]
- **Set point chain: ramp, limits, PID** — lvdrive_spec_ramp, lvdrive_spec_limits, lvdrive_spec_pid, lvdrive_spec_operating_modes [EXTRACTED 1.00]
- **Shared LabVIEW DLL contract (CLFN, error codes, no allocation per cycle)** — lvfilter_v2_readme_lvf_autofilter, lvactuator_docs_lvactuator_guide_clfn_settings, lvdrive_readme_ramp_block, lvactuator_readme_platform_builds [INFERRED 0.85]
- **Actuator block (LVActuator DLL): spec, code, tests, CI** — readme_actuator_block, lvactuator_spec_spec, lvactuator_docs_lvactuator_guide_guide, lvactuator_src_actuator_actuator, lvactuator_src_engine_engine, lvactuator_src_sensor_sensorstate, lvactuator_src_ffi_lva_execute, lvactuator_src_ffi_lva_executesensor, lvactuator_lvactuator_lvaactuatorconfig, lvactuator_tests_stress_check_invariants, lvactuator_tests_scenarios_fault_ids_are_unique_per_actuator, lvactuator_simulator_simulator_simulator, lvactuator_simulator_plant_conveyorplant, github_workflows_lvactuator_rust_jobs_build [INFERRED 0.95]
- **Ramp block (LVDrive DLL): spec, code, tests, CI** — readme_ramp_block, lvdrive_spec_spec, lvdrive_spec_ramp, lvdrive_readme_ramp_block, lvdrive_src_ramp_ramp, lvdrive_src_ramp_ramp_s_curve_step, lvdrive_src_ramp_rampconfig, lvdrive_src_ramp_engine_rampengine, lvdrive_src_ffi_ldr_rampexecute, lvdrive_lvdrive_ldrrampconfig, lvdrive_analysis_existing_rt_ref_ramp_v1_1, github_workflows_lvdrive_rust_jobs_build [INFERRED 0.95]
- **Filter block (LVFilter_V2 DLL): spec, code, tests, CI** — readme_filter_block, lvfilter_v2_readme_lvf_autofilter, lvfilter_v2_readme_filter_types, lvfilter_v2_readme_memory_limits, lvfilter_v2_src_lib_lvf_autofilter, lvfilter_v2_src_lib_channel, lvfilter_v2_src_lib_channel_process, lvfilter_v2_src_lib_instance, lvfilter_v2_src_lib_run, lvfilter_v2_lvfilter_v2, lvfilter_v2_tests_test_api, github_workflows_lvfilter_rust_jobs_build [INFERRED 0.95]
- **LabVIEW DLL blocks: actuator, ramp, filter** — readme_actuator_block, readme_ramp_block, readme_filter_block, readme_dll_libraries [EXTRACTED 1.00]

## Communities (39 total, 8 thin omitted)

### Community 0 - "Actuator Scenario Tests"
Cohesion: 0.06
Nodes (103): ALL_FAULT_TYPES, api_errors(), broken_wire_raises_out_of_range_after_delay(), BYPASS, bypass_completes_after_on_time_without_feedback(), command(), command_present_at_startup_waits_for_a_change(), common_fault_reset_clears_all_actuators() (+95 more)

### Community 1 - "Actuator Engine"
Cohesion: 0.06
Nodes (38): Engine, ExecuteInputs, ExecuteOutputs, SensorOutputs, ErrorCode, ArraySize, CommandNotSupported, InternalError (+30 more)

### Community 2 - "Actuator ABI Tests"
Cohesion: 0.07
Nodes (16): ActuatorConfig, ApiTests, Arrays, CommandSettings, double_acting_config(), SensorConfig, Status, Arrays (+8 more)

### Community 3 - "LVFilter Engine"
Cohesion: 0.06
Nodes (31): Filter types (IIR low/high/band, moving average, EMA, RMS), LVF_AutoFilter export, Per-instance and total memory limits, ARG, BUSY, Channel, CLEANUP, CONFIG (+23 more)

### Community 4 - "Integration Guide & Visuals"
Cohesion: 0.05
Nodes (33): Cluster byte map, Fault ID decoder, Interactive Call Library Function Node, Actuator state machine diagram, Call sequence Init / Configure / Execute / Close, Call Library Function Node settings, LVActuator guide: API usage and LabVIEW integration, Interactive integration guide (HTML) (+25 more)

### Community 5 - "Ramp Block Tests"
Cohesion: 0.14
Nodes (35): RampInputs, close(), counts_are_clamped_to_max_count(), CYCLE_MS, deceleration_rate_applies_towards_zero(), disabled_ramp_passes_the_setpoint_through(), engine_reconfigure_keeps_the_output(), fly_catch_starts_from_the_actual_value_on_enable() (+27 more)

### Community 6 - "Plant Model (cylinder/conveyor)"
Cohesion: 0.07
Nodes (16): Testing from LabVIEW: simulation mode, Python Node, pure LabVIEW plant, ActuatorPlant, apply_fault(), ConveyorPlant, labview_create(), labview_inject_fault(), labview_sensor_raw(), labview_step() (+8 more)

### Community 7 - "LVActuator CI Pipeline"
Cohesion: 0.05
Nodes (38): defaults, permissions, runs-on, steps, strategy, run, GH_TOKEN, RUSTDOCFLAGS (+30 more)

### Community 8 - "LVDrive CI Workflow"
Cohesion: 0.05
Nodes (38): defaults, permissions, runs-on, steps, strategy, run, GH_TOKEN, RUSTDOCFLAGS (+30 more)

### Community 9 - "LVFilter CI Workflow"
Cohesion: 0.05
Nodes (37): defaults, permissions, runs-on, steps, strategy, run, GH_TOKEN, file (+29 more)

### Community 10 - "Actuator Config & Feedback Modes"
Cohesion: 0.09
Nodes (28): ActuatorConfig, CommandSettings, LvaActuatorConfig, LvaCommandSettings, MAX_RETRY_COUNT, parse_bool(), UNUSED_COMMAND, validate_command() (+20 more)

### Community 11 - "Actuator State Machine"
Cohesion: 0.15
Nodes (6): Actuator, ActuatorInputs, ActuatorOutputs, CycleContext, ActuatorStatus, MAX_ACTUATORS

### Community 12 - "Position Sensor"
Cohesion: 0.11
Nodes (15): ExpectedMotion, FeedbackSource, SensorAndSwitches, SensorOnly, SwitchesOnly, LvaSensorConfig, SensorConfig, SensorFault (+7 more)

### Community 13 - "Actuator Stress Test"
Cohesion: 0.16
Nodes (15): ACTUATORS, Arrays, check_invariants(), CYCLES, DEFAULT_SCENARIOS, garbage_configurations_never_panic(), is_momentary_drive(), Moment (+7 more)

### Community 14 - "Solenoid Drive & Activity"
Cohesion: 0.13
Nodes (14): Activity, Drive, Held, Off, Pulse, UntilFeedback, has_unexpected_feedback(), plan_drive() (+6 more)

### Community 16 - "Simulator Scenarios"
Cohesion: 0.18
Nodes (14): build_report(), build_scenarios(), conveyor(), conveyor_at(), retry_cylinder(), sensor_valve(), command(), double_acting() (+6 more)

### Community 18 - "LVDrive C Interface"
Cohesion: 0.23
Nodes (13): guarded(), input_array(), LDR_GetVersion(), LDR_RampClose(), LDR_RampConfigure(), LDR_RampExecute(), LDR_RampInit(), LDR_RampPreset() (+5 more)

### Community 19 - "Dashboard Server"
Cohesion: 0.15
Nodes (6): main(), make_handler(), do_GET(), do_POST(), send(), SimulationThread

### Community 20 - "Feedback & Simulated Feedback"
Cohesion: 0.18
Nodes (7): SimulatedFeedback, Feedback, Target, .ALL, Disengage, Engage, Mid

### Community 21 - "Ramp Engine (multi-channel)"
Cohesion: 0.18
Nodes (4): MAX_CHANNELS, RampEngine, RampInputArrays, RampOutputArrays

### Community 22 - "Python Config Structures"
Cohesion: 0.19
Nodes (6): ActuatorConfig, CommandSettings, default_library_path(), make_config(), make_sensor_config(), SensorConfig

### Community 23 - "Drive Spec & RT Reference"
Cohesion: 0.15
Nodes (12): Customer 11-word free telegram (PQW 378-398), Reference LabVIEW RT project (AL-RT, reference only), Torque PID with coast / brake feed-forward (reference), Axis types: vector, servo, speed only, Speed and torque limits, Operating modes: speed, torque, position, jog, homing, PID block with feed-forward, PROFIdrive state machine (STW1 / ZSW1) (+4 more)

### Community 24 - "Ramp Algorithm"
Cohesion: 0.26
Nodes (4): REF_RAMP_V1.1 ramp algorithm (reference), moves_away_from_zero(), Ramp, Ramp block (LVDrive DLL)

### Community 25 - "Guide HTML Builder"
Cohesion: 0.35
Nodes (7): build(), inline(), link(), load_visuals(), markdown_to_html(), slug(), table()

### Community 26 - "Ramp Profile Report"
Cohesion: 0.29
Nodes (6): base(), load(), main(), plot(), RampConfig, run_case()

### Community 27 - "LVDrive Error Codes"
Cohesion: 0.22
Nodes (9): ErrorCode, ArraySize, InternalError, InvalidConfig, InvalidId, NotInitialized, NullPointer, Ok (+1 more)

### Community 28 - "Ramp Configuration"
Cohesion: 0.22
Nodes (8): LdrRampConfig, MAX_STEP_S, RampConfig, RampOutputs, RampTimeMode, FullRange, Rate, TimeToTarget

### Community 29 - "Roll-over Safe Timer"
Cohesion: 0.33
Nodes (3): counts_down_and_expires(), survives_tick_roll_over(), Timer

### Community 30 - "Actuator Positions"
Cohesion: 0.25
Nodes (6): Position, Disengaged, Engaged, Mid, Moving, Unknown

### Community 31 - "Ramp States"
Cohesion: 0.22
Nodes (9): RampState, Accelerating, Bypass, Decelerating, Held, InvalidSetpoint, QuickStop, Reached (+1 more)

### Community 33 - "Commands"
Cohesion: 0.67
Nodes (3): Command, Move, NoActivity

## Knowledge Gaps
- **87 isolated node(s):** `lvactuator`, `Timeout`, `NoMovement`, `Engage`, `Disengage` (+82 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 307 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Actuator block (LVActuator DLL)` connect `Integration Guide & Visuals` to `Actuator Scenario Tests`, `Actuator Engine`, `Plant Model (cylinder/conveyor)`, `LVActuator CI Pipeline`, `Actuator State Machine`, `Position Sensor`, `Actuator Stress Test`, `Simulator Core`?**
  _High betweenness centrality (0.382) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Actuator` (e.g. with `LVActuator specification` and `Actuator block (LVActuator DLL)`) actually correct?**
  _`Actuator` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `lvactuator`, `Timeout`, `NoMovement` to the rest of the system?**
  _87 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actuator Scenario Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.0647419072615923 - nodes in this community are weakly interconnected._
- **Why does `Simulator` connect `Simulator Core` to `Scenario Builder`, `Integration Guide & Visuals`, `Plant Model (cylinder/conveyor)`, `Simulator Scenarios`, `Python DLL Wrapper`, `Dashboard Server`, `Python Config Structures`?**
  _High betweenness centrality (0.223) - this node is a cross-community bridge._
- **Should `Actuator Engine` be split into smaller, more focused modules?**
  _Cohesion score 0.06201923076923077 - nodes in this community are weakly interconnected._
- **Why does `Actuator` connect `Actuator State Machine` to `Actuator Engine`, `Integration Guide & Visuals`, `Position Sensor`, `Solenoid Drive & Activity`, `Feedback & Simulated Feedback`, `Roll-over Safe Timer`, `Actuator Positions`?**
  _High betweenness centrality (0.172) - this node is a cross-community bridge._