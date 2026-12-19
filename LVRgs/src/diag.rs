//! Diagnostics: location IDs, interlock IDs, events and the trace ring buffer
//! (SPEC.md section 11). Fixed size, no allocation.

/// Entries kept in the trace.
pub const TRACE_SIZE: usize = 256;

/// Location: not configured.
pub const LOC_NOT_CONFIGURED: u32 = 1;
/// Location: not homed, idle.
pub const LOC_NOT_HOMED: u32 = 10;
/// Location: ready, idle, Auto.
pub const LOC_READY_AUTO: u32 = 20;
/// Location: ready, idle, Manual.
pub const LOC_READY_MANUAL: u32 = 21;
/// Location: fault latched.
pub const LOC_FAULT: u32 = 30;
/// Location: stop active.
pub const LOC_STOPPED: u32 = 40;
/// Location: homing step 1, Z to 0 (1102 = step 2 ... 1105 = step 5; home mode 2
/// engages at the default neutral: 1114 / 1115 instead of 1104 / 1105).
pub const LOC_HOMING: u32 = 1100;
/// Location: auto shift, + phase × 100 + step (2101 = disengage step 1).
pub const LOC_SHIFT: u32 = 2000;
/// Location: retry, returning to the phase start point.
pub const LOC_RETRY_RETURN: u32 = 2501;
/// Location: retry, waiting for the retry delay.
pub const LOC_RETRY_WAIT: u32 = 2502;
/// Location: manual move.
pub const LOC_MANUAL: u32 = 3001;

/// Interlock: X / Y / Z not in position (1, 2, 3).
pub const IL_NOT_IN_POSITION: u32 = 1;
/// Interlock: X / Y / Z torque above limit (11, 12, 13).
pub const IL_TORQUE: u32 = 11;
/// Interlock: not homed.
pub const IL_NOT_HOMED: u32 = 20;
/// Interlock: waiting for operator ack.
pub const IL_OPERATOR_ACK: u32 = 21;
/// Interlock: waiting for the retry delay.
pub const IL_RETRY_DELAY: u32 = 22;
/// Interlock: start ignored, busy.
pub const IL_START_BUSY: u32 = 30;
/// Interlock: mode change ignored, busy.
pub const IL_MODE_BUSY: u32 = 31;
/// Interlock: stop active.
pub const IL_STOP: u32 = 32;
/// Interlock: fault latched.
pub const IL_FAULT: u32 = 40;

/// Events written to the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Configuration accepted.
    Configured = 1,
    /// Auto shift started (value = target gear ID).
    ShiftStarted = 10,
    /// Auto shift finished (value = gear ID).
    ShiftDone = 11,
    /// Start rejected (value = fault code).
    StartRejected = 12,
    /// Target equals the current gear: nothing to do.
    AlreadyThere = 13,
    /// Step reached (value = step number).
    StepReached = 20,
    /// Step timeout (value = step number).
    StepTimeout = 21,
    /// Torque blocked (value = axis 1..3).
    TorqueBlocked = 22,
    /// Retry started (value = retry number).
    RetryStarted = 30,
    /// Retry resumed the phase after the delay.
    RetryResumed = 31,
    /// Phase failed after all retries (value = fault code).
    PhaseFailed = 32,
    /// Homing started.
    HomingStarted = 40,
    /// Homing at home, waiting for operator.
    HomingAtHome = 41,
    /// Operator ack received.
    OperatorAck = 42,
    /// Homing complete.
    Homed = 43,
    /// Manual move started.
    ManualStarted = 50,
    /// Manual move done.
    ManualDone = 51,
    /// Mode changed (value = 0 auto, 1 manual).
    ModeChanged = 60,
    /// Manual → Auto needs homing.
    HomingRequiredAfterManual = 61,
    /// Manual → Auto matched a table row (value = gear ID).
    MatchedAfterManual = 62,
    /// Stop: motion aborted.
    Stopped = 70,
    /// Fault latched (value = fault code).
    Fault = 80,
    /// Fault reset.
    FaultReset = 81,
    /// Fault reset at a known path position: next shift starts via neutral
    /// (value = row ID the path recovers from).
    RecoverViaNeutral = 82,
    /// Position lost while idle (moved by hand or off the select position):
    /// homing required (value = axis 1..3 that left its tolerance).
    PositionLost = 83,
}

