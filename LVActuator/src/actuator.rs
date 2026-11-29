//! Logic of one actuator, executed once per LabVIEW loop.
//!
//! Order of processing in every cycle (`Actuator::execute`):
//!
//!  1. System health FALSE -> stop, all solenoids OFF, nothing else.
//!  2. Fault reset (rising edge of the reset input).
//!  3. Read feedback (switches, position sensor or simulated); sensor faults.
//!  4. Latched fault -> ignore all commands.
//!  5. Interlock FALSE -> stop, solenoids OFF (optional latched fault).
//!  6. Start-up / after reset or interlock -> record the command, do not act.
//!  7. Command change -> start, cancel or reject an activity.
//!  8. Running activity -> completion, timeout and travel faults.
//!  9. Solenoid drive -> end of pulse / stop at feedback.
//! 10. Coil protection (max solenoid ON time).
//! 11. Position monitoring after completion (mismatch, position lost).

use crate::config::{ActuatorConfig, CommandSettings};
use crate::error::ErrorCode;
use crate::probe::{self, Probe, Stage};
use crate::sensor::{ExpectedMotion, SensorConfig, SensorFault, SensorState};
use crate::timer::Timer;
use crate::types::{
    ActingType, Command, FaultType, Feedback, FeedbackCount, FeedbackMode, FeedbackType, Position,
    SolenoidMode, Target,
};

// ---------------------------------------------------------------------------
// Public data passed in and out every cycle
// ---------------------------------------------------------------------------

/// Inputs of one actuator for one cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActuatorInputs {
    /// Raw command: -1, 0, 1 or 2.
    pub command: i8,
    /// Engaged / disengaged / mid feedback signals (limit switches or proximity sensors).
    pub feedback: Feedback,
    /// Rising edge clears a latched fault.
    pub fault_reset: bool,
    /// Interlock number: 0 = OK, 1..=65535 = this interlock is active (solenoids OFF).
    pub interlock_id: u16,
    /// TRUE = new commands may start.
    pub permissive: bool,
    /// Raw position sensor value (mA / V); ignored without sensor.
    pub position_raw: f32,
}

impl Default for ActuatorInputs {
    fn default() -> Self {
        ActuatorInputs {
            command: -1,
            feedback: Feedback::default(),
            fault_reset: false,
            interlock_id: 0,
            permissive: true,
            position_raw: 0.0,
        }
    }
}

/// Values shared by all actuators in one cycle.
#[derive(Clone, Copy, Debug)]
pub struct CycleContext {
    /// LabVIEW millisecond tick.
    pub now_ms: u32,
    /// FALSE: all actuators do nothing and all outputs are OFF (SPEC.md 6A).
    pub system_healthy: bool,
    /// TRUE: the DLL generates the feedback itself (SPEC.md 14.8).
    pub simulation: bool,
}

/// Outputs of one actuator after one cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActuatorOutputs {
    /// Engage solenoid / motor up output.
    pub engage: bool,
    /// Disengage solenoid / motor down output.
    pub disengage: bool,
    /// TRUE when the last command is completed (SPEC.md section 7).
    pub task_over: bool,
    /// Remaining solenoid pulse time (0 when no timed pulse is running).
    pub solenoid_remaining_ms: u32,
    /// Remaining feedback delay time (0 when not waiting for feedback).
    pub feedback_remaining_ms: u32,
    /// Current position (SPEC.md section 9).
    pub position: Position,
    /// Measured time from command start to feedback of the last completed command.
    pub travel_time_ms: u32,
    /// Number of completed engage commands (maintenance counter).
    pub cycle_count: u32,
    /// `ID x 8 + n`, 0 = no fault.
    pub fault_id: u16,
    /// Error of the last command (0 = OK), e.g. PERMISSIVE_MISSING.
    pub command_error: ErrorCode,
    /// Position sensor: scaled position in % (0 without sensor).
    pub actual_position_pct: f32,
    /// Position sensor: speed in %/s, + towards engaged.
    pub speed_pct_per_s: f32,
    /// Position sensor fault code (0 = none, SPEC.md 15.5).
    pub sensor_fault: u8,
    /// Attempt of the current / last command, 0 = first try (SPEC.md 17.5).
    pub retry_attempt: u8,
    /// Total retries since start.
    pub retry_total: u32,
    /// TRUE after any retry, until a fault reset.
    pub retry_warning: bool,
}

// ---------------------------------------------------------------------------
// Internal state
// ---------------------------------------------------------------------------

/// Why an attempt failed (decides whether it may be retried).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RetryCause {
    Timeout,
    NoMovement,
}

