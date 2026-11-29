//! Station configuration: the C layout passed by LabVIEW and its validation.
//!
//! The whole configuration is one LabVIEW cluster of **DBL only** (no padding, identical
//! on every platform). Whole-number settings (rig type, counts, flags) are DBL too.

use crate::error::ErrorCode;

/// Number of shaft slots per station (SPEC.md section 2).
pub const SHAFTS: usize = 8;
/// Maximum entries in the UUT gear table.
pub const MAX_GEARS: usize = 12;
/// Maximum ratios of one slave gearbox (SGB).
pub const MAX_SGB_GEARS: usize = 8;
/// Maximum moving-average length.
pub const MAX_AVERAGING: usize = 100;

// ---------------------------------------------------------------------------
// Shaft slots
// ---------------------------------------------------------------------------

/// Index of a shaft in every per-shaft array (SPEC.md section 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Shaft {
    /// Input of the unit under test (UUT).
    Ip = 0,
    /// Transmission output.
    Op = 1,
    /// Between the two transmissions of a back-to-back rig.
    Mid = 2,
    /// Front axle left.
    FaLh = 3,
    /// Front axle right.
    FaRh = 4,
    /// Rear axle left (left output of a single axle / transaxle).
    RaLh = 5,
    /// Rear axle right.
    RaRh = 6,
    /// Power take-off.
    Pto = 7,
}

// ---------------------------------------------------------------------------
// C layout (must match lvrigcalc.h)
// ---------------------------------------------------------------------------

/// Settings of one shaft: 29 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LrcShaftConfig {
    /// 0 = not available, 1 = RTS (rotary torque sensor), 2 = motor (drive) torque.
    pub torque_source: f64,
    /// +1 / -1: makes the power positive in the drive direction (SPEC.md section 2).
    pub torque_sign: f64,
    /// +1 / -1: makes the speed positive for forward rotation (reverse ratio negative).
    pub speed_sign: f64,
    /// 0 = no slave gearbox; 1 = single ratio; up to 8 ratios.
    pub sgb_count: f64,
    /// SGB ratios, i = n_motor / n_UUT.
    pub sgb_ratio: [f64; MAX_SGB_GEARS],
    /// SGB efficiency when power flows UUT -> motor (0.5..=1).
    pub sgb_eff_to_motor: [f64; MAX_SGB_GEARS],
    /// SGB efficiency when power flows motor -> UUT (0.5..=1).
    pub sgb_eff_to_uut: [f64; MAX_SGB_GEARS],
    /// Friction torque (Nm) subtracted from motor torque in the direction of rotation.
    pub friction_torque: f64,
}

/// Settings of one station: 40 DBL + 8 shafts x 29 DBL = 272 DBL.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LrcStationConfig {
    /// Rig type 1..=15 (SPEC.md section 3).
    pub rig_type: f64,
    /// 1 = PTO shaft used (rig types 8..=10).
    pub pto_present: f64,
    /// Number of entries in `gear_ratios` (0..=12).
    pub gear_count: f64,
    /// Transmission ratio per gear (reverse = negative).
    pub gear_ratios: [f64; MAX_GEARS],
    /// Ratio after the transmission (axle x AGB) used for gear detection; 0 = 1.
    pub downstream_ratio: f64,
    /// Expected n_IP / mean front wheel speed, 0 = no check.
    pub expected_front_ratio: f64,
    /// Expected n_IP / mean rear wheel speed, 0 = no check.
    pub expected_rear_ratio: f64,
    /// Expected n_IP / n_PTO, 0 = no check.
    pub expected_pto_ratio: f64,
    /// Gear detection / ratio window in % (> 0).
    pub ratio_tolerance_pct: f64,
    /// Below this speed (rpm) ratios are not valid.
    pub min_speed_rpm: f64,
    /// Below this input power (kW) efficiency is not valid.
    pub min_power_kw: f64,
    /// Moving average length 1..=100 (1 = off).
    pub averaging_samples: f64,
    /// Back-to-back: 1 = MID speed is measured (speed input of shaft MID).
    pub mid_speed_measured: f64,
    /// Back-to-back: ratio of transmission 1, used for the MID speed when not measured.
    pub b2b_first_ratio: f64,
    /// AGB 4x4 (rig 12, 15): rear share of the output power with the diff lock off, %.
    /// 0 = 70 %. With the diff lock on the expected share is 50 %.
    pub agb_rear_share_pct: f64,
    /// AGB 4x4: allowed deviation of the measured front / rear split, % points. 0 = 5.
    pub split_tolerance_pct: f64,
    /// Back-to-back: number of entries in `gear_ratios_2` (0..=12).
    pub gear_count_2: f64,
    /// Back-to-back: gear table of transmission 2 (`gear_ratios` is transmission 1).
    pub gear_ratios_2: [f64; MAX_GEARS],
    /// Settings per shaft, in shaft order.
    pub shafts: [LrcShaftConfig; SHAFTS],
}

