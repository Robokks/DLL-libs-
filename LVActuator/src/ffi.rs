//! C interface called by LabVIEW (Call Library Function Node).
//!
//! This is the only module with `unsafe` code. Each function:
//! - checks every pointer before use (NULL_POINTER);
//! - catches any panic, so a bug can never crash LabVIEW (INTERNAL_ERROR);
//! - returns an `ErrorCode` as i32 (0 = OK).
//!
//! One engine exists per process, protected by a mutex.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;
use std::sync::{Mutex, MutexGuard};

use crate::config::LvaActuatorConfig;
use crate::engine::{Engine, ExecuteInputs, ExecuteOutputs, SensorOutputs};
use crate::error::{to_code, ErrorCode};
use crate::probe;
use crate::sensor::LvaSensorConfig;

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// Status of one actuator as returned by `LVA_GetStatus` (all fields 32-bit).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LvaStatus {
    /// Raw command value of the last cycle (-1, 0, 1, 2).
    pub last_command: i32,
    /// Position code: 0 Unknown, 1 Disengaged, 2 Engaged, 3 Mid, 4 Moving.
    pub position: u32,
    /// 1 = Task Over.
    pub task_over: u32,
    /// 1 = engage output ON.
    pub engage: u32,
    /// 1 = disengage output ON.
    pub disengage: u32,
    /// Remaining solenoid pulse time in ms.
    pub solenoid_timer_ms: u32,
    /// Remaining feedback delay in ms.
    pub feedback_timer_ms: u32,
    /// Travel time of the last completed command in ms.
    pub travel_time_ms: u32,
    /// Completed engage commands.
    pub cycle_count: u32,
    /// Fault ID `ID x 8 + n`, 0 = no fault.
    pub fault_id: u32,
    /// Error code of the last command, 0 = OK.
    pub command_error: u32,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Runs `body` with panic protection and converts the result to a code.
fn guarded(body: impl FnOnce() -> Result<(), ErrorCode>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(result) => to_code(result),
        Err(_) => ErrorCode::InternalError.code(),
    }
}

/// Locks the engine. A poisoned lock (earlier panic) is recovered.
fn lock_engine() -> MutexGuard<'static, Option<Engine>> {
    ENGINE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Runs `body` on the initialized engine.
fn with_engine(body: impl FnOnce(&mut Engine) -> Result<(), ErrorCode>) -> i32 {
    guarded(|| {
        let mut guard = lock_engine();
        let engine = guard.as_mut().ok_or(ErrorCode::NotInitialized)?;
        body(engine)
    })
}

/// Converts a LabVIEW I32 actuator ID to an index.
fn to_index(id: i32) -> Result<usize, ErrorCode> {
    usize::try_from(id).map_err(|_| ErrorCode::InvalidId)
}

/// Builds an input slice from a LabVIEW array pointer.
///
/// # Safety
/// `pointer` must point to at least `length` readable elements.
unsafe fn input_array<'a, T>(pointer: *const T, length: usize) -> Result<&'a [T], ErrorCode> {
    if pointer.is_null() {
        return Err(ErrorCode::NullPointer);
    }
    Ok(slice::from_raw_parts(pointer, length))
}

/// Builds an output slice from a LabVIEW array pointer.
///
/// # Safety
/// `pointer` must point to at least `length` writable elements.
unsafe fn output_array<'a, T>(pointer: *mut T, length: usize) -> Result<&'a mut [T], ErrorCode> {
    if pointer.is_null() {
        return Err(ErrorCode::NullPointer);
    }
    Ok(slice::from_raw_parts_mut(pointer, length))
}

// ---------------------------------------------------------------------------
// Exported functions
// ---------------------------------------------------------------------------

/// Creates the engine for `count` actuators (1..=256). Calling it again
/// replaces the engine and clears all configurations.
#[no_mangle]
pub extern "C" fn LVA_Init(count: i32) -> i32 {
    guarded(|| {
        let count = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        let engine = Engine::new(count)?;
        *lock_engine() = Some(engine);
        Ok(())
    })
}

/// Releases the engine.
#[no_mangle]
pub extern "C" fn LVA_Close() -> i32 {
    guarded(|| {
        *lock_engine() = None;
        Ok(())
    })
}

/// Configures one actuator. The actuator restarts (cycle count is kept).
///
/// # Safety
/// `config` must point to a valid `LvaActuatorConfig`.
#[no_mangle]
pub unsafe extern "C" fn LVA_Configure(id: i32, config: *const LvaActuatorConfig) -> i32 {
    with_engine(|engine| {
        let config = config.as_ref().ok_or(ErrorCode::NullPointer)?;
        engine.configure(to_index(id)?, config)
    })
}

