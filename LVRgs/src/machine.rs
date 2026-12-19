//! The RGS state machine, run once per LabVIEW cycle (SPEC.md sections 4–5, 11).
//!
//! `Machine::execute` takes the input cluster and fills the output cluster. It does
//! not allocate. Timers use the LabVIEW ms tick and are roll-over safe.

use crate::config::{Config, HomeMode, Phase, Point, RANGE_DEFAULT, ROW_NEUTRAL_DEFAULT};
use crate::diag::{self, Event, Trace};
use crate::error::Fault;
use crate::planner::{axis_velocity, plan, Path, Step};

/// Gear ID output while the position is unknown.
pub const UNKNOWN_GEAR: f64 = -99.0;

/// Inputs every cycle: 21 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RgsInputs {
    /// 0 = Auto, 1 = Manual.
    pub mode: f64,
    /// Auto: target gear ID (1..12, -1 R1, -2 R2, 0 neutral).
    pub target_gear: f64,
    /// Target range: 0 low, 1 high, 2 default (gear 0 + 2 = default neutral N-D;
    /// a gear with 2 takes its range from the table).
    pub target_range: f64,
    /// Manual: set position X, Y, Z, mm.
    pub set_position: [f64; 3],
    /// Rising edge starts a shift (Auto) or a move (Manual).
    pub start: f64,
    /// 1 = stop (abort motion, velocity 0).
    pub stop: f64,
    /// Rising edge clears a latched fault.
    pub fault_reset: f64,
    /// Rising edge starts homing.
    pub home: f64,
    /// Rising edge: operator confirms the lever is in neutral.
    pub operator_ack: f64,
    /// Range before power down: 0 low, 1 high.
    pub last_range: f64,
    /// Actual position X, Y, Z, mm.
    pub actual: [f64; 3],
    /// In-position tolerance X, Y, Z, mm.
    pub tolerance: [f64; 3],
    /// Actual torque X, Y, Z (% or Nm, same unit as the limits).
    pub torque: [f64; 3],
}

/// Outputs every cycle: 28 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RgsOutputs {
    /// Table row (1..16, 17 = default neutral N-D) of the position being approached,
    /// 0 = intermediate point.
    pub position_index: f64,
    /// Current step (1..), 0 = idle.
    pub step: f64,
    /// Steps of the current motion.
    pub step_count: f64,
    /// Commanded position X, Y, Z, mm.
    pub position: [f64; 3],
    /// Velocity X, Y, Z, mm/s.
    pub velocity: [f64; 3],
    /// Torque limit X, Y, Z for the drives.
    pub torque_limit: [f64; 3],
    /// Current gear ID (-99 = unknown).
    pub current_gear: f64,
    /// Current range: 0 low, 1 high, 2 = at the default neutral N-D (-1 = unknown).
    pub current_range: f64,
    /// Motion active.
    pub busy: f64,
    /// Actual position within tolerance of the commanded position.
    pub in_position: f64,
    /// Last shift / move finished.
    pub done: f64,
    /// Homing steps 1–2 finished, waiting for the operator.
    pub home_done: f64,
    /// Homing complete.
    pub homed: f64,
    /// State: 0 not homed, 1 homing, 2 waiting operator, 3 engaging Z, 4 ready, 5 moving, 6 fault.
    pub state: f64,
    /// Fault code (section 8).
    pub fault_code: f64,
    /// Retries of the current shift.
    pub retry_count: f64,
    /// Retries since configuration.
    pub total_retries: f64,
    /// Phase: 0 none, 1 disengage, 2 select, 3 engage, 4 homing, 5 manual.
    pub phase: f64,
    /// Diagnostics: location ID (section 11.1).
    pub location: f64,
    /// Diagnostics: interlock ID (section 11.2).
    pub interlock: f64,
    /// Diagnostics: time in the current location, ms.
    pub location_time_ms: f64,
    /// Diagnostics: last event ID.
    pub last_event: f64,
}

