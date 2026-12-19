//! Configuration cluster from LabVIEW, its validation, and the position table
//! geometry (SPEC.md sections 2, 3 and 6).
//!
//! All values are DBL so the cluster has no padding on any platform.

use crate::error::ErrorCode;

/// Rows in the position table: gears 1..=12, R1, R2, N-L, N-H.
pub const ROWS: usize = 16;
/// Maximum curve points per gear and between the neutrals.
pub const MAX_CURVE: usize = 4;
/// Row of reverse R1.
pub const ROW_R1: usize = 12;
/// Row of reverse R2.
pub const ROW_R2: usize = 13;
/// Row of neutral low.
pub const ROW_NEUTRAL_LOW: usize = 14;
/// Row of neutral high.
pub const ROW_NEUTRAL_HIGH: usize = 15;
/// Torque limit phases: disengage, select, engage, homing, manual.
pub const PHASES: usize = 5;
/// Positions known to the validated configuration: the 16 table rows plus the
/// default neutral N-D (from the `neutral_default_*` settings, not a table row).
pub const POSITIONS: usize = ROWS + 1;
/// Position index of the default neutral N-D (output `position_index` / GetPath row = 17).
pub const ROW_NEUTRAL_DEFAULT: usize = ROWS;
/// Range value "default / none": input `target_range` with gear 0 selects N-D;
/// output `current_range` while at N-D.
pub const RANGE_DEFAULT: f64 = 2.0;

/// Homing X / Y target and end position (setting `home_mode`, SPEC.md 5.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeMode {
    /// 0: X / Y to home X / Y, then engage at the neutral of the last range.
    HomeXy = 0,
    /// 1: X / Y to the neutral of the last range, engage there.
    LastRangeNeutral = 1,
    /// 2: X / Y to the default neutral N-D, engage there (needs N-D enabled).
    DefaultNeutral = 2,
}

/// Movement phase (index into the torque limit table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Gear → gate neutral.
    Disengage = 0,
    /// Across the gate / neutral to neutral.
    Select = 1,
    /// Gate neutral → gear.
    Engage = 2,
    /// Homing moves.
    Homing = 3,
    /// Manual move.
    Manual = 4,
}

/// A point in robot coordinates, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// X axis.
    pub x: f64,
    /// Y axis.
    pub y: f64,
    /// Z axis (0 = gripper lifted).
    pub z: f64,
}

impl Point {
    /// Point from an array [x, y, z].
    pub fn from_array(values: [f64; 3]) -> Point {
        Point {
            x: values[0],
            y: values[1],
            z: values[2],
        }
    }

    /// As an array [x, y, z].
    pub fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// True when every axis differs by at most `tolerance`.
    pub fn same_as(self, other: Point, tolerance: f64) -> bool {
        self.to_array()
            .iter()
            .zip(other.to_array())
            .all(|(a, b)| (a - b).abs() <= tolerance)
    }
}

/// One table row as received from LabVIEW: 15 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RgsRow {
    /// 1 = this position exists on the gearbox.
    pub enabled: f64,
    /// 0 = low range, 1 = high range.
    pub range: f64,
    /// Engaged position X, mm.
    pub x: f64,
    /// Engaged position Y, mm.
    pub y: f64,
    /// Engaged position Z, mm.
    pub z: f64,
    /// Curve points used, 0..=4.
    pub curve_count: f64,
    /// Curve points from the gate neutral towards the gear: x0, y0, x1, y1, ...
    pub curve: [f64; 2 * MAX_CURVE],
    /// Engage speed of this gear, mm/s; 0 = common engage speed.
    pub engage_speed: f64,
}

