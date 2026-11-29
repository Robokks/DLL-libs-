//! Scenario tests: one test per rule of SPEC.md.
//!
//! The `Rig` helper owns an engine and all LabVIEW-style arrays, so each test
//! reads like a timing diagram: set inputs, advance time, check outputs.

use lvactuator::config::{LvaActuatorConfig, LvaCommandSettings};
use lvactuator::engine::{Engine, ExecuteInputs, ExecuteOutputs, SensorOutputs};
use lvactuator::error::ErrorCode;
use lvactuator::sensor::LvaSensorConfig;
use lvactuator::types::Position;

// ---------------------------------------------------------------------------
// Constants used in the configurations
// ---------------------------------------------------------------------------

const SINGLE: u32 = 0;
const DOUBLE: u32 = 1;

const BYPASS: u32 = 0;
const FEEDBACK_ONLY: u32 = 1;
const FEEDBACK_AND_TIME: u32 = 2;

const PULSE: u32 = 0;
const HOLD: u32 = 1;

const ALL_FAULT_TYPES: u32 = 0xFF;

const CONTINUOUS: u32 = 0;
const MOMENTARY: u32 = 1;

const DISENGAGE: i8 = 0;
const ENGAGE: i8 = 1;
const MID: i8 = 2;
const NO_ACTIVITY: i8 = -1;

const ON_TIME: u32 = 500;
const DELAY: u32 = 2_000;

/// Command settings with the usual test values.
fn command(mode: u32) -> LvaCommandSettings {
    LvaCommandSettings {
        solenoid_on_time_ms: ON_TIME,
        feedback_delay_ms: DELAY,
        feedback_mode: mode,
        feedback_check_enable: u32::from(mode != BYPASS),
        fault_enable: 1,
        solenoid_mode: PULSE,
        simulated_travel_ms: 300,
        feedback_type: CONTINUOUS,
        retry_count: 0,
        retry_delay_ms: 0,
    }
}

/// Configuration with the same feedback mode for all three commands.
fn config(acting_type: u32, feedback_count: u32, mode: u32) -> LvaActuatorConfig {
    LvaActuatorConfig {
        medium: 1,
        acting_type,
        feedback_count,
        max_solenoid_on_ms: 0,
        fault_type_enable: ALL_FAULT_TYPES,
        interlock_latch: 0,
        commands: [command(mode); 3],
    }
}

// ---------------------------------------------------------------------------
// Test rig
// ---------------------------------------------------------------------------

struct Rig {
    engine: Engine,
    now_ms: u32,
    system_healthy: bool,
    // Inputs
    command: Vec<i8>,
    engaged: Vec<u8>,
    disengaged: Vec<u8>,
    mid: Vec<u8>,
    reset: bool,
    interlock: Vec<u16>,
    permissive: Vec<u8>,
    position_raw: Vec<f32>,
    // Outputs
    engage: Vec<u8>,
    disengage: Vec<u8>,
    task_over: Vec<u8>,
    solenoid_timer: Vec<u32>,
    feedback_timer: Vec<u32>,
    position: Vec<u8>,
    travel_time: Vec<u32>,
    cycle_count: Vec<u32>,
    fault_id: Vec<u16>,
    command_error: Vec<u8>,
    retry_attempt: Vec<u8>,
    retry_total: Vec<u32>,
    retry_warning: Vec<u8>,
    actual_position: Vec<f32>,
    speed: Vec<f32>,
    sensor_fault: Vec<u8>,
}

impl Rig {
    /// Engine with `count` actuators, all configured with `config`, started at
    /// the disengaged position (start-up cycle already executed).
    fn new(count: usize, config: LvaActuatorConfig) -> Rig {
        let mut engine = Engine::new(count).unwrap();
        for id in 0..count {
            engine.configure(id, &config).unwrap();
        }
        let mut rig = Rig {
            engine,
            now_ms: 0,
            system_healthy: true,
            command: vec![NO_ACTIVITY; count],
            engaged: vec![0; count],
            disengaged: vec![u8::from(config.feedback_count > 0); count],
            mid: vec![0; count],
            reset: false,
            interlock: vec![0; count],
            permissive: vec![1; count],
            position_raw: vec![SENSOR_RAW_DISENGAGED; count],
            engage: vec![0; count],
            disengage: vec![0; count],
            task_over: vec![0; count],
            solenoid_timer: vec![0; count],
            feedback_timer: vec![0; count],
            position: vec![0; count],
            travel_time: vec![0; count],
            cycle_count: vec![0; count],
            fault_id: vec![0; count],
            command_error: vec![0; count],
            retry_attempt: vec![0; count],
            retry_total: vec![0; count],
            retry_warning: vec![0; count],
            actual_position: vec![0.0; count],
            speed: vec![0.0; count],
            sensor_fault: vec![0; count],
        };
        rig.run();
        rig
    }

    fn single(config: LvaActuatorConfig) -> Rig {
        Rig::new(1, config)
    }

    /// Executes one cycle at the current time.
    fn run(&mut self) {
        let inputs = ExecuteInputs {
            command: &self.command,
            engaged_feedback: &self.engaged,
            disengaged_feedback: &self.disengaged,
            mid_feedback: &self.mid,
            fault_reset: self.reset,
            interlock: &self.interlock,
            permissive: &self.permissive,
            position_raw: Some(&self.position_raw),
        };
        let mut outputs = ExecuteOutputs {
            engage: &mut self.engage,
            disengage: &mut self.disengage,
            task_over: &mut self.task_over,
            solenoid_timer_ms: &mut self.solenoid_timer,
            feedback_timer_ms: &mut self.feedback_timer,
            position: &mut self.position,
            travel_time_ms: &mut self.travel_time,
            cycle_count: &mut self.cycle_count,
            fault_id: &mut self.fault_id,
            command_error: &mut self.command_error,
            retry_attempt: &mut self.retry_attempt,
            retry_total: &mut self.retry_total,
            retry_warning: &mut self.retry_warning,
            sensor: Some(SensorOutputs {
                actual_position_pct: &mut self.actual_position,
                speed_pct_per_s: &mut self.speed,
                sensor_fault: &mut self.sensor_fault,
            }),
        };
        self.engine
            .execute(self.now_ms, self.system_healthy, &inputs, &mut outputs)
            .unwrap();
    }

