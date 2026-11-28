//! Ramp block (ramp-function generator), SPEC.md section 5.
//!
//! One `Ramp` moves its output towards a set point at a limited rate.
//! Processing order in every cycle (`Ramp::step`):
//!
//! 1. Disabled          -> output = set point (bypass), nothing else.
//! 2. Enable / sync edge -> with fly catch, start from the actual value.
//! 3. Target            -> set point, or 0 during quick stop.
//! 4. Hold              -> output frozen.
//! 5. Rate              -> by ramp time mode, magnitude direction, rate limit.
//! 6. Move              -> linear or S-curve (jerk), never past the target.
//! 7. Tracking window   -> do not run ahead of the actual value.
//! 8. Scaled output     -> drive counts (I16), NaN-safe.

use crate::error::ErrorCode;

// ---------------------------------------------------------------------------
// C layout (must match lvdrive.h). All fields are DBL: no padding anywhere,
// identical in LabVIEW on Windows x86 / x64 and Linux.
// ---------------------------------------------------------------------------

/// Settings of one ramp channel, as a LabVIEW cluster of 10 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LdrRampConfig {
    /// 0 = Rate (units/s), 1 = Time for full range (s), 2 = Time to target (s).
    pub ramp_time_mode: f64,
    /// Rate: units/s. Full range: s from 0 to `max_value`. Time to target: s.
    /// Used while the magnitude increases (moving away from zero).
    pub acceleration: f64,
    /// As `acceleration`, used while the magnitude decreases (towards zero).
    pub deceleration: f64,
    /// Quick stop rate in units/s (always a rate).
    pub quick_stop_rate: f64,
    /// S-curve: maximum change of the rate in units/s², 0 = linear ramp.
    pub jerk: f64,
    /// Upper limit of the rate in units/s for every mode, 0 = no limit.
    pub rate_limit: f64,
    /// Full scale of the value (e.g. 3000 rpm or 1400 Nm), > 0.
    pub max_value: f64,
    /// Drive counts at full scale (e.g. 16384), 1..=32767.
    pub max_count: f64,
    /// 1 = start from the actual value on enable / sync (fly catch).
    pub fly_catch: f64,
    /// Do not let the output run more than this ahead of the actual value
    /// (towards the target), 0 = off.
    pub tracking_window: f64,
}

// ---------------------------------------------------------------------------
// Validated settings
// ---------------------------------------------------------------------------

/// How acceleration / deceleration are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampTimeMode {
    /// Values are rates in units/s.
    Rate,
    /// Values are times in s for a change of `max_value`.
    FullRange,
    /// Values are times in s to reach each new set point from the current value.
    TimeToTarget,
}

/// Validated ramp settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RampConfig {
    /// How `acceleration` / `deceleration` are interpreted.
    pub mode: RampTimeMode,
    /// Acceleration setting (rate or time, by `mode`).
    pub acceleration: f64,
    /// Deceleration setting (rate or time, by `mode`).
    pub deceleration: f64,
    /// Quick stop rate in units/s.
    pub quick_stop_rate: f64,
    /// Jerk in units/s², 0 = linear.
    pub jerk: f64,
    /// Rate limit in units/s, `f64::INFINITY` = none.
    pub rate_limit: f64,
    /// Full scale value.
    pub max_value: f64,
    /// Drive counts at full scale.
    pub max_count: f64,
    /// Start from the actual value on enable / sync.
    pub fly_catch: bool,
    /// Tracking window, 0 = off.
    pub tracking_window: f64,
}