/// Configuration cluster: 293 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RgsConfig {
    /// Shift axis: 0 = X (select = Y), 1 = Y (select = X).
    pub shift_axis: f64,
    /// Position table (section 3).
    pub rows: [RgsRow; ROWS],
    /// Points between N-L and N-H used, 0..=4.
    pub neutral_curve_count: f64,
    /// Points from N-L towards N-H: x0, y0, x1, y1, ...
    pub neutral_curve: [f64; 2 * MAX_CURVE],
    /// Disengage speed, mm/s.
    pub speed_disengage: f64,
    /// Select speed, mm/s.
    pub speed_select: f64,
    /// Common engage speed, mm/s.
    pub speed_engage: f64,
    /// Maximum speed per axis X, Y, Z, mm/s.
    pub max_speed: [f64; 3],
    /// Step timeout, ms.
    pub step_timeout_ms: f64,
    /// Manual move speed, mm/s.
    pub manual_speed: f64,
    /// Software limit minimum X, Y, Z, mm.
    pub limit_min: [f64; 3],
    /// Software limit maximum X, Y, Z, mm.
    pub limit_max: [f64; 3],
    /// Torque limit per phase (disengage, select, engage, homing, manual) and axis; 0 = not monitored.
    pub torque_limit: [f64; PHASES * 3],
    /// Torque above the limit for this long makes the step blocked, ms.
    pub torque_filter_ms: f64,
    /// Torque unit for display: 0 = % of rated torque, 1 = Nm.
    pub torque_unit: f64,
    /// Retries per phase, 0..=10.
    pub retry_count: f64,
    /// Wait before a retry, ms.
    pub retry_delay_ms: f64,
    /// Speed of a retried phase, % of the phase speed (1..=100).
    pub retry_speed_pct: f64,
    /// Manual → Auto: 0 = homing required, 1 = continue from a matched table position.
    pub manual_to_auto: f64,
    /// Homing: 0 = X / Y to home X / Y below, 1 = neutral of the last range,
    /// 2 = default neutral N-D (needs `neutral_default_enabled` = 1).
    pub home_mode: f64,
    /// Home position X, mm.
    pub home_x: f64,
    /// Home position Y, mm.
    pub home_y: f64,
    /// Homing speed, mm/s.
    pub homing_speed: f64,
    /// 1 = the default neutral N-D exists (gear 0 + range 2), 0 = not used.
    pub neutral_default_enabled: f64,
    /// Default neutral N-D position X, mm.
    pub neutral_default_x: f64,
    /// Default neutral N-D position Y, mm.
    pub neutral_default_y: f64,
    /// Default neutral N-D position Z (gripper engaged), mm.
    pub neutral_default_z: f64,
}

/// One validated table row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    /// Position exists.
    pub enabled: bool,
    /// High range.
    pub high: bool,
    /// Engaged position.
    pub point: Point,
    /// Curve points (x, y) from the gate neutral towards the gear.
    pub curve: [(f64, f64); MAX_CURVE],
    /// Curve points used.
    pub curve_count: usize,
    /// Engage speed, mm/s (0 = common).
    pub engage_speed: f64,
}

/// Validated configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Shift axis is Y (else X).
    pub shift_is_y: bool,
    /// Position table, plus the default neutral N-D at `ROW_NEUTRAL_DEFAULT`
    /// (enabled only when configured; no range, never has curve points).
    pub rows: [Row; POSITIONS],
    /// Points from N-L towards N-H.
    pub neutral_curve: [(f64, f64); MAX_CURVE],
    /// Neutral curve points used.
    pub neutral_curve_count: usize,
    /// Phase speeds: disengage, select, engage, mm/s.
    pub speed: [f64; 3],
    /// Maximum speed per axis, mm/s.
    pub max_speed: [f64; 3],
    /// Step timeout, ms.
    pub step_timeout_ms: u32,
    /// Manual speed, mm/s.
    pub manual_speed: f64,
    /// Software limits.
    pub limit_min: [f64; 3],
    /// Software limits.
    pub limit_max: [f64; 3],
    /// Torque limit [phase][axis].
    pub torque_limit: [[f64; 3]; PHASES],
    /// Torque filter, ms.
    pub torque_filter_ms: u32,
    /// Retries per phase.
    pub retry_count: u32,
    /// Retry delay, ms.
    pub retry_delay_ms: u32,
    /// Retry speed factor (0..=1].
    pub retry_factor: f64,
    /// Manual → Auto continues from a matched position (else homing required).
    pub manual_to_auto_match: bool,
    /// Homing X / Y target and end position.
    pub home_mode: HomeMode,
    /// Home X / Y.
    pub home_xy: (f64, f64),
    /// Homing speed, mm/s.
    pub homing_speed: f64,
}

