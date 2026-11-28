//! Scenario tests: one test per rule of SPEC.md.
//!
//! The `Rig` helper owns an engine and all LabVIEW-style arrays, so each test
//! reads like a timing diagram: set inputs, advance time, check outputs.

use lvactuator::config::{LvaActuatorConfig, LvaCommandSettings};
use lvactuator::engine::{Engine, ExecuteInputs, ExecuteOutputs};
use lvactuator::error::ErrorCode;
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
    reset: Vec<u8>,
    interlock: Vec<u8>,
    permissive: Vec<u8>,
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
            reset: vec![0; count],
            interlock: vec![1; count],
            permissive: vec![1; count],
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
            fault_reset: &self.reset,
            interlock: &self.interlock,
            permissive: &self.permissive,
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

    rig.reset[0] = 1;
    rig.advance(10);
    assert_eq!(rig.fault(0), 0);
    rig.reset[0] = 0;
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
    rig.interlock[0] = 0;
    rig.advance(10);
    assert!(!rig.engage_out(0));
    assert!(!rig.task_over(0));
    rig.interlock[0] = 1;
    rig.advance(10);
    assert!(!rig.engage_out(0), "no restart without a command change");
    assert_eq!(rig.fault(0), 0);
}

#[test]
fn latched_interlock_raises_fault_8() {
    let mut cfg = config(DOUBLE, 2, FEEDBACK_ONLY);
    cfg.interlock_latch = 1;
    let mut rig = Rig::single(cfg);
    rig.interlock[0] = 0;
    rig.advance(10);
    assert_eq!(rig.fault(0), fault_id(0, 8));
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