impl RampConfig {
    /// Checks and converts the settings received from LabVIEW.
    pub fn from_raw(raw: &LdrRampConfig) -> Result<RampConfig, ErrorCode> {
        let values = [
            raw.ramp_time_mode,
            raw.acceleration,
            raw.deceleration,
            raw.quick_stop_rate,
            raw.jerk,
            raw.rate_limit,
            raw.max_value,
            raw.max_count,
            raw.fly_catch,
            raw.tracking_window,
        ];
        if !values.iter().all(|value| value.is_finite()) {
            return Err(ErrorCode::InvalidConfig);
        }

        let mode = match raw.ramp_time_mode {
            0.0 => RampTimeMode::Rate,
            1.0 => RampTimeMode::FullRange,
            2.0 => RampTimeMode::TimeToTarget,
            _ => return Err(ErrorCode::InvalidConfig),
        };
        let fly_catch = match raw.fly_catch {
            0.0 => false,
            1.0 => true,
            _ => return Err(ErrorCode::InvalidConfig),
        };

        // Rates and full-range times must be > 0; time to target may be 0
        // (jump, unless the rate limit applies).
        let times_ok = match mode {
            RampTimeMode::Rate | RampTimeMode::FullRange => {
                raw.acceleration > 0.0 && raw.deceleration > 0.0
            }
            RampTimeMode::TimeToTarget => raw.acceleration >= 0.0 && raw.deceleration >= 0.0,
        };
        let valid = times_ok
            && raw.quick_stop_rate > 0.0
            && raw.jerk >= 0.0
            && raw.rate_limit >= 0.0
            && raw.max_value > 0.0
            && (1.0..=32767.0).contains(&raw.max_count)
            && raw.tracking_window >= 0.0;
        if !valid {
            return Err(ErrorCode::InvalidConfig);
        }

        Ok(RampConfig {
            mode,
            acceleration: raw.acceleration,
            deceleration: raw.deceleration,
            quick_stop_rate: raw.quick_stop_rate,
            jerk: raw.jerk,
            rate_limit: if raw.rate_limit > 0.0 {
                raw.rate_limit
            } else {
                f64::INFINITY
            },
            max_value: raw.max_value,
            max_count: raw.max_count,
            fly_catch,
            tracking_window: raw.tracking_window,
        })
    }
}

// ---------------------------------------------------------------------------
// Per-cycle data
// ---------------------------------------------------------------------------

/// Inputs of one ramp channel for one cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RampInputs {
    /// Set point.
    pub setpoint: f64,
    /// Actual value (feedback), used by fly catch and the tracking window.
    pub actual: f64,
    /// FALSE: output = set point (bypass).
    pub enable: bool,
    /// Ramp to 0 with the quick stop rate.
    pub quick_stop: bool,
    /// Freeze the output.
    pub hold: bool,
    /// Rising edge: jump to the actual value (fly catch on demand).
    pub sync: bool,
}

impl Default for RampInputs {
    fn default() -> Self {
        RampInputs {
            setpoint: 0.0,
            actual: 0.0,
            enable: true,
            quick_stop: false,
            hold: false,
            sync: false,
        }
    }
}

/// What the ramp is doing (`State[]` output).
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RampState {
    /// Output equals the target.
    #[default]
    Reached = 0,
    /// Magnitude increasing (acceleration).
    Accelerating = 1,
    /// Magnitude decreasing (deceleration).
    Decelerating = 2,
    /// Quick stop active.
    QuickStop = 3,
    /// Hold input active.
    Held = 4,
    /// Output held back by the tracking window.
    Tracking = 5,
    /// Ramp disabled: output = set point.
    Bypass = 6,
    /// Set point is NaN / Inf: output held.
    InvalidSetpoint = 7,
}

/// Outputs of one ramp channel after one cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RampOutputs {
    /// Ramped value.
    pub value: f64,
    /// Ramped value in drive counts: value / max_value x max_count, clamped.
    pub counts: i16,
    /// TRUE when the output equals the target.
    pub ramp_over: bool,
    /// What the ramp is doing.
    pub state: RampState,
    /// Rate of change in this cycle, units/s (signed).
    pub rate: f64,
}

// ---------------------------------------------------------------------------
// Ramp
// ---------------------------------------------------------------------------

/// Longest cycle time used for one step; a longer pause does not create a jump.
const MAX_STEP_S: f64 = 1.0;

