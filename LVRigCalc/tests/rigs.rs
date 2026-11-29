//! LVRigCalc tests: the worked examples of SPEC.md section 8 and one test per
//! rule, for every rig type, plus a randomized test.

use lvrigcalc::calc::{calculate, LrcResult, ShaftInput, ShaftResult};
use lvrigcalc::config::{LrcShaftConfig, LrcStationConfig, Shaft, StationConfig, SHAFTS};
use lvrigcalc::error::ErrorCode;

const NONE: f64 = 0.0;
const RTS: f64 = 1.0;
const MOTOR: f64 = 2.0;

fn shaft(source: f64) -> LrcShaftConfig {
    LrcShaftConfig {
        torque_source: source,
        torque_sign: 1.0,
        speed_sign: 1.0,
        sgb_count: 0.0,
        sgb_ratio: [0.0; 8],
        sgb_eff_to_motor: [1.0; 8],
        sgb_eff_to_uut: [1.0; 8],
        friction_torque: 0.0,
    }
}

/// Station of a rig type: every shaft RTS, a 6-speed + reverse gear table.
/// Power in kW from torque (Nm) and speed (rpm).
fn p(torque: f64, speed: f64) -> f64 {
    torque * speed * std::f64::consts::TAU / 60.0 / 1000.0
}

fn station(rig_type: f64) -> LrcStationConfig {
    let mut gear_ratios = [0.0; 12];
    gear_ratios[..7].copy_from_slice(&[12.0, 8.0, 4.0, 2.8, 1.5, 1.0, -10.0]);
    LrcStationConfig {
        rig_type,
        pto_present: 0.0,
        gear_count: 7.0,
        gear_ratios,
        downstream_ratio: 0.0,
        expected_front_ratio: 0.0,
        expected_rear_ratio: 0.0,
        expected_pto_ratio: 0.0,
        ratio_tolerance_pct: 2.0,
        min_speed_rpm: 50.0,
        min_power_kw: 0.5,
        averaging_samples: 1.0,
        mid_speed_measured: 0.0,
        b2b_first_ratio: 0.0,
        agb_rear_share_pct: 0.0,
        split_tolerance_pct: 0.0,
        gear_count_2: 0.0,
        gear_ratios_2: [0.0; 12],
        shafts: [shaft(RTS); SHAFTS],
    }
}

/// Speed and RTS torque per shaft (motor torque = same value).
fn measure(values: &[(Shaft, f64, f64)]) -> [ShaftInput; SHAFTS] {
    let mut inputs = [ShaftInput::default(); SHAFTS];
    for &(shaft, speed, torque) in values {
        inputs[shaft as usize] = ShaftInput {
            speed,
            motor_torque: torque,
            rts_torque: torque,
            sgb_gear: 0.0,
        };
    }
    inputs
}

fn run(
    raw: &LrcStationConfig,
    inputs: &[ShaftInput; SHAFTS],
) -> ([ShaftResult; SHAFTS], LrcResult) {
    let config = StationConfig::from_raw(raw).expect("valid config");
    calculate(&config, inputs)
}

fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= tolerance
}

macro_rules! assert_near {
    ($actual:expr, $expected:expr, $tol:expr) => {
        assert!(
            near($actual, $expected, $tol),
            "{} = {} (expected {})",
            stringify!($actual),
            $actual,
            $expected
        )
    };
}

use Shaft::*;

// ---------------------------------------------------------------------------
// Worked examples (SPEC.md section 8)
// ---------------------------------------------------------------------------

#[test]
fn transmission_drive_example() {
    let (shafts, r) = run(
        &station(1.0),
        &measure(&[(Ip, 2000.0, 300.0), (Op, 500.0, 1150.0)]),
    );
    assert_near!(r.power_in, 62.83, 0.01);
    assert_near!(r.power_out, 60.21, 0.01);
    assert_near!(r.power_loss, 2.62, 0.01);
    assert_near!(r.efficiency, 95.83, 0.01);
    assert_eq!(
        (r.efficiency_valid, r.efficiency_plausible, r.flow_mode),
        (1.0, 1.0, 1.0)
    );
    assert_near!(r.ratio_overall, 4.0, 1e-9);
    assert_eq!(r.detected_gear, 3.0, "table entry 4.00 is gear 3");
    assert_near!(r.torque_ratio, 1150.0 / 300.0, 1e-9);
    assert_eq!(shafts[Op as usize].source, 1);
}

