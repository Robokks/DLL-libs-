//! Test rig calculation for one station and one cycle (SPEC.md section 6).
//!
//! Order:
//! 1. SGB gear per shaft (selected, single, or detected from the gear table).
//! 2. Shaft torque, speed and power at the UUT side (friction, sign, SGB).
//! 3. Input / output power, losses, power flow mode, efficiency.
//! 4. Back-to-back: efficiency per transmission (MID torque) or estimate.
//! 5. Ratios, gear detection, ratio errors.
//! 6. Differential speed, torque / power split, PTO share, torque ratio.
//!
//! No result is ever NaN or infinite: an output that cannot be calculated is 0
//! and its valid flag is 0.

use crate::config::{
    RigLayout, Shaft, ShaftConfig, StationConfig, TorqueSource, MAX_GEARS, SHAFTS,
};

/// kW per (Nm x rpm).
const KW_PER_NM_RPM: f64 = 2.0 * std::f64::consts::PI / 60.0 / 1000.0;
/// Efficiencies outside 0..100 % by more than this are flagged implausible.
const PLAUSIBILITY_MARGIN_PCT: f64 = 1e-9;

// ---------------------------------------------------------------------------
// Inputs and outputs
// ---------------------------------------------------------------------------

/// Measured values of one shaft for one cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShaftInput {
    /// Speed at the measuring point (motor side when an SGB is fitted), rpm.
    pub speed: f64,
    /// Drive (motor) torque, Nm.
    pub motor_torque: f64,
    /// Rotary torque sensor value, Nm.
    pub rts_torque: f64,
    /// Selected SGB gear 1..=8; 0 = single ratio / detect.
    pub sgb_gear: f64,
}

/// Values of one shaft at the UUT side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShaftResult {
    /// Torque at the UUT, Nm.
    pub torque: f64,
    /// Speed at the UUT (with speed sign), rpm.
    pub speed: f64,
    /// Power, kW (positive in the drive direction, SPEC.md section 2).
    pub power: f64,
    /// Torque source used: 0 none, 1 RTS, 2 motor.
    pub source: u8,
    /// SGB gear used (1..=8), 0 = no SGB.
    pub sgb_gear_used: u8,
    /// Torque and speed available and finite.
    pub available: bool,
    /// Speed available and finite (ratios need speed only).
    pub speed_available: bool,
}

/// Results of one station: a LabVIEW cluster of 29 DBL (flags 0 / 1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LrcResult {
    /// Input power, kW.
    pub power_in: f64,
    /// Sum of output power, kW.
    pub power_out: f64,
    /// Losses, kW (P_in - P_out).
    pub power_loss: f64,
    /// Overall efficiency, %.
    pub efficiency: f64,
    /// 1 = efficiency valid.
    pub efficiency_valid: f64,
    /// 1 = efficiency within 0..100 %.
    pub efficiency_plausible: f64,
    /// 0 idle, 1 drive, 2 coast / brake.
    pub flow_mode: f64,
    /// Back-to-back: efficiency of transmission 1, %.
    pub efficiency_1: f64,
    /// Back-to-back: efficiency of transmission 2, %.
    pub efficiency_2: f64,
    /// Back-to-back: 1 = efficiency_1 / _2 estimated as sqrt(total).
    pub efficiency_estimated: f64,
    /// 1 = all speeds for the ratios above the minimum speed.
    pub ratio_valid: f64,
    /// n_IP / mean output speed.
    pub ratio_overall: f64,
    /// Detected gear (index in the gear table, 1..=12), 0 = none.
    pub detected_gear: f64,
    /// Error of the overall ratio against the detected gear, %.
    pub gear_ratio_error: f64,
    /// n_IP / mean front wheel speed.
    pub ratio_front: f64,
    /// Error against the expected front ratio, %.
    pub ratio_front_error: f64,
    /// n_IP / mean rear wheel speed.
    pub ratio_rear: f64,
    /// Error against the expected rear ratio, %.
    pub ratio_rear_error: f64,
    /// n_IP / n_PTO.
    pub ratio_pto: f64,
    /// Error against the expected PTO ratio, %.
    pub ratio_pto_error: f64,
    /// Front axle n_LH - n_RH, rpm.
    pub diff_speed_front: f64,
    /// Rear axle n_LH - n_RH, rpm.
    pub diff_speed_rear: f64,
    /// Front axle left torque share, %.
    pub split_left_front: f64,
    /// Rear axle left torque share, %.
    pub split_left_rear: f64,
    /// Front power share of front + rear, %.
    pub split_front: f64,
    /// PTO power, kW.
    pub pto_power: f64,
    /// PTO power as % of input power.
    pub pto_share: f64,
    /// Output torque sum / input torque (UUT side, without PTO).
    pub torque_ratio: f64,
    /// Back-to-back: ratio of transmission 1, n_IP / n_MID.
    pub ratio_t1: f64,
    /// Back-to-back: ratio of transmission 2, n_OP / n_MID (driven from its output).
    pub ratio_t2: f64,
    /// Back-to-back: detected gear of transmission 2 (table 2 index 1..=12), 0 = none.
    pub detected_gear_2: f64,
    /// Back-to-back: gear ratio error of transmission 2, %.
    pub gear_ratio_error_2: f64,
    /// AGB 4x4: expected front power share, % (50 with diff lock, else 100 - rear share).
    pub expected_split_front: f64,
    /// AGB 4x4: measured - expected front share, % points.
    pub split_error: f64,
    /// AGB 4x4: 0 = not checked, 1 = split within tolerance, 2 = outside tolerance.
    pub split_check: f64,
    /// 1 = station configured and calculated.
    pub configured: f64,
}