    /// Advances time by `ms` and executes one cycle.
    fn advance(&mut self, ms: u32) {
        self.now_ms = self.now_ms.wrapping_add(ms);
        self.run();
    }

    /// Sets the feedback of actuator `id`.
    fn feedback(&mut self, id: usize, disengaged: bool, engaged: bool, mid: bool) {
        self.disengaged[id] = u8::from(disengaged);
        self.engaged[id] = u8::from(engaged);
        self.mid[id] = u8::from(mid);
    }

    fn at_disengaged(&mut self, id: usize) {
        self.feedback(id, true, false, false);
    }
    fn at_engaged(&mut self, id: usize) {
        self.feedback(id, false, true, false);
    }
    fn at_mid(&mut self, id: usize) {
        self.feedback(id, false, false, true);
    }
    fn travelling(&mut self, id: usize) {
        self.feedback(id, false, false, false);
    }

    /// Sets a command and executes one cycle at the same time.
    fn command(&mut self, id: usize, value: i8) {
        self.command[id] = value;
        self.run();
    }

    /// Moves a 2/3-feedback actuator to engaged with Feedback only.
    fn engage_completed(&mut self, id: usize) {
        self.command(id, ENGAGE);
        self.at_engaged(id);
        self.advance(100);
        assert!(self.task_over(id));
    }

    // Output accessors
    fn engage_out(&self, id: usize) -> bool {
        self.engage[id] != 0
    }
    fn disengage_out(&self, id: usize) -> bool {
        self.disengage[id] != 0
    }
    fn task_over(&self, id: usize) -> bool {
        self.task_over[id] != 0
    }
    fn position(&self, id: usize) -> u8 {
        self.position[id]
    }
    fn fault(&self, id: usize) -> u16 {
        self.fault_id[id]
    }
    fn error(&self, id: usize) -> u8 {
        self.command_error[id]
    }
}

fn fault_id(actuator_id: u16, n: u16) -> u16 {
    actuator_id * 8 + n
}

// ---------------------------------------------------------------------------
// Start-up and commands (SPEC.md sections 3, 7, 11)
// ---------------------------------------------------------------------------

#[test]
fn startup_reads_position_and_drives_nothing() {
    let rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    assert_eq!(rig.position(0), Position::Disengaged as u8);
    assert!(!rig.engage_out(0) && !rig.disengage_out(0));
    assert!(rig.task_over(0));
}

#[test]
fn command_present_at_startup_waits_for_a_change() {
    let cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    let mut rig = Rig::single(cfg);
    rig.command[0] = ENGAGE;
    rig.engine.configure(0, &cfg).unwrap(); // restart with ENGAGE already set
    rig.run();
    assert!(!rig.engage_out(0));
    rig.command(0, DISENGAGE);
    assert!(rig.task_over(0), "already disengaged: completes at once");
    rig.command(0, ENGAGE);
    assert!(rig.engage_out(0));
}

#[test]
fn repeated_command_does_not_restart() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.advance(1_000);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
}

#[test]
fn no_activity_turns_outputs_off_and_sets_task_over() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    assert!(rig.engage_out(0));
    rig.command(0, NO_ACTIVITY);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
}

#[test]
fn new_command_takes_over_running_activity() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(100);
    rig.command(0, DISENGAGE);
    assert!(!rig.engage_out(0));
    assert!(rig.disengage_out(0));
    assert_eq!(rig.feedback_timer[0], DELAY);
}

#[test]
fn invalid_command_is_reported_and_ignored() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, 7);
    assert_eq!(rig.error(0), ErrorCode::InvalidCommand as u8);
    assert!(!rig.engage_out(0) && !rig.disengage_out(0));
}

// ---------------------------------------------------------------------------
// Output behaviour (SPEC.md section 4)
// ---------------------------------------------------------------------------

#[test]
fn double_acting_pulse_turns_off_after_on_time() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    assert!(rig.engage_out(0));
    assert_eq!(rig.solenoid_timer[0], ON_TIME);
    rig.advance(200);
    assert_eq!(rig.solenoid_timer[0], ON_TIME - 200);
    rig.advance(ON_TIME - 200);
    assert!(!rig.engage_out(0));
    assert_eq!(rig.solenoid_timer[0], 0);
}

#[test]
fn single_acting_solenoid_on_while_engage_commanded() {
    let mut rig = Rig::single(config(SINGLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.advance(10_000);
    assert!(rig.engage_out(0));
    rig.command(0, DISENGAGE);
    assert!(!rig.engage_out(0) && !rig.disengage_out(0));
}

#[test]
fn mid_from_disengaged_uses_engage_solenoid_until_mid_feedback() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.command(0, MID);
    assert!(rig.engage_out(0));
    rig.travelling(0);
    rig.advance(1_000);
    assert!(rig.engage_out(0), "mid ignores the on-time pulse");
    rig.at_mid(0);
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
    assert_eq!(rig.position(0), Position::Mid as u8);
}

#[test]
fn mid_from_engaged_uses_disengage_solenoid() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.command(0, MID);
    assert!(rig.disengage_out(0));
}

#[test]
fn mid_with_unknown_position_does_nothing() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.travelling(0);
    rig.advance(10);
    rig.command(0, MID);
    assert_eq!(rig.error(0), ErrorCode::PositionUnknown as u8);
    assert!(!rig.engage_out(0) && !rig.disengage_out(0));
}

#[test]
fn mid_not_supported_on_two_feedback_actuator() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, MID);
    assert_eq!(rig.error(0), ErrorCode::CommandNotSupported as u8);
}

// ---------------------------------------------------------------------------
// Feedback modes (SPEC.md section 5)
// ---------------------------------------------------------------------------

