//! Diagnostics: where each actuator is in its cycle logic (location ID), what
//! blocks it (interlock ID), and an event trace of all actuators (SPEC.md section 18).
//!
//! Derived from the actuator state every cycle; `LVA_Execute` is unchanged.

/// Branch of the cycle logic taken by an actuator in the last cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Not configured.
    #[default]
    NotConfigured,
    /// System health FALSE: all outputs OFF.
    Unhealthy,
    /// Fault latched: commands ignored.
    Faulted,
    /// Interlock FALSE: solenoids forced OFF.
    InterlockOff,
    /// Start-up / after reset or interlock: waiting for a command change.
    WaitCommandChange,
    /// Normal processing.
    Running,
}

/// Probe values of one actuator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    /// Location ID (section 18.1).
    pub location: u32,
    /// Interlock ID (section 18.2), 0 = none.
    pub interlock: u32,
    /// Time of the last location change, ms.
    pub since_ms: u32,
    /// Interlock number that stops the actuator (input, or latched with its fault), 0 = none.
    pub source: u16,
}

/// Location: not configured.
pub const LOC_NOT_CONFIGURED: u32 = 1;
/// Location: idle, no command yet.
pub const LOC_IDLE: u32 = 10;
/// Location: system not healthy, outputs OFF.
pub const LOC_UNHEALTHY: u32 = 20;
/// Location: fault latched.
pub const LOC_FAULT: u32 = 30;
/// Location: interlock active, solenoids OFF.
pub const LOC_INTERLOCK: u32 = 40;
/// Location: waiting for a command change.
pub const LOC_WAIT_CHANGE: u32 = 50;
/// Location: activity base; + target × 100 (1 disengage, 2 engage, 3 mid) + sub-step.
pub const LOC_ACTIVITY: u32 = 1000;
/// Sub-step: solenoid pulse running.
pub const SUB_PULSE: u32 = 1;
/// Sub-step: solenoid ON until feedback.
pub const SUB_UNTIL_FEEDBACK: u32 = 2;
/// Sub-step: solenoid held (single acting).
pub const SUB_HELD: u32 = 3;
/// Sub-step: solenoid OFF, waiting for feedback.
pub const SUB_WAIT_FEEDBACK: u32 = 4;
/// Sub-step: retry pause.
pub const SUB_RETRY_PAUSE: u32 = 5;
/// Sub-step: mid search, going down.
pub const SUB_MID_SEARCH: u32 = 6;
/// Location: task over, monitoring the position.
pub const LOC_HOLDING: u32 = 2001;
/// Location: position lost, timer running.
pub const LOC_POSITION_LOST: u32 = 2002;

/// Interlock: an interlock is active (number in `source`).
pub const IL_INTERLOCK: u32 = 1;
/// Interlock: permissive missing at the last command change.
pub const IL_PERMISSIVE: u32 = 2;
/// Interlock: system not healthy.
pub const IL_UNHEALTHY: u32 = 3;
/// Interlock: fault latched, waiting for fault reset.
pub const IL_FAULT: u32 = 4;
/// Interlock: waiting for a command change.
pub const IL_WAIT_CHANGE: u32 = 5;
/// Interlock: waiting for the target feedback.
pub const IL_WAIT_FEEDBACK: u32 = 6;
/// Interlock: retry pause.
pub const IL_RETRY_PAUSE: u32 = 7;
/// Interlock: last command invalid.
pub const IL_INVALID_COMMAND: u32 = 8;
/// Interlock: last command not supported by this actuator type.
pub const IL_NOT_SUPPORTED: u32 = 9;
/// Interlock: position unknown for the last command.
pub const IL_POSITION_UNKNOWN: u32 = 10;

/// Events in the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Command input changed (value = new command).
    CommandChanged = 1,
    /// Location changed (value = new location ID).
    LocationChanged = 2,
    /// Task over (value = position code).
    TaskOver = 3,
    /// Fault raised (value = fault ID).
    FaultRaised = 4,
    /// Fault cleared.
    FaultCleared = 5,
    /// Retry started (value = attempt).
    RetryStarted = 6,
    /// Command rejected (value = error code).
    CommandError = 7,
    /// Interlock ID changed (value = new interlock ID).
    InterlockChanged = 8,
    /// Interlock source changed (value = interlock number, 0 = cleared).
    InterlockSource = 9,
}

