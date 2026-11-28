//! Analog position sensor support (SPEC.md section 15).
//!
//! Converts the raw sensor value (mA / V) to % of stroke, derives the
//! disengaged / engaged / mid signals, measures the speed and checks the
//! sensor faults: out of range, no movement and switch disagreement.

use crate::error::ErrorCode;
use crate::timer::Timer;
use crate::types::{Feedback, FeedbackCount, Target};

// ---------------------------------------------------------------------------
// C layout (must match lvactuator.h)
// ---------------------------------------------------------------------------

/// Sensor settings passed by LabVIEW. Only 32-bit fields: no padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LvaSensorConfig {
    /// 0 = switches only, 1 = sensor only, 2 = sensor + switches.
    pub feedback_source: u32,
    /// Raw value (mA / V) at 0 % stroke (disengaged).
    pub raw_at_disengaged: f32,
    /// Raw value at 100 % stroke (engaged). May be lower than `raw_at_disengaged`.
    pub raw_at_engaged: f32,
    /// Disengaged signal TRUE at or below this position (%).
    pub disengaged_limit_pct: f32,
    /// Engaged signal TRUE at or above this position (%).
    pub engaged_limit_pct: f32,
    /// Centre of the mid window (%), 3-position actuators only.
    pub mid_center_pct: f32,
    /// Mid signal TRUE within centre +/- this value (%).
    pub mid_window_pct: f32,
    /// Below this position (%) the sensor is out of range (e.g. broken wire).
    pub range_low_pct: f32,
    /// Above this position (%) the sensor is out of range.
    pub range_high_pct: f32,
    /// Out of range must last this long (ms) before the fault.
    pub out_of_range_delay_ms: u32,
    /// Minimum movement (%) expected within `no_movement_time_ms`.
    pub no_movement_distance_pct: f32,
    /// 0 = no-movement check disabled.
    pub no_movement_time_ms: u32,
    /// Source 2: switches and sensor must disagree this long (ms) before the fault.
    pub disagreement_delay_ms: u32,
    /// Bit 0 out of range, bit 1 no movement, bit 2 disagreement.
    pub sensor_fault_enable: u32,
}

// ---------------------------------------------------------------------------
// Validated settings
// ---------------------------------------------------------------------------

/// Which signals drive the actuator logic (SPEC.md 15.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackSource {
    /// Limit switches only; the sensor is ignored.
    SwitchesOnly,
    /// Signals derived from the sensor drive the logic.
    SensorOnly,
    /// Switches drive the logic; the sensor checks them.
    SensorAndSwitches,
}

/// Sensor fault code (`SensorFault[]` output, SPEC.md 15.5).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorFault {
    /// Sensor value outside the configured range.
    OutOfRange = 1,
    /// Output ON but the position does not change.
    NoMovement = 2,
    /// Limit switch and sensor signal differ (source 2).
    Disagreement = 3,
}