#[test]
fn bypass_completes_after_on_time_without_feedback() {
    let mut rig = Rig::single(config(DOUBLE, 0, BYPASS));
    rig.command(0, ENGAGE);
    assert!(!rig.task_over(0));
    rig.advance(ON_TIME);
    assert!(rig.task_over(0));
    assert_eq!(rig.position(0), Position::Engaged as u8);
}

#[test]
fn feedback_only_completes_when_feedback_arrives_and_measures_travel() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(300);
    assert!(!rig.task_over(0));
    assert_eq!(rig.feedback_timer[0], DELAY - 300);
    rig.at_engaged(0);
    rig.advance(150);
    assert!(rig.task_over(0));
    assert_eq!(rig.travel_time[0], 450);
    assert_eq!(rig.cycle_count[0], 1);
}

#[test]
fn feedback_and_time_keeps_solenoid_on_for_full_delay_and_ignores_bounce() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_AND_TIME));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(400);
    rig.at_engaged(0);
    rig.advance(100);
    rig.travelling(0); // bounce
    rig.advance(100);
    rig.at_engaged(0);
    rig.advance(100);
    assert!(rig.engage_out(0), "solenoid stays ON after feedback");
    assert!(!rig.task_over(0));
    assert_eq!(rig.fault(0), 0);
    rig.advance(DELAY - 700);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
    assert_eq!(rig.travel_time[0], 500, "first time the feedback was seen");
}

#[test]
fn feedback_and_time_faults_when_feedback_missing_at_end() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_AND_TIME));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(rig.fault(0), fault_id(0, 1));
}

#[test]
fn hold_mode_keeps_solenoid_on_until_feedback() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].solenoid_mode = HOLD;
    let mut rig = Rig::single(cfg);
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(1_500);
    assert!(rig.engage_out(0));
    rig.at_engaged(0);
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
}

// ---------------------------------------------------------------------------
// Faults (SPEC.md section 6)
// ---------------------------------------------------------------------------

#[test]
fn timeout_latches_fault_turns_solenoids_off_and_ignores_commands() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].solenoid_mode = HOLD;
    let mut rig = Rig::single(cfg);
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(rig.fault(0), fault_id(0, 1));
    assert!(!rig.engage_out(0));
    assert!(!rig.task_over(0));

    rig.command(0, DISENGAGE);
    assert!(!rig.disengage_out(0), "commands ignored while faulted");

    rig.reset = true;
    rig.advance(10);
    assert_eq!(rig.fault(0), 0);
    rig.reset = false;
    rig.command(0, ENGAGE);
    assert!(
        rig.engage_out(0),
        "works again after reset and command change"
    );
}

#[test]
fn timeout_without_fault_enable_turns_off_and_task_over_stays_false() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].fault_enable = 0;
    let mut rig = Rig::single(cfg);
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(rig.fault(0), 0);
    assert!(!rig.engage_out(0));
    assert!(!rig.task_over(0));
}

#[test]
fn multiple_feedbacks_fault() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.feedback(0, true, true, false);
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 4));
}

#[test]
fn mismatch_during_travel() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.command(0, MID);
    rig.at_engaged(0);
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 5));
}

#[test]
fn passing_through_mid_is_not_a_mismatch() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    rig.at_mid(0);
    rig.advance(100);
    assert_eq!(rig.fault(0), 0);
    rig.at_engaged(0);
    rig.advance(100);
    assert!(rig.task_over(0));
}

#[test]
fn mismatch_after_completion() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.at_disengaged(0);
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 5));
}

#[test]
fn position_lost_after_completion() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.travelling(0);
    rig.advance(10); // position-lost timer starts here
    assert_eq!(rig.position(0), Position::Unknown as u8);
    rig.advance(DELAY - 1);
    assert_eq!(rig.fault(0), 0);
    rig.advance(1);
    assert_eq!(rig.fault(0), fault_id(0, 6));
}

#[test]
fn fault_type_mask_disables_one_fault_type() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.fault_type_enable = ALL_FAULT_TYPES & !(1 << 4); // mismatch off
    let mut rig = Rig::single(cfg);
    rig.engage_completed(0);
    rig.at_disengaged(0);
    rig.advance(10);
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn fault_on_one_actuator_does_not_stop_the_others() {
    let mut rig = Rig::new(3, config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command[0] = ENGAGE;
    rig.command[2] = ENGAGE;
    rig.run();
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(rig.fault(0), fault_id(0, 1));
    rig.command(1, ENGAGE);
    assert!(rig.engage_out(1));
    assert_eq!(rig.fault(1), 0);
}

#[test]
fn fault_ids_are_unique_per_actuator() {
    let mut rig = Rig::new(256, config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command[255] = ENGAGE;
    rig.run();
    rig.travelling(255);
    rig.advance(DELAY);
    assert_eq!(rig.fault(255), 2041);
}

#[test]
fn first_out_keeps_first_fault_until_all_reset() {
    let mut rig = Rig::new(3, config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(2, ENGAGE);
    rig.travelling(2);
    rig.advance(1_000);
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(1_000);
    assert_eq!(rig.fault(2), fault_id(2, 1));
    assert_eq!(rig.engine.first_out_fault_id(), fault_id(2, 1));
    rig.advance(1_000);
    assert_eq!(rig.fault(0), fault_id(0, 1));
    assert_eq!(rig.engine.first_out_fault_id(), fault_id(2, 1));
    rig.engine.reset_all();
    rig.advance(10);
    assert_eq!(rig.engine.first_out_fault_id(), 0);
}

// ---------------------------------------------------------------------------
// System health, interlock, permissive (SPEC.md sections 6A, 14.1)
// ---------------------------------------------------------------------------

#[test]
fn system_health_false_turns_everything_off() {
    let mut rig = Rig::new(2, config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    rig.system_healthy = false;
    rig.advance(10);
    assert!(!rig.engage_out(0));
    rig.command(1, ENGAGE);
    assert!(!rig.engage_out(1), "nothing processed");
}

#[test]
fn interlock_forces_off_and_waits_for_new_command() {
    let mut rig = Rig::single(config(SINGLE, 2, FEEDBACK_ONLY));
    rig.engage_completed(0);
    rig.interlock[0] = 12;
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert!(!rig.task_over(0));
    rig.interlock[0] = 0;
    rig.advance(10);
    assert!(!rig.engage_out(0), "no restart without a command change");
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn latched_interlock_raises_fault_8() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.interlock_latch = 1;
    let mut rig = Rig::single(cfg);
    rig.interlock[0] = 21;
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 8));
    // The latched fault keeps which interlock caused it, also after the interlock clears.
    rig.interlock[0] = 0;
    rig.advance(10);
    assert_eq!(rig.engine.probe(0).unwrap().source, 21);
    assert!(
        rig.trace_events().contains(&(0, 9, 21.0)),
        "interlock source event"
    );
    rig.reset = true;
    rig.advance(10);
    rig.reset = false;
    rig.advance(10);
    assert_eq!(rig.fault(0), 0);
    assert_eq!(
        rig.engine.probe(0).unwrap().source,
        0,
        "cleared by fault reset"
    );
}

#[test]
fn permissive_missing_blocks_start_until_true() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.permissive[0] = 0;
    rig.command(0, ENGAGE);
    assert!(!rig.engage_out(0));
    assert_eq!(rig.error(0), ErrorCode::PermissiveMissing as u8);
    rig.permissive[0] = 1;
    rig.advance(10);
    assert!(rig.engage_out(0));
    assert_eq!(rig.error(0), 0);
}

// ---------------------------------------------------------------------------
// Extended features (SPEC.md section 14)
// ---------------------------------------------------------------------------

#[test]
fn max_solenoid_on_time_protects_coil() {
    let mut cfg = config(SINGLE, 2, FEEDBACK_ONLY);
    cfg.max_solenoid_on_ms = 5_000;
    let mut rig = Rig::single(cfg);
    rig.engage_completed(0);
    rig.advance(4_800);
    assert!(rig.engage_out(0));
    rig.advance(100);
    assert!(!rig.engage_out(0));
    assert_eq!(rig.fault(0), fault_id(0, 7));
}

#[test]
fn cycle_count_can_be_restored() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engine.set_cycle_count(0, 41).unwrap();
    rig.engage_completed(0);
    assert_eq!(rig.cycle_count[0], 42);
}