// ---------------------------------------------------------------------------
// Validated configuration
// ---------------------------------------------------------------------------

/// Where the torque of a shaft comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TorqueSource {
    /// No torque value for this shaft.
    NotAvailable = 0,
    /// Rotary torque sensor at the UUT side.
    Rts = 1,
    /// Drive (motor) torque, corrected for friction and SGB.
    Motor = 2,
}

/// Validated settings of one shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaftConfig {
    /// Torque source.
    pub source: TorqueSource,
    /// Torque sign (+1 / -1).
    pub torque_sign: f64,
    /// Speed sign (+1 / -1).
    pub speed_sign: f64,
    /// Number of SGB ratios (0 = no SGB).
    pub sgb_count: usize,
    /// SGB ratios (n_motor / n_UUT).
    pub sgb_ratio: [f64; MAX_SGB_GEARS],
    /// SGB efficiency, power UUT -> motor.
    pub sgb_eff_to_motor: [f64; MAX_SGB_GEARS],
    /// SGB efficiency, power motor -> UUT.
    pub sgb_eff_to_uut: [f64; MAX_SGB_GEARS],
    /// Friction torque in Nm.
    pub friction_torque: f64,
}

/// Validated settings of one station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationConfig {
    /// Rig type 1..=15.
    pub rig_type: u8,
    /// PTO shaft used.
    pub pto_present: bool,
    /// Transmission gear table.
    pub gear_ratios: [f64; MAX_GEARS],
    /// Number of valid gear table entries.
    pub gear_count: usize,
    /// Ratio after the transmission (1 when not configured).
    pub downstream_ratio: f64,
    /// Expected front ratio, 0 = no check.
    pub expected_front_ratio: f64,
    /// Expected rear ratio, 0 = no check.
    pub expected_rear_ratio: f64,
    /// Expected PTO ratio, 0 = no check.
    pub expected_pto_ratio: f64,
    /// Ratio tolerance as a fraction (2 % = 0.02).
    pub tolerance: f64,
    /// Minimum speed in rpm.
    pub min_speed: f64,
    /// Minimum power in kW.
    pub min_power: f64,
    /// Moving average length.
    pub averaging: usize,
    /// MID speed is measured.
    pub mid_speed_measured: bool,
    /// Back-to-back: ratio of transmission 1 (0 = unknown).
    pub b2b_first_ratio: f64,
    /// AGB 4x4: expected rear share with the diff lock off, %.
    pub agb_rear_share_pct: f64,
    /// AGB 4x4: allowed split deviation, % points.
    pub split_tolerance_pct: f64,
    /// AGB 4x4: diff lock engaged (set at run time with `LRC_SetDiffLock`).
    pub diff_lock: bool,
    /// Back-to-back: gear table of transmission 2.
    pub gear_ratios_2: [f64; MAX_GEARS],
    /// Back-to-back: entries used in `gear_ratios_2`.
    pub gear_count_2: usize,
    /// Shaft settings.
    pub shafts: [ShaftConfig; SHAFTS],
}