impl Config {
    /// Checks and converts the configuration received from LabVIEW.
    pub fn from_raw(raw: &RgsConfig) -> Result<Config, ErrorCode> {
        let invalid = Err(ErrorCode::InvalidConfig);
        let positive = |v: f64| v.is_finite() && v > 0.0;
        let non_negative = |v: f64| v.is_finite() && v >= 0.0;

        let mut rows = [Row::default(); POSITIONS];
        for (index, (row, raw_row)) in rows.iter_mut().zip(&raw.rows).enumerate() {
            *row = Row::from_raw(raw_row)?;
            // The neutrals always exist and belong to their own range.
            if index == ROW_NEUTRAL_LOW || index == ROW_NEUTRAL_HIGH {
                row.enabled = true;
                row.high = index == ROW_NEUTRAL_HIGH;
                row.curve_count = 0;
            }
        }
        let (neutral_curve, neutral_curve_count) =
            curve_points(&raw.neutral_curve, raw.neutral_curve_count)?;
        let neutral_default = Point {
            x: raw.neutral_default_x,
            y: raw.neutral_default_y,
            z: raw.neutral_default_z,
        };
        if !neutral_default.to_array().iter().all(|v| v.is_finite()) {
            return invalid;
        }
        rows[ROW_NEUTRAL_DEFAULT] = Row {
            enabled: flag(raw.neutral_default_enabled)?,
            point: neutral_default,
            ..Row::default()
        };

        let speed = [raw.speed_disengage, raw.speed_select, raw.speed_engage];
        let limits_ok = (0..3).all(|axis| {
            raw.limit_min[axis].is_finite()
                && raw.limit_max[axis].is_finite()
                && raw.limit_min[axis] < raw.limit_max[axis]
        });
        let all_ok = speed.iter().all(|&v| positive(v))
            && raw.max_speed.iter().all(|&v| positive(v))
            && positive(raw.step_timeout_ms)
            && positive(raw.manual_speed)
            && positive(raw.homing_speed)
            && limits_ok
            && raw.torque_limit.iter().all(|&v| non_negative(v))
            && non_negative(raw.torque_filter_ms)
            && non_negative(raw.retry_delay_ms)
            && (1.0..=100.0).contains(&raw.retry_speed_pct)
            && raw.home_x.is_finite()
            && raw.home_y.is_finite();
        if !all_ok {
            return invalid;
        }
        let mut torque_limit = [[0.0; 3]; PHASES];
        for (phase, limits) in torque_limit.iter_mut().enumerate() {
            limits.copy_from_slice(&raw.torque_limit[phase * 3..phase * 3 + 3]);
        }
        flag(raw.torque_unit)?;
        let home_mode = match whole(raw.home_mode, 0, 2)? {
            0 => HomeMode::HomeXy,
            1 => HomeMode::LastRangeNeutral,
            _ => HomeMode::DefaultNeutral,
        };
        let default_enabled = rows[ROW_NEUTRAL_DEFAULT].enabled;
        if home_mode == HomeMode::DefaultNeutral && !default_enabled {
            return invalid;
        }
        let config = Config {
            shift_is_y: flag(raw.shift_axis)?,
            rows,
            neutral_curve,
            neutral_curve_count,
            speed,
            max_speed: raw.max_speed,
            step_timeout_ms: milliseconds(raw.step_timeout_ms),
            manual_speed: raw.manual_speed,
            limit_min: raw.limit_min,
            limit_max: raw.limit_max,
            torque_limit,
            torque_filter_ms: milliseconds(raw.torque_filter_ms),
            retry_count: whole(raw.retry_count, 0, 10)? as u32,
            retry_delay_ms: milliseconds(raw.retry_delay_ms),
            retry_factor: raw.retry_speed_pct / 100.0,
            manual_to_auto_match: flag(raw.manual_to_auto)?,
            home_mode,
            home_xy: (raw.home_x, raw.home_y),
            homing_speed: raw.homing_speed,
        };
        // The default neutral must be reachable: inside the software limits.
        if default_enabled && !config.inside_limits(neutral_default) {
            return invalid;
        }
        Ok(config)
    }

    /// Shift and select coordinates of a point.
    pub fn shift_select(&self, point: Point) -> (f64, f64) {
        if self.shift_is_y {
            (point.y, point.x)
        } else {
            (point.x, point.y)
        }
    }

    /// Point from shift / select coordinates and Z.
    pub fn from_shift_select(&self, shift: f64, select: f64, z: f64) -> Point {
        if self.shift_is_y {
            Point {
                x: select,
                y: shift,
                z,
            }
        } else {
            Point {
                x: shift,
                y: select,
                z,
            }
        }
    }

    /// Row of the neutral of a range.
    pub fn neutral_row(high: bool) -> usize {
        if high {
            ROW_NEUTRAL_HIGH
        } else {
            ROW_NEUTRAL_LOW
        }
    }