#[test]
fn simulation_generates_feedback_after_travel_time() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.engine.set_simulation(true);
    rig.travelling(0); // real inputs are ignored
    rig.command(0, ENGAGE);
    rig.advance(299);
    assert!(!rig.task_over(0));
    rig.advance(1);
    assert!(rig.task_over(0));
    assert_eq!(rig.position(0), Position::Engaged as u8);
}

#[test]
fn timers_survive_tick_roll_over() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.now_ms = u32::MAX - 100;
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY - 1);
    assert_eq!(rig.fault(0), 0);
    assert_eq!(rig.feedback_timer[0], 1);
    rig.advance(1);
    assert_eq!(rig.fault(0), fault_id(0, 1));
}

// ---------------------------------------------------------------------------
// Configuration validation and API errors
// ---------------------------------------------------------------------------

#[test]
fn invalid_configurations_are_rejected() {
    let mut engine = Engine::new(1).unwrap();
    let reject = |engine: &mut Engine, cfg: LvaActuatorConfig| {
        assert_eq!(engine.configure(0, &cfg), Err(ErrorCode::InvalidConfig));
    };

    reject(&mut engine, config(DOUBLE, 0, FEEDBACK_ONLY)); // feedback without signals
    reject(&mut engine, config(SINGLE, 3, FEEDBACK_ONLY)); // mid on single acting
    reject(&mut engine, config(DOUBLE, 2, 9)); // unknown mode

    let mut zero_pulse = config(DOUBLE, 2, FEEDBACK_ONLY);
    zero_pulse.commands[1].solenoid_on_time_ms = 0;
    reject(&mut engine, zero_pulse);

    let mut zero_delay = config(DOUBLE, 2, FEEDBACK_ONLY);
    zero_delay.commands[0].feedback_delay_ms = 0;
    reject(&mut engine, zero_delay);

    let mut hold_in_bypass = config(DOUBLE, 2, BYPASS);
    hold_in_bypass.commands[1].solenoid_mode = HOLD;
    reject(&mut engine, hold_in_bypass);
}

#[test]
fn api_errors() {
    assert_eq!(Engine::new(0).err(), Some(ErrorCode::ArraySize));
    assert_eq!(Engine::new(257).err(), Some(ErrorCode::ArraySize));
    let mut engine = Engine::new(2).unwrap();
    assert_eq!(engine.reset(0), Err(ErrorCode::InvalidId), "not configured");
    assert_eq!(
        engine.configure(2, &config(DOUBLE, 2, FEEDBACK_ONLY)),
        Err(ErrorCode::InvalidId)
    );
}

// ---------------------------------------------------------------------------
// Position sensor (SPEC.md section 15)
// ---------------------------------------------------------------------------

const SENSOR_RAW_DISENGAGED: f32 = 4.0; // mA at 0 %
const SENSOR_RAW_ENGAGED: f32 = 20.0; // mA at 100 %

const SWITCHES_ONLY: u32 = 0;
const SENSOR_ONLY: u32 = 1;
const SENSOR_AND_SWITCHES: u32 = 2;

fn sensor_config(source: u32) -> LvaSensorConfig {
    LvaSensorConfig {
        feedback_source: source,
        raw_at_disengaged: SENSOR_RAW_DISENGAGED,
        raw_at_engaged: SENSOR_RAW_ENGAGED,
        disengaged_limit_pct: 2.0,
        engaged_limit_pct: 98.0,
        mid_center_pct: 50.0,
        mid_window_pct: 3.0,
        range_low_pct: -5.0,
        range_high_pct: 105.0,
        out_of_range_delay_ms: 200,
        no_movement_distance_pct: 2.0,
        no_movement_time_ms: 500,
        disagreement_delay_ms: 300,
        sensor_fault_enable: 0b111,
    }
}

/// Raw mA for a stroke position in %.
fn milliamps(percent: f32) -> f32 {
    SENSOR_RAW_DISENGAGED + (SENSOR_RAW_ENGAGED - SENSOR_RAW_DISENGAGED) * percent / 100.0
}

