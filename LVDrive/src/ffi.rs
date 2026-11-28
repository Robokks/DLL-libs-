//! C interface called by LabVIEW (Call Library Function Node).
//!
//! This is the only module with `unsafe` code. Each function checks every
//! pointer, catches any panic (INTERNAL_ERROR) and returns an error code.
//! One ramp engine exists per process, protected by a mutex.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::sync::{Mutex, MutexGuard};

use crate::error::{to_code, ErrorCode};
use crate::ramp::LdrRampConfig;
use crate::ramp_engine::{RampEngine, RampInputArrays, RampOutputArrays};

static RAMPS: Mutex<Option<RampEngine>> = Mutex::new(None);

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn guarded(body: impl FnOnce() -> Result<(), ErrorCode>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(result) => to_code(result),
        Err(_) => ErrorCode::InternalError.code(),
    }
}

fn lock_ramps() -> MutexGuard<'static, Option<RampEngine>> {
    RAMPS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_ramps(body: impl FnOnce(&mut RampEngine) -> Result<(), ErrorCode>) -> i32 {
    guarded(|| {
        let mut guard = lock_ramps();
        let engine = guard.as_mut().ok_or(ErrorCode::NotInitialized)?;
        body(engine)
    })
}

fn to_index(id: i32) -> Result<usize, ErrorCode> {
    usize::try_from(id).map_err(|_| ErrorCode::InvalidId)
}

/// # Safety
/// `pointer` must point to at least `length` readable elements.
unsafe fn input_array<'a, T>(pointer: *const T, length: usize) -> Result<&'a [T], ErrorCode> {
    if pointer.is_null() {
        return Err(ErrorCode::NullPointer);
    }
    Ok(slice::from_raw_parts(pointer, length))
}

/// # Safety
/// `pointer` must point to at least `length` writable elements.
unsafe fn output_array<'a, T>(pointer: *mut T, length: usize) -> Result<&'a mut [T], ErrorCode> {
    if pointer.is_null() {
        return Err(ErrorCode::NullPointer);
    }
    Ok(slice::from_raw_parts_mut(pointer, length))
}

// ---------------------------------------------------------------------------
// Ramp block
// ---------------------------------------------------------------------------

/// Creates the ramp engine for `count` channels (1..=256). Calling it again
/// replaces the engine.
#[no_mangle]
pub extern "C" fn LDR_RampInit(count: i32) -> i32 {
    guarded(|| {
        let count = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        *lock_ramps() = Some(RampEngine::new(count)?);
        Ok(())
    })
}

/// Releases the ramp engine.
#[no_mangle]
pub extern "C" fn LDR_RampClose() -> i32 {
    guarded(|| {
        *lock_ramps() = None;
        Ok(())
    })
}

/// Configures one ramp channel. The current output is kept (no jump).
///
/// # Safety
/// `config` must point to a valid `LdrRampConfig`.
#[no_mangle]
pub unsafe extern "C" fn LDR_RampConfigure(id: i32, config: *const LdrRampConfig) -> i32 {
    with_ramps(|engine| {
        let config = config.as_ref().ok_or(ErrorCode::NullPointer)?;
        engine.configure(to_index(id)?, config)
    })
}

/// Sets the output of one configured channel (e.g. after a restart).
#[no_mangle]
pub extern "C" fn LDR_RampPreset(id: i32, value: f64) -> i32 {
    with_ramps(|engine| engine.preset(to_index(id)?, value))
}

/// Runs one cycle for all ramp channels. Every array has `count` elements.
///
/// # Safety
/// Every pointer must point to an array of `count` elements of its type.
#[no_mangle]
pub unsafe extern "C" fn LDR_RampExecute(
    time_ms: u32,
    count: i32,
    // Inputs
    setpoint: *const f64,
    actual: *const f64,
    enable: *const u8,
    quick_stop: *const u8,
    hold: *const u8,
    sync: *const u8,
    // Outputs
    value: *mut f64,
    counts: *mut i16,
    ramp_over: *mut u8,
    state: *mut u8,
    rate: *mut f64,
) -> i32 {
    with_ramps(|engine| {
        let length = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        if length != engine.count() {
            return Err(ErrorCode::ArraySize);
        }
        let inputs = RampInputArrays {
            setpoint: input_array(setpoint, length)?,
            actual: input_array(actual, length)?,
            enable: input_array(enable, length)?,
            quick_stop: input_array(quick_stop, length)?,
            hold: input_array(hold, length)?,
            sync: input_array(sync, length)?,
        };
        let mut outputs = RampOutputArrays {
            value: output_array(value, length)?,
            counts: output_array(counts, length)?,
            ramp_over: output_array(ramp_over, length)?,
            state: output_array(state, length)?,
            rate: output_array(rate, length)?,
        };
        engine.execute(time_ms, &inputs, &mut outputs)
    })
}

/// DLL version, e.g. 0.1.0. Works without any init.
///
/// # Safety
/// The three pointers must be writable.
#[no_mangle]
pub unsafe extern "C" fn LDR_GetVersion(major: *mut u32, minor: *mut u32, patch: *mut u32) -> i32 {
    guarded(|| {
        let (Some(major), Some(minor), Some(patch)) =
            (major.as_mut(), minor.as_mut(), patch.as_mut())
        else {
            return Err(ErrorCode::NullPointer);
        };
        *major = env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or(0);
        *minor = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap_or(0);
        *patch = env!("CARGO_PKG_VERSION_PATCH").parse().unwrap_or(0);
        Ok(())
    })
}