/// Block state (output `state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Position unknown.
    NotHomed = 0,
    /// Homing steps 1–2.
    Homing = 1,
    /// Homing step 3.
    WaitOperator = 2,
    /// Homing steps 4–5.
    EngagingZ = 3,
    /// Idle, position known.
    Ready = 4,
    /// Shift or manual move running.
    Moving = 5,
    /// Fault latched.
    Fault = 6,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Shift { from: usize, to: usize },
    HomeToHome,
    HomeEngage,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Retry {
    Off,
    /// Moving back to the start point of the phase starting at `phase_start`.
    Returning {
        point: Point,
        phase_start: usize,
        last: bool,
    },
    /// Waiting for the retry delay before repeating the phase.
    Waiting {
        point: Point,
        phase_start: usize,
        since: u32,
    },
}

#[derive(Clone, Copy, Debug)]
struct Motion {
    kind: Kind,
    path: Path,
    path_start: Point,
    index: usize,
    started: u32,
    /// Expected time of the current step, ms (distance ÷ velocity).
    expected_ms: u32,
    velocity: [f64; 3],
    factor: f64,
    retry: Retry,
    torque_since: Option<u32>,
}

impl Motion {
    fn new(kind: Kind, path: Path, start: Point, now: u32) -> Motion {
        Motion {
            kind,
            path,
            path_start: start,
            index: 0,
            started: now,
            expected_ms: 0,
            velocity: [0.0; 3],
            factor: 1.0,
            retry: Retry::Off,
            torque_since: None,
        }
    }

    fn step(&self) -> &Step {
        &self.path.steps()[self.index]
    }

    fn target(&self) -> Point {
        match self.retry {
            Retry::Returning { point, .. } | Retry::Waiting { point, .. } => point,
            Retry::Off => self.step().target,
        }
    }

    fn phase(&self) -> Phase {
        self.step().phase.unwrap_or(Phase::Homing)
    }

    /// Steps left including the current one (1 = last step).
    fn remaining_steps(&self) -> u32 {
        (self.path.steps().len() - self.index) as u32
    }

    /// Start point of the step at `index` (end of the previous step or the path start).
    fn point_before(&self, index: usize) -> Point {
        index
            .checked_sub(1)
            .map_or(self.path_start, |i| self.path.steps()[i].target)
    }
}

/// Edge detector for a DBL bit.
#[derive(Clone, Copy, Debug, Default)]
struct Edge(bool);

impl Edge {
    fn rising(&mut self, value: f64) -> bool {
        let now = value >= 0.5;
        let rising = now && !self.0;
        self.0 = now;
        rising
    }
}

/// The gear shifter block.
#[derive(Clone, Debug)]
pub struct Machine {
    config: Config,
    state: State,
    homed: bool,
    current: Option<usize>,
    last_range_high: bool,
    manual: bool,
    manual_moved: bool,
    motion: Option<Motion>,
    hold: Option<Point>,
    /// Row whose lane the lever is in after a faulted shift (gear unknown).
    recover: Option<usize>,
    fault: Fault,
    done: bool,
    retries: u32,
    total_retries: u32,
    start_edge: Edge,
    home_edge: Edge,
    ack_edge: Edge,
    reset_edge: Edge,
    location: u32,
    location_since: u32,
    last_event: u32,
    trace: Trace,
}

impl Machine {
    /// New machine: not homed.
    pub fn new(config: Config) -> Machine {
        Machine {
            config,
            state: State::NotHomed,
            homed: false,
            current: None,
            last_range_high: false,
            manual: false,
            manual_moved: false,
            motion: None,
            hold: None,
            recover: None,
            fault: Fault::None,
            done: false,
            retries: 0,
            total_retries: 0,
            start_edge: Edge::default(),
            home_edge: Edge::default(),
            ack_edge: Edge::default(),
            reset_edge: Edge::default(),
            location: diag::LOC_NOT_HOMED,
            location_since: 0,
            last_event: 0,
            trace: Trace::default(),
        }
    }

    /// Replaces the configuration. Motion stops; the position must be homed again.
    pub fn reconfigure(&mut self, config: Config, now: u32) {
        let trace = self.trace;
        *self = Machine::new(config);
        self.trace = trace;
        self.event(now, Event::Configured, 0.0);
    }

