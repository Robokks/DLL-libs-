//! Basic types shared by the whole library: commands, positions,
//! feedback signals, fault types and configuration enums.

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Position an actuator can be commanded to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Disengaged end position (command 0).
    Disengage,
    /// Engaged end position (command 1).
    Engage,
    /// Mid position (command 2), 3-position actuators only.
    Mid,
}

impl Target {
    /// All targets, in settings-index order.
    pub const ALL: [Target; 3] = [Target::Disengage, Target::Engage, Target::Mid];

    /// Index into the per-command settings (0 = disengage, 1 = engage, 2 = mid).
    pub fn index(self) -> usize {
        match self {
            Target::Disengage => 0,
            Target::Engage => 1,
            Target::Mid => 2,
        }
    }

    /// Position reached when this command completes.
    pub fn position(self) -> Position {
        match self {
            Target::Disengage => Position::Disengaged,
            Target::Engage => Position::Engaged,
            Target::Mid => Position::Mid,
        }
    }

    /// Fault raised when the feedback for this command does not arrive in time.
    pub fn timeout_fault(self) -> FaultType {
        match self {
            Target::Disengage => FaultType::DisengageTimeout,
            Target::Engage => FaultType::EngageTimeout,
            Target::Mid => FaultType::MidTimeout,
        }
    }
}

/// Command received from LabVIEW (`Cmd[]` input).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// -1: no activity, outputs OFF, state forgotten.
    NoActivity,
    /// 0, 1 or 2: move to a position.
    Move(Target),
}

impl Command {
    /// Decodes the raw LabVIEW value. Returns `None` for invalid values.
    pub fn from_raw(raw: i8) -> Option<Command> {
        match raw {
            -1 => Some(Command::NoActivity),
            0 => Some(Command::Move(Target::Disengage)),
            1 => Some(Command::Move(Target::Engage)),
            2 => Some(Command::Move(Target::Mid)),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Position and feedback
// ---------------------------------------------------------------------------

/// Current position (`Position[]` output).
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    /// No valid feedback (between positions, or after start-up).
    Unknown = 0,
    /// At the disengaged position.
    Disengaged = 1,
    /// At the engaged position.
    Engaged = 2,
    /// At the mid position.
    Mid = 3,
    /// A command is running.
    Moving = 4,
}

impl Position {
    /// The target this position belongs to, if it is an end or mid position.
    pub fn as_target(self) -> Option<Target> {
        match self {
            Position::Disengaged => Some(Target::Disengage),
            Position::Engaged => Some(Target::Engage),
            Position::Mid => Some(Target::Mid),
            Position::Unknown | Position::Moving => None,
        }
    }
}

/// The three feedback (limit switch) signals of one actuator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Feedback {
    /// Disengaged feedback signal.
    pub disengaged: bool,
    /// Engaged feedback signal.
    pub engaged: bool,
    /// Mid feedback signal.
    pub mid: bool,
}

impl Feedback {
    /// Feedback with only the signal of `target` active.
    pub fn only(target: Target) -> Feedback {
        let mut feedback = Feedback::default();
        feedback.set(target, true);
        feedback
    }

    /// Feedback matching a known position (none for Unknown / Moving).
    pub fn from_position(position: Position) -> Feedback {
        position.as_target().map(Feedback::only).unwrap_or_default()
    }

    /// This feedback with the signal of `target` also active.
    pub fn with_active(mut self, target: Target) -> Feedback {
        self.set(target, true);
        self
    }

    /// Is the feedback signal for `target` active?
    pub fn is_active(self, target: Target) -> bool {
        match target {
            Target::Disengage => self.disengaged,
            Target::Engage => self.engaged,
            Target::Mid => self.mid,
        }
    }

    fn set(&mut self, target: Target, value: bool) {
        match target {
            Target::Disengage => self.disengaged = value,
            Target::Engage => self.engaged = value,
            Target::Mid => self.mid = value,
        }
    }

    /// Number of active feedback signals.
    pub fn active_count(self) -> usize {
        usize::from(self.disengaged) + usize::from(self.engaged) + usize::from(self.mid)
    }

    /// The position shown by the feedback, when exactly one signal is active.
    pub fn single_target(self) -> Option<Target> {
        if self.active_count() != 1 {
            return None;
        }
        Target::ALL
            .into_iter()
            .find(|&target| self.is_active(target))
    }

    /// Keeps only the signals that physically exist for this feedback count.
    pub fn masked(self, feedback_count: FeedbackCount) -> Feedback {
        match feedback_count {
            FeedbackCount::None => Feedback::default(),
            FeedbackCount::Two => Feedback { mid: false, ..self },
            FeedbackCount::Three => self,
        }
    }
}

// ---------------------------------------------------------------------------
// Faults
// ---------------------------------------------------------------------------

/// Fault type `n` used in `FaultID = ID x 8 + n` (SPEC.md section 9).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultType {
    /// Engaged feedback not received in time.
    EngageTimeout = 1,
    /// Disengaged feedback not received in time.
    DisengageTimeout = 2,
    /// Mid feedback not received in time.
    MidTimeout = 3,
    /// More than one feedback signal TRUE at the same time.
    MultipleFeedbacks = 4,
    /// Feedback of a different position than commanded.
    FeedbackMismatch = 5,
    /// Feedback of the reached position lost without a command.
    PositionLost = 6,
    /// Solenoid ON longer than Max Solenoid ON Time (coil protection).
    MaxSolenoidOnTime = 7,
    /// Interlock dropped (only with Interlock Latch).
    InterlockTrip = 8,
}

impl FaultType {
    /// Number of fault types (fault IDs reserved per actuator).
    pub const COUNT: u16 = 8;

    /// Bit of this fault type in the `fault_type_enable` mask (bit 0 = n 1).
    pub fn enable_bit(self) -> u8 {
        1 << (self as u8 - 1)
    }

    /// Unique fault ID across all actuators: `ID x 8 + n`.
    pub fn fault_id(self, actuator_id: u16) -> u16 {
        actuator_id * Self::COUNT + self as u16
    }
}

// ---------------------------------------------------------------------------
// Configuration enums
// ---------------------------------------------------------------------------

/// Hydraulic or pneumatic. Does not change the logic (SPEC.md section 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    /// Hydraulic actuator.
    Hydraulic,
    /// Pneumatic actuator.
    Pneumatic,
}

/// Single acting (spring return) or double acting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActingType {
    /// Single acting: one solenoid, spring return.
    Single,
    /// Double acting: two solenoids / up and down outputs.
    Double,
}

/// Number of feedback signals wired to the actuator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackCount {
    /// No feedback signals.
    None,
    /// Disengaged and engaged signals.
    Two,
    /// Disengaged, engaged and mid signals.
    Three,
}

/// How an activity is completed (SPEC.md section 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackMode {
    /// Completed when Solenoid On-Time has elapsed. Feedback not checked.
    Bypass,
    /// Completed as soon as the feedback arrives.
    FeedbackOnly,
    /// Solenoid ON for the full Feedback Delay Time; feedback checked at the end.
    FeedbackAndTime,
}

/// Is the feedback signal present all the time at the position (SPEC.md 16)?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackType {
    /// Feedback stays ON while at the position.
    Continuous,
    /// Short pulse (proximity sensor passed): stop on the edge, latch the position.
    Momentary,
}

/// Double acting solenoid drive (SPEC.md section 14.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolenoidMode {
    /// ON for Solenoid On-Time.
    Pulse,
    /// ON until the commanded feedback arrives.
    HoldUntilFeedback,
}