/// The two solenoid outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Solenoid {
    Engage,
    Disengage,
}

/// How the solenoid output is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drive {
    Off,
    /// ON until the timer expires.
    Pulse {
        solenoid: Solenoid,
        timer: Timer,
    },
    /// ON until the feedback of `target` arrives.
    UntilFeedback {
        solenoid: Solenoid,
        target: Target,
    },
    /// ON as long as the command stays (single acting engage).
    Held {
        solenoid: Solenoid,
    },
}

impl Drive {
    /// The same drive started again at `now_ms` (for a retry).
    fn restarted(self, now_ms: u32) -> Drive {
        match self {
            Drive::Pulse { solenoid, timer } => Drive::Pulse {
                solenoid,
                timer: Timer::start(now_ms, timer.duration_ms()),
            },
            other => other,
        }
    }

    fn active_solenoid(&self) -> Option<Solenoid> {
        match *self {
            Drive::Off => None,
            Drive::Pulse { solenoid, .. }
            | Drive::UntilFeedback { solenoid, .. }
            | Drive::Held { solenoid } => Some(solenoid),
        }
    }

    fn pulse_remaining_ms(&self, now_ms: u32) -> u32 {
        match self {
            Drive::Pulse { timer, .. } => timer.remaining_ms(now_ms),
            _ => 0,
        }
    }
}

/// An activity from command start until completion or timeout.
#[derive(Clone, Copy, Debug)]
struct Activity {
    target: Target,
    settings: CommandSettings,
    /// Bypass: Solenoid On-Time. Otherwise: Feedback Delay Time.
    timer: Timer,
    /// Feedback when the command started, plus the latched start position
    /// (signals that are not a mismatch during this activity).
    start_feedback: Feedback,
    /// First time the target feedback was seen (travel time measurement).
    target_seen_at_ms: Option<u32>,
    /// Mid search from an unknown position, still going down (SPEC.md 16.3).
    mid_search_down: bool,
    /// Drive of the current attempt, repeated by a retry (same direction).
    attempt_drive: Drive,
    /// Attempt number: 0 = first try.
    attempt: u8,
    /// Running during the pause between attempts (SPEC.md 17.4).
    retry_wait: Option<Timer>,
}

/// Feedback generated by the DLL in simulation mode (SPEC.md section 14.8).
#[derive(Clone, Copy, Debug, Default)]
struct SimulatedFeedback {
    feedback: Feedback,
    arrival: Option<(Target, Timer)>,
}

impl SimulatedFeedback {
    /// Movement starts: the old position switch opens, the target arrives later.
    fn start_travel(&mut self, target: Target, travel_ms: u32, now_ms: u32) {
        self.feedback = Feedback::default();
        self.arrival = Some((target, Timer::start(now_ms, travel_ms)));
    }

    /// Movement stopped before arrival: the actuator stays where it is.
    fn stop(&mut self) {
        self.arrival = None;
    }

    fn update(&mut self, now_ms: u32) -> Feedback {
        if let Some((target, timer)) = self.arrival {
            if timer.is_expired(now_ms) {
                self.feedback = Feedback::only(target);
                self.arrival = None;
            }
        }
        self.feedback
    }
}

/// One actuator: configuration plus runtime state.
#[derive(Clone, Debug)]
pub struct Actuator {
    id: u16,
    config: Option<ActuatorConfig>,

    // Command handling
    last_command: i8,
    waiting_for_command_change: bool,
    command_error: ErrorCode,
    previous_fault_reset: bool,

    // Motion
    activity: Option<Activity>,
    drive: Drive,
    /// Coil protection timer, running while any solenoid is ON.
    solenoid_on_timer: Option<Timer>,
    /// Last completed command whose position is being monitored.
    completed: Option<Target>,
    /// Running while the reached position has no active feedback.
    position_lost_timer: Option<Timer>,

    // Status
    position: Position,
    task_over: bool,
    fault: Option<FaultType>,
    retry_attempt: u8,
    retry_total: u32,
    retry_warning: bool,
    sensor: Option<SensorState>,
    sensor_fault: Option<SensorFault>,
    travel_time_ms: u32,
    cycle_count: u32,
    simulated: SimulatedFeedback,
    /// Branch of the cycle logic taken in the last cycle (diagnostics).
    stage: Stage,
    /// Probe values (SPEC.md 18).
    probe: Probe,
    /// Interlock number that caused a latched interlock fault (0 = none).
    latched_interlock: u16,
    last_outputs: ActuatorOutputs,
}

