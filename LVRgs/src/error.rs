//! Error codes returned by the C functions, and fault codes of the block.

/// Return code of every DLL function (0 = OK). Same values as the other DLLs.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorCode {
    /// No error.
    #[default]
    Ok = 0,
    /// A configuration value is out of range, not a number, or not allowed.
    InvalidConfig = 4,
    /// A null pointer was passed from LabVIEW.
    NullPointer = 6,
    /// `RGS_Init` / `RGS_Configure` has not been called.
    NotInitialized = 9,
    /// Unexpected internal error (a bug); caught inside the DLL.
    InternalError = 10,
}

impl ErrorCode {
    /// Numeric value returned through the C interface.
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// Converts an internal `Result` into the C return code.
pub fn to_code(result: Result<(), ErrorCode>) -> i32 {
    match result {
        Ok(()) => ErrorCode::Ok.code(),
        Err(error) => error.code(),
    }
}

/// Latched fault of the block (output `fault_code`, SPEC.md section 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fault {
    /// No fault.
    #[default]
    None = 0,
    /// Target gear ID not 1..=12, -1, -2 or 0.
    InvalidGear = 1,
    /// Target gear not enabled in the table.
    GearDisabled = 2,
    /// Target range does not match the range of the gear in the table.
    RangeMismatch = 3,
    /// Auto command while not homed.
    HomingRequired = 4,
    /// Homing or manual step not reached within the step timeout.
    StepTimeout = 5,
    /// Manual set position outside the software limits.
    OutsideLimits = 6,
    /// Disengage phase failed after all retries.
    DisengageFailed = 7,
    /// Select phase failed after all retries.
    SelectFailed = 8,
    /// Engage phase failed after all retries.
    EngageFailed = 9,
    /// Torque above the limit during a homing or manual step.
    TorqueBlocked = 10,
}

/// Text for an error code of any RGS function (for the LabVIEW error cluster).
pub fn error_text(code: i32) -> &'static str {
    match code {
        0 => "LVRgs: no error",
        4 => "LVRgs INVALID_CONFIG: a configuration value is out of range or not allowed",
        6 => "LVRgs NULL_POINTER: a cluster or value was not wired",
        9 => "LVRgs NOT_INITIALIZED: call RGS_Init and RGS_Configure first",
        10 => "LVRgs INTERNAL: unexpected internal error",
        _ => "LVRgs: unknown error code",
    }
}

/// Text for a fault code (output `fault_code`).
pub fn fault_text(code: i32) -> &'static str {
    match code {
        0 => "No fault",
        1 => "Invalid gear ID",
        2 => "Gear not enabled in the table",
        3 => "Target range does not match the gear's range",
        4 => "Homing required",
        5 => "Step not reached within the step timeout",
        6 => "Manual position outside the software limits",
        7 => "Disengage failed after all retries",
        8 => "Select failed after all retries",
        9 => "Engage failed after all retries",
        10 => "Torque above the limit",
        _ => "Unknown fault code",
    }
}