impl Rig {
    fn with_sensor(config: LvaActuatorConfig, sensor: LvaSensorConfig) -> Rig {
        let mut rig = Rig::single(config);
        rig.engine.configure_sensor(0, &config, &sensor).unwrap();
        rig.run();
        rig
    }

    /// Sets the sensor to `percent` and switches off all limit switches.
    fn sensor_at(&mut self, percent: f32) {
        self.position_raw[0] = milliamps(percent);
    }
}

#[test]
fn sensor_only_engage_completes_at_engaged_limit() {
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor_config(SENSOR_ONLY));
    rig.travelling(0); // switches are ignored with sensor only
    assert_eq!(rig.position(0), Position::Disengaged as u8);
    rig.command(0, ENGAGE);
    for percent in [20.0, 40.0, 60.0, 80.0, 97.0] {
        rig.sensor_at(percent);
        rig.advance(100);
        assert!(!rig.task_over(0));
    }
    rig.sensor_at(98.5);
    rig.advance(100);
    assert!(rig.task_over(0));
    assert_eq!(rig.position(0), Position::Engaged as u8);
    assert!((rig.actual_position[0] - 98.5).abs() < 0.01);
    assert_eq!(rig.sensor_fault[0], 0);
}

#[test]
fn sensor_mid_signal_on_three_position_actuator() {
    let mut cfg = config(DOUBLE, 3, FEEDBACK_ONLY);
    cfg.commands[2].solenoid_mode = HOLD;
    let mut rig = Rig::with_sensor(cfg, sensor_config(SENSOR_ONLY));
    rig.command(0, MID);
    assert!(rig.engage_out(0));
    rig.sensor_at(30.0);
    rig.advance(300);
    rig.sensor_at(48.0);
    rig.advance(300);
    assert!(!rig.engage_out(0));
    assert_eq!(rig.position(0), Position::Mid as u8);
}

#[test]
fn reversed_sensor_scaling() {
    let mut sensor = sensor_config(SENSOR_ONLY);
    sensor.raw_at_disengaged = 10.0; // volts
    sensor.raw_at_engaged = 0.0;
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor);
    rig.position_raw[0] = 2.5;
    rig.advance(10);
    assert!((rig.actual_position[0] - 75.0).abs() < 0.01);
}

#[test]
fn speed_is_measured() {
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor_config(SENSOR_ONLY));
    rig.command(0, ENGAGE);
    for step in 1..=100 {
        rig.sensor_at(step as f32 * 0.5); // 0.5 % per 10 ms = 50 %/s
        rig.advance(10);
    }
    assert!((rig.speed[0] - 50.0).abs() < 1.0, "speed {}", rig.speed[0]);
}

#[test]
fn broken_wire_raises_out_of_range_after_delay() {
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor_config(SENSOR_ONLY));
    rig.position_raw[0] = 0.0; // 0 mA = -25 %
    rig.advance(10);
    assert_eq!(rig.position(0), Position::Unknown as u8);
    assert_eq!(rig.sensor_fault[0], 0);
    rig.advance(200);
    assert_eq!(rig.sensor_fault[0], 1);
    assert_eq!(
        rig.fault(0),
        0,
        "FaultID numbering is not used for sensor faults"
    );

    rig.command(0, ENGAGE);
    assert!(!rig.engage_out(0), "commands ignored while sensor faulted");

    rig.sensor_at(0.0);
    rig.reset = true;
    rig.advance(10);
    assert_eq!(rig.sensor_fault[0], 0);
}

#[test]
fn no_movement_detects_jam_before_feedback_timeout() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].solenoid_mode = HOLD;
    let mut rig = Rig::with_sensor(cfg, sensor_config(SENSOR_ONLY));
    rig.command(0, ENGAGE);
    rig.sensor_at(1.0); // jammed near the start
    rig.advance(10); // first cycle with the solenoid ON: check starts
    rig.advance(499);
    assert_eq!(rig.sensor_fault[0], 0);
    rig.advance(1);
    assert_eq!(rig.sensor_fault[0], 2);
    assert!(!rig.engage_out(0));
    assert_eq!(
        rig.fault(0),
        0,
        "no engage timeout: detected before the 2000 ms delay"
    );
}

#[test]
fn no_movement_not_raised_when_target_reached() {
    // Feedback + Time keeps the solenoid ON at the end of stroke: not a jam.
    let mut rig = Rig::with_sensor(
        config(DOUBLE, 2, FEEDBACK_AND_TIME),
        sensor_config(SENSOR_ONLY),
    );
    rig.command(0, ENGAGE);
    rig.sensor_at(50.0);
    rig.advance(300);
    rig.sensor_at(100.0);
    rig.advance(300);
    rig.advance(1_000);
    assert_eq!(rig.sensor_fault[0], 0);
    rig.advance(500);
    assert!(rig.task_over(0));
}

#[test]
fn disagreement_between_switch_and_sensor() {
    let mut rig = Rig::with_sensor(
        config(DOUBLE, 2, FEEDBACK_ONLY),
        sensor_config(SENSOR_AND_SWITCHES),
    );
    rig.sensor_at(0.0);
    rig.at_disengaged(0);
    rig.advance(10);
    rig.sensor_at(50.0); // sensor says travelling, switch still says disengaged
    rig.advance(10); // disagreement seen: timer starts
    rig.advance(299);
    assert_eq!(rig.sensor_fault[0], 0);
    rig.advance(1);
    assert_eq!(rig.sensor_fault[0], 3);
}

#[test]
fn switches_drive_logic_with_sensor_and_switches() {
    let mut rig = Rig::with_sensor(
        config(DOUBLE, 2, FEEDBACK_ONLY),
        sensor_config(SENSOR_AND_SWITCHES),
    );
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.sensor_at(50.0);
    rig.advance(100);
    rig.at_engaged(0);
    rig.sensor_at(100.0);
    rig.advance(100);
    assert!(rig.task_over(0));
    assert_eq!(rig.sensor_fault[0], 0);
}