impl Actuator {
    /// Creates an unconfigured actuator. It drives nothing until configured.
    pub fn new(id: u16) -> Actuator {
        Actuator {
            id,
            config: None,
            last_command: -1,
            waiting_for_command_change: true,
            command_error: ErrorCode::Ok,
            previous_fault_reset: false,
            activity: None,
            drive: Drive::Off,
            solenoid_on_timer: None,
            completed: None,
            position_lost_timer: None,
            position: Position::Unknown,
            task_over: true,
            fault: None,
            retry_attempt: 0,
            retry_total: 0,
            retry_warning: false,
            sensor: None,
            sensor_fault: None,
            travel_time_ms: 0,
            cycle_count: 0,
            simulated: SimulatedFeedback::default(),
            stage: Stage::NotConfigured,
            probe: Probe::default(),
            latched_interlock: 0,
            last_outputs: ActuatorOutputs::default(),
        }
    }

    // -----------------------------------------------------------------------
    // Management functions (called from Engine)
    // -----------------------------------------------------------------------

    /// Applies a new configuration and restarts the actuator (cycle count kept).
    pub fn configure(&mut self, config: ActuatorConfig, sensor: Option<SensorConfig>) {
        let cycle_count = self.cycle_count;
        let retry_total = self.retry_total;
        *self = Actuator::new(self.id);
        self.retry_total = retry_total;
        self.config = Some(config);
        self.sensor = sensor.map(SensorState::new);
        self.cycle_count = cycle_count;
    }

    /// TRUE once `configure` has been called for this actuator.
    pub fn is_configured(&self) -> bool {
        self.config.is_some()
    }

    /// Raw command value seen in the last cycle.
    pub fn last_command(&self) -> i8 {
        self.last_command
    }

    /// Outputs of the last `execute` call.
    pub fn last_outputs(&self) -> ActuatorOutputs {
        self.last_outputs
    }

    /// Restores a saved cycle count (e.g. after a restart of the application).
    pub fn set_cycle_count(&mut self, value: u32) {
        self.cycle_count = value;
        self.last_outputs.cycle_count = value;
    }

    /// Clears a latched fault. The actuator then waits for a command change.
    pub fn reset_fault(&mut self) {
        self.retry_warning = false;
        self.latched_interlock = 0;
        let had_fault = self.fault.take().is_some();
        let had_sensor_fault = self.sensor_fault.take().is_some();
        if had_fault || had_sensor_fault {
            self.waiting_for_command_change = true;
            if let Some(sensor) = self.sensor.as_mut() {
                sensor.clear_checks();
            }
        }
    }

    fn is_faulted(&self) -> bool {
        self.fault.is_some() || self.sensor_fault.is_some()
    }

    /// Simulation switched on: start from the current known position.
    pub fn start_simulation(&mut self) {
        self.simulated = SimulatedFeedback {
            feedback: Feedback::from_position(self.position),
            arrival: None,
        };
    }

    // -----------------------------------------------------------------------
    // Cyclic execution
    // -----------------------------------------------------------------------

    /// Runs one cycle and returns the outputs.
    pub fn execute(&mut self, inputs: &ActuatorInputs, cycle: &CycleContext) -> ActuatorOutputs {
        self.stage = Stage::Running;
        let outputs = self.run_cycle(inputs, cycle);
        self.last_outputs = outputs;
        self.update_probe(cycle.now_ms, inputs.interlock_id);
        outputs
    }

    fn run_cycle(&mut self, inputs: &ActuatorInputs, cycle: &CycleContext) -> ActuatorOutputs {
        let Some(config) = self.config else {
            self.stage = Stage::NotConfigured;
            return ActuatorOutputs::default();
        };
        let now_ms = cycle.now_ms;

        // 1. System health: do nothing, all solenoids OFF.
        if !cycle.system_healthy {
            self.stage = Stage::Unhealthy;
            self.stop();
            self.waiting_for_command_change = true;
            return self.outputs(now_ms);
        }

        // 2. Fault reset on rising edge.
        if inputs.fault_reset && !self.previous_fault_reset {
            self.reset_fault();
        }
        self.previous_fault_reset = inputs.fault_reset;

        // 3. Feedback (switches, position sensor or simulated).
        let feedback = self.read_feedback(&config, inputs, cycle);

        self.update_position(&config, feedback);

        // 4. Latched fault: ignore all commands until reset.
        if self.is_faulted() {
            self.stage = Stage::Faulted;
            self.last_command = inputs.command;
            return self.outputs(now_ms);
        }

        // 5. Interlock: force solenoids OFF.
        if inputs.interlock_id != 0 {
            self.stage = Stage::InterlockOff;
            self.stop();
            self.waiting_for_command_change = true;
            if config.interlock_latch
                && !self.is_faulted()
                && self.raise_fault(&config, FaultType::InterlockTrip, None)
            {
                // Keep which interlock caused the latched fault until reset.
                self.latched_interlock = inputs.interlock_id;
            }
            self.last_command = inputs.command;
            return self.outputs(now_ms);
        }

        // 6. Start-up, after reset or after interlock: wait for a command change.
        if self.waiting_for_command_change {
            self.stage = Stage::WaitCommandChange;
            self.waiting_for_command_change = false;
            self.last_command = inputs.command;
            return self.outputs(now_ms);
        }

        // 7. New command.
        if inputs.command != self.last_command {
            self.handle_command_change(&config, inputs, feedback, cycle);
        }

        // 8 - 11. Running activity, solenoid drive, coil protection, monitoring.
        self.update_activity(&config, feedback, now_ms);
        self.update_drive(feedback, now_ms);
        self.check_max_solenoid_on(&config, now_ms);
        self.monitor_position(&config, feedback, now_ms);

        self.update_position(&config, feedback);
        self.outputs(now_ms)
    }