#[test]
fn transmission_coast_uses_inverse_efficiency() {
    // Power flows from the output back to the input: both powers negative.
    let (_, r) = run(
        &station(1.0),
        &measure(&[(Ip, 2000.0, -191.0), (Op, 500.0, -811.7)]),
    );
    assert_eq!(r.flow_mode, 2.0);
    assert_near!(r.efficiency, r.power_in / r.power_out * 100.0, 1e-9);
    assert!(
        r.efficiency > 90.0 && r.efficiency < 100.0,
        "{}",
        r.efficiency
    );
}

#[test]
fn back_to_back_without_mid_sensor_estimates_each_transmission() {
    let mut config = station(2.0);
    config.shafts[Mid as usize] = shaft(NONE);
    // P_in 50 kW, P_out 45.125 kW
    let torque_in = 50.0 / (1000.0 * std::f64::consts::TAU / 60.0 / 1000.0);
    let torque_out = 45.125 / (1000.0 * std::f64::consts::TAU / 60.0 / 1000.0);
    let (_, r) = run(
        &config,
        &measure(&[(Ip, 1000.0, torque_in), (Op, 1000.0, torque_out)]),
    );
    assert_near!(r.efficiency, 90.25, 1e-9);
    assert_near!(r.efficiency_1, 95.0, 1e-9);
    assert_near!(r.efficiency_2, 95.0, 1e-9);
    assert_eq!(r.efficiency_estimated, 1.0);
}

#[test]
fn back_to_back_with_mid_sensor_gives_each_transmission() {
    let mut config = station(2.0);
    config.mid_speed_measured = 1.0;
    let (_, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 300.0),
            (Mid, 500.0, 1140.0),
            (Op, 2000.0, 270.0),
        ]),
    );
    assert_near!(
        r.efficiency_1,
        p(1140.0, 500.0) / p(300.0, 2000.0) * 100.0,
        1e-9
    );
    assert_near!(
        r.efficiency_2,
        p(270.0, 2000.0) / p(1140.0, 500.0) * 100.0,
        1e-9
    );
    assert_eq!(r.efficiency_estimated, 0.0);
}

#[test]
fn back_to_back_mid_speed_from_first_ratio() {
    let mut config = station(2.0);
    config.b2b_first_ratio = 4.0;
    let (_, r) = run(
        &config,
        &measure(&[(Ip, 2000.0, 300.0), (Mid, 0.0, 1140.0), (Op, 2000.0, 270.0)]),
    );
    assert_eq!(r.efficiency_estimated, 0.0);
    assert!(r.efficiency_1 > 90.0 && r.efficiency_1 < 100.0);
}

#[test]
fn back_to_back_output_to_output_detects_each_transmission_gear() {
    // T1 in gear 3 (4.0): IP 2000 -> MID 500. T2 (own table) in gear 2 (2.5), driven
    // from its output: OP = MID x 2.5 = 1250 rpm.
    let mut config = station(2.0);
    config.mid_speed_measured = 1.0;
    config.gear_count_2 = 3.0;
    config.gear_ratios_2[..3].copy_from_slice(&[5.0, 2.5, 1.0]);
    let (_, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 300.0),
            (Mid, 500.0, 1140.0),
            (Op, 1250.0, 410.0),
        ]),
    );
    assert_near!(r.ratio_t1, 4.0, 1e-9);
    assert_near!(r.ratio_t2, 2.5, 1e-9);
    assert_eq!((r.detected_gear, r.detected_gear_2), (3.0, 2.0));
    assert_near!(r.ratio_overall, 1.6, 1e-9);
    assert_near!(
        r.efficiency_1,
        p(1140.0, 500.0) / p(300.0, 2000.0) * 100.0,
        1e-9
    );
    assert_near!(
        r.efficiency_2,
        p(410.0, 1250.0) / p(1140.0, 500.0) * 100.0,
        1e-9
    );
}