// ---------------------------------------------------------------------------
// Station calculation
// ---------------------------------------------------------------------------

/// Calculates one station. `inputs` are already averaged.
pub fn calculate(
    config: &StationConfig,
    inputs: &[ShaftInput; SHAFTS],
) -> ([ShaftResult; SHAFTS], LrcResult) {
    let layout = RigLayout::of(config.rig_type);
    let mut result = LrcResult {
        configured: 1.0,
        ..LrcResult::default()
    };

    // 1-2. Shafts at the UUT side.
    let targets = ratio_targets(config, &layout);
    let ip = shaft_result(config, Shaft::Ip, &inputs[Shaft::Ip as usize], None, &[]);
    let mut shafts = [ShaftResult::default(); SHAFTS];
    shafts[Shaft::Ip as usize] = ip;
    for &shaft in layout.outputs.iter().chain(used_extras(config, &layout)) {
        let index = shaft as usize;
        shafts[index] = shaft_result(config, shaft, &inputs[index], Some(&ip), targets.as_slice());
    }

    // 3. Power, mode, efficiency.
    let power_out: f64 = output_shafts(config, &layout)
        .map(|s| shafts[s as usize].power)
        .sum();
    let all_available =
        ip.available && output_shafts(config, &layout).all(|s| shafts[s as usize].available);
    result.power_in = finite(ip.power);
    result.power_out = finite(power_out);
    result.power_loss = finite(ip.power - power_out);
    result.flow_mode = if !ip.available || ip.power.abs() < config.min_power.max(f64::MIN_POSITIVE)
    {
        0.0
    } else if ip.power > 0.0 {
        1.0
    } else {
        2.0
    };
    if all_available && result.flow_mode != 0.0 {
        let efficiency = efficiency_pct(ip.power, power_out, result.flow_mode, config.min_power);
        if let Some(efficiency) = efficiency {
            result.efficiency = efficiency;
            result.efficiency_valid = 1.0;
            let plausible =
                (-PLAUSIBILITY_MARGIN_PCT..=100.0 + PLAUSIBILITY_MARGIN_PCT).contains(&efficiency);
            result.efficiency_plausible = f64::from(u8::from(plausible));
        }
    }

    // 4. Back-to-back.
    if layout.back_to_back {
        back_to_back(config, inputs, &shafts, &mut result);
    }

    // 5. Ratios and gear detection.
    ratios(config, &layout, &shafts, &mut result);

    // 6. Differential, split, PTO, torque ratio.
    split(config, &layout, &shafts, &mut result);

    (shafts, result)
}

/// Shafts used besides IP and the rig outputs (PTO, MID).
fn used_extras(config: &StationConfig, layout: &RigLayout) -> &'static [Shaft] {
    match (config.pto_present, layout.back_to_back) {
        (true, _) => &[Shaft::Pto],
        (false, true) => &[Shaft::Mid],
        _ => &[],
    }
}

/// Output shafts counted in P_out (rig outputs plus PTO). No allocation.
fn output_shafts<'a>(
    config: &StationConfig,
    layout: &'a RigLayout,
) -> impl Iterator<Item = Shaft> + 'a {
    let pto = config.pto_present.then_some(Shaft::Pto);
    layout.outputs.iter().copied().chain(pto)
}

/// Overall ratios the SGB gear detection may match: gear table x downstream
/// ratio, plus the expected front / rear / PTO ratios. Fixed size, no allocation.
struct RatioTargets {
    values: [f64; MAX_GEARS + 3],
    count: usize,
}