/// Configures one actuator with a position sensor (SPEC.md section 15).
///
/// # Safety
/// `config` and `sensor` must point to valid structures.
#[no_mangle]
pub unsafe extern "C" fn LVA_ConfigureSensor(
    id: i32,
    config: *const LvaActuatorConfig,
    sensor: *const LvaSensorConfig,
) -> i32 {
    with_engine(|engine| {
        let config = config.as_ref().ok_or(ErrorCode::NullPointer)?;
        let sensor = sensor.as_ref().ok_or(ErrorCode::NullPointer)?;
        engine.configure_sensor(to_index(id)?, config, sensor)
    })
}

/// Pointers shared by `LVA_Execute` and `LVA_ExecuteSensor`.
struct ExecutePointers {
    command: *const i8,
    engaged_feedback: *const u8,
    disengaged_feedback: *const u8,
    mid_feedback: *const u8,
    interlock: *const u16,
    permissive: *const u8,
    engage: *mut u8,
    disengage: *mut u8,
    task_over: *mut u8,
    solenoid_timer_ms: *mut u32,
    feedback_timer_ms: *mut u32,
    position: *mut u8,
    travel_time_ms: *mut u32,
    cycle_count: *mut u32,
    fault_id: *mut u16,
    command_error: *mut u8,
    retry_attempt: *mut u8,
    retry_total: *mut u32,
    retry_warning: *mut u8,
    first_out_fault_id: *mut u16,
}

/// Additional pointers of `LVA_ExecuteSensor`.
struct SensorPointers {
    position_raw: *const f32,
    actual_position_pct: *mut f32,
    speed_pct_per_s: *mut f32,
    sensor_fault: *mut u8,
}

/// Common body of `LVA_Execute` and `LVA_ExecuteSensor`.
///
/// # Safety
/// Every pointer must point to an array of `count` elements of its type.
unsafe fn execute(
    time_ms: u32,
    system_health: u8,
    fault_reset: u8,
    count: i32,
    p: ExecutePointers,
    sensor: Option<SensorPointers>,
) -> i32 {
    with_engine(|engine| {
        let length = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        if length != engine.count() {
            return Err(ErrorCode::ArraySize);
        }
        let first_out = p
            .first_out_fault_id
            .as_mut()
            .ok_or(ErrorCode::NullPointer)?;

        let (position_raw, sensor_outputs) = match sensor {
            Some(sensor) => (
                Some(input_array(sensor.position_raw, length)?),
                Some(SensorOutputs {
                    actual_position_pct: output_array(sensor.actual_position_pct, length)?,
                    speed_pct_per_s: output_array(sensor.speed_pct_per_s, length)?,
                    sensor_fault: output_array(sensor.sensor_fault, length)?,
                }),
            ),
            None => (None, None),
        };

        let inputs = ExecuteInputs {
            command: input_array(p.command, length)?,
            engaged_feedback: input_array(p.engaged_feedback, length)?,
            disengaged_feedback: input_array(p.disengaged_feedback, length)?,
            mid_feedback: input_array(p.mid_feedback, length)?,
            fault_reset: fault_reset != 0,
            interlock: input_array(p.interlock, length)?,
            permissive: input_array(p.permissive, length)?,
            position_raw,
        };
        let mut outputs = ExecuteOutputs {
            engage: output_array(p.engage, length)?,
            disengage: output_array(p.disengage, length)?,
            task_over: output_array(p.task_over, length)?,
            solenoid_timer_ms: output_array(p.solenoid_timer_ms, length)?,
            feedback_timer_ms: output_array(p.feedback_timer_ms, length)?,
            position: output_array(p.position, length)?,
            travel_time_ms: output_array(p.travel_time_ms, length)?,
            cycle_count: output_array(p.cycle_count, length)?,
            fault_id: output_array(p.fault_id, length)?,
            command_error: output_array(p.command_error, length)?,
            retry_attempt: output_array(p.retry_attempt, length)?,
            retry_total: output_array(p.retry_total, length)?,
            retry_warning: output_array(p.retry_warning, length)?,
            sensor: sensor_outputs,
        };

        engine.execute(time_ms, system_health != 0, &inputs, &mut outputs)?;
        *first_out = engine.first_out_fault_id();
        Ok(())
    })
}

