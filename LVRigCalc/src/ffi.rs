//! C interface called by LabVIEW (Call Library Function Node).
//!
//! The only module with `unsafe` code. Every function checks its pointers,
//! catches panics (INTERNAL_ERROR) and returns an error code (0 = OK).

use std::ffi::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::sync::{Mutex, MutexGuard};

use crate::calc::LrcResult;
use crate::config::{LrcStationConfig, SHAFTS};
use crate::engine::{Engine, InputArrays, OutputArrays};
use crate::error::{to_code, ErrorCode};

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn guarded(body: impl FnOnce() -> Result<(), ErrorCode>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(result) => to_code(result),
        Err(_) => ErrorCode::InternalError.code(),
    }
}

fn lock_engine() -> MutexGuard<'static, Option<Engine>> {
    ENGINE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_engine(body: impl FnOnce(&mut Engine) -> Result<(), ErrorCode>) -> i32 {
    guarded(|| {
        let mut guard = lock_engine();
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

/// Creates the engine for `count` stations (1..=16). Calling it again replaces it.
#[no_mangle]
pub extern "C" fn LRC_Init(count: i32) -> i32 {
    guarded(|| {
        let count = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        *lock_engine() = Some(Engine::new(count)?);
        Ok(())
    })
}

/// Releases the engine.
#[no_mangle]
pub extern "C" fn LRC_Close() -> i32 {
    guarded(|| {
        *lock_engine() = None;
        Ok(())
    })
}

/// Configures one station (rig type and settings).
///
/// # Safety
/// `config` must point to a valid `LrcStationConfig`.
#[no_mangle]
pub unsafe extern "C" fn LRC_Configure(id: i32, config: *const LrcStationConfig) -> i32 {
    with_engine(|engine| {
        let config = config.as_ref().ok_or(ErrorCode::NullPointer)?;
        engine.configure(to_index(id)?, config)
    })
}

/// Clears the averaging buffer of one station.
#[no_mangle]
pub extern "C" fn LRC_Reset(id: i32) -> i32 {
    with_engine(|engine| engine.reset(to_index(id)?))
}

/// Sets the AGB 4x4 diff lock of a station: `locked` 0 = off (rear share as
/// configured, default 70 %), 1 = on (50 / 50). Kept when the station is configured again.
#[no_mangle]
pub extern "C" fn LRC_SetDiffLock(id: i32, locked: i32) -> i32 {
    with_engine(|engine| match locked {
        0 | 1 => engine.set_diff_lock(to_index(id)?, locked == 1),
        _ => Err(ErrorCode::InvalidConfig),
    })
}

/// Calculates all stations. Shaft arrays have `count x 8` elements,
/// `results` has `count` clusters.
///
/// # Safety
/// Every pointer must point to an array of the stated length and type.
#[no_mangle]
pub unsafe extern "C" fn LRC_Execute(
    count: i32,
    // Inputs (count x 8)
    speed: *const f64,
    motor_torque: *const f64,
    rts_torque: *const f64,
    sgb_gear: *const f64,
    // Outputs (count x 8)
    shaft_torque: *mut f64,
    shaft_speed: *mut f64,
    shaft_power: *mut f64,
    shaft_source: *mut u8,
    sgb_gear_used: *mut u8,
    // Outputs (count)
    results: *mut LrcResult,
) -> i32 {
    with_engine(|engine| {
        let stations = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        if stations != engine.count() {
            return Err(ErrorCode::ArraySize);
        }
        let per_shaft = stations * SHAFTS;
        let inputs = InputArrays {
            speed: input_array(speed, per_shaft)?,
            motor_torque: input_array(motor_torque, per_shaft)?,
            rts_torque: input_array(rts_torque, per_shaft)?,
            sgb_gear: input_array(sgb_gear, per_shaft)?,
        };
        let mut outputs = OutputArrays {
            shaft_torque: output_array(shaft_torque, per_shaft)?,
            shaft_speed: output_array(shaft_speed, per_shaft)?,
            shaft_power: output_array(shaft_power, per_shaft)?,
            shaft_source: output_array(shaft_source, per_shaft)?,
            sgb_gear_used: output_array(sgb_gear_used, per_shaft)?,
            results: output_array(results, stations)?,
        };
        engine.execute(&inputs, &mut outputs)
    })
}

/// Writes the text of `code` into `buffer` (C string, at most `size` bytes including
/// the terminating 0, truncated if longer). Works without `LRC_Init`.
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn LRC_GetErrorText(code: i32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| {
        if buffer.is_null() || size == 0 {
            return Err(ErrorCode::NullPointer);
        }
        let text = crate::error::error_text(code).as_bytes();
        let length = text.len().min(size as usize - 1);
        std::ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), length);
        *buffer.add(length) = 0;
        Ok(())
    })
}

/// DLL version. Works without `LRC_Init`.
///
/// # Safety
/// The three pointers must be writable.
#[no_mangle]
pub unsafe extern "C" fn LRC_GetVersion(major: *mut u32, minor: *mut u32, patch: *mut u32) -> i32 {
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