    fn read_feedback(
        &mut self,
        config: &ActuatorConfig,
        inputs: &ActuatorInputs,
        cycle: &CycleContext,
    ) -> Feedback {
        // DLL simulation mode generates the feedback; sensor checks are skipped.
        if cycle.simulation {
            return self
                .simulated
                .update(cycle.now_ms)
                .masked(config.feedback_count);
        }

        let switches = inputs.feedback.masked(config.feedback_count);
        let motion = ExpectedMotion {
            driving_towards: self.driving_towards(),
        };
        let Some(sensor) = self.sensor.as_mut() else {
            return switches;
        };

        let reading = sensor.update(inputs.position_raw, switches, motion, cycle.now_ms);
        if let Some(fault) = reading.fault {
            // No movement: try again before the fault (SPEC.md 17.2).
            let retried = fault == SensorFault::NoMovement
                && self.try_retry(cycle.now_ms, RetryCause::NoMovement);
            if !retried && !self.is_faulted() {
                self.stop();
                self.sensor_fault = Some(fault);
            }
        }
        reading.feedback.masked(config.feedback_count)
    }

    /// Target a solenoid is currently driving towards (for the no-movement check).
    fn driving_towards(&self) -> Option<Target> {
        self.drive.active_solenoid()?;
        self.activity.map(|activity| activity.target)
    }

    // -----------------------------------------------------------------------
    // 7. Commands
    // -----------------------------------------------------------------------

    fn handle_command_change(
        &mut self,
        config: &ActuatorConfig,
        inputs: &ActuatorInputs,
        feedback: Feedback,
        cycle: &CycleContext,
    ) {
        let raw_command = inputs.command;

        let target = match Command::from_raw(raw_command) {
            None => {
                // Ignored; a running activity continues.
                self.command_error = ErrorCode::InvalidCommand;
                self.last_command = raw_command;
                return;
            }
            Some(Command::NoActivity) => {
                self.cancel_motion();
                self.completed = None;
                self.task_over = true;
                self.command_error = ErrorCode::Ok;
                self.last_command = raw_command;
                return;
            }
            Some(Command::Move(target)) => target,
        };

        // Not accepted yet: retried every cycle until Permissive is TRUE.
        if !inputs.permissive {
            self.command_error = ErrorCode::PermissiveMissing;
            return;
        }
        self.last_command = raw_command;

        if target == Target::Mid {
            if !config.supports_mid() {
                self.command_error = ErrorCode::CommandNotSupported;
                return;
            }
            match self.position {
                Position::Mid => {
                    // Already at mid: nothing to move.
                    self.cancel_motion();
                    self.completed = Some(Target::Mid);
                    self.task_over = true;
                    self.command_error = ErrorCode::Ok;
                    return;
                }
                Position::Unknown | Position::Moving => {
                    // Momentary sensors: search for mid, going down first.
                    if config.settings(Target::Mid).feedback_type != FeedbackType::Momentary {
                        self.command_error = ErrorCode::PositionUnknown;
                        return;
                    }
                    self.command_error = ErrorCode::Ok;
                    self.start_activity(config, target, feedback, cycle);
                    if let Some(activity) = self.activity.as_mut() {
                        activity.mid_search_down = true;
                    }
                    return;
                }
                Position::Disengaged | Position::Engaged => {}
            }
        }

        self.command_error = ErrorCode::Ok;
        self.start_activity(config, target, feedback, cycle);
    }