impl SensorFault {
    fn enable_bit(self) -> u32 {
        1 << (self as u32 - 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Validated sensor settings (SPEC.md 15.3).
pub struct SensorConfig {
    /// Which signals drive the actuator logic.
    pub source: FeedbackSource,
    raw_at_disengaged: f32,
    raw_span: f32,
    disengaged_limit_pct: f32,
    engaged_limit_pct: f32,
    mid_center_pct: f32,
    mid_window_pct: f32,
    range_low_pct: f32,
    range_high_pct: f32,
    out_of_range_delay_ms: u32,
    no_movement_distance_pct: f32,
    no_movement_time_ms: u32,
    disagreement_delay_ms: u32,
    fault_enable: u32,
    has_mid: bool,
}

impl SensorConfig {
    /// Checks the sensor settings (SPEC.md 15.3). `None` = switches only.
    pub fn from_raw(
        raw: &LvaSensorConfig,
        feedback_count: FeedbackCount,
    ) -> Result<Option<SensorConfig>, ErrorCode> {
        let source = match raw.feedback_source {
            0 => return Ok(None),
            1 => FeedbackSource::SensorOnly,
            2 => FeedbackSource::SensorAndSwitches,
            _ => return Err(ErrorCode::InvalidConfig),
        };

        let analog_values = [
            raw.raw_at_disengaged,
            raw.raw_at_engaged,
            raw.disengaged_limit_pct,
            raw.engaged_limit_pct,
            raw.mid_center_pct,
            raw.mid_window_pct,
            raw.range_low_pct,
            raw.range_high_pct,
            raw.no_movement_distance_pct,
        ];
        let has_mid = feedback_count == FeedbackCount::Three;
        let mid_low = raw.mid_center_pct - raw.mid_window_pct;
        let mid_high = raw.mid_center_pct + raw.mid_window_pct;

        let valid = feedback_count != FeedbackCount::None
            && analog_values.iter().all(|value| value.is_finite())
            && raw.raw_at_disengaged != raw.raw_at_engaged
            && 0.0 <= raw.disengaged_limit_pct
            && raw.disengaged_limit_pct < raw.engaged_limit_pct
            && raw.engaged_limit_pct <= 100.0
            && (!has_mid
                || (raw.mid_window_pct > 0.0
                    && mid_low > raw.disengaged_limit_pct
                    && mid_high < raw.engaged_limit_pct))
            && raw.range_low_pct < 0.0
            && raw.range_high_pct > 100.0
            && raw.no_movement_distance_pct > 0.0
            && raw.sensor_fault_enable <= 0b111;
        if !valid {
            return Err(ErrorCode::InvalidConfig);
        }

        Ok(Some(SensorConfig {
            source,
            raw_at_disengaged: raw.raw_at_disengaged,
            raw_span: raw.raw_at_engaged - raw.raw_at_disengaged,
            disengaged_limit_pct: raw.disengaged_limit_pct,
            engaged_limit_pct: raw.engaged_limit_pct,
            mid_center_pct: raw.mid_center_pct,
            mid_window_pct: raw.mid_window_pct,
            range_low_pct: raw.range_low_pct,
            range_high_pct: raw.range_high_pct,
            out_of_range_delay_ms: raw.out_of_range_delay_ms,
            no_movement_distance_pct: raw.no_movement_distance_pct,
            no_movement_time_ms: raw.no_movement_time_ms,
            disagreement_delay_ms: raw.disagreement_delay_ms,
            fault_enable: raw.sensor_fault_enable,
            has_mid,
        }))
    }

    /// Raw value to % of stroke (SPEC.md 15.4).
    fn percent_of_stroke(&self, raw: f32) -> f32 {
        (raw - self.raw_at_disengaged) / self.raw_span * 100.0
    }

    fn is_enabled(&self, fault: SensorFault) -> bool {
        self.fault_enable & fault.enable_bit() != 0
    }

    /// Disengaged / engaged / mid signals derived from the position.
    ///
    /// A signal that is TRUE stays TRUE until the position leaves its limit by
    /// more than `SIGNAL_HYSTERESIS_PCT`, so sensor noise at a limit does not
    /// make the signal flicker (SPEC.md 15.4).
    fn derive_feedback(&self, position_pct: f32, previous: Feedback) -> Feedback {
        let margin = |was_active: bool| {
            if was_active {
                SIGNAL_HYSTERESIS_PCT
            } else {
                0.0
            }
        };
        Feedback {
            disengaged: position_pct <= self.disengaged_limit_pct + margin(previous.disengaged),
            engaged: position_pct >= self.engaged_limit_pct - margin(previous.engaged),
            mid: self.has_mid
                && (position_pct - self.mid_center_pct).abs()
                    <= self.mid_window_pct + margin(previous.mid),
        }
    }
}

// ---------------------------------------------------------------------------
// Runtime state
// ---------------------------------------------------------------------------

/// Hysteresis of the derived signals, in % of stroke.
const SIGNAL_HYSTERESIS_PCT: f32 = 1.0;

/// Speed filter time constant (SPEC.md 15.6: "averaged over about 100 ms").
const SPEED_FILTER_MS: f32 = 100.0;

/// Result of one sensor evaluation.
#[derive(Clone, Copy, Debug)]
pub struct SensorReading {
    /// Signals for the actuator logic (derived or switches, by source).
    pub feedback: Feedback,
    /// Sensor fault detected in this cycle (already filtered by enable bits).
    pub fault: Option<SensorFault>,
}

/// The movement the actuator logic expects in this cycle.
#[derive(Clone, Copy, Debug)]
pub struct ExpectedMotion {
    /// Commanded target while a solenoid is driving towards it.
    pub driving_towards: Option<Target>,
}

#[derive(Clone, Copy, Debug)]
/// Runtime state of one actuator's position sensor.
pub struct SensorState {
    /// Validated settings.
    pub config: SensorConfig,
    /// Last scaled position in % (NaN when the raw value is not a number).
    pub position_pct: f32,
    /// Filtered speed in %/s, positive towards engaged.
    pub speed_pct_per_s: f32,
    previous: Option<(u32, f32)>,
    derived: Feedback,
    out_of_range_timer: Option<Timer>,
    disagreement_timer: Option<Timer>,
    /// Position at the last detected movement, and the timer since then.
    no_movement: Option<(f32, Timer)>,
}

impl SensorState {
    /// Creates the state for a newly configured sensor.
    pub fn new(config: SensorConfig) -> SensorState {
        SensorState {
            config,
            position_pct: 0.0,
            speed_pct_per_s: 0.0,
            previous: None,
            derived: Feedback::default(),
            out_of_range_timer: None,
            disagreement_timer: None,
            no_movement: None,
        }
    }

    /// Evaluates one cycle.
    pub fn update(
        &mut self,
        raw: f32,
        switches: Feedback,
        motion: ExpectedMotion,
        now_ms: u32,
    ) -> SensorReading {
        let config = self.config;
        let position_pct = if raw.is_finite() {
            config.percent_of_stroke(raw)
        } else {
            f32::NAN
        };
        self.update_speed(position_pct, now_ms);
        self.position_pct = position_pct;

        let in_range =
            position_pct >= config.range_low_pct && position_pct <= config.range_high_pct;
        let derived = if in_range {
            config.derive_feedback(position_pct, self.derived)
        } else {
            Feedback::default()
        };
        self.derived = derived;

        // All checks run every cycle (their timers must keep running); the
        // first enabled fault is reported.
        let detected = [
            self.check_out_of_range(in_range, now_ms),
            self.check_disagreement(in_range, derived, switches, now_ms),
            self.check_no_movement(in_range, derived, motion, now_ms),
        ];
        let fault = detected
            .into_iter()
            .flatten()
            .find(|&fault| config.is_enabled(fault));

        let feedback = match config.source {
            FeedbackSource::SensorOnly => derived,
            FeedbackSource::SwitchesOnly | FeedbackSource::SensorAndSwitches => switches,
        };
        SensorReading { feedback, fault }
    }

    fn update_speed(&mut self, position_pct: f32, now_ms: u32) {
        if let Some((previous_ms, previous_pct)) = self.previous {
            let dt_ms = now_ms.wrapping_sub(previous_ms) as f32;
            let instant = (position_pct - previous_pct) / dt_ms * 1000.0;
            if dt_ms > 0.0 && instant.is_finite() {
                let alpha = dt_ms / (SPEED_FILTER_MS + dt_ms);
                self.speed_pct_per_s += alpha * (instant - self.speed_pct_per_s);
            }
        }
        if !position_pct.is_finite() {
            self.speed_pct_per_s = 0.0;
        }
        self.previous = Some((now_ms, position_pct));
    }

    fn check_out_of_range(&mut self, in_range: bool, now_ms: u32) -> Option<SensorFault> {
        if in_range {
            self.out_of_range_timer = None;
            return None;
        }
        let timer = *self
            .out_of_range_timer
            .get_or_insert(Timer::start(now_ms, self.config.out_of_range_delay_ms));
        timer.is_expired(now_ms).then_some(SensorFault::OutOfRange)
    }

    fn check_disagreement(
        &mut self,
        in_range: bool,
        derived: Feedback,
        switches: Feedback,
        now_ms: u32,
    ) -> Option<SensorFault> {
        if self.config.source != FeedbackSource::SensorAndSwitches
            || !in_range
            || derived == switches
        {
            self.disagreement_timer = None;
            return None;
        }
        let timer = *self
            .disagreement_timer
            .get_or_insert(Timer::start(now_ms, self.config.disagreement_delay_ms));
        timer
            .is_expired(now_ms)
            .then_some(SensorFault::Disagreement)
    }

    /// No movement while a solenoid drives towards a target not yet reached.
    fn check_no_movement(
        &mut self,
        in_range: bool,
        derived: Feedback,
        motion: ExpectedMotion,
        now_ms: u32,
    ) -> Option<SensorFault> {
        let expecting_motion = self.config.no_movement_time_ms > 0
            && in_range
            && motion
                .driving_towards
                .is_some_and(|target| !derived.is_active(target));
        if !expecting_motion {
            self.no_movement = None;
            return None;
        }

        let position_pct = self.position_pct;
        let (reference_pct, timer) = *self.no_movement.get_or_insert((
            position_pct,
            Timer::start(now_ms, self.config.no_movement_time_ms),
        ));

        if (position_pct - reference_pct).abs() >= self.config.no_movement_distance_pct {
            // Moved far enough: restart the check from here.
            self.no_movement = Some((
                position_pct,
                Timer::start(now_ms, self.config.no_movement_time_ms),
            ));
            return None;
        }
        timer.is_expired(now_ms).then_some(SensorFault::NoMovement)
    }

    /// Clears timers after a reset or a new configuration.
    pub fn clear_checks(&mut self) {
        self.out_of_range_timer = None;
        self.disagreement_timer = None;
        self.no_movement = None;
    }
}