#[test]
fn back_to_back_gear_2_outside_tolerance_and_mid_below_min_speed() {
    let mut config = station(2.0);
    config.mid_speed_measured = 1.0;
    config.gear_count_2 = 1.0;
    config.gear_ratios_2[0] = 2.5;
    let (_, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 300.0),
            (Mid, 500.0, 1140.0),
            (Op, 1400.0, 380.0),
        ]),
    );
    assert_eq!(
        (r.detected_gear, r.detected_gear_2),
        (3.0, 0.0),
        "2.8 is 12 % off 2.5"
    );
    let (_, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 300.0),
            (Mid, 10.0, 1140.0),
            (Op, 1250.0, 380.0),
        ]),
    );
    assert_eq!(
        (r.ratio_t1, r.detected_gear),
        (0.0, 0.0),
        "MID below minimum speed"
    );
}

#[test]
fn rear_axle_with_sgb_and_motor_torque_example() {
    let mut config = station(6.0);
    config.shafts[Ip as usize] = shaft(RTS);
    for wheel in [RaLh, RaRh] {
        let s = &mut config.shafts[wheel as usize];
        *s = shaft(MOTOR);
        s.sgb_count = 1.0;
        s.sgb_ratio[0] = 3.0;
        s.sgb_eff_to_motor[0] = 0.97;
    }
    let (shafts, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 330.0),
            (RaLh, 1500.0, 200.0),
            (RaRh, 1500.0, 200.0),
        ]),
    );
    assert_near!(shafts[RaLh as usize].torque, 618.6, 0.05);
    assert_near!(shafts[RaLh as usize].speed, 500.0, 1e-9);
    assert_near!(shafts[RaLh as usize].power, 32.39, 0.01);
    assert_eq!(shafts[RaLh as usize].sgb_gear_used, 1);
    assert_near!(r.power_in, 69.12, 0.01);
    assert_near!(r.efficiency, 93.7, 0.05);
    assert_near!(r.ratio_rear, 4.0, 1e-9);
    assert_eq!(r.diff_speed_rear, 0.0);
    assert_near!(r.split_left_rear, 50.0, 1e-9);
    assert_eq!(r.detected_gear, 0.0, "pure axle rig: no gear detection");
}

#[test]
fn sgb_efficiency_follows_power_direction() {
    let mut config = station(1.0);
    let s = &mut config.shafts[Op as usize];
    *s = shaft(MOTOR);
    s.sgb_count = 1.0;
    s.sgb_ratio[0] = 2.0;
    s.sgb_eff_to_motor[0] = 0.95;
    s.sgb_eff_to_uut[0] = 0.90;
    let (drive, _) = run(
        &config,
        &measure(&[(Ip, 1000.0, 100.0), (Op, 500.0, 100.0)]),
    );
    assert_near!(drive[Op as usize].torque, 100.0 * 2.0 / 0.95, 1e-9);
    let (coast, _) = run(
        &config,
        &measure(&[(Ip, 1000.0, -100.0), (Op, 500.0, -100.0)]),
    );
    assert_near!(coast[Op as usize].torque, -100.0 * 2.0 * 0.90, 1e-9);
}

#[test]
fn multi_ratio_sgb_selected_or_detected() {
    let mut config = station(1.0);
    let s = &mut config.shafts[Op as usize];
    s.sgb_count = 2.0;
    s.sgb_ratio[0] = 1.0;
    s.sgb_ratio[1] = 2.5;
    // OP motor at 1250 rpm; with SGB 2.5 the UUT turns at 500 rpm -> ratio 4.0 (gear 3).
    let mut inputs = measure(&[(Ip, 2000.0, 300.0), (Op, 1250.0, 1100.0)]);
    let (shafts, r) = run(&config, &inputs);
    assert_eq!(shafts[Op as usize].sgb_gear_used, 2, "detected");
    assert_eq!(r.detected_gear, 3.0);
    inputs[Op as usize].sgb_gear = 1.0;
    let (shafts, _) = run(&config, &inputs);
    assert_eq!(shafts[Op as usize].sgb_gear_used, 1, "selected");
}

#[test]
fn transmission_with_agb_4x2_two_motors() {
    let mut config = station(11.0);
    config.downstream_ratio = 2.0; // AGB ratio
    let (shafts, r) = run(
        &config,
        &measure(&[(Ip, 2000.0, 300.0), (Op, 250.0, 2300.0)]),
    );
    assert_near!(r.ratio_overall, 8.0, 1e-9);
    assert_eq!(r.detected_gear, 3.0, "8 / AGB 2 = gear ratio 4.0");
    assert_near!(
        r.efficiency,
        p(2300.0, 250.0) / p(300.0, 2000.0) * 100.0,
        1e-9
    );
    assert_eq!((r.ratio_rear, r.split_left_rear), (0.0, 0.0));
    assert_eq!(shafts[RaLh as usize], ShaftResult::default());
}