/// One trace entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceEntry {
    /// Time, ms (LabVIEW tick count).
    pub time_ms: u32,
    /// Location ID at the event.
    pub location: u32,
    /// Event ID.
    pub event: u32,
    /// Event value.
    pub value: f64,
}

/// Ring buffer of the last `TRACE_SIZE` events.
#[derive(Clone, Copy, Debug)]
pub struct Trace {
    entries: [TraceEntry; TRACE_SIZE],
    next: usize,
    count: usize,
}

impl Default for Trace {
    fn default() -> Trace {
        Trace {
            entries: [TraceEntry::default(); TRACE_SIZE],
            next: 0,
            count: 0,
        }
    }
}

impl Trace {
    /// Adds an event.
    pub fn add(&mut self, time_ms: u32, location: u32, event: Event, value: f64) {
        self.entries[self.next] = TraceEntry {
            time_ms,
            location,
            event: event as u32,
            value,
        };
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
    let phase = |p: u32| match p {
        1 => "disengage",
        2 => "select",
        _ => "engage",
    };
    match id {
        LOC_NOT_CONFIGURED => "Not configured".into(),
        LOC_NOT_HOMED => "Not homed, idle".into(),
        LOC_READY_AUTO => "Ready, idle (Auto)".into(),
        LOC_READY_MANUAL => "Ready, idle (Manual)".into(),
        LOC_FAULT => "Fault latched".into(),
        LOC_STOPPED => "Stopped".into(),
        1101 => "Homing 1: Z to 0".into(),
        1102 => "Homing 2: X / Y to home".into(),
        1103 => "Homing 3: waiting for operator (lever to neutral + ack)".into(),
        1104 => "Homing 4: X / Y to neutral of the last range".into(),
        1105 => "Homing 5: Z down, engaging the lever".into(),
        1114 => "Homing 4: X / Y to the default neutral".into(),
        1115 => "Homing 5: Z down, engaging the lever at the default neutral".into(),
        LOC_RETRY_RETURN => "Retry: returning to the phase start point".into(),
        LOC_RETRY_WAIT => "Retry: waiting for the retry delay".into(),
        LOC_MANUAL => "Manual move".into(),
        id if (2101..2400).contains(&id) => {
            format!("Auto: {}, step {}", phase(id / 100 - 20), id % 100)
        }
        _ => "Unknown location".into(),
    }
}

/// Text of an interlock ID.
pub fn interlock_text(id: u32) -> &'static str {
    match id {
        0 => "None",
        1 => "X not in position",
        2 => "Y not in position",
        3 => "Z not in position",
        11 => "X torque above limit",
        12 => "Y torque above limit",
        13 => "Z torque above limit",
        IL_NOT_HOMED => "Not homed",
        IL_OPERATOR_ACK => "Waiting for operator ack",
        IL_RETRY_DELAY => "Waiting for the retry delay",
        IL_START_BUSY => "Start ignored: busy",
        IL_MODE_BUSY => "Mode change ignored: busy",
        IL_STOP => "Stop active",
        IL_FAULT => "Fault latched: waiting for fault reset",
        _ => "Unknown interlock",
    }
}

/// Text of an event ID.
pub fn event_text(id: u32) -> &'static str {
    match id {
        1 => "Configured",
        10 => "Shift started",
        11 => "Shift done",
        12 => "Start rejected",
        13 => "Already in the target gear",
        20 => "Step reached",
        21 => "Step timeout",
        22 => "Torque blocked",
        30 => "Retry started",
        31 => "Retry: phase resumed",
        32 => "Phase failed after retries",
        40 => "Homing started",
        41 => "Homing: at home, waiting for operator",
        42 => "Operator ack",
        43 => "Homed",
        50 => "Manual move started",
        51 => "Manual move done",
        60 => "Mode changed",
        61 => "Manual → Auto: homing required",
        62 => "Manual → Auto: position matched",
        70 => "Stopped",
        80 => "Fault",
        81 => "Fault reset",
        82 => "Fault reset: position known, next shift goes via neutral",
        83 => "Position lost (moved by hand): homing required",
        _ => "Unknown event",
    }
}