/// Runs one cycle for all actuators. Every array has `count` elements.
///
/// # Safety
/// Every pointer must point to an array of `count` elements of its type.
#[no_mangle]
pub unsafe extern "C" fn LVA_Execute(
    time_ms: u32,
    system_health: u8,
    fault_reset: u8,
    count: i32,
    // Inputs
    command: *const i8,
    engaged_feedback: *const u8,
    disengaged_feedback: *const u8,
    mid_feedback: *const u8,
    interlock: *const u16,
    permissive: *const u8,
    // Outputs
    engage: *mut u8,
    disengage: *mut u8,
    task_over: *mut u8,
    solenoid_timer_ms: *mut u32,
    feedback_timer_ms: *mut u32,
    position: *mut u8,
    travel_time_ms: *mut u32,
    cycle_count: *mut u32,
    fault_id: *mut u16,
    command_error: *mut u8,
    retry_attempt: *mut u8,
    retry_total: *mut u32,
    retry_warning: *mut u8,
    first_out_fault_id: *mut u16,
) -> i32 {
    let pointers = ExecutePointers {
        command,
        engaged_feedback,
        disengaged_feedback,
        mid_feedback,
        interlock,
        permissive,
        engage,
        disengage,
        task_over,
        solenoid_timer_ms,
        feedback_timer_ms,
        position,
        travel_time_ms,
        cycle_count,
        fault_id,
        command_error,
        retry_attempt,
        retry_total,
        retry_warning,
        first_out_fault_id,
    };
    execute(time_ms, system_health, fault_reset, count, pointers, None)
}

/// Same as `LVA_Execute`, plus the position sensor arrays (SPEC.md 15.6).
///
/// # Safety
/// Every pointer must point to an array of `count` elements of its type.
#[no_mangle]
pub unsafe extern "C" fn LVA_ExecuteSensor(
    time_ms: u32,
    system_health: u8,
    fault_reset: u8,
    count: i32,
    // Inputs
    command: *const i8,
    engaged_feedback: *const u8,
    disengaged_feedback: *const u8,
    mid_feedback: *const u8,
    interlock: *const u16,
    permissive: *const u8,
    position_raw: *const f32,
    // Outputs
    engage: *mut u8,
    disengage: *mut u8,
    task_over: *mut u8,
    solenoid_timer_ms: *mut u32,
    feedback_timer_ms: *mut u32,
    position: *mut u8,
    travel_time_ms: *mut u32,
    cycle_count: *mut u32,
    fault_id: *mut u16,
    command_error: *mut u8,
    retry_attempt: *mut u8,
    retry_total: *mut u32,
    retry_warning: *mut u8,
    actual_position_pct: *mut f32,
    speed_pct_per_s: *mut f32,
    sensor_fault: *mut u8,
    first_out_fault_id: *mut u16,
) -> i32 {
    let pointers = ExecutePointers {
        command,
        engaged_feedback,
        disengaged_feedback,
        mid_feedback,
        interlock,
        permissive,
        engage,
        disengage,
        task_over,
        solenoid_timer_ms,
        feedback_timer_ms,
        position,
        travel_time_ms,
        cycle_count,
        fault_id,
        command_error,
        retry_attempt,
        retry_total,
        retry_warning,
        first_out_fault_id,
    };
    let sensor = SensorPointers {
        position_raw,
        actual_position_pct,
        speed_pct_per_s,
        sensor_fault,
    };
    execute(
        time_ms,
        system_health,
        fault_reset,
        count,
        pointers,
        Some(sensor),
    )
}

/// Clears the latched fault of one actuator.
#[no_mangle]
pub extern "C" fn LVA_Reset(id: i32) -> i32 {
    with_engine(|engine| engine.reset(to_index(id)?))
}

/// Clears the latched faults of all actuators.
#[no_mangle]
pub extern "C" fn LVA_ResetAll() -> i32 {
    with_engine(|engine| {
        engine.reset_all();
        Ok(())
    })
}

/// Status of one actuator as of the last `LVA_Execute`.
///
/// # Safety
/// `status` must point to a writable `LvaStatus`.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetStatus(id: i32, status: *mut LvaStatus) -> i32 {
    with_engine(|engine| {
        let status = status.as_mut().ok_or(ErrorCode::NullPointer)?;
        let actuator = engine.status(to_index(id)?)?;
        let outputs = actuator.outputs;
        *status = LvaStatus {
            last_command: i32::from(actuator.last_command),
            position: outputs.position as u32,
            task_over: u32::from(outputs.task_over),
            engage: u32::from(outputs.engage),
            disengage: u32::from(outputs.disengage),
            solenoid_timer_ms: outputs.solenoid_remaining_ms,
            feedback_timer_ms: outputs.feedback_remaining_ms,
            travel_time_ms: outputs.travel_time_ms,
            cycle_count: outputs.cycle_count,
            fault_id: u32::from(outputs.fault_id),
            command_error: outputs.command_error as u32,
        };
        Ok(())
    })
}