#[test]
fn transmission_with_agb_4x4_three_motors() {
    let mut config = station(12.0);
    config.downstream_ratio = 2.0; // AGB ratio
    config.expected_front_ratio = 8.0;
    config.expected_rear_ratio = 8.0;
    let (shafts, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 400.0),
            (FaLh, 250.0, 1100.0), // front AGB output
            (RaLh, 250.0, 1900.0), // rear AGB output
            (FaRh, 250.0, 999.0),  // not used
            (RaRh, 250.0, 999.0),  // not used
        ]),
    );
    assert_eq!(shafts[FaRh as usize], ShaftResult::default());
    assert_eq!(shafts[RaRh as usize], ShaftResult::default());
    assert_near!(r.ratio_overall, 8.0, 1e-9);
    assert_eq!(r.detected_gear, 3.0);
    assert_near!(r.ratio_front, 8.0, 1e-9);
    assert_eq!(r.ratio_rear_error, 0.0);
    assert_near!(r.split_front, 1100.0 / (1100.0 + 1900.0) * 100.0, 1e-9);
    assert_eq!((r.diff_speed_front, r.split_left_front), (0.0, 0.0));
    assert_near!(r.power_out, p(3000.0, 250.0), 1e-9);
    assert_near!(r.torque_ratio, 3000.0 / 400.0, 1e-9);
}

#[test]
fn transmission_with_agb_and_front_and_rear_axle_five_motors() {
    let mut config = station(15.0);
    config.downstream_ratio = 4.0; // AGB x axle
    config.expected_front_ratio = 16.0;
    config.expected_rear_ratio = 16.0;
    let (_, r) = run(
        &config,
        &measure(&[
            (Ip, 2000.0, 400.0),
            (FaLh, 125.0, 1100.0),
            (FaRh, 125.0, 1100.0),
            (RaLh, 125.0, 1700.0),
            (RaRh, 125.0, 1700.0),
        ]),
    );
    assert_near!(r.ratio_overall, 16.0, 1e-9);
    assert_eq!(r.detected_gear, 3.0, "16 / downstream 4 = gear ratio 4.0");
    assert_near!(r.ratio_front, 16.0, 1e-9);
    assert_near!(r.split_left_rear, 50.0, 1e-9);
    assert_near!(r.split_front, 1100.0 / (1100.0 + 1700.0) * 100.0, 1e-9);
}

#[test]
fn agb_split_diff_lock_off_expects_70_rear() {
    // Rear 2100 Nm, front 900 Nm at the same speed -> front share 30 %.
    let inputs = measure(&[
        (Ip, 2000.0, 400.0),
        (FaLh, 250.0, 900.0),
        (RaLh, 250.0, 2100.0),
    ]);
    let (_, r) = run(&station(12.0), &inputs);
    assert_near!(r.split_front, 30.0, 1e-9);
    assert_eq!(r.expected_split_front, 30.0);
    assert_near!(r.split_error, 0.0, 1e-9);
    assert_eq!(r.split_check, 1.0);
}

#[test]
fn agb_split_diff_lock_on_expects_50_50() {
    let mut config = StationConfig::from_raw(&station(15.0)).unwrap();
    config.diff_lock = true;
    let inputs = measure(&[
        (Ip, 2000.0, 400.0),
        (FaLh, 125.0, 800.0),
        (FaRh, 125.0, 800.0),
        (RaLh, 125.0, 1600.0),
        (RaRh, 125.0, 1600.0),
    ]);
    let (_, r) = calculate(&config, &inputs);
    assert_eq!(r.expected_split_front, 50.0);
    assert_near!(r.split_error, 100.0 / 3.0 - 50.0, 1e-9);
    assert_eq!(r.split_check, 2.0, "33 / 67 is outside 50 / 50 +- 5");
}