/// One ramp channel: settings plus state.
#[derive(Clone, Debug)]
pub struct Ramp {
    config: RampConfig,
    value: f64,
    /// Current signed rate (S-curve state), units/s.
    rate: f64,
    /// Rate for time-to-target mode, recalculated on a target change.
    target_rate: f64,
    last_target: Option<f64>,
    previous_enable: bool,
    previous_sync: bool,
    last_time_ms: Option<u32>,
}

impl Ramp {
    /// Creates a ramp starting at `initial_value`.
    pub fn new(config: RampConfig, initial_value: f64) -> Ramp {
        Ramp {
            config,
            value: if initial_value.is_finite() {
                initial_value
            } else {
                0.0
            },
            rate: 0.0,
            target_rate: 0.0,
            last_target: None,
            previous_enable: false,
            previous_sync: false,
            last_time_ms: None,
        }
    }

    /// Current output value.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Sets the output to a value (e.g. after a restart). Ignored if not finite.
    pub fn preset(&mut self, value: f64) {
        if value.is_finite() {
            self.value = value;
            self.rate = 0.0;
            self.last_target = None;
        }
    }

    /// Runs one cycle at LabVIEW tick `now_ms` (roll-over safe).
    pub fn step(&mut self, now_ms: u32, inputs: &RampInputs) -> RampOutputs {
        let dt = self.elapsed_s(now_ms);
        let (state, rate) = self.update(dt, inputs);
        RampOutputs {
            value: self.value,
            counts: self.counts(),
            ramp_over: matches!(state, RampState::Reached | RampState::Bypass),
            state,
            rate,
        }
    }

    fn elapsed_s(&mut self, now_ms: u32) -> f64 {
        let elapsed_ms = self
            .last_time_ms
            .map_or(0, |last| now_ms.wrapping_sub(last));
        self.last_time_ms = Some(now_ms);
        (f64::from(elapsed_ms) / 1000.0).min(MAX_STEP_S)
    }

    fn update(&mut self, dt: f64, inputs: &RampInputs) -> (RampState, f64) {
        let enable_edge = inputs.enable && !self.previous_enable;
        let sync_edge = inputs.sync && !self.previous_sync;
        self.previous_enable = inputs.enable;
        self.previous_sync = inputs.sync;
        let start_value = self.value;

        // 1. Disabled: bypass.
        if !inputs.enable {
            if inputs.setpoint.is_finite() {
                self.value = inputs.setpoint;
            }
            self.rate = 0.0;
            self.last_target = None;
            return (RampState::Bypass, 0.0);
        }

        // 2. Fly catch: start from the actual value.
        let catch = (enable_edge && self.config.fly_catch) || sync_edge;
        if catch && inputs.actual.is_finite() {
            self.value = inputs.actual;
            self.rate = 0.0;
            self.last_target = None;
        }

        // 3. Target.
        if !inputs.setpoint.is_finite() && !inputs.quick_stop {
            self.rate = 0.0;
            return (RampState::InvalidSetpoint, 0.0);
        }
        let target = if inputs.quick_stop {
            0.0
        } else {
            inputs.setpoint
        };

        // 4. Hold.
        if inputs.hold {
            self.rate = 0.0;
            return (RampState::Held, 0.0);
        }

        // 5. Rate.
        let remaining = target - self.value;
        let increasing_magnitude = moves_away_from_zero(self.value, target);
        let max_rate = self.max_rate(target, increasing_magnitude, inputs.quick_stop);

        // 6. Move.
        if remaining == 0.0 {
            self.rate = 0.0;
        } else if dt > 0.0 {
            let step = if self.config.jerk > 0.0 {
                self.s_curve_step(remaining, max_rate, dt)
            } else {
                remaining.signum() * max_rate * dt
            };
            let towards_target = step * remaining > 0.0;
            if !step.is_finite() || (towards_target && step.abs() >= remaining.abs()) {
                self.value = target;
                self.rate = 0.0;
            } else {
                self.value += step;
                if self.config.jerk == 0.0 {
                    self.rate = step / dt;
                }
            }
        }

        // 7. Tracking window: do not run ahead of a drive that cannot follow.
        //    Only the side towards the target is limited, so the window holds
        //    the ramp back but never pulls it forward faster than its rate.
        let mut tracking = false;
        if self.config.tracking_window > 0.0 && inputs.actual.is_finite() {
            let window = self.config.tracking_window;
            let limited = if target > inputs.actual {
                self.value.min(inputs.actual + window)
            } else if target < inputs.actual {
                self.value.max(inputs.actual - window)
            } else {
                self.value
            };
            if limited != self.value {
                self.value = limited;
                self.rate = 0.0;
                tracking = true;
            }
        }

        let rate = if dt > 0.0 {
            (self.value - start_value) / dt
        } else {
            0.0
        };
        let state = if self.value == target {
            RampState::Reached
        } else if tracking {
            RampState::Tracking
        } else if inputs.quick_stop {
            RampState::QuickStop
        } else if increasing_magnitude {
            RampState::Accelerating
        } else {
            RampState::Decelerating
        };
        (state, rate)
    }