/// Probe of every actuator as of the last `LVA_Execute` (SPEC.md 18): location ID,
/// interlock ID, time in the current location (ms) as arrays of `count` U32, and the
/// interlock number that stops each actuator (`count` U16, 0 = none).
///
/// # Safety
/// Each pointer must point to `count` writable values (U32, U32, U32, U16).
#[no_mangle]
pub unsafe extern "C" fn LVA_GetProbe(
    count: i32,
    location: *mut u32,
    interlock: *mut u32,
    time_in_location_ms: *mut u32,
    interlock_source: *mut u16,
) -> i32 {
    with_engine(|engine| {
        let n = usize::try_from(count).map_err(|_| ErrorCode::ArraySize)?;
        if n != engine.count() {
            return Err(ErrorCode::ArraySize);
        }
        let location = output_array(location, n)?;
        let interlock = output_array(interlock, n)?;
        let time = output_array(time_in_location_ms, n)?;
        let source = output_array(interlock_source, n)?;
        let now = engine.last_now_ms();
        for id in 0..n {
            let probe = engine.probe(id)?;
            location[id] = probe.location;
            interlock[id] = probe.interlock;
            time[id] = now.wrapping_sub(probe.since_ms);
            source[id] = probe.source;
        }
        Ok(())
    })
}

/// Copies the event trace of all actuators, oldest first, as rows of 5 DBL
/// (time ms, actuator ID, location ID, event ID, value) into `buffer` (`rows` rows).
/// `written` receives the rows copied (the trace keeps the last 1024 events).
///
/// # Safety
/// `buffer` must be writable for `rows × 5` DBL, `written` writable.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetTrace(buffer: *mut f64, rows: u32, written: *mut u32) -> i32 {
    with_engine(|engine| {
        let written = written.as_mut().ok_or(ErrorCode::NullPointer)?;
        let out = output_array(buffer, rows as usize * 5)?;
        let mut n = 0;
        for (row, entry) in out.chunks_exact_mut(5).zip(engine.trace().iter()) {
            row.copy_from_slice(&[
                f64::from(entry.time_ms),
                f64::from(entry.actuator),
                f64::from(entry.location),
                f64::from(entry.event),
                entry.value,
            ]);
            n += 1;
        }
        *written = n;
        Ok(())
    })
}

/// Copies `text` as a C string into `buffer` (`size` bytes, truncated).
unsafe fn write_text(
    text: &str,
    buffer: *mut std::ffi::c_char,
    size: u32,
) -> Result<(), ErrorCode> {
    if buffer.is_null() || size == 0 {
        return Err(ErrorCode::NullPointer);
    }
    let length = text.len().min(size as usize - 1);
    std::ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), length);
    *buffer.add(length) = 0;
    Ok(())
}

/// Text of a location ID. Works without `LVA_Init`.
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetLocationText(
    id: u32,
    buffer: *mut std::ffi::c_char,
    size: u32,
) -> i32 {
    guarded(|| write_text(&probe::location_text(id), buffer, size))
}

/// Text of an interlock ID. Works without `LVA_Init`.
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetInterlockText(
    id: u32,
    buffer: *mut std::ffi::c_char,
    size: u32,
) -> i32 {
    guarded(|| write_text(probe::interlock_text(id), buffer, size))
}

/// Text of an event ID. Works without `LVA_Init`.
///
/// # Safety
/// `buffer` must be writable for `size` bytes.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetEventText(
    id: u32,
    buffer: *mut std::ffi::c_char,
    size: u32,
) -> i32 {
    guarded(|| write_text(probe::event_text(id), buffer, size))
}

/// Restores a saved cycle count.
#[no_mangle]
pub extern "C" fn LVA_SetCycleCount(id: i32, value: u32) -> i32 {
    with_engine(|engine| engine.set_cycle_count(to_index(id)?, value))
}

/// Simulation mode on (1) or off (0) for all actuators.
#[no_mangle]
pub extern "C" fn LVA_SetSimulation(enabled: u8) -> i32 {
    with_engine(|engine| {
        engine.set_simulation(enabled != 0);
        Ok(())
    })
}

/// DLL version, e.g. 1.0.0. Works without `LVA_Init`.
///
/// # Safety
/// The three pointers must be writable.
#[no_mangle]
pub unsafe extern "C" fn LVA_GetVersion(major: *mut u32, minor: *mut u32, patch: *mut u32) -> i32 {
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