impl StationConfig {
    /// Checks and converts the configuration received from LabVIEW.
    pub fn from_raw(raw: &LrcStationConfig) -> Result<StationConfig, ErrorCode> {
        let invalid = Err(ErrorCode::InvalidConfig);
        let rig_type = whole(raw.rig_type, 1, 15)? as u8;
        let gear_count = whole(raw.gear_count, 0, MAX_GEARS as i64)? as usize;
        let averaging = whole(raw.averaging_samples, 1, MAX_AVERAGING as i64)? as usize;
        let pto_present = flag(raw.pto_present)?;
        if pto_present && !(8..=10).contains(&rig_type) {
            return invalid;
        }
        let gear_count_2 = whole(raw.gear_count_2, 0, MAX_GEARS as i64)? as usize;
        let table_ok = |table: &[f64]| table.iter().all(|r| r.is_finite() && *r != 0.0);
        let gears_ok = table_ok(&raw.gear_ratios[..gear_count])
            && table_ok(&raw.gear_ratios_2[..gear_count_2]);
        let scalars = [
            raw.downstream_ratio,
            raw.expected_front_ratio,
            raw.expected_rear_ratio,
            raw.expected_pto_ratio,
            raw.b2b_first_ratio,
        ];
        let split_ok = (0.0..100.0).contains(&raw.agb_rear_share_pct)
            && (0.0..=50.0).contains(&raw.split_tolerance_pct);
        let scalars_ok = scalars.iter().all(|value| value.is_finite());
        let limits_ok = raw.ratio_tolerance_pct > 0.0
            && raw.ratio_tolerance_pct <= 50.0
            && raw.min_speed_rpm >= 0.0
            && raw.min_power_kw >= 0.0
            && raw.min_speed_rpm.is_finite()
            && raw.min_power_kw.is_finite();
        if !(gears_ok && scalars_ok && limits_ok && split_ok) {
            return invalid;
        }

        let mut shafts = [ShaftConfig::UNUSED; SHAFTS];
        for (slot, raw_shaft) in shafts.iter_mut().zip(&raw.shafts) {
            *slot = ShaftConfig::from_raw(raw_shaft)?;
        }

        Ok(StationConfig {
            rig_type,
            pto_present,
            gear_ratios: raw.gear_ratios,
            gear_count,
            downstream_ratio: if raw.downstream_ratio == 0.0 {
                1.0
            } else {
                raw.downstream_ratio
            },
            expected_front_ratio: raw.expected_front_ratio,
            expected_rear_ratio: raw.expected_rear_ratio,
            expected_pto_ratio: raw.expected_pto_ratio,
            tolerance: raw.ratio_tolerance_pct / 100.0,
            min_speed: raw.min_speed_rpm,
            min_power: raw.min_power_kw,
            averaging,
            mid_speed_measured: flag(raw.mid_speed_measured)?,
            b2b_first_ratio: raw.b2b_first_ratio,
            agb_rear_share_pct: default_if_zero(raw.agb_rear_share_pct, 70.0),
            split_tolerance_pct: default_if_zero(raw.split_tolerance_pct, 5.0),
            diff_lock: false,
            gear_ratios_2: raw.gear_ratios_2,
            gear_count_2,
            shafts,
        })
    }
}

impl ShaftConfig {
    const UNUSED: ShaftConfig = ShaftConfig {
        source: TorqueSource::NotAvailable,
        torque_sign: 1.0,
        speed_sign: 1.0,
        sgb_count: 0,
        sgb_ratio: [0.0; MAX_SGB_GEARS],
        sgb_eff_to_motor: [1.0; MAX_SGB_GEARS],
        sgb_eff_to_uut: [1.0; MAX_SGB_GEARS],
        friction_torque: 0.0,
    };