impl RatioTargets {
    fn as_slice(&self) -> &[f64] {
        &self.values[..self.count]
    }
}

fn ratio_targets(config: &StationConfig, layout: &RigLayout) -> RatioTargets {
    let mut targets = RatioTargets {
        values: [0.0; MAX_GEARS + 3],
        count: 0,
    };
    let mut push = |value: f64| {
        if value != 0.0 && value.is_finite() {
            targets.values[targets.count] = value;
            targets.count += 1;
        }
    };
    if layout.transmission {
        for ratio in &config.gear_ratios[..config.gear_count] {
            push(ratio * config.downstream_ratio);
        }
    }
    push(config.expected_front_ratio);
    push(config.expected_rear_ratio);
    push(config.expected_pto_ratio);
    targets
}

/// Torque, speed and power of one shaft at the UUT side (SPEC.md 6.1, 6.2).
fn shaft_result(
    config: &StationConfig,
    shaft: Shaft,
    input: &ShaftInput,
    ip: Option<&ShaftResult>,
    targets: &[f64],
) -> ShaftResult {
    let settings = &config.shafts[shaft as usize];
    let gear = sgb_gear(settings, input, ip, targets);
    let ratio = gear.map_or(1.0, |g| settings.sgb_ratio[g]);
    let speed_available = input.speed.is_finite();
    let raw_speed = if speed_available { input.speed } else { 0.0 };
    let uut_speed = raw_speed / ratio;

    let raw_torque = match settings.source {
        TorqueSource::NotAvailable => None,
        TorqueSource::Rts => Some(input.rts_torque),
        TorqueSource::Motor => {
            Some(input.motor_torque - settings.friction_torque * raw_speed.signum())
        }
    }
    .filter(|torque| torque.is_finite());

    let mut result = ShaftResult {
        speed: finite(settings.speed_sign * uut_speed),
        source: settings.source as u8,
        sgb_gear_used: gear.map_or(0, |g| g as u8 + 1),
        speed_available,
        ..ShaftResult::default()
    };
    let Some(raw_torque) = raw_torque.filter(|_| speed_available) else {
        return result;
    };

    let signed = settings.torque_sign * raw_torque;
    let torque = match (settings.source, gear) {
        // Motor torque through an SGB: ratio and efficiency by power direction.
        (TorqueSource::Motor, Some(g)) => {
            let into_uut = signed * raw_speed >= 0.0;
            let into_uut = if shaft == Shaft::Ip {
                into_uut
            } else {
                !into_uut
            };
            if into_uut {
                signed * ratio * settings.sgb_eff_to_uut[g]
            } else {
                signed * ratio / settings.sgb_eff_to_motor[g]
            }
        }
        // RTS sits at the UUT side; no SGB torque correction.
        _ => signed,
    };
    result.torque = finite(torque);
    result.power = finite(torque * uut_speed * KW_PER_NM_RPM);
    result.available = true;
    result
}