#[test]
fn agb_split_setting_and_other_rigs() {
    let mut raw = station(12.0);
    raw.agb_rear_share_pct = 60.0;
    raw.split_tolerance_pct = 2.0;
    let inputs = measure(&[
        (Ip, 2000.0, 400.0),
        (FaLh, 250.0, 1200.0),
        (RaLh, 250.0, 1800.0),
    ]);
    let (_, r) = run(&raw, &inputs);
    assert_eq!((r.expected_split_front, r.split_check), (40.0, 1.0));
    // Rig 10 has no AGB split check.
    let (_, r) = run(&station(10.0), &measure(&[(Ip, 2000.0, 400.0)]));
    assert_eq!((r.expected_split_front, r.split_check), (0.0, 0.0));
    raw.agb_rear_share_pct = 100.0;
    assert!(StationConfig::from_raw(&raw).is_err());
}

#[test]
fn pto_is_rejected_on_agb_rigs_11_to_15() {
    for rig in [11.0, 12.0, 13.0, 14.0, 15.0] {
        let mut config = station(rig);
        config.pto_present = 1.0;
        assert_eq!(
            StationConfig::from_raw(&config).err(),
            Some(ErrorCode::InvalidConfig)
        );
    }
}

#[test]
fn five_motor_rig_without_pto_ignores_the_pto_shaft() {
    let (shafts, r) = run(
        &station(10.0),
        &measure(&[
            (Ip, 2000.0, 400.0),
            (FaLh, 125.0, 1400.0),
            (FaRh, 125.0, 1400.0),
            (RaLh, 125.0, 1400.0),
            (RaRh, 125.0, 1400.0),
            (Pto, 1000.0, 999.0),
        ]),
    );
    assert_eq!(shafts[Pto as usize], ShaftResult::default());
    assert_eq!((r.pto_power, r.ratio_pto), (0.0, 0.0));
    assert_near!(r.split_front, 50.0, 1e-9);
}

// ---------------------------------------------------------------------------
// Validity rules
// ---------------------------------------------------------------------------

#[test]
fn missing_torque_makes_efficiency_invalid() {
    let mut config = station(1.0);
    config.shafts[Op as usize] = shaft(NONE);
    let (shafts, r) = run(
        &config,
        &measure(&[(Ip, 2000.0, 300.0), (Op, 500.0, 1150.0)]),
    );
    assert_eq!(r.efficiency_valid, 0.0);
    assert_eq!(r.efficiency, 0.0);
    assert_eq!(shafts[Op as usize].source, 0);
    assert_near!(r.ratio_overall, 4.0, 1e-9);
}

#[test]
fn low_power_is_idle_and_low_speed_has_no_ratio() {
    let (_, r) = run(
        &station(1.0),
        &measure(&[(Ip, 40.0, 10.0), (Op, 10.0, 38.0)]),
    );
    assert_eq!(r.flow_mode, 0.0);
    assert_eq!(r.efficiency_valid, 0.0);
    assert_eq!(r.ratio_valid, 0.0);
    assert_eq!(r.ratio_overall, 0.0);
}

#[test]
fn ratio_outside_tolerance_detects_no_gear() {
    let (_, r) = run(
        &station(1.0),
        &measure(&[(Ip, 2000.0, 300.0), (Op, 560.0, 1000.0)]),
    );
    assert_eq!(
        r.detected_gear, 0.0,
        "ratio 3.57 is not within 2 % of any gear"
    );
}

#[test]
fn reverse_gear_has_a_negative_ratio() {
    let mut config = station(1.0);
    config.shafts[Op as usize].speed_sign = -1.0;
    let (_, r) = run(
        &config,
        &measure(&[(Ip, 2000.0, 300.0), (Op, 200.0, 2800.0)]),
    );
    assert_near!(r.ratio_overall, -10.0, 1e-9);
    assert_eq!(r.detected_gear, 7.0, "reverse entry -10");
}

#[test]
fn friction_offset_reduces_motor_torque() {
    let mut config = station(1.0);
    config.shafts[Ip as usize] = shaft(MOTOR);
    config.shafts[Ip as usize].friction_torque = 5.0;
    let (shafts, _) = run(
        &config,
        &measure(&[(Ip, 2000.0, 305.0), (Op, 500.0, 1150.0)]),
    );
    assert_near!(shafts[Ip as usize].torque, 300.0, 1e-9);
}