    /// Gate neutral point of a row: its select coordinate, the shift coordinate and
    /// Z of the neutral of its range (section 3).
    pub fn gate_neutral(&self, row: usize) -> Point {
        let neutral = self.rows[Config::neutral_row(self.rows[row].high)].point;
        let (neutral_shift, _) = self.shift_select(neutral);
        let (_, select) = self.shift_select(self.rows[row].point);
        self.from_shift_select(neutral_shift, select, neutral.z)
    }

    /// Table row of a gear ID and range: 1..=12 → gear, -1 / -2 → reverse,
    /// 0 → neutral of the range. `None` for an invalid ID.
    pub fn row_of(gear_id: f64, high: bool) -> Option<usize> {
        if gear_id.fract() != 0.0 {
            None
        } else if (1.0..=12.0).contains(&gear_id) {
            Some(gear_id as usize - 1)
        } else if gear_id == -1.0 {
            Some(ROW_R1)
        } else if gear_id == -2.0 {
            Some(ROW_R2)
        } else if gear_id == 0.0 {
            Some(Config::neutral_row(high))
        } else {
            None
        }
    }

    /// Gear ID of a row (inverse of `row_of`).
    pub fn gear_id(row: usize) -> f64 {
        match row {
            ROW_R1 => -1.0,
            ROW_R2 => -2.0,
            ROW_NEUTRAL_LOW | ROW_NEUTRAL_HIGH | ROW_NEUTRAL_DEFAULT => 0.0,
            gear => gear as f64 + 1.0,
        }
    }

    /// Enabled position (table row or N-D) whose point matches `point` within
    /// `tolerance` per axis; the table rows come first.
    pub fn match_row(&self, point: Point, tolerance: [f64; 3]) -> Option<usize> {
        self.rows.iter().position(|row| {
            row.enabled
                && row
                    .point
                    .to_array()
                    .iter()
                    .zip(point.to_array())
                    .zip(tolerance)
                    .all(|((a, b), t)| (a - b).abs() <= t)
        })
    }

    /// True when `point` is inside the software limits.
    pub fn inside_limits(&self, point: Point) -> bool {
        point
            .to_array()
            .iter()
            .enumerate()
            .all(|(axis, v)| (self.limit_min[axis]..=self.limit_max[axis]).contains(v))
    }
}

impl Row {
    fn from_raw(raw: &RgsRow) -> Result<Row, ErrorCode> {
        let (curve, curve_count) = curve_points(&raw.curve, raw.curve_count)?;
        let point_ok = [raw.x, raw.y, raw.z].iter().all(|v| v.is_finite());
        if !point_ok || !(raw.engage_speed.is_finite() && raw.engage_speed >= 0.0) {
            return Err(ErrorCode::InvalidConfig);
        }
        Ok(Row {
            enabled: flag(raw.enabled)?,
            high: flag(raw.range)?,
            point: Point {
                x: raw.x,
                y: raw.y,
                z: raw.z,
            },
            curve,
            curve_count,
            engage_speed: raw.engage_speed,
        })
    }
}

fn curve_points(
    raw: &[f64; 2 * MAX_CURVE],
    count: f64,
) -> Result<([(f64, f64); MAX_CURVE], usize), ErrorCode> {
    let count = whole(count, 0, MAX_CURVE as i64)? as usize;
    let mut points = [(0.0, 0.0); MAX_CURVE];
    for (index, point) in points.iter_mut().enumerate().take(count) {
        *point = (raw[2 * index], raw[2 * index + 1]);
        if !(point.0.is_finite() && point.1.is_finite()) {
            return Err(ErrorCode::InvalidConfig);
        }
    }
    Ok((points, count))
}

/// A whole number within `min..=max` stored as DBL.
fn whole(value: f64, min: i64, max: i64) -> Result<i64, ErrorCode> {
    if value.fract() == 0.0 && (min as f64..=max as f64).contains(&value) {
        Ok(value as i64)
    } else {
        Err(ErrorCode::InvalidConfig)
    }
}

/// A 0 / 1 flag stored as DBL.
fn flag(value: f64) -> Result<bool, ErrorCode> {
    Ok(whole(value, 0, 1)? == 1)
}

fn milliseconds(value: f64) -> u32 {
    value.min(u32::MAX as f64) as u32
}