#[test]
fn sensor_fault_enable_mask() {
    let mut sensor = sensor_config(SENSOR_ONLY);
    sensor.sensor_fault_enable = 0b110; // out of range disabled
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor);
    rig.position_raw[0] = 0.0;
    rig.advance(1_000);
    assert_eq!(rig.sensor_fault[0], 0);
    assert_eq!(rig.position(0), Position::Unknown as u8);
}

#[test]
fn configure_without_sensor_removes_it() {
    let cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    let mut rig = Rig::with_sensor(cfg, sensor_config(SENSOR_ONLY));
    rig.sensor_at(40.0);
    rig.advance(10);
    assert!(rig.actual_position[0] > 39.0);
    rig.engine.configure(0, &cfg).unwrap();
    rig.advance(10);
    assert_eq!(rig.actual_position[0], 0.0);
}

#[test]
fn invalid_sensor_configurations_are_rejected() {
    let mut engine = Engine::new(1).unwrap();
    let cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    let reject = |engine: &mut Engine, sensor: LvaSensorConfig| {
        assert_eq!(
            engine.configure_sensor(0, &cfg, &sensor),
            Err(ErrorCode::InvalidConfig)
        );
    };

    let mut equal_raw = sensor_config(SENSOR_ONLY);
    equal_raw.raw_at_engaged = equal_raw.raw_at_disengaged;
    reject(&mut engine, equal_raw);

    let mut limits_crossed = sensor_config(SENSOR_ONLY);
    limits_crossed.disengaged_limit_pct = 99.0;
    reject(&mut engine, limits_crossed);

    let mut range = sensor_config(SENSOR_ONLY);
    range.range_high_pct = 100.0;
    reject(&mut engine, range);

    let mut source = sensor_config(SENSOR_ONLY);
    source.feedback_source = 3;
    reject(&mut engine, source);

    let mut nan = sensor_config(SENSOR_ONLY);
    nan.mid_window_pct = f32::NAN;
    reject(&mut engine, nan);

    // Sensor needs at least 2 positions.
    assert_eq!(
        engine.configure_sensor(0, &config(DOUBLE, 0, BYPASS), &sensor_config(SENSOR_ONLY)),
        Err(ErrorCode::InvalidConfig)
    );
    // Source 0 = switches only: accepted, sensor ignored.
    assert_eq!(
        engine.configure_sensor(0, &cfg, &sensor_config(SWITCHES_ONLY)),
        Ok(())
    );
}

#[test]
fn derived_signal_has_hysteresis_against_noise() {
    let mut rig = Rig::with_sensor(config(DOUBLE, 2, FEEDBACK_ONLY), sensor_config(SENSOR_ONLY));
    rig.engage_completed_with_sensor();
    for noisy in [97.5, 98.3, 97.2, 98.0, 97.1] {
        rig.sensor_at(noisy); // within 1 % below the 98 % limit
        rig.advance(10);
        assert_eq!(rig.position(0), Position::Engaged as u8, "at {noisy} %");
    }
    rig.sensor_at(96.9);
    rig.advance(10);
    assert_eq!(rig.position(0), Position::Unknown as u8);
}

impl Rig {
    fn engage_completed_with_sensor(&mut self) {
        self.command(0, ENGAGE);
        self.sensor_at(100.0);
        self.advance(10);
        assert!(self.task_over(0));
    }
}

// ---------------------------------------------------------------------------
// Momentary feedback: up/down conveyor with proximity sensors (SPEC.md 16)
// ---------------------------------------------------------------------------

/// 3-position up/down drive: all commands momentary, held until the edge.
fn conveyor() -> LvaActuatorConfig {
    let mut cfg = config(DOUBLE, 3, FEEDBACK_ONLY);
    for settings in cfg.commands.iter_mut() {
        settings.feedback_type = MOMENTARY;
        settings.solenoid_mode = HOLD;
    }
    cfg
}

/// Conveyor that has already reached the engaged (top) sensor and coasted off it.
fn conveyor_at_top() -> Rig {
    let mut rig = Rig::single(conveyor());
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(1_000);
    rig.at_engaged(0);
    rig.advance(10);
    rig.travelling(0);
    rig.advance(10);
    rig
}

#[test]
fn momentary_stops_output_in_the_same_cycle_as_the_sensor_edge() {
    let mut rig = Rig::single(conveyor());
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(1_000);
    assert!(rig.engage_out(0));
    rig.at_engaged(0); // proximity sensor reached
    rig.advance(10);
    assert!(
        !rig.engage_out(0),
        "output OFF in the cycle the sensor is seen"
    );
    assert!(rig.task_over(0));
}

#[test]
fn momentary_latches_position_after_coasting_past_the_sensor() {
    let mut rig = conveyor_at_top();
    rig.advance(60_000);
    assert_eq!(rig.position(0), Position::Engaged as u8);
    assert_eq!(rig.fault(0), 0, "no position lost fault");
    assert!(rig.task_over(0));
}

#[test]
fn momentary_already_on_sensor_never_switches_output_on() {
    let mut rig = Rig::single(conveyor());
    rig.at_engaged(0);
    rig.advance(10);
    rig.command(0, ENGAGE);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
}

#[test]
fn momentary_mid_uses_latched_position_for_direction() {
    let mut rig = conveyor_at_top();
    rig.command(0, MID);
    assert!(
        rig.disengage_out(0),
        "from the top, mid is reached going down"
    );
    rig.advance(500);
    rig.at_mid(0);
    rig.advance(10);
    assert!(!rig.disengage_out(0));
    rig.travelling(0);
    rig.advance(10_000);
    assert_eq!(rig.position(0), Position::Mid as u8);
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn momentary_passing_mid_sensor_does_not_stop_end_travel() {
    let mut rig = Rig::single(conveyor());
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(500);
    rig.at_mid(0); // passing the mid proximity sensor on the way up
    rig.advance(10);
    rig.travelling(0);
    rig.advance(10);
    assert!(rig.engage_out(0));
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn momentary_missed_sensor_stops_at_max_run_time() {
    let mut rig = Rig::single(conveyor());
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY - 10);
    assert!(rig.engage_out(0));
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert_eq!(rig.fault(0), fault_id(0, 1));
}

#[test]
fn momentary_other_sensor_after_stop_is_a_mismatch() {
    let mut rig = conveyor_at_top();
    rig.at_disengaged(0);
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 5));
}