    fn start_activity(
        &mut self,
        config: &ActuatorConfig,
        target: Target,
        feedback: Feedback,
        cycle: &CycleContext,
    ) {
        let now_ms = cycle.now_ms;
        let settings = *config.settings(target);
        let start_position = self.position;

        // A new command always takes over (SPEC.md section 3).
        self.cancel_motion();

        let timer_duration_ms = match settings.feedback_mode {
            FeedbackMode::Bypass => settings.solenoid_on_time_ms,
            FeedbackMode::FeedbackOnly | FeedbackMode::FeedbackAndTime => {
                settings.feedback_delay_ms
            }
        };

        self.drive = plan_drive(config, target, &settings, start_position, now_ms);
        self.activity = Some(Activity {
            target,
            settings,
            timer: Timer::start(now_ms, timer_duration_ms),
            // The position being left is never a mismatch, even when its
            // sensor is crossed again after coasting past it (SPEC.md 16.2).
            start_feedback: start_position
                .as_target()
                .map_or(feedback, |left| feedback.with_active(left)),
            target_seen_at_ms: None,
            mid_search_down: false,
            attempt_drive: self.drive,
            attempt: 0,
            retry_wait: None,
        });
        self.retry_attempt = 0;
        self.completed = None;
        self.task_over = false;
        self.position = Position::Moving;

        if cycle.simulation && config.feedback_count != FeedbackCount::None {
            self.simulated
                .start_travel(target, settings.simulated_travel_ms, now_ms);
        }
    }

    // -----------------------------------------------------------------------
    // 8. Running activity
    // -----------------------------------------------------------------------

    fn update_activity(&mut self, config: &ActuatorConfig, feedback: Feedback, now_ms: u32) {
        let Some(mut activity) = self.activity else {
            return;
        };
        let target = activity.target;
        let target_active = feedback.is_active(target);

        // Mid search: the bottom sensor came first, so the carrier was below
        // mid. Reverse up and stop on the mid edge (SPEC.md 16.3).
        if activity.mid_search_down && feedback.disengaged {
            activity.mid_search_down = false;
            activity.start_feedback = activity.start_feedback.with_active(Target::Disengage);
            activity.timer = Timer::start(now_ms, activity.settings.feedback_delay_ms);
            self.drive = Drive::UntilFeedback {
                solenoid: Solenoid::Engage,
                target: Target::Mid,
            };
            activity.attempt_drive = self.drive;
            self.activity = Some(activity);
            return;
        }

        if activity.settings.checks_feedback() {
            if feedback.active_count() > 1
                && self.raise_fault(config, FaultType::MultipleFeedbacks, Some(target))
            {
                return;
            }
            if has_unexpected_feedback(&activity, feedback)
                && self.raise_fault(config, FaultType::FeedbackMismatch, Some(target))
            {
                return;
            }
            if target_active && activity.target_seen_at_ms.is_none() {
                activity.target_seen_at_ms = Some(now_ms);
                self.activity = Some(activity);
            }
        }

        if self.update_retry_wait(activity, target_active, now_ms) {
            return;
        }

        let expired = activity.timer.is_expired(now_ms);

        match activity.settings.feedback_mode {
            FeedbackMode::Bypass => {
                if expired {
                    self.complete(target, 0);
                }
            }
            FeedbackMode::FeedbackOnly => {
                if target_active {
                    self.complete(target, activity.timer.elapsed_ms(now_ms));
                } else if expired {
                    self.timeout(config, target, now_ms);
                }
            }
            FeedbackMode::FeedbackAndTime => {
                // Solenoid ON for the full delay; only the state at the end counts.
                if expired {
                    if target_active {
                        let seen_at_ms = activity.target_seen_at_ms.unwrap_or(now_ms);
                        self.complete(target, activity.timer.elapsed_ms(seen_at_ms));
                    } else {
                        self.timeout(config, target, now_ms);
                    }
                }
            }
        }
    }

    fn complete(&mut self, target: Target, travel_time_ms: u32) {
        self.activity = None;
        self.completed = Some(target);
        self.task_over = true;
        self.travel_time_ms = travel_time_ms;
        if target == Target::Engage {
            self.cycle_count = self.cycle_count.wrapping_add(1);
        }
    }

    fn timeout(&mut self, config: &ActuatorConfig, target: Target, now_ms: u32) {
        if self.try_retry(now_ms, RetryCause::Timeout) {
            return;
        }
        // Solenoids OFF and Task Over FALSE, with or without a fault.
        self.stop();
        self.raise_fault(config, target.timeout_fault(), Some(target));
    }

    // -----------------------------------------------------------------------
    // Retry (SPEC.md section 17)
    // -----------------------------------------------------------------------