/// Entries kept in the trace (shared by all actuators).
pub const TRACE_SIZE: usize = 1024;

/// One trace entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceEntry {
    /// Time, ms.
    pub time_ms: u32,
    /// Actuator ID.
    pub actuator: u16,
    /// Location ID of the actuator at the event.
    pub location: u32,
    /// Event ID.
    pub event: u32,
    /// Event value.
    pub value: f64,
}

/// Ring buffer of the last `TRACE_SIZE` events. Allocated once, at init.
#[derive(Clone, Debug)]
pub struct Trace {
    entries: Vec<TraceEntry>,
    next: usize,
    count: usize,
}

impl Default for Trace {
    fn default() -> Trace {
        Trace {
            entries: vec![TraceEntry::default(); TRACE_SIZE],
            next: 0,
            count: 0,
        }
    }
}

impl Trace {
    /// Adds an event (overwrites the oldest when full; no allocation).
    pub fn add(&mut self, entry: TraceEntry) {
        self.entries[self.next] = entry;
        self.next = (self.next + 1) % TRACE_SIZE;
        self.count = (self.count + 1).min(TRACE_SIZE);
    }

    /// Entries, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &TraceEntry> {
        let start = (self.next + TRACE_SIZE - self.count) % TRACE_SIZE;
        (0..self.count).map(move |i| &self.entries[(start + i) % TRACE_SIZE])
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.count
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Text of a location ID.
pub fn location_text(id: u32) -> String {
    match id {
        LOC_NOT_CONFIGURED => "Not configured".into(),
        LOC_IDLE => "Idle, no command yet".into(),
        LOC_UNHEALTHY => "System not healthy: outputs OFF".into(),
        LOC_FAULT => "Fault latched: commands ignored".into(),
        LOC_INTERLOCK => "Interlock active: solenoids forced OFF".into(),
        LOC_WAIT_CHANGE => "Waiting for a command change".into(),
        LOC_HOLDING => "Task over: monitoring the position".into(),
        LOC_POSITION_LOST => "Position feedback lost: timer running".into(),
        id if (1101..1400).contains(&id) => {
            let target = match id / 100 % 10 {
                1 => "disengage",
                2 => "engage",
                _ => "mid",
            };
            let step = match id % 100 {
                SUB_PULSE => "solenoid pulse running",
                SUB_UNTIL_FEEDBACK => "solenoid ON until feedback",
                SUB_HELD => "solenoid held",
                SUB_WAIT_FEEDBACK => "waiting for feedback",
                SUB_RETRY_PAUSE => "retry pause",
                SUB_MID_SEARCH => "mid search, going down",
                _ => "unknown step",
            };
            format!("Command {target}: {step}")
        }
        _ => "Unknown location".into(),
    }
}

/// Text of an interlock ID.
pub fn interlock_text(id: u32) -> &'static str {
    match id {
        0 => "None",
        IL_INTERLOCK => "Interlock active (see interlock source)",
        IL_PERMISSIVE => "Permissive missing at the command change",
        IL_UNHEALTHY => "System not healthy",
        IL_FAULT => "Fault latched: waiting for fault reset",
        IL_WAIT_CHANGE => "Waiting for a command change",
        IL_WAIT_FEEDBACK => "Waiting for the target feedback",
        IL_RETRY_PAUSE => "Retry pause",
        IL_INVALID_COMMAND => "Last command invalid",
        IL_NOT_SUPPORTED => "Command not supported by this actuator type",
        IL_POSITION_UNKNOWN => "Position unknown for this command",
        _ => "Unknown interlock",
    }
}

/// Text of an event ID.
pub fn event_text(id: u32) -> &'static str {
    match id {
        1 => "Command changed",
        2 => "Location changed",
        3 => "Task over",
        4 => "Fault raised",
        5 => "Fault cleared",
        6 => "Retry started",
        7 => "Command error",
        8 => "Interlock changed",
        9 => "Interlock source",
        _ => "Unknown event",
    }
}