    fn from_raw(raw: &LrcShaftConfig) -> Result<ShaftConfig, ErrorCode> {
        let source = match whole(raw.torque_source, 0, 2)? {
            0 => TorqueSource::NotAvailable,
            1 => TorqueSource::Rts,
            _ => TorqueSource::Motor,
        };
        let sgb_count = whole(raw.sgb_count, 0, MAX_SGB_GEARS as i64)? as usize;
        let sign_ok = |sign: f64| sign == 1.0 || sign == -1.0;
        let efficiency_ok = |eff: &f64| (0.5..=1.0).contains(eff);
        let sgb_ok = raw.sgb_ratio[..sgb_count]
            .iter()
            .all(|ratio| ratio.is_finite() && *ratio > 0.0)
            && raw.sgb_eff_to_motor[..sgb_count].iter().all(efficiency_ok)
            && raw.sgb_eff_to_uut[..sgb_count].iter().all(efficiency_ok);
        if !(sign_ok(raw.torque_sign)
            && sign_ok(raw.speed_sign)
            && sgb_ok
            && raw.friction_torque.is_finite())
        {
            return Err(ErrorCode::InvalidConfig);
        }
        Ok(ShaftConfig {
            source,
            torque_sign: raw.torque_sign,
            speed_sign: raw.speed_sign,
            sgb_count,
            sgb_ratio: raw.sgb_ratio,
            sgb_eff_to_motor: raw.sgb_eff_to_motor,
            sgb_eff_to_uut: raw.sgb_eff_to_uut,
            friction_torque: raw.friction_torque,
        })
    }
}

/// `value`, or `default` when the setting is 0 (not set).
fn default_if_zero(value: f64, default: f64) -> f64 {
    if value == 0.0 {
        default
    } else {
        value
    }
}

/// A whole number within `min..=max` stored as DBL.
fn whole(value: f64, min: i64, max: i64) -> Result<i64, ErrorCode> {
    if value.is_finite() && value.fract() == 0.0 && (min as f64..=max as f64).contains(&value) {
        Ok(value as i64)
    } else {
        Err(ErrorCode::InvalidConfig)
    }
}

/// 0 or 1 stored as DBL.
fn flag(value: f64) -> Result<bool, ErrorCode> {
    Ok(whole(value, 0, 1)? == 1)
}

// ---------------------------------------------------------------------------
// Rig layouts
// ---------------------------------------------------------------------------

/// Which shafts a rig type uses (SPEC.md section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RigLayout {
    /// Output shafts used for P_out (in shaft order).
    pub outputs: &'static [Shaft],
    /// Front output shafts: wheels LH + RH, or the single AGB front output (FA_LH slot).
    pub front: &'static [Shaft],
    /// Rear output shafts: wheels LH + RH, or the single AGB rear output (RA_LH slot).
    pub rear: &'static [Shaft],
    /// A transmission is part of the UUT (gear detection makes sense).
    pub transmission: bool,
    /// Back-to-back rig.
    pub back_to_back: bool,
    /// The AGB splits the power between front and rear output (rig 12, 15).
    pub agb_split: bool,
}

impl RigLayout {
    /// Layout of a rig type; the PTO is added when `pto_present`.
    pub fn of(rig_type: u8) -> RigLayout {
        use Shaft::*;
        const NONE: &[Shaft] = &[];
        const FRONT: &[Shaft] = &[FaLh, FaRh];
        const REAR: &[Shaft] = &[RaLh, RaRh];
        const BOTH: &[Shaft] = &[FaLh, FaRh, RaLh, RaRh];
        const AGB_4X4: &[Shaft] = &[FaLh, RaLh];
        let (outputs, front, rear, transmission) = match rig_type {
            1 | 2 | 11 => (&[Op][..], NONE, NONE, true), // 11: AGB 4x2, single output
            3..=5 | 9 | 14 => (REAR, NONE, REAR, true),  // 14: with AGB
            6 => (REAR, NONE, REAR, false),
            7 => (FRONT, FRONT, NONE, false),
            8 | 13 => (FRONT, FRONT, NONE, true), // 13: with AGB
            10 | 15 => (BOTH, FRONT, REAR, true), // 15: with AGB
            _ => (AGB_4X4, &[FaLh][..], &[RaLh][..], true), // 12: AGB 4x4, front + rear output
        };
        RigLayout {
            outputs,
            front,
            rear,
            transmission,
            back_to_back: rig_type == 2,
            agb_split: rig_type == 12 || rig_type == 15,
        }
    }
}