    /// Starts the pause before the next attempt, if a retry is allowed.
    /// Returns TRUE when retrying (no fault must be raised).
    fn try_retry(&mut self, now_ms: u32, cause: RetryCause) -> bool {
        let Some(mut activity) = self.activity else {
            return false;
        };
        let settings = activity.settings;
        let attempts_left = activity.attempt < settings.retry_count;
        // Momentary: a missed end sensor leaves the carrier near the stopper,
        // so only "did not move" is retried (SPEC.md 17.3).
        let momentary_timeout =
            cause == RetryCause::Timeout && settings.feedback_type == FeedbackType::Momentary;
        if !attempts_left || momentary_timeout {
            return false;
        }

        activity.attempt += 1;
        activity.retry_wait = Some(Timer::start(now_ms, settings.retry_delay_ms));
        self.activity = Some(activity);
        self.drive = Drive::Off;
        self.solenoid_on_timer = None;
        self.retry_attempt = activity.attempt;
        self.retry_total = self.retry_total.wrapping_add(1);
        self.retry_warning = true;
        true
    }

    /// During the pause between attempts. Returns TRUE while waiting.
    fn update_retry_wait(
        &mut self,
        mut activity: Activity,
        target_active: bool,
        now_ms: u32,
    ) -> bool {
        let Some(wait) = activity.retry_wait else {
            return false;
        };
        if target_active && activity.settings.checks_feedback() {
            // Arrived late: the command is done, no new attempt needed.
            self.complete(activity.target, activity.timer.elapsed_ms(now_ms));
        } else if wait.is_expired(now_ms) {
            // Next attempt: same direction, full timing.
            activity.retry_wait = None;
            activity.timer = Timer::start(now_ms, activity.timer.duration_ms());
            activity.target_seen_at_ms = None;
            self.drive = activity.attempt_drive.restarted(now_ms);
            self.activity = Some(activity);
        }
        true
    }

    // -----------------------------------------------------------------------
    // 9. Solenoid drive
    // -----------------------------------------------------------------------

    fn update_drive(&mut self, feedback: Feedback, now_ms: u32) {
        let finished = match self.drive {
            Drive::Pulse { timer, .. } => timer.is_expired(now_ms),
            Drive::UntilFeedback { target, .. } => feedback.is_active(target),
            Drive::Off | Drive::Held { .. } => false,
        };
        if finished {
            self.drive = Drive::Off;
        }
    }

    // -----------------------------------------------------------------------
    // 10. Coil protection
    // -----------------------------------------------------------------------

    fn check_max_solenoid_on(&mut self, config: &ActuatorConfig, now_ms: u32) {
        if self.drive.active_solenoid().is_none() {
            self.solenoid_on_timer = None;
            return;
        }
        if config.max_solenoid_on_ms == 0 {
            return;
        }

        let timer = *self
            .solenoid_on_timer
            .get_or_insert(Timer::start(now_ms, config.max_solenoid_on_ms));

        if timer.is_expired(now_ms) {
            let command = self
                .activity
                .map(|activity| activity.target)
                .or(self.completed);
            self.stop();
            self.raise_fault(config, FaultType::MaxSolenoidOnTime, command);
        }
    }

    // -----------------------------------------------------------------------
    // 11. Position monitoring after completion
    // -----------------------------------------------------------------------

    fn monitor_position(&mut self, config: &ActuatorConfig, feedback: Feedback, now_ms: u32) {
        let Some(target) = self.completed else {
            self.position_lost_timer = None;
            return;
        };
        if self.activity.is_some() || self.is_faulted() {
            return;
        }
        let settings = *config.settings(target);
        if !settings.checks_feedback() {
            return;
        }

        if feedback.active_count() > 1 {
            self.raise_fault(config, FaultType::MultipleFeedbacks, Some(target));
            return;
        }

        if let Some(position) = feedback.single_target() {
            self.position_lost_timer = None;
            if position != target {
                self.raise_fault(config, FaultType::FeedbackMismatch, Some(target));
            }
            return;
        }

        // Momentary feedback: the sensor turning OFF after the stop is normal
        // (coasting), so the position is latched, not lost (SPEC.md 16.2).
        if settings.feedback_type == FeedbackType::Momentary {
            return;
        }

        // No feedback active: the reached position has been lost.
        let timer = *self
            .position_lost_timer
            .get_or_insert(Timer::start(now_ms, settings.feedback_delay_ms));

        if timer.is_expired(now_ms)
            && !self.raise_fault(config, FaultType::PositionLost, Some(target))
        {
            // Fault disabled: stop watching this position.
            self.completed = None;
            self.position_lost_timer = None;
        }
    }

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    /// Raises a latched fault if it is enabled. Returns TRUE when raised.
    ///
    /// A fault is enabled when the Fault Enable of the command (if any) and the
    /// Fault Type Enable bit are both ON (SPEC.md sections 6.2 and 14.4).
    fn raise_fault(
        &mut self,
        config: &ActuatorConfig,
        fault: FaultType,
        command: Option<Target>,
    ) -> bool {
        let command_enabled = command.map_or(true, |target| config.settings(target).fault_enable);
        let type_enabled = config.fault_type_enable & fault.enable_bit() != 0;
        if !(command_enabled && type_enabled) {
            return false;
        }
        self.stop();
        self.fault = Some(fault);
        true
    }