    /// Planned path of the running motion: start point and steps (empty when idle).
    pub fn path(&self) -> (Point, &[Step]) {
        match &self.motion {
            Some(m) => (m.path_start, m.path.steps()),
            None => (Point::default(), &[]),
        }
    }

    /// The trace (section 11.3).
    pub fn trace(&self) -> &Trace {
        &self.trace
    }

    fn event(&mut self, now: u32, event: Event, value: f64) {
        self.last_event = event as u32;
        self.trace.add(now, self.location, event, value);
    }

    fn set_fault(&mut self, now: u32, fault: Fault, actual: Point) {
        if let Some(m) = &self.motion {
            if let Kind::Shift { from, to } = m.kind {
                self.recover = Some(self.lane_of(m, from, to));
            }
        }
        self.fault = fault;
        self.state = State::Fault;
        self.motion = None;
        self.hold = Some(actual);
        self.event(now, Event::Fault, fault as i32 as f64);
    }

    /// Row whose lane holds the lever during a shift step: the start gear while
    /// disengaging, the neutral line while selecting, the target gear while engaging.
    fn lane_of(&self, m: &Motion, from: usize, to: usize) -> usize {
        let index = match m.retry {
            Retry::Off => m.index,
            Retry::Returning { phase_start, .. } | Retry::Waiting { phase_start, .. } => phase_start,
        };
        match m.path.steps()[index].phase {
            Some(Phase::Disengage) => from,
            Some(Phase::Engage) => to,
            _ => {
                // Neutral of the last neutral passed, else of the start range
                // (N-D itself when starting from N-D: it has no range).
                let passed = m.path.steps()[..index]
                    .iter()
                    .rev()
                    .find_map(|s| s.row.filter(|&r| is_neutral_row(r)));
                if passed.is_none() && from == ROW_NEUTRAL_DEFAULT {
                    return ROW_NEUTRAL_DEFAULT;
                }
                let high = passed.map_or(self.config.rows[from].high, |r| self.config.rows[r].high);
                Config::neutral_row(high)
            }
        }
    }

    /// Idle in Auto with a known position: the lever must stay where it was left.
    fn check_drift(&mut self, now: u32, actual: Point, tolerance: [f64; 3]) {
        if self.manual || !self.homed || self.motion.is_some() {
            return;
        }
        let Some(hold) = self.hold else {
            return;
        };
        let (a, h) = (actual.to_array(), hold.to_array());
        if let Some(axis) = (0..3).find(|&i| (a[i] - h[i]).abs() > tolerance[i]) {
            self.homed = false;
            self.current = None;
            self.recover = None;
            self.hold = Some(actual);
            if self.state == State::Ready {
                self.state = State::NotHomed;
            }
            self.event(now, Event::PositionLost, axis as f64 + 1.0);
        }
    }

    /// One cycle.
    pub fn execute(&mut self, now: u32, input: &RgsInputs) -> RgsOutputs {
        let actual = Point::from_array(input.actual);
        let tolerance = input.tolerance.map(f64::abs);
        let start = self.start_edge.rising(input.start);
        let home = self.home_edge.rising(input.home);
        let ack = self.ack_edge.rising(input.operator_ack);
        let reset = self.reset_edge.rising(input.fault_reset);
        let mut interlock = 0;

        self.mode_change(now, input.mode >= 0.5, actual, tolerance, &mut interlock);
        self.check_drift(now, actual, tolerance);

        if input.stop >= 0.5 {
            if self.motion.is_some() {
                self.abort(now, actual, tolerance);
            }
            interlock = diag::IL_STOP;
        } else if self.state == State::Fault {
            if reset {
                self.fault_reset(now, actual, tolerance);
            } else {
                interlock = diag::IL_FAULT;
            }
        } else if self.motion.is_none() {
            self.idle(now, input, actual, start, home, ack, &mut interlock);
        } else if start {
            interlock = diag::IL_START_BUSY;
        }

        if self.motion.is_some() {
            self.run_motion(now, input, actual, tolerance, &mut interlock);
        }
        // States entered during this cycle show their interlock at once.
        if interlock == 0 && self.motion.is_none() {
            interlock = match self.state {
                State::WaitOperator => diag::IL_OPERATOR_ACK,
                State::NotHomed if !self.manual => diag::IL_NOT_HOMED,
                _ => 0,
            };
        }
        if self.state == State::Fault && interlock != diag::IL_STOP {
            interlock = diag::IL_FAULT;
        }
        self.outputs(now, input, actual, tolerance, interlock)
    }