#[test]
fn invalid_numbers_never_leave_the_calculation() {
    let (shafts, r) = run(
        &station(12.0),
        &measure(&[
            (Ip, f64::NAN, 300.0),
            (FaLh, f64::INFINITY, 1.0),
            (RaLh, 100.0, f64::NAN),
        ]),
    );
    let all = [
        r.power_in,
        r.power_out,
        r.efficiency,
        r.ratio_overall,
        r.ratio_front,
        r.split_front,
    ];
    assert!(all.iter().all(|v| v.is_finite()));
    assert!(shafts
        .iter()
        .all(|s| s.torque.is_finite() && s.speed.is_finite() && s.power.is_finite()));
    assert_eq!(r.efficiency_valid, 0.0);
}

#[test]
fn every_rig_type_uses_only_its_shafts() {
    let used: [(f64, &[Shaft]); 15] = [
        (1.0, &[Ip, Op]),
        (2.0, &[Ip, Op, Mid]),
        (3.0, &[Ip, RaLh, RaRh]),
        (4.0, &[Ip, RaLh, RaRh]),
        (5.0, &[Ip, RaLh, RaRh]),
        (6.0, &[Ip, RaLh, RaRh]),
        (7.0, &[Ip, FaLh, FaRh]),
        (8.0, &[Ip, FaLh, FaRh]),
        (9.0, &[Ip, RaLh, RaRh]),
        (10.0, &[Ip, FaLh, FaRh, RaLh, RaRh]),
        (11.0, &[Ip, Op]),
        (12.0, &[Ip, FaLh, RaLh]),
        (13.0, &[Ip, FaLh, FaRh]),
        (14.0, &[Ip, RaLh, RaRh]),
        (15.0, &[Ip, FaLh, FaRh, RaLh, RaRh]),
    ];
    let all: Vec<(Shaft, f64, f64)> = [Ip, Op, Mid, FaLh, FaRh, RaLh, RaRh, Pto]
        .iter()
        .map(|&s| (s, 600.0, 100.0))
        .collect();
    for (rig, shafts_used) in used {
        let (shafts, r) = run(&station(rig), &measure(&all));
        for s in [Ip, Op, Mid, FaLh, FaRh, RaLh, RaRh, Pto] {
            let active = shafts[s as usize] != ShaftResult::default();
            assert_eq!(active, shafts_used.contains(&s), "rig {rig} shaft {s:?}");
        }
        assert_eq!(r.configured, 1.0);
    }
}

#[test]
fn invalid_configurations_are_rejected() {
    let reject = |change: fn(&mut LrcStationConfig)| {
        let mut config = station(1.0);
        change(&mut config);
        assert_eq!(
            StationConfig::from_raw(&config).err(),
            Some(ErrorCode::InvalidConfig)
        );
    };
    reject(|c| c.rig_type = 16.0);
    reject(|c| c.gear_count_2 = 13.0);
    reject(|c| {
        c.gear_count_2 = 1.0;
        c.gear_ratios_2[0] = 0.0;
    });
    reject(|c| c.rig_type = 1.5);
    reject(|c| c.pto_present = 1.0); // PTO only for rig types 8-10
    reject(|c| c.gear_count = 13.0);
    reject(|c| c.gear_ratios[0] = 0.0);
    reject(|c| c.ratio_tolerance_pct = 0.0);
    reject(|c| c.averaging_samples = 101.0);
    reject(|c| c.shafts[1].torque_sign = 0.0);
    reject(|c| c.shafts[1].torque_source = 3.0);
    reject(|c| {
        c.shafts[1].sgb_count = 1.0;
        c.shafts[1].sgb_ratio[0] = 2.0;
        c.shafts[1].sgb_eff_to_motor[0] = 0.4;
    });
    reject(|c| {
        c.shafts[1].sgb_count = 1.0;
        c.shafts[1].sgb_ratio[0] = 0.0;
    });
    reject(|c| c.downstream_ratio = f64::NAN);
}

// ---------------------------------------------------------------------------
// Engine: averaging and stations
// ---------------------------------------------------------------------------