    /// Ends the current activity and solenoid drive.
    fn cancel_motion(&mut self) {
        if self.activity.take().is_some() {
            self.task_over = false;
        }
        self.drive = Drive::Off;
        self.solenoid_on_timer = None;
        self.position_lost_timer = None;
        self.simulated.stop();
    }

    /// Full stop: solenoids OFF, nothing completed, Task Over FALSE.
    /// The actuator may move afterwards (spring return), so the reached
    /// position is no longer monitored.
    fn stop(&mut self) {
        self.cancel_motion();
        self.completed = None;
        self.task_over = false;
    }

    fn update_position(&mut self, config: &ActuatorConfig, feedback: Feedback) {
        let has_feedback = config.feedback_count != FeedbackCount::None;

        self.position = if self.activity.is_some() {
            Position::Moving
        } else if let Some(target) = self
            .completed
            .filter(|&target| !has_feedback || !config.settings(target).checks_feedback())
        {
            // No feedback to read: assume the commanded position was reached.
            target.position()
        } else if let Some(target) = self.completed.filter(|&target| {
            config.settings(target).feedback_type == FeedbackType::Momentary
                && feedback.active_count() == 0
        }) {
            // Momentary: sensor passed, position latched (SPEC.md 16.2).
            target.position()
        } else if has_feedback {
            feedback
                .single_target()
                .map_or(Position::Unknown, Target::position)
        } else {
            Position::Unknown
        };
    }

    /// Probe values of the last cycle (SPEC.md 18).
    pub fn probe(&self) -> Probe {
        self.probe
    }

    /// Location and interlock IDs from the state after this cycle.
    fn update_probe(&mut self, now_ms: u32, interlock_id: u16) {
        let (location, interlock) = match self.stage {
            Stage::NotConfigured => (probe::LOC_NOT_CONFIGURED, 0),
            Stage::Unhealthy => (probe::LOC_UNHEALTHY, probe::IL_UNHEALTHY),
            Stage::InterlockOff if self.is_faulted() => (probe::LOC_FAULT, probe::IL_FAULT),
            Stage::InterlockOff => (probe::LOC_INTERLOCK, probe::IL_INTERLOCK),
            Stage::Faulted => (probe::LOC_FAULT, probe::IL_FAULT),
            Stage::WaitCommandChange => (probe::LOC_WAIT_CHANGE, probe::IL_WAIT_CHANGE),
            Stage::Running if self.is_faulted() => (probe::LOC_FAULT, probe::IL_FAULT),
            Stage::Running => self.running_probe(),
        };
        // A rejected command shows why, unless something more important blocks.
        let interlock = match (interlock, self.command_error) {
            (0 | probe::IL_WAIT_FEEDBACK, ErrorCode::PermissiveMissing) => probe::IL_PERMISSIVE,
            (0, ErrorCode::InvalidCommand) => probe::IL_INVALID_COMMAND,
            (0, ErrorCode::CommandNotSupported) => probe::IL_NOT_SUPPORTED,
            (0, ErrorCode::PositionUnknown) => probe::IL_POSITION_UNKNOWN,
            (id, _) => id,
        };
        if location != self.probe.location {
            self.probe.since_ms = now_ms;
        }
        self.probe.location = location;
        self.probe.interlock = interlock;
        // Which interlock stops the actuator: the latched one while its fault is
        // active, else the interlock input (only when the actuator is configured).
        self.probe.source = match self.stage {
            Stage::NotConfigured => 0,
            _ if self.latched_interlock != 0 => self.latched_interlock,
            _ => interlock_id,
        };
    }

