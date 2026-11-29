//! Error codes returned to LabVIEW.
//!
//! Every exported function returns one of these codes (0 = OK). The values
//! match LVActuator where the meaning is the same.

/// Result code shared by all DLL functions.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorCode {
    /// No error.
    #[default]
    Ok = 0,
    /// Station ID outside 0..count, or the station is not configured.
    InvalidId = 1,
    /// A configuration value is out of range, not a number, or not allowed.
    InvalidConfig = 4,
    /// A null pointer was passed from LabVIEW.
    NullPointer = 6,
    /// Array length does not match the channel count, or count outside 1..=16.
    ArraySize = 8,
    /// The init function has not been called.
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

/// Text for an error code returned by any LRC function (for the LabVIEW error cluster).
pub fn error_text(code: i32) -> &'static str {
    match code {
        0 => "LVRigCalc: no error",
        1 => "LVRigCalc INVALID_ID: station id outside 0..count-1, or station not configured",
        4 => "LVRigCalc INVALID_CONFIG: a configuration value is out of range or not allowed",
        6 => "LVRigCalc NULL_POINTER: an array or value was not wired",
        8 => "LVRigCalc ARRAY_SIZE: count differs from LRC_Init, or an array has the wrong length",
        9 => "LVRigCalc NOT_INITIALIZED: call LRC_Init first",
        10 => "LVRigCalc INTERNAL: unexpected internal error",
        _ => "LVRigCalc: unknown error code",
    }
}

/// Converts an internal `Result` into the C return code.
pub fn to_code(result: Result<(), ErrorCode>) -> i32 {
    match result {
        Ok(()) => ErrorCode::Ok.code(),
        Err(error) => error.code(),
    }
}