#[test]
fn momentary_configuration_rules() {
    let mut engine = Engine::new(1).unwrap();
    assert_eq!(engine.configure(0, &conveyor()), Ok(()));

    let mut pulse = conveyor();
    pulse.commands[1].solenoid_mode = PULSE;
    assert_eq!(engine.configure(0, &pulse), Err(ErrorCode::InvalidConfig));

    let mut single = config(SINGLE, 2, FEEDBACK_ONLY);
    single.commands[1].feedback_type = MOMENTARY;
    assert_eq!(engine.configure(0, &single), Err(ErrorCode::InvalidConfig));

    let mut feedback_and_time = conveyor();
    feedback_and_time.commands[0].feedback_mode = FEEDBACK_AND_TIME;
    assert_eq!(
        engine.configure(0, &feedback_and_time),
        Err(ErrorCode::InvalidConfig)
    );

    let mut unknown_type = conveyor();
    unknown_type.commands[0].feedback_type = 2;
    assert_eq!(
        engine.configure(0, &unknown_type),
        Err(ErrorCode::InvalidConfig)
    );
}

#[test]
fn momentary_recrossing_the_start_sensor_is_not_a_mismatch() {
    // Stopped at the top, coasted past the sensor; going down crosses it again.
    let mut rig = conveyor_at_top();
    rig.command(0, MID);
    rig.at_engaged(0);
    rig.advance(10);
    rig.travelling(0);
    rig.advance(10);
    assert_eq!(rig.fault(0), 0);
    assert!(rig.disengage_out(0));
}

#[test]
fn momentary_mid_search_from_above_mid_goes_down() {
    let mut rig = Rig::single(conveyor());
    rig.travelling(0); // power-up between sensors: position unknown
    rig.advance(10);
    assert_eq!(rig.position(0), Position::Unknown as u8);
    rig.command(0, MID);
    assert_eq!(rig.error(0), 0);
    assert!(rig.disengage_out(0), "search starts going down");
    rig.advance(500);
    rig.at_mid(0);
    rig.advance(10);
    assert!(!rig.disengage_out(0));
    assert!(rig.task_over(0));
    rig.travelling(0);
    rig.advance(10);
    assert_eq!(rig.position(0), Position::Mid as u8);
}

#[test]
fn momentary_mid_search_from_below_mid_reverses_at_bottom() {
    let mut rig = Rig::single(conveyor());
    rig.travelling(0);
    rig.advance(10);
    rig.command(0, MID);
    rig.advance(DELAY - 100); // long way down (below mid)
    rig.at_disengaged(0); // bottom sensor first
    rig.advance(10);
    assert!(!rig.disengage_out(0));
    assert!(rig.engage_out(0), "reversed up in the same cycle");
    assert_eq!(rig.fault(0), 0);
    rig.travelling(0);
    rig.advance(DELAY - 100); // max run time restarted at the reversal
    assert_eq!(rig.fault(0), 0);
    rig.at_mid(0);
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert!(rig.task_over(0));
}

#[test]
fn continuous_mid_with_unknown_position_is_still_rejected() {
    let mut rig = Rig::single(config(DOUBLE, 3, FEEDBACK_ONLY));
    rig.travelling(0);
    rig.advance(10);
    rig.command(0, MID);
    assert_eq!(rig.error(0), ErrorCode::PositionUnknown as u8);
    assert!(!rig.disengage_out(0) && !rig.engage_out(0));
}

#[test]
fn common_fault_reset_clears_all_actuators() {
    let mut rig = Rig::new(3, config(DOUBLE, 2, FEEDBACK_ONLY));
    for id in [0, 2] {
        rig.command[id] = ENGAGE;
        rig.feedback(id, false, false, false);
    }
    rig.run();
    rig.advance(DELAY);
    assert_eq!(rig.fault(0), fault_id(0, 1));
    assert_eq!(rig.fault(2), fault_id(2, 1));
    rig.reset = true;
    rig.advance(10);
    assert_eq!((rig.fault(0), rig.fault(2)), (0, 0));
    rig.reset = false;
    rig.advance(10);
}

// ---------------------------------------------------------------------------
// Retry (SPEC.md section 17)
// ---------------------------------------------------------------------------

const RETRY_DELAY: u32 = 300;

/// Double acting, 2 retries on engage, hold until feedback.
fn with_retries(count: u32) -> LvaActuatorConfig {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].solenoid_mode = HOLD;
    cfg.commands[1].retry_count = count;
    cfg.commands[1].retry_delay_ms = RETRY_DELAY;
    cfg
}

#[test]
fn retry_succeeds_on_second_attempt_with_warning() {
    let mut rig = Rig::single(with_retries(2));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY); // attempt 1 times out
    assert_eq!(rig.fault(0), 0, "no fault: retrying");
    assert!(!rig.engage_out(0), "outputs OFF during the retry delay");
    assert_eq!(rig.position(0), Position::Moving as u8);
    assert_eq!(rig.retry_attempt[0], 1);
    assert_eq!(rig.retry_warning[0], 1);

    rig.advance(RETRY_DELAY);
    assert!(rig.engage_out(0), "attempt 2 in the same direction");
    assert_eq!(
        rig.feedback_timer[0], DELAY,
        "full timing for the new attempt"
    );
    rig.advance(500);
    rig.at_engaged(0);
    rig.advance(10);
    assert!(rig.task_over(0));
    assert_eq!(rig.fault(0), 0);
    assert_eq!(rig.retry_total[0], 1);
    assert_eq!(rig.retry_warning[0], 1, "warning stays until reset");

    rig.reset = true;
    rig.advance(10);
    assert_eq!(rig.retry_warning[0], 0);
}