    fn running_probe(&self) -> (u32, u32) {
        let Some(activity) = self.activity else {
            return match (self.completed, self.position_lost_timer) {
                (_, Some(_)) => (probe::LOC_POSITION_LOST, 0),
                (Some(_), None) => (probe::LOC_HOLDING, 0),
                (None, None) => (probe::LOC_IDLE, 0),
            };
        };
        let base = probe::LOC_ACTIVITY + (activity.target.index() as u32 + 1) * 100;
        if activity.retry_wait.is_some() {
            return (base + probe::SUB_RETRY_PAUSE, probe::IL_RETRY_PAUSE);
        }
        if activity.mid_search_down {
            return (base + probe::SUB_MID_SEARCH, probe::IL_WAIT_FEEDBACK);
        }
        let sub = match self.drive {
            Drive::Pulse { .. } => probe::SUB_PULSE,
            Drive::UntilFeedback { .. } => probe::SUB_UNTIL_FEEDBACK,
            Drive::Held { .. } => probe::SUB_HELD,
            Drive::Off => probe::SUB_WAIT_FEEDBACK,
        };
        (base + sub, probe::IL_WAIT_FEEDBACK)
    }

    fn outputs(&self, now_ms: u32) -> ActuatorOutputs {
        let solenoid = self.drive.active_solenoid();

        let feedback_remaining_ms = match self.activity {
            Some(activity) if activity.settings.checks_feedback() => {
                activity.timer.remaining_ms(now_ms)
            }
            _ => self
                .position_lost_timer
                .map_or(0, |timer| timer.remaining_ms(now_ms)),
        };

        ActuatorOutputs {
            engage: solenoid == Some(Solenoid::Engage),
            disengage: solenoid == Some(Solenoid::Disengage),
            task_over: self.task_over,
            solenoid_remaining_ms: self.drive.pulse_remaining_ms(now_ms),
            feedback_remaining_ms,
            position: self.position,
            travel_time_ms: self.travel_time_ms,
            cycle_count: self.cycle_count,
            fault_id: self.fault.map_or(0, |fault| fault.fault_id(self.id)),
            command_error: self.command_error,
            actual_position_pct: self
                .sensor
                .map(|sensor| sensor.position_pct)
                .filter(|position| position.is_finite())
                .unwrap_or(0.0),
            speed_pct_per_s: self.sensor.map_or(0.0, |sensor| sensor.speed_pct_per_s),
            sensor_fault: self.sensor_fault.map_or(0, |fault| fault as u8),
            retry_attempt: self.retry_attempt,
            retry_total: self.retry_total,
            retry_warning: self.retry_warning,
        }
    }
}

// ---------------------------------------------------------------------------
// Free helper functions
// ---------------------------------------------------------------------------

/// Chooses how the solenoids are driven for a new command (SPEC.md section 4).
fn plan_drive(
    config: &ActuatorConfig,
    target: Target,
    settings: &CommandSettings,
    start_position: Position,
    now_ms: u32,
) -> Drive {
    // Single acting: solenoid ON while engaged, the spring disengages.
    if config.acting_type == ActingType::Single {
        return match target {
            Target::Engage => Drive::Held {
                solenoid: Solenoid::Engage,
            },
            Target::Disengage | Target::Mid => Drive::Off,
        };
    }

    // Double acting: mid moves away from the current end position.
    let solenoid = match target {
        Target::Engage => Solenoid::Engage,
        Target::Disengage => Solenoid::Disengage,
        Target::Mid if start_position == Position::Disengaged => Solenoid::Engage,
        Target::Mid => Solenoid::Disengage,
    };
    let pulse = |duration_ms| Drive::Pulse {
        solenoid,
        timer: Timer::start(now_ms, duration_ms),
    };

    match (target, settings.feedback_mode, settings.solenoid_mode) {
        (_, FeedbackMode::Bypass, _) => pulse(settings.solenoid_on_time_ms),
        (Target::Mid, _, _) => Drive::UntilFeedback {
            solenoid,
            target: Target::Mid,
        },
        (_, FeedbackMode::FeedbackAndTime, _) => pulse(settings.feedback_delay_ms),
        (_, FeedbackMode::FeedbackOnly, SolenoidMode::HoldUntilFeedback) => {
            Drive::UntilFeedback { solenoid, target }
        }
        (_, FeedbackMode::FeedbackOnly, SolenoidMode::Pulse) => pulse(settings.solenoid_on_time_ms),
    }
}

/// Feedback mismatch during travel (SPEC.md section 6.1).
///
/// A feedback other than the commanded one becomes TRUE. Not a mismatch:
/// - the start position (it was already TRUE when the command started);
/// - the mid switch while travelling between the end positions, because the
///   actuator passes through mid on the way.
fn has_unexpected_feedback(activity: &Activity, feedback: Feedback) -> bool {
    Target::ALL.into_iter().any(|other| {
        let passing_through_mid = other == Target::Mid && activity.target != Target::Mid;
        other != activity.target
            && feedback.is_active(other)
            && !activity.start_feedback.is_active(other)
            && !passing_through_mid
    })
}