    /// Maximum rate magnitude for this cycle (units/s).
    fn max_rate(&mut self, target: f64, increasing_magnitude: bool, quick_stop: bool) -> f64 {
        let config = self.config;
        let rate = if quick_stop {
            config.quick_stop_rate
        } else {
            let setting = if increasing_magnitude {
                config.acceleration
            } else {
                config.deceleration
            };
            match config.mode {
                RampTimeMode::Rate => setting,
                RampTimeMode::FullRange => config.max_value / setting,
                RampTimeMode::TimeToTarget => {
                    // New target: rate = distance / time, kept until the next change.
                    if self.last_target != Some(target) {
                        self.last_target = Some(target);
                        self.target_rate = (target - self.value).abs() / setting;
                    }
                    self.target_rate
                }
            }
        };
        // Time 0 gives an infinite rate (jump) unless the rate limit applies.
        rate.min(config.rate_limit)
    }

    /// S-curve: the rate changes by at most jerk x dt per cycle and is reduced
    /// in time to stop at the target.
    fn s_curve_step(&mut self, remaining: f64, max_rate: f64, dt: f64) -> f64 {
        let jerk = self.config.jerk;
        let direction = remaining.signum();
        let speed = self.rate * direction; // > 0: moving towards the target
                                           // Distance needed to stop when the rate drops by jerk x dt every cycle
                                           // (exact for discrete steps: v²/2j + v·dt/2).
        let moving = speed.max(0.0);
        let stopping_distance = moving * moving / (2.0 * jerk) + moving * dt / 2.0;

        let new_speed = if speed < 0.0 {
            // Moving away from the target (set point reversed): slow down first.
            speed + jerk * dt
        } else if remaining.abs() - speed * dt <= stopping_distance {
            // Close to the target: reduce the rate to stop there.
            speed - jerk * dt
        } else {
            speed + jerk * dt
        };
        let limited = new_speed.clamp(-max_rate, max_rate);
        // Never let a reduction stall the ramp short of the target.
        let speed = if limited <= 0.0 && speed >= 0.0 {
            (jerk * dt).min(max_rate)
        } else {
            limited
        };
        self.rate = speed * direction;
        self.rate * dt
    }

    /// Output scaled to drive counts, clamped, NaN-safe.
    fn counts(&self) -> i16 {
        let scaled = self.value / self.config.max_value * self.config.max_count;
        if !scaled.is_finite() {
            return 0;
        }
        // max_count <= 32767, so the clamped value fits an i16.
        scaled
            .round()
            .clamp(-self.config.max_count, self.config.max_count) as i16
    }
}

/// TRUE when going from `value` to `target` increases the magnitude
/// (acceleration); a zero crossing first decelerates to zero.
fn moves_away_from_zero(value: f64, target: f64) -> bool {
    let same_side = value == 0.0 || value.signum() == target.signum();
    same_side && target.abs() > value.abs()
}