#[test]
fn fault_after_the_last_retry() {
    let mut rig = Rig::single(with_retries(2));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    for attempt in 1..=2 {
        rig.advance(DELAY);
        assert_eq!(rig.fault(0), 0);
        assert_eq!(rig.retry_attempt[0], attempt);
        rig.advance(RETRY_DELAY);
    }
    rig.advance(DELAY); // third attempt fails
    assert_eq!(rig.fault(0), fault_id(0, 1));
    assert!(!rig.engage_out(0));
    assert_eq!(rig.retry_total[0], 2);
}

#[test]
fn feedback_during_retry_delay_completes_the_command() {
    let mut rig = Rig::single(with_retries(1));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    rig.at_engaged(0); // arrived late
    rig.advance(10);
    assert!(rig.task_over(0));
    assert!(!rig.engage_out(0));
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn mismatch_is_never_retried() {
    let mut rig = Rig::single(with_retries(3));
    rig.engage_completed(0);
    rig.at_disengaged(0); // other position's switch: wiring / sensor problem
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 5), "immediate fault, no retry");
    assert_eq!(rig.retry_total[0], 0);
}

#[test]
fn new_command_cancels_the_retry() {
    let mut rig = Rig::single(with_retries(2));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(rig.retry_attempt[0], 1);
    rig.command(0, DISENGAGE);
    assert!(rig.disengage_out(0));
    assert_eq!(rig.retry_attempt[0], 0);
    rig.advance(RETRY_DELAY);
    assert!(!rig.engage_out(0), "old retry does not restart");
}

#[test]
fn momentary_timeout_is_not_retried() {
    let mut cfg = conveyor();
    cfg.commands[1].retry_count = 2;
    let mut rig = Rig::single(cfg);
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.advance(DELAY);
    assert_eq!(
        rig.fault(0),
        fault_id(0, 1),
        "carrier may be near the stopper"
    );
    assert_eq!(rig.retry_total[0], 0);
}

#[test]
fn no_movement_is_retried() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.commands[1].solenoid_mode = HOLD;
    cfg.commands[1].retry_count = 1;
    cfg.commands[1].retry_delay_ms = RETRY_DELAY;
    let mut rig = Rig::with_sensor(cfg, sensor_config(SENSOR_ONLY));
    rig.command(0, ENGAGE);
    rig.sensor_at(1.0); // stuck
    rig.advance(10);
    rig.advance(500);
    assert_eq!(rig.sensor_fault[0], 0, "retrying instead of sensor fault");
    assert_eq!(rig.retry_attempt[0], 1);
    rig.advance(RETRY_DELAY);
    assert!(rig.engage_out(0));
    rig.advance(10);
    rig.advance(500); // still stuck on the second attempt
    assert_eq!(rig.sensor_fault[0], 2);
}

#[test]
fn retry_count_above_ten_is_rejected() {
    let mut engine = Engine::new(1).unwrap();
    assert_eq!(engine.configure(0, &with_retries(10)), Ok(()));
    assert_eq!(
        engine.configure(0, &with_retries(11)),
        Err(ErrorCode::InvalidConfig)
    );
}

// ---------------------------------------------------------------------------
// Probe and trace (SPEC.md section 18)
// ---------------------------------------------------------------------------

impl Rig {
    fn probe(&self, id: usize) -> (u32, u32) {
        let probe = self.engine.probe(id).unwrap();
        (probe.location, probe.interlock)
    }

    fn trace_events(&self) -> Vec<(u16, u32, f64)> {
        self.engine
            .trace()
            .iter()
            .map(|e| (e.actuator, e.event, e.value))
            .collect()
    }
}

#[test]
fn probe_follows_an_engage_command() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.command(0, ENGAGE);
    rig.travelling(0);
    rig.run();
    // Engage = target index 1 → 12xx; pulse running, waiting for feedback.
    assert_eq!(rig.probe(0), (1201, 6));
    rig.advance(ON_TIME + 10);
    assert_eq!(
        rig.probe(0),
        (1204, 6),
        "pulse over, still waiting for feedback"
    );
    rig.at_engaged(0);
    rig.run();
    assert_eq!(rig.probe(0), (2001, 0), "task over, monitoring");
    let events = rig.trace_events();
    assert!(
        events.contains(&(0, 1, f64::from(ENGAGE))),
        "command changed"
    );
    assert!(events.iter().any(|e| e.1 == 3), "task over");
}

#[test]
fn probe_shows_interlock_permissive_fault_and_health() {
    let mut rig = Rig::single(config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.interlock[0] = 37;
    rig.run();
    assert_eq!(rig.probe(0), (40, 1), "interlock 37 active");
    assert_eq!(rig.engine.probe(0).unwrap().source, 37, "interlock source");
    rig.interlock[0] = 0;
    rig.run();
    rig.permissive[0] = 0;
    rig.command(0, ENGAGE);
    assert_eq!(rig.probe(0).1, 2, "permissive missing");
    rig.permissive[0] = 1;
    rig.command(0, DISENGAGE);
    rig.command(0, ENGAGE);
    rig.advance(DELAY + 10); // no feedback → timeout fault
    assert_eq!(rig.probe(0), (30, 4), "fault latched");
    assert!(
        rig.trace_events().iter().any(|e| e.1 == 4),
        "fault raised event"
    );
    rig.system_healthy = false;
    rig.run();
    assert_eq!(rig.probe(0), (20, 3), "system not healthy");
}

#[test]
fn probe_time_in_location_and_trace_per_actuator() {
    let mut rig = Rig::new(3, config(DOUBLE, 2, FEEDBACK_ONLY));
    rig.run(); // leave the start-up state (waiting for a command change)
    let startup_events = rig.trace_events().len();
    rig.command(2, ENGAGE);
    rig.travelling(2);
    rig.run();
    rig.advance(300);
    let probe = rig.engine.probe(2).unwrap();
    assert_eq!(rig.now_ms.wrapping_sub(probe.since_ms), 300);
    let after = &rig.trace_events()[startup_events..];
    assert!(
        !after.is_empty() && after.iter().all(|e| e.0 == 2),
        "only actuator 2 had events"
    );
}