    fn mode_change(
        &mut self,
        now: u32,
        manual: bool,
        actual: Point,
        tolerance: [f64; 3],
        interlock: &mut u32,
    ) {
        if manual == self.manual {
            return;
        }
        if self.motion.is_some() {
            *interlock = diag::IL_MODE_BUSY;
            return;
        }
        self.manual = manual;
        self.event(now, Event::ModeChanged, f64::from(u8::from(manual)));
        if !manual && self.manual_moved {
            self.manual_moved = false;
            let matched = self.config.match_row(actual, tolerance);
            match matched.filter(|_| self.config.manual_to_auto_match && self.homed) {
                Some(row) => {
                    self.current = Some(row);
                    self.event(now, Event::MatchedAfterManual, Config::gear_id(row));
                }
                None => {
                    self.homed = false;
                    self.current = None;
                    if self.state == State::Ready {
                        self.state = State::NotHomed;
                    }
                    self.event(now, Event::HomingRequiredAfterManual, 0.0);
                }
            }
        }
    }

    fn abort(&mut self, now: u32, actual: Point, tolerance: [f64; 3]) {
        let kind = self.motion.map(|m| m.kind);
        self.motion = None;
        self.hold = Some(actual);
        self.event(now, Event::Stopped, 0.0);
        match kind {
            Some(Kind::HomeToHome | Kind::HomeEngage) => {
                self.homed = false;
                self.state = State::NotHomed;
            }
            Some(Kind::Shift { .. }) => {
                self.current = self
                    .config
                    .match_row(actual, tolerance)
                    .filter(|_| self.homed);
                if self.current.is_none() {
                    self.homed = false;
                }
                self.state = if self.homed {
                    State::Ready
                } else {
                    State::NotHomed
                };
            }
            _ => {
                self.state = if self.homed {
                    State::Ready
                } else {
                    State::NotHomed
                }
            }
        }
    }