#[test]
fn engine_averages_and_keeps_stations_independent() {
    use lvrigcalc::engine::{Engine, InputArrays, OutputArrays};
    let mut engine = Engine::new(2).unwrap();
    let mut config = station(1.0);
    config.averaging_samples = 4.0;
    engine.configure(1, &config).unwrap();
    let mut results = [LrcResult::default(); 2];
    let (mut torque, mut speed, mut power) = ([0.0; 16], [0.0; 16], [0.0; 16]);
    let (mut source, mut gear) = ([0u8; 16], [0u8; 16]);
    for ip_torque in [100.0, 200.0, 300.0, 400.0] {
        let mut speeds = [0.0; 16];
        let mut torques = [0.0; 16];
        speeds[8] = 2000.0;
        speeds[9] = 500.0;
        torques[8] = ip_torque;
        torques[9] = 1000.0;
        let inputs = InputArrays {
            speed: &speeds,
            motor_torque: &torques,
            rts_torque: &torques,
            sgb_gear: &[0.0; 16],
        };
        let mut outputs = OutputArrays {
            shaft_torque: &mut torque,
            shaft_speed: &mut speed,
            shaft_power: &mut power,
            shaft_source: &mut source,
            sgb_gear_used: &mut gear,
            results: &mut results,
        };
        engine.execute(&inputs, &mut outputs).unwrap();
    }
    assert_near!(torque[8], 250.0, 1e-9);
    assert_eq!(
        results[0],
        LrcResult::default(),
        "unconfigured station outputs 0"
    );
    assert_eq!(results[1].configured, 1.0);
    assert_eq!(Engine::new(17).err(), Some(ErrorCode::ArraySize));
    assert_eq!(engine.reset(0), Err(ErrorCode::InvalidId));
}

// ---------------------------------------------------------------------------
// Randomized test
// ---------------------------------------------------------------------------

#[test]
fn random_inputs_keep_power_balance_and_finite_outputs() {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let pick = |r: u64, values: &[f64]| values[(r % values.len() as u64) as usize];
    for _ in 0..20_000 {
        let rig = (next() % 15 + 1) as f64;
        let mut config = station(rig);
        if (8.0..=10.0).contains(&rig) && next() % 2 == 0 {
            config.pto_present = 1.0;
        }
        for s in config.shafts.iter_mut() {
            s.torque_source = pick(next(), &[NONE, RTS, MOTOR, MOTOR]);
            s.torque_sign = pick(next(), &[1.0, -1.0]);
            if next() % 3 == 0 {
                s.sgb_count = 2.0;
                s.sgb_ratio[0] = 1.0;
                s.sgb_ratio[1] = 3.0;
                s.sgb_eff_to_motor[..2].copy_from_slice(&[0.97, 0.95]);
                s.sgb_eff_to_uut[..2].copy_from_slice(&[0.96, 0.94]);
            }
        }
        let mut inputs = [ShaftInput::default(); SHAFTS];
        for input in inputs.iter_mut() {
            input.speed = pick(next(), &[0.0, 1.0, -800.0, 2000.0, f64::NAN, 1e9]);
            input.motor_torque = pick(next(), &[0.0, 50.0, -300.0, 1e7, f64::INFINITY]);
            input.rts_torque = pick(next(), &[0.0, 120.0, -60.0, f64::NAN]);
            input.sgb_gear = pick(next(), &[0.0, 1.0, 2.0, 9.0, f64::NAN]);
        }
        let config = StationConfig::from_raw(&config).unwrap();
        let (shafts, r) = calculate(&config, &inputs);
        let values = [
            r.power_in,
            r.power_out,
            r.power_loss,
            r.efficiency,
            r.efficiency_1,
            r.efficiency_2,
            r.ratio_overall,
            r.gear_ratio_error,
            r.ratio_front,
            r.ratio_rear,
            r.ratio_pto,
            r.diff_speed_front,
            r.diff_speed_rear,
            r.split_left_front,
            r.split_left_rear,
            r.split_front,
            r.pto_power,
            r.pto_share,
            r.torque_ratio,
        ];
        assert!(values.iter().all(|v| v.is_finite()), "{r:?}");
        assert!(shafts
            .iter()
            .all(|s| s.torque.is_finite() && s.speed.is_finite() && s.power.is_finite()));
        if r.efficiency_valid == 1.0 {
            assert!(near(
                r.power_loss,
                r.power_in - r.power_out,
                1e-6 * r.power_in.abs().max(1.0)
            ));
        }
    }
}
