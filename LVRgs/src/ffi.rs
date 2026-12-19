//! C interface called by LabVIEW (Call Library Function Node).
//!
//! The only module with `unsafe` code. Every function checks its pointers,
//! catches panics (INTERNAL_ERROR) and returns an error code (0 = OK).

use std::ffi::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};

use crate::config::{Config, RgsConfig};
use crate::diag;
use crate::error::{self, to_code, ErrorCode};
use crate::machine::{Machine, RgsInputs, RgsOutputs};

/// `None` before `RGS_Init`; `Some(None)` after init, before configure.
static ROBOT: Mutex<Option<Option<Machine>>> = Mutex::new(None);

fn guarded(body: impl FnOnce() -> Result<(), ErrorCode>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(result) => to_code(result),
        Err(_) => ErrorCode::InternalError.code(),
    }
}

fn lock() -> MutexGuard<'static, Option<Option<Machine>>> {
    ROBOT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Creates the block (one robot). Calling it again clears everything.
#[no_mangle]
pub extern "C" fn RGS_Init() -> i32 {
    guarded(|| {
        *lock() = Some(None);
        Ok(())
    })
}

/// Releases the block.
#[no_mangle]
pub extern "C" fn RGS_Close() -> i32 {
    guarded(|| {
        *lock() = None;
        Ok(())
    })
}

/// Checks and applies the configuration (293 DBL). Motion stops; homing is needed again.
///
/// # Safety
/// `config` must point to a readable `RgsConfig`.
#[no_mangle]
pub unsafe extern "C" fn RGS_Configure(time_ms: u32, config: *const RgsConfig) -> i32 {
    guarded(|| {
        let raw = config.as_ref().ok_or(ErrorCode::NullPointer)?;
        let config = Config::from_raw(raw)?;
        let mut guard = lock();
        let slot = guard.as_mut().ok_or(ErrorCode::NotInitialized)?;
        match slot {
            Some(machine) => machine.reconfigure(config, time_ms),
            None => {
                let mut machine = Machine::new(config);
                machine.reconfigure(config, time_ms);
                *slot = Some(machine);
            }
        }
        Ok(())
    })
}

/// One cycle: inputs (21 DBL) in, outputs (28 DBL) out.
///
/// # Safety
/// `inputs` must be readable, `outputs` writable.
#[no_mangle]
pub unsafe extern "C" fn RGS_Execute(
    time_ms: u32,
    inputs: *const RgsInputs,
    outputs: *mut RgsOutputs,
) -> i32 {
    guarded(|| {
        let (Some(inputs), Some(outputs)) = (inputs.as_ref(), outputs.as_mut()) else {
            return Err(ErrorCode::NullPointer);
        };
        let mut guard = lock();
        let machine = guard
            .as_mut()
            .and_then(Option::as_mut)
            .ok_or(ErrorCode::NotInitialized)?;
        *outputs = machine.execute(time_ms, inputs);
        Ok(())
    })
}

/// Copies the trace, oldest first, as rows of 4 DBL (time ms, location, event, value)
/// into `buffer` (`rows` rows). `count` receives the number of rows written.
///
/// # Safety
/// `buffer` must be writable for `rows × 4` DBL, `count` writable.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetTrace(buffer: *mut f64, rows: u32, count: *mut u32) -> i32 {
    guarded(|| {
        let Some(count) = count.as_mut() else {
            return Err(ErrorCode::NullPointer);
        };
        if buffer.is_null() {
            return Err(ErrorCode::NullPointer);
        }
        let guard = lock();
        let machine = guard
            .as_ref()
            .and_then(Option::as_ref)
            .ok_or(ErrorCode::NotInitialized)?;
        let out = std::slice::from_raw_parts_mut(buffer, rows as usize * 4);
        let mut written = 0;
        for (row, entry) in out.chunks_exact_mut(4).zip(machine.trace().iter()) {
            row.copy_from_slice(&[
                f64::from(entry.time_ms),
                f64::from(entry.location),
                f64::from(entry.event),
                entry.value,
            ]);
            written += 1;
        }
        *count = written;
        Ok(())
    })
}

/// Copies the planned path of the running motion as rows of 5 DBL (x, y, z, phase
/// 1..5, table row 1..16, 17 = default neutral N-D, or 0) into `buffer` (`rows` rows). Row 0 is the start point
/// (phase 0). `count` receives the rows written (0 when idle).
///
/// # Safety
/// `buffer` must be writable for `rows × 5` DBL, `count` writable.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetPath(buffer: *mut f64, rows: u32, count: *mut u32) -> i32 {
    guarded(|| {
        let Some(count) = count.as_mut() else {
            return Err(ErrorCode::NullPointer);
        };
        if buffer.is_null() {
            return Err(ErrorCode::NullPointer);
        }
        let guard = lock();
        let machine = guard
            .as_ref()
            .and_then(Option::as_ref)
            .ok_or(ErrorCode::NotInitialized)?;
        let (start, steps) = machine.path();
        let out = std::slice::from_raw_parts_mut(buffer, rows as usize * 5);
        let mut written = 0;
        if !steps.is_empty() {
            let start_row = [start.x, start.y, start.z, 0.0, 0.0];
            let rows_iter = std::iter::once(start_row).chain(steps.iter().map(|step| {
                [
                    step.target.x,
                    step.target.y,
                    step.target.z,
                    step.phase.map_or(0.0, |p| p as i32 as f64 + 1.0),
                    step.row.map_or(0.0, |r| r as f64 + 1.0),
                ]
            }));
            for (row, values) in out.chunks_exact_mut(5).zip(rows_iter) {
                row.copy_from_slice(&values);
                written += 1;
            }
        }
        *count = written;
        Ok(())
    })
}

/// Copies `text` as a C string into `buffer` (`size` bytes, truncated).
unsafe fn write_text(text: &str, buffer: *mut c_char, size: u32) -> Result<(), ErrorCode> {
    if buffer.is_null() || size == 0 {
        return Err(ErrorCode::NullPointer);
    }
    let length = text.len().min(size as usize - 1);
    std::ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), length);
    *buffer.add(length) = 0;
    Ok(())
}

/// Text of a location ID (section 11.1).
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetLocationText(id: u32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| write_text(&diag::location_text(id), buffer, size))
}

/// Text of an interlock ID (section 11.2).
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetInterlockText(id: u32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| write_text(diag::interlock_text(id), buffer, size))
}

/// Text of an event ID (section 11.3).
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetEventText(id: u32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| write_text(diag::event_text(id), buffer, size))
}

/// Text of a fault code (output `fault_code`).
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetFaultText(code: i32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| write_text(error::fault_text(code), buffer, size))
}

/// Text of an error code returned by any RGS function.
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetErrorText(code: i32, buffer: *mut c_char, size: u32) -> i32 {
    guarded(|| write_text(error::error_text(code), buffer, size))
}

/// DLL version. Works without `RGS_Init`.
///
/// # Safety
/// The three pointers must be writable.
#[no_mangle]
pub unsafe extern "C" fn RGS_GetVersion(major: *mut u32, minor: *mut u32, patch: *mut u32) -> i32 {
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