    fn fault_reset(&mut self, now: u32, actual: Point, tolerance: [f64; 3]) {
        self.fault = Fault::None;
        self.event(now, Event::FaultReset, 0.0);
        if self.manual {
            self.recover = None;
            self.state = if self.homed { State::Ready } else { State::NotHomed };
            return;
        }
        // A lever moved since the fault was caught by check_drift (homed = false).
        let matched = self.config.match_row(actual, tolerance).filter(|_| self.homed);
        if let Some(row) = matched.filter(|_| !self.manual_moved) {
            self.current = Some(row);
            self.recover = None;
            self.state = State::Ready;
        } else if let Some(row) = self.recover.filter(|_| self.homed && !self.manual_moved) {
            // Still on the planned path: gear unknown, next shift goes via neutral.
            self.current = None;
            self.state = State::Ready;
            self.event(now, Event::RecoverViaNeutral, Config::gear_id(row));
        } else {
            self.homed = false;
            self.current = None;
            self.recover = None;
            self.state = State::NotHomed;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn idle(
        &mut self,
        now: u32,
        input: &RgsInputs,
        actual: Point,
        start: bool,
        home: bool,
        ack: bool,
        interlock: &mut u32,
    ) {
        if self.state == State::WaitOperator {
            if ack {
                self.event(now, Event::OperatorAck, 0.0);
                self.start_home_engage(now, actual);
            } else {
                *interlock = diag::IL_OPERATOR_ACK;
            }
            return;
        }
        if home {
            self.start_homing(now, input, actual);
        } else if start {
            self.done = false;
            if self.manual {
                self.start_manual(now, input, actual);
            } else {
                self.start_shift(now, input, actual);
            }
        } else if !self.homed && !self.manual {
            *interlock = diag::IL_NOT_HOMED;
        }
    }

    fn start_homing(&mut self, now: u32, input: &RgsInputs, actual: Point) {
        self.last_range_high = input.last_range >= 0.5;
        self.homed = false;
        self.current = None;
        self.recover = None;
        let (x, y) = match self.config.home_mode {
            HomeMode::HomeXy => self.config.home_xy,
            HomeMode::LastRangeNeutral | HomeMode::DefaultNeutral => {
                let neutral = self.config.rows[self.home_row()].point;
                (neutral.x, neutral.y)
            }
        };
        let mut path = Path::default();
        let speed = self.config.homing_speed;
        for target in [Point { z: 0.0, ..actual }, Point { x, y, z: 0.0 }] {
            path.push(actual, step(target, Phase::Homing, speed));
        }
        self.begin(now, Kind::HomeToHome, path, actual, State::Homing);
        self.event(now, Event::HomingStarted, 0.0);
    }

    /// Position homing engages at: N-D in home mode 2, else the neutral of the last range.
    fn home_row(&self) -> usize {
        if self.config.home_mode == HomeMode::DefaultNeutral {
            ROW_NEUTRAL_DEFAULT
        } else {
            Config::neutral_row(self.last_range_high)
        }
    }

    fn start_home_engage(&mut self, now: u32, actual: Point) {
        let neutral = self.config.rows[self.home_row()].point;
        let mut path = Path::default();
        let speed = self.config.homing_speed;
        for target in [Point { z: 0.0, ..neutral }, neutral] {
            path.push(actual, step(target, Phase::Homing, speed));
        }
        self.begin(now, Kind::HomeEngage, path, actual, State::EngagingZ);
    }

    fn start_manual(&mut self, now: u32, input: &RgsInputs, actual: Point) {
        let target = Point::from_array(input.set_position);
        if !self.config.inside_limits(target) {
            self.set_fault(now, Fault::OutsideLimits, actual);
            return;
        }
        let mut path = Path::default();
        path.push(
            actual,
            step(target, Phase::Manual, self.config.manual_speed),
        );
        self.manual_moved = true;
        self.event(now, Event::ManualStarted, 0.0);
        self.begin(now, Kind::Manual, path, actual, State::Moving);
    }

    fn start_shift(&mut self, now: u32, input: &RgsInputs, actual: Point) {
        // Range exactly 2 = default: gear 0 → N-D, a gear → its range from the table.
        // Every other value keeps its old meaning (≥ 0.5 = high).
        let default_range = input.target_range == RANGE_DEFAULT;
        let high = input.target_range >= 0.5 && !default_range;
        let checked = match Config::row_of(input.target_gear, high) {
            _ if !self.homed => Err(Fault::HomingRequired),
            None => Err(Fault::InvalidGear),
            Some(row) if default_range && is_neutral_row(row) => {
                if self.config.rows[ROW_NEUTRAL_DEFAULT].enabled {
                    Ok(ROW_NEUTRAL_DEFAULT)
                } else {
                    Err(Fault::GearDisabled)
                }
            }
            Some(row) if !self.config.rows[row].enabled => Err(Fault::GearDisabled),
            Some(row) if !default_range && self.config.rows[row].high != high => {
                Err(Fault::RangeMismatch)
            }
            Some(row) => Ok(row),
        };
        let (to, from) = match (checked, self.current.or(self.recover)) {
            (Ok(to), Some(from)) => (to, from),
            (Err(fault), _) => {
                self.event(now, Event::StartRejected, fault as i32 as f64);
                self.set_fault(now, fault, actual);
                return;
            }
            (Ok(_), None) => {
                self.set_fault(now, Fault::HomingRequired, actual);
                return;
            }
        };
        self.retries = 0;
        if to == from && self.current.is_some() {
            self.done = true;
            self.event(now, Event::AlreadyThere, Config::gear_id(to));
            return;
        }
        let path = plan(&self.config, from, actual, to);
        self.event(now, Event::ShiftStarted, input.target_gear);
        if path.steps().is_empty() {
            self.current = Some(to);
            self.done = true;
            return;
        }
        self.recover = None;
        self.begin(now, Kind::Shift { from, to }, path, actual, State::Moving);
    }

    fn begin(&mut self, now: u32, kind: Kind, path: Path, start: Point, state: State) {
        let mut motion = Motion::new(kind, path, start, now);
        if motion.path.steps().is_empty() {
            // Already there: finish at once.
            self.state = state;
            self.motion = Some(motion);
            self.complete(now, start);
            return;
        }
        motion.velocity = self.velocity(&motion, start);
        motion.expected_ms = move_time_ms(start, motion.target(), motion.velocity);
        self.motion = Some(motion);
        self.state = state;
        self.hold = None;
    }

    fn velocity(&self, motion: &Motion, from: Point) -> [f64; 3] {
        axis_velocity(
            from,
            motion.target(),
            motion.step().speed * motion.factor,
            self.config.max_speed,
        )
    }

    fn run_motion(
        &mut self,
        now: u32,
        input: &RgsInputs,
        actual: Point,
        tolerance: [f64; 3],
        interlock: &mut u32,
    ) {
        let Some(mut motion) = self.motion else {
            return;
        };

        if let Retry::Waiting {
            point,
            phase_start,
            since,
        } = motion.retry
        {
            *interlock = diag::IL_RETRY_DELAY;
            motion.velocity = [0.0; 3];
            if now.wrapping_sub(since) >= self.config.retry_delay_ms {
                motion.retry = Retry::Off;
                motion.index = phase_start;
                motion.factor = self.config.retry_factor;
                motion.started = now;
                motion.torque_since = None;
                motion.velocity = self.velocity(&motion, point);
                motion.expected_ms = move_time_ms(point, motion.target(), motion.velocity);
                self.motion = Some(motion);
                self.event(now, Event::RetryResumed, self.retries as f64);
            } else {
                self.motion = Some(motion);
            }
            return;
        }

        let target = motion.target();
        let limits = self.config.torque_limit[motion.phase() as usize];
        let over = (0..3).find(|&a| limits[a] > 0.0 && input.torque[a].abs() > limits[a]);
        let blocked = match over {
            Some(axis) => {
                *interlock = diag::IL_TORQUE + axis as u32;
                let since = *motion.torque_since.get_or_insert(now);
                now.wrapping_sub(since) >= self.config.torque_filter_ms
            }
            None => {
                motion.torque_since = None;
                false
            }
        };
        let in_position =
            (0..3).all(|a| (actual.to_array()[a] - target.to_array()[a]).abs() <= tolerance[a]);

        if in_position && !blocked {
            self.motion = Some(motion);
            self.step_reached(now);
            return;
        }
        // Allowed time = expected move time + step timeout as margin (SPEC 5.5).
        let allowed = motion
            .expected_ms
            .saturating_add(self.config.step_timeout_ms);
        let timed_out = now.wrapping_sub(motion.started) > allowed;
        if blocked || timed_out {
            self.motion = Some(motion);
            if blocked {
                self.event(
                    now,
                    Event::TorqueBlocked,
                    over.map_or(0.0, |a| a as f64 + 1.0),
                );
            } else {
                self.event(now, Event::StepTimeout, motion.index as f64 + 1.0);
            }
            self.step_failed(now, actual, blocked);
            return;
        }
        if *interlock == 0 {
            let axis = (0..3)
                .find(|&a| (actual.to_array()[a] - target.to_array()[a]).abs() > tolerance[a])
                .unwrap_or(0);
            *interlock = diag::IL_NOT_IN_POSITION + axis as u32;
        }
        self.motion = Some(motion);
    }

    fn step_reached(&mut self, now: u32) {
        let Some(mut motion) = self.motion else {
            return;
        };
        self.event(now, Event::StepReached, motion.index as f64 + 1.0);
        match motion.retry {
            Retry::Returning {
                point,
                phase_start,
                last,
            } => {
                if last {
                    let fault = phase_fault(motion.path.steps()[phase_start].phase);
                    self.event(now, Event::PhaseFailed, fault as i32 as f64);
                    self.set_fault(now, fault, point);
                    return;
                }
                motion.retry = Retry::Waiting {
                    point,
                    phase_start,
                    since: now,
                };
                motion.velocity = [0.0; 3];
                self.motion = Some(motion);
                return;
            }
            Retry::Waiting { .. } => return,
            Retry::Off => {}
        }
        let reached = motion.target();
        motion.index += 1;
        if motion.index >= motion.path.steps().len() {
            motion.index -= 1;
            self.motion = Some(motion);
            self.complete(now, reached);
            return;
        }
        motion.started = now;
        motion.torque_since = None;
        motion.velocity = self.velocity(&motion, reached);
        motion.expected_ms = move_time_ms(reached, motion.target(), motion.velocity);
        self.motion = Some(motion);
    }

    fn step_failed(&mut self, now: u32, actual: Point, blocked: bool) {
        let Some(mut motion) = self.motion else {
            return;
        };
        match motion.kind {
            Kind::Shift { .. } => {}
            Kind::HomeToHome | Kind::HomeEngage => {
                self.homed = false;
                let fault = if blocked {
                    Fault::TorqueBlocked
                } else {
                    Fault::StepTimeout
                };
                self.set_fault(now, fault, actual);
                return;
            }
            Kind::Manual => {
                let fault = if blocked {
                    Fault::TorqueBlocked
                } else {
                    Fault::StepTimeout
                };
                self.set_fault(now, fault, actual);
                return;
            }
        }
        // Auto shift: retry the phase, or return to its start point and fault.
        let (phase_start, returning) = match motion.retry {
            Retry::Off => (motion.path.phase_start(motion.index), false),
            Retry::Returning { phase_start, .. } => (phase_start, true),
            Retry::Waiting { .. } => return,
        };
        if returning {
            // The way back is blocked too: fault where it stands.
            let fault = phase_fault(motion.path.steps()[phase_start].phase);
            self.event(now, Event::PhaseFailed, fault as i32 as f64);
            self.set_fault(now, fault, actual);
            return;
        }
        let point = motion.point_before(phase_start);
        let last = self.retries >= self.config.retry_count;
        if !last {
            self.retries += 1;
            self.total_retries += 1;
            self.event(now, Event::RetryStarted, self.retries as f64);
        }
        motion.retry = Retry::Returning {
            point,
            phase_start,
            last,
        };
        motion.started = now;
        motion.torque_since = None;
        let speed = motion.path.steps()[phase_start].speed * self.config.retry_factor;
        motion.velocity = axis_velocity(actual, point, speed, self.config.max_speed);
        motion.expected_ms = move_time_ms(actual, point, motion.velocity);
        self.motion = Some(motion);
    }

    fn complete(&mut self, now: u32, reached: Point) {
        let Some(motion) = self.motion.take() else {
            return;
        };
        self.hold = Some(reached);
        match motion.kind {
            Kind::HomeToHome => {
                self.state = State::WaitOperator;
                self.event(now, Event::HomingAtHome, 0.0);
            }
            Kind::HomeEngage => {
                self.homed = true;
                self.manual_moved = false;
                self.current = Some(self.home_row());
                self.state = State::Ready;
                self.event(now, Event::Homed, 0.0);
            }
            Kind::Manual => {
                self.done = true;
                self.state = if self.homed {
                    State::Ready
                } else {
                    State::NotHomed
                };
                self.event(now, Event::ManualDone, 0.0);
            }
            Kind::Shift { to, .. } => {
                self.current = Some(to);
                self.done = true;
                self.state = State::Ready;
                self.event(now, Event::ShiftDone, Config::gear_id(to));
            }
        }
    }

    fn location_of(&self, stop: bool) -> u32 {
        if stop && self.motion.is_none() {
            return diag::LOC_STOPPED;
        }
        match (&self.motion, self.state) {
            (Some(m), _) => match (m.retry, m.kind) {
                (Retry::Returning { .. }, _) => diag::LOC_RETRY_RETURN,
                (Retry::Waiting { .. }, _) => diag::LOC_RETRY_WAIT,
                // Each homing move has 2 steps; a step already done at the start (e.g. Z
                // already 0) is left out of the path, so count from the end.
                (Retry::Off, Kind::HomeToHome) => diag::LOC_HOMING + 3 - m.remaining_steps(),
                (Retry::Off, Kind::HomeEngage) => {
                    // Home mode 2 engages at N-D: own IDs 1114 / 1115.
                    let default = self.config.home_mode == HomeMode::DefaultNeutral;
                    diag::LOC_HOMING + 6 - m.remaining_steps() + if default { 10 } else { 0 }
                }
                (Retry::Off, Kind::Manual) => diag::LOC_MANUAL,
                (Retry::Off, Kind::Shift { .. }) => {
                    let phase = m.phase() as u32 + 1;
                    let in_phase = m.index - m.path.phase_start(m.index) + 1;
                    diag::LOC_SHIFT + phase * 100 + in_phase as u32
                }
            },
            (None, State::WaitOperator) => diag::LOC_HOMING + 3,
            (None, State::Fault) => diag::LOC_FAULT,
            (None, _) if self.manual => diag::LOC_READY_MANUAL,
            (None, _) if self.homed => diag::LOC_READY_AUTO,
            _ => diag::LOC_NOT_HOMED,
        }
    }

    fn outputs(
        &mut self,
        now: u32,
        input: &RgsInputs,
        actual: Point,
        tolerance: [f64; 3],
        interlock: u32,
    ) -> RgsOutputs {
        let location = self.location_of(input.stop >= 0.5);
        if location != self.location {
            self.location = location;
            self.location_since = now;
        }
        let position = match &self.motion {
            Some(m) => m.target(),
            None => *self.hold.get_or_insert(actual),
        };
        let (velocity, phase, row, step, steps) = match &self.motion {
            Some(m) => {
                let row = match m.retry {
                    Retry::Off => m.step().row.map_or(0.0, |r| r as f64 + 1.0),
                    _ => 0.0,
                };
                (
                    m.velocity,
                    Some(m.phase()),
                    row,
                    m.index as f64 + 1.0,
                    m.path.steps().len() as f64,
                )
            }
            None => ([0.0; 3], None, 0.0, 0.0, 0.0),
        };
        let limit_phase = phase.unwrap_or(Phase::Engage);
        let in_position =
            (0..3).all(|a| (actual.to_array()[a] - position.to_array()[a]).abs() <= tolerance[a]);
        let flag = |b: bool| f64::from(u8::from(b));
        let (gear, range) = match self.current.filter(|_| self.homed) {
            Some(ROW_NEUTRAL_DEFAULT) => (0.0, RANGE_DEFAULT),
            Some(r) => (Config::gear_id(r), flag(self.config.rows[r].high)),
            None => (UNKNOWN_GEAR, -1.0),
        };
        RgsOutputs {
            position_index: row,
            step,
            step_count: steps,
            position: position.to_array(),
            velocity,
            torque_limit: self.config.torque_limit[limit_phase as usize],
            current_gear: gear,
            current_range: range,
            busy: flag(self.motion.is_some()),
            in_position: flag(in_position),
            done: flag(self.done),
            home_done: flag(self.state == State::WaitOperator),
            homed: flag(self.homed),
            state: self.state as i32 as f64,
            fault_code: self.fault as i32 as f64,
            retry_count: self.retries as f64,
            total_retries: self.total_retries as f64,
            phase: phase.map_or(0.0, |p| p as i32 as f64 + 1.0),
            location: location as f64,
            interlock: interlock as f64,
            location_time_ms: now.wrapping_sub(self.location_since) as f64,
            last_event: self.last_event as f64,
        }
    }
}

/// Time to move from `from` to `to` at `velocity` per axis, ms.
fn move_time_ms(from: Point, to: Point, velocity: [f64; 3]) -> u32 {
    let seconds = (0..3)
        .filter(|&axis| velocity[axis] > 0.0)
        .map(|axis| (to.to_array()[axis] - from.to_array()[axis]).abs() / velocity[axis])
        .fold(0.0, f64::max);
    (seconds * 1000.0).min(u32::MAX as f64) as u32
}

fn step(target: Point, phase: Phase, speed: f64) -> Step {
    Step {
        target,
        phase: Some(phase),
        row: None,
        speed,
    }
}

fn phase_fault(phase: Option<Phase>) -> Fault {
    match phase {
        Some(Phase::Disengage) => Fault::DisengageFailed,
        Some(Phase::Select) => Fault::SelectFailed,
        _ => Fault::EngageFailed,
    }
}

/// True for the N-L and N-H rows.
fn is_neutral_row(row: usize) -> bool {
    row == Config::neutral_row(false) || row == Config::neutral_row(true)
}