/// SGB gear index (0-based) of a shaft, `None` without SGB.
fn sgb_gear(
    settings: &ShaftConfig,
    input: &ShaftInput,
    ip: Option<&ShaftResult>,
    targets: &[f64],
) -> Option<usize> {
    if settings.sgb_count == 0 {
        return None;
    }
    let selected = input.sgb_gear;
    if selected.is_finite() && selected >= 1.0 && selected <= settings.sgb_count as f64 {
        return Some(selected as usize - 1);
    }
    if settings.sgb_count == 1 {
        return Some(0);
    }
    // Detect: the SGB gear whose UUT speed best matches an expected overall ratio.
    let ip_speed = ip.map_or(0.0, |ip| ip.speed);
    let best = (0..settings.sgb_count)
        .filter_map(|g| {
            let shaft_speed = settings.speed_sign * input.speed / settings.sgb_ratio[g];
            let ratio = ip_speed / shaft_speed;
            targets
                .iter()
                .map(|target| ((ratio - target) / target).abs())
                .filter(|error| error.is_finite())
                .min_by(f64::total_cmp)
                .map(|error| (g, error))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    Some(best.map_or(0, |(g, _)| g))
}

/// Efficiency in % for drive (P_out / P_in) or coast (P_in / P_out).
fn efficiency_pct(power_in: f64, power_out: f64, flow_mode: f64, min_power: f64) -> Option<f64> {
    let value = if flow_mode == 1.0 {
        power_out / power_in
    } else {
        if power_out.abs() < min_power.max(f64::MIN_POSITIVE) {
            return None;
        }
        power_in / power_out
    };
    Some(value * 100.0).filter(|v| v.is_finite())
}

/// Back-to-back efficiency per transmission (SPEC.md 6.5).
fn back_to_back(
    config: &StationConfig,
    inputs: &[ShaftInput; SHAFTS],
    shafts: &[ShaftResult; SHAFTS],
    result: &mut LrcResult,
) {
    let ip = &shafts[Shaft::Ip as usize];
    let mid = &shafts[Shaft::Mid as usize];
    let mid_speed = if config.mid_speed_measured {
        mid.speed_available
            .then_some(inputs[Shaft::Mid as usize].speed)
    } else if config.b2b_first_ratio != 0.0 && ip.speed_available {
        Some(inputs[Shaft::Ip as usize].speed / config.b2b_first_ratio)
    } else {
        None
    };
    let mid_power = mid_speed
        .filter(|_| mid.available)
        .map(|speed| mid.torque * speed * KW_PER_NM_RPM)
        .filter(|p| p.is_finite() && p.abs() >= config.min_power.max(f64::MIN_POSITIVE));

    if result.efficiency_valid == 1.0 {
        let power_out = result.power_out;
        if let Some(mid_power) = mid_power {
            let (first, second) = if result.flow_mode == 1.0 {
                (mid_power / ip.power, power_out / mid_power)
            } else {
                (ip.power / mid_power, mid_power / power_out)
            };
            result.efficiency_1 = finite(first * 100.0);
            result.efficiency_2 = finite(second * 100.0);
        } else if result.efficiency > 0.0 {
            let each = (result.efficiency / 100.0).sqrt() * 100.0;
            result.efficiency_1 = each;
            result.efficiency_2 = each;
            result.efficiency_estimated = 1.0;
        }
    }
}

/// Ratios, gear detection and ratio errors (SPEC.md 6.6).
fn ratios(
    config: &StationConfig,
    layout: &RigLayout,
    shafts: &[ShaftResult; SHAFTS],
    result: &mut LrcResult,
) {
    let speed = |s: Shaft| shafts[s as usize].speed;
    let ok = |s: Shaft| {
        shafts[s as usize].speed_available
            && shafts[s as usize].speed.abs() >= config.min_speed.max(f64::MIN_POSITIVE)
    };
    let ip_speed = speed(Shaft::Ip);
    let outputs_ok = ok(Shaft::Ip) && layout.outputs.iter().all(|&s| ok(s));
    result.ratio_valid = f64::from(u8::from(outputs_ok));
    if !outputs_ok {
        return;
    }

    let mean = |list: &[Shaft]| list.iter().map(|&s| speed(s)).sum::<f64>() / list.len() as f64;
    let ratio = |n_out: f64| finite(ip_speed / n_out);
    let error = |actual: f64, expected: f64| {
        if expected == 0.0 {
            0.0
        } else {
            finite((actual - expected) / expected * 100.0)
        }
    };

    result.ratio_overall = ratio(mean(layout.outputs));
    if !layout.front.is_empty() {
        result.ratio_front = ratio(mean(layout.front));
        result.ratio_front_error = error(result.ratio_front, config.expected_front_ratio);
    }
    if !layout.rear.is_empty() {
        result.ratio_rear = ratio(mean(layout.rear));
        result.ratio_rear_error = error(result.ratio_rear, config.expected_rear_ratio);
    }
    if config.pto_present && ok(Shaft::Pto) {
        result.ratio_pto = ratio(speed(Shaft::Pto));
        result.ratio_pto_error = error(result.ratio_pto, config.expected_pto_ratio);
    }

    // Gear detection: closest gear table entry within the tolerance.
    if layout.back_to_back {
        back_to_back_gears(config, shafts, result);
    } else if layout.transmission {
        let table = &config.gear_ratios[..config.gear_count];
        if let Some((gear, error)) = detect_gear(table, config, result.ratio_overall) {
            result.detected_gear = gear;
            result.gear_ratio_error = error;
        }
    }
}

/// Closest entry of `table` (x downstream ratio) to `measured` within the tolerance:
/// (gear number 1.., error %).
fn detect_gear(table: &[f64], config: &StationConfig, measured: f64) -> Option<(f64, f64)> {
    table
        .iter()
        .enumerate()
        .map(|(index, gear)| {
            let target = gear * config.downstream_ratio;
            (index, (measured - target) / target)
        })
        .filter(|(_, relative)| relative.is_finite() && relative.abs() <= config.tolerance)
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map(|(index, relative)| (index as f64 + 1.0, finite(relative * 100.0)))
}

/// Back-to-back (SPEC.md 6.5): the transmissions are coupled output to output at MID.
/// Transmission 1 = n_IP / n_MID (gear table 1), transmission 2 = n_OP / n_MID
/// (gear table 2). MID speed is measured, or n_IP / `b2b_first_ratio`.
fn back_to_back_gears(
    config: &StationConfig,
    shafts: &[ShaftResult; SHAFTS],
    result: &mut LrcResult,
) {
    let (ip, mid, op) = (
        &shafts[Shaft::Ip as usize],
        &shafts[Shaft::Mid as usize],
        &shafts[Shaft::Op as usize],
    );
    let mid_speed = if config.mid_speed_measured {
        mid.speed_available.then_some(mid.speed)
    } else if config.b2b_first_ratio != 0.0 {
        Some(ip.speed / config.b2b_first_ratio)
    } else {
        None
    };
    let Some(mid_speed) = mid_speed.filter(|n| n.abs() >= config.min_speed.max(f64::MIN_POSITIVE))
    else {
        return;
    };
    result.ratio_t1 = finite(ip.speed / mid_speed);
    result.ratio_t2 = finite(op.speed / mid_speed);
    let table_1 = &config.gear_ratios[..config.gear_count];
    if let Some((gear, error)) = detect_gear(table_1, config, result.ratio_t1) {
        result.detected_gear = gear;
        result.gear_ratio_error = error;
    }
    let table_2 = &config.gear_ratios_2[..config.gear_count_2];
    if let Some((gear, error)) = detect_gear(table_2, config, result.ratio_t2) {
        result.detected_gear_2 = gear;
        result.gear_ratio_error_2 = error;
    }
}

/// Differential speed, torque / power split, PTO share, torque ratio (SPEC.md 6.6).
fn split(
    config: &StationConfig,
    layout: &RigLayout,
    shafts: &[ShaftResult; SHAFTS],
    result: &mut LrcResult,
) {
    let get = |s: Shaft| &shafts[s as usize];
    let left_share = |left: Shaft, right: Shaft| {
        let (l, r) = (get(left), get(right));
        let total = l.torque + r.torque;
        if l.available && r.available && total.abs() > f64::EPSILON {
            finite(l.torque / total * 100.0)
        } else {
            0.0
        }
    };
    // Differential speed and left share only where there are two wheels.
    if let [left, right] = *layout.front {
        result.diff_speed_front = finite(get(left).speed - get(right).speed);
        result.split_left_front = left_share(left, right);
    }
    if let [left, right] = *layout.rear {
        result.diff_speed_rear = finite(get(left).speed - get(right).speed);
        result.split_left_rear = left_share(left, right);
    }
    if !layout.front.is_empty() && !layout.rear.is_empty() {
        let power = |list: &[Shaft]| list.iter().map(|&s| get(s).power).sum::<f64>();
        let (front, rear) = (power(layout.front), power(layout.rear));
        let all = layout.outputs.iter().all(|&s| get(s).available);
        if all && (front + rear).abs() > f64::EPSILON {
            result.split_front = finite(front / (front + rear) * 100.0);
        }
    }
    if config.pto_present && get(Shaft::Pto).available {
        result.pto_power = get(Shaft::Pto).power;
        if result.flow_mode != 0.0 {
            result.pto_share = finite(result.pto_power / result.power_in * 100.0);
        }
    }
    let ip = get(Shaft::Ip);
    let out_ok = layout.outputs.iter().all(|&s| get(s).available);
    if ip.available && out_ok && ip.torque.abs() > f64::EPSILON {
        let out: f64 = layout.outputs.iter().map(|&s| get(s).torque).sum();
        result.torque_ratio = finite(out / ip.torque);
    }
    if layout.agb_split {
        agb_split_check(config, layout, shafts, result);
    }
}

/// AGB 4x4: compares the measured front power share with the expected split
/// (diff lock on 50 / 50, off = configured rear share). SPEC.md 6.7.
fn agb_split_check(
    config: &StationConfig,
    layout: &RigLayout,
    shafts: &[ShaftResult; SHAFTS],
    result: &mut LrcResult,
) {
    result.expected_split_front = if config.diff_lock {
        50.0
    } else {
        100.0 - config.agb_rear_share_pct
    };
    let measured = layout.outputs.iter().all(|&s| shafts[s as usize].available)
        && result.flow_mode != 0.0
        && result.power_out.abs() > f64::EPSILON;
    if measured {
        result.split_error = finite(result.split_front - result.expected_split_front);
        result.split_check = if result.split_error.abs() <= config.split_tolerance_pct {
            1.0
        } else {
            2.0
        };
    }
}

/// Replaces NaN / infinity by 0 (no invalid number ever leaves the DLL).
fn finite(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}
