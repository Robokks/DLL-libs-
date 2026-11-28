//! Error codes returned to LabVIEW.
//!
//! Every exported function returns one of these codes (0 = OK).
//! Per-actuator command errors are also reported in the `CommandError[]`
//! output array of `LVA_Execute`.

/// Result code shared by all DLL functions (see SPEC.md section 12).
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorCode {
    /// No error.
    #[default]
    Ok = 0,
    /// Actuator ID outside 0..count, or the actuator is not configured.
    InvalidId = 1,
    /// Command is not one of -1, 0, 1, 2.
    InvalidCommand = 2,
    /// Command not possible for this actuator (e.g. mid on a 2-feedback actuator).
    CommandNotSupported = 3,
    /// A configuration value is out of range or not allowed.
    InvalidConfig = 4,
    /// Mid requested while the current position is unknown.
    PositionUnknown = 5,
    /// A null pointer was passed from LabVIEW.
    NullPointer = 6,
    /// Command change while Permissive = FALSE.
    PermissiveMissing = 7,
    /// Array length does not match the actuator count, or count outside 1..=256.
    ArraySize = 8,
    /// `LVA_Init` has not been called.
    NotInitialized = 9,
    /// Unexpected internal error (a bug); the call had no effect on LabVIEW.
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
