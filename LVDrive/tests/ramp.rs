//! Ramp block tests: one test per feature (SPEC.md section 5) plus a
//! randomized stress test with invariants checked on every cycle.

use lvdrive::error::ErrorCode;
use lvdrive::ramp::{LdrRampConfig, Ramp, RampConfig, RampInputs, RampState};

const RATE: f64 = 0.0;
const FULL_RANGE: f64 = 1.0;
const TIME_TO_TARGET: f64 = 2.0;
const CYCLE_MS: u32 = 10;

/// Linear ramp, 1000 units/s up, 500 units/s down, full scale 3000 = 16384 counts.
fn rate_config() -> LdrRampConfig {
    LdrRampConfig {
        ramp_time_mode: RATE,
        acceleration: 1000.0,
        deceleration: 500.0,
        quick_stop_rate: 5000.0,
        jerk: 0.0,
        rate_limit: 0.0,
        max_value: 3000.0,
        max_count: 16384.0,
        fly_catch: 0.0,
        tracking_window: 0.0,
    }
}

/// Test driver: a ramp plus a clock.
struct Rig {
    ramp: Ramp,
    now_ms: u32,
    inputs: RampInputs,
    last: lvdrive::ramp::RampOutputs,
}

impl Rig {
    fn new(raw: LdrRampConfig) -> Rig {
        let config = RampConfig::from_raw(&raw).expect("valid test config");
        let mut rig = Rig {
            ramp: Ramp::new(config, 0.0),
            now_ms: 0,
            inputs: RampInputs::default(),
            last: Default::default(),
        };
        rig.cycle(); // first cycle: time base, no movement
        rig
    }

    fn cycle(&mut self) {
        self.last = self.ramp.step(self.now_ms, &self.inputs);
    }

    /// Runs `ms` of 10 ms cycles.
    fn run(&mut self, ms: u32) {
        for _ in 0..ms / CYCLE_MS {
            self.now_ms = self.now_ms.wrapping_add(CYCLE_MS);
            self.cycle();
        }
    }

    /// Runs until the ramp is over, returns the time it took (ms).
    fn run_until_over(&mut self, limit_ms: u32) -> u32 {
        let start = self.now_ms;
        for _ in 0..limit_ms / CYCLE_MS {
            self.now_ms = self.now_ms.wrapping_add(CYCLE_MS);
            self.cycle();
            if self.last.ramp_over {
                break;
            }
        }
        self.now_ms.wrapping_sub(start)
    }

    fn value(&self) -> f64 {
        self.last.value
    }
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-6
}

// ---------------------------------------------------------------------------
// Ramp time modes
// ---------------------------------------------------------------------------

#[test]
fn rate_mode_accelerates_at_the_set_rate() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1500.0;
    rig.run(1000);
    assert!(close(rig.value(), 1000.0), "{}", rig.value());
    assert_eq!(rig.last.state, RampState::Accelerating);
    assert!(close(rig.last.rate, 1000.0));
    assert_eq!(rig.run_until_over(5000), 500);
    assert!(close(rig.value(), 1500.0));
    assert_eq!(rig.last.counts, 8192, "1500 of 3000 = 50 % of 16384");
}

#[test]
fn deceleration_rate_applies_towards_zero() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1500.0;
    rig.run_until_over(5000);
    rig.inputs.setpoint = 0.0;
    rig.cycle();
    assert_eq!(rig.run_until_over(10_000), 3000, "1500 at 500/s");
    assert_eq!(rig.last.state, RampState::Reached);
}

#[test]
fn zero_crossing_decelerates_then_accelerates() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1000.0;
    rig.run_until_over(5000);
    rig.inputs.setpoint = -1000.0;
    rig.run(1000);
    assert!(
        close(rig.value(), 500.0),
        "decelerating at 500/s: {}",
        rig.value()
    );
    assert_eq!(rig.last.state, RampState::Decelerating);
    rig.run(1000);
    assert!(close(rig.value(), 0.0));
    rig.run(500);
    assert!(
        close(rig.value(), -500.0),
        "accelerating at 1000/s: {}",
        rig.value()
    );
    assert_eq!(rig.last.state, RampState::Accelerating);
}

#[test]
fn full_range_mode_uses_time_for_max_value() {
    let mut config = rate_config();
    config.ramp_time_mode = FULL_RANGE;
    config.acceleration = 3.0; // 0 -> 3000 in 3 s = 1000 units/s
    config.deceleration = 6.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 600.0;
    assert_eq!(rig.run_until_over(5000), 600);
}

#[test]
fn time_to_target_reaches_each_new_setpoint_in_the_set_time() {
    let mut config = rate_config();
    config.ramp_time_mode = TIME_TO_TARGET;
    config.acceleration = 2.0;
    config.deceleration = 2.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 600.0;
    assert_eq!(rig.run_until_over(5000), 2000);
    rig.inputs.setpoint = 2600.0; // larger step, same time
    assert_eq!(rig.run_until_over(5000), 2000);
}

#[test]
fn time_to_target_recalculates_when_the_setpoint_changes() {
    let mut config = rate_config();
    config.ramp_time_mode = TIME_TO_TARGET;
    config.acceleration = 1.0;
    config.deceleration = 1.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1000.0;
    rig.run(500);
    assert!(close(rig.value(), 500.0));
    rig.inputs.setpoint = 1500.0; // 1000 left, new 1 s
    assert_eq!(rig.run_until_over(5000), 1000);
}

#[test]
fn rate_limit_caps_every_mode() {
    let mut config = rate_config();
    config.ramp_time_mode = TIME_TO_TARGET;
    config.acceleration = 0.0; // would jump
    config.deceleration = 0.0;
    config.rate_limit = 2000.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1000.0;
    assert_eq!(rig.run_until_over(5000), 500);
}

#[test]
fn time_zero_without_limit_jumps() {
    let mut config = rate_config();
    config.ramp_time_mode = TIME_TO_TARGET;
    config.acceleration = 0.0;
    config.deceleration = 0.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1000.0;
    rig.run(10);
    assert!(close(rig.value(), 1000.0));
    assert!(rig.last.ramp_over);
}

// ---------------------------------------------------------------------------
// Quick stop, hold, bypass
// ---------------------------------------------------------------------------

#[test]
fn quick_stop_ramps_to_zero_at_quick_stop_rate() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1500.0;
    rig.run_until_over(5000);
    rig.inputs.quick_stop = true;
    rig.run(100);
    assert_eq!(rig.last.state, RampState::QuickStop);
    assert_eq!(
        rig.run_until_over(5000),
        200,
        "1500 at 5000/s = 300 ms in total"
    );
    assert!(close(rig.value(), 0.0));
}

#[test]
fn hold_freezes_the_output() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1500.0;
    rig.run(500);
    rig.inputs.hold = true;
    rig.run(1000);
    assert!(close(rig.value(), 500.0));
    assert_eq!(rig.last.state, RampState::Held);
    rig.inputs.hold = false;
    rig.run(500);
    assert!(close(rig.value(), 1000.0));
}

#[test]
fn disabled_ramp_passes_the_setpoint_through() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.enable = false;
    rig.inputs.setpoint = 2000.0;
    rig.run(10);
    assert!(close(rig.value(), 2000.0));
    assert_eq!(rig.last.state, RampState::Bypass);
    assert!(rig.last.ramp_over);
}

// ---------------------------------------------------------------------------
// Fly catch and tracking
// ---------------------------------------------------------------------------

#[test]
fn fly_catch_starts_from_the_actual_value_on_enable() {
    let mut config = rate_config();
    config.fly_catch = 1.0;
    let mut rig = Rig::new(config);
    rig.inputs.enable = false;
    rig.inputs.setpoint = 0.0;
    rig.run(10);
    rig.inputs.actual = 800.0; // motor still turning
    rig.inputs.setpoint = 1000.0;
    rig.inputs.enable = true;
    rig.run(10);
    assert!(close(rig.value(), 810.0), "started at 800: {}", rig.value());
}

#[test]
fn without_fly_catch_enable_starts_from_the_last_output() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.enable = false;
    rig.inputs.setpoint = 0.0;
    rig.run(10);
    rig.inputs.actual = 800.0;
    rig.inputs.setpoint = 1000.0;
    rig.inputs.enable = true;
    rig.run(10);
    assert!(close(rig.value(), 10.0));
}

#[test]
fn sync_edge_jumps_to_the_actual_value() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 3000.0;
    rig.run(100);
    rig.inputs.actual = 1234.0;
    rig.inputs.sync = true;
    rig.run(10);
    assert!(close(rig.value(), 1244.0));
    rig.run(10); // sync still TRUE: no second jump
    assert!(close(rig.value(), 1254.0));
}

#[test]
fn tracking_window_keeps_output_near_the_actual_value() {
    let mut config = rate_config();
    config.tracking_window = 50.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1000.0;
    rig.inputs.actual = 100.0; // drive at its torque limit, not following
    rig.run(1000);
    assert!(close(rig.value(), 150.0), "{}", rig.value());
    assert_eq!(rig.last.state, RampState::Tracking);
    rig.inputs.actual = 140.0;
    rig.run(10);
    assert!(
        close(rig.value(), 160.0),
        "continues from the window: {}",
        rig.value()
    );
}

#[test]
fn tracking_window_never_pulls_the_output_forward() {
    let mut config = rate_config();
    config.tracking_window = 50.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1000.0;
    rig.inputs.actual = 900.0; // actual ahead of the ramp output
    rig.run(100);
    assert!(
        close(rig.value(), 100.0),
        "ramps at its own rate: {}",
        rig.value()
    );
}

// ---------------------------------------------------------------------------
// S-curve
// ---------------------------------------------------------------------------

#[test]
fn s_curve_limits_rate_change_and_does_not_overshoot() {
    let mut config = rate_config();
    config.jerk = 4000.0; // reaches 1000 units/s in 0.25 s
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 1500.0;
    let mut previous_rate = 0.0;
    let mut previous_value = 0.0;
    let mut peak_rate: f64 = 0.0;
    for _ in 0..400 {
        rig.run(CYCLE_MS);
        let rate = rig.last.rate;
        assert!((rate - previous_rate).abs() <= 4000.0 * 0.01 + 1e-6, "jerk");
        assert!(rig.value() >= previous_value - 1e-9, "monotonic");
        assert!(rig.value() <= 1500.0 + 1e-9, "no overshoot");
        peak_rate = peak_rate.max(rate);
        previous_rate = rate;
        previous_value = rig.value();
        if rig.last.ramp_over {
            break;
        }
    }
    assert!(rig.last.ramp_over, "reached the target");
    assert!(close(rig.value(), 1500.0));
    assert!(
        peak_rate <= 1000.0 + 1e-6 && peak_rate > 900.0,
        "peak {peak_rate}"
    );
}

#[test]
fn s_curve_setpoint_reversal_slows_down_first() {
    let mut config = rate_config();
    config.jerk = 2000.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 3000.0;
    rig.run(1000);
    let before = rig.value();
    rig.inputs.setpoint = 0.0;
    rig.run(10);
    assert!(
        rig.value() > before,
        "still moving up while the rate reduces"
    );
    assert!(rig.run_until_over(20_000) < 20_000);
    assert!(close(rig.value(), 0.0));
}

// ---------------------------------------------------------------------------
// Scaling, invalid numbers, time
// ---------------------------------------------------------------------------

#[test]
fn counts_are_clamped_to_max_count() {
    let mut config = rate_config();
    config.ramp_time_mode = TIME_TO_TARGET;
    config.acceleration = 0.0;
    config.deceleration = 0.0;
    let mut rig = Rig::new(config);
    rig.inputs.setpoint = 4500.0;
    rig.run(10);
    assert_eq!(rig.last.counts, 16384);
    rig.inputs.setpoint = -9000.0;
    rig.run(10);
    assert_eq!(rig.last.counts, -16384);
}

#[test]
fn invalid_setpoint_holds_the_output() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1000.0;
    rig.run(500);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        rig.inputs.setpoint = bad;
        rig.run(100);
        assert!(close(rig.value(), 500.0));
        assert_eq!(rig.last.state, RampState::InvalidSetpoint);
        assert_eq!(rig.last.counts, 2731);
    }
}

#[test]
fn quick_stop_works_with_invalid_setpoint() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 1000.0;
    rig.run(500);
    rig.inputs.setpoint = f64::NAN;
    rig.inputs.quick_stop = true;
    rig.run_until_over(1000);
    assert!(close(rig.value(), 0.0));
}

#[test]
fn long_pause_does_not_jump_more_than_one_second() {
    let mut rig = Rig::new(rate_config());
    rig.inputs.setpoint = 3000.0;
    rig.now_ms += 60_000;
    rig.cycle();
    assert!(close(rig.value(), 1000.0), "{}", rig.value());
}

#[test]
fn tick_roll_over_is_handled() {
    let mut rig = Rig::new(rate_config());
    rig.now_ms = u32::MAX - 5;
    rig.cycle();
    rig.inputs.setpoint = 1000.0;
    rig.run(500);
    assert!(close(rig.value(), 500.0), "{}", rig.value());
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[test]
fn invalid_configurations_are_rejected() {
    let reject = |change: fn(&mut LdrRampConfig)| {
        let mut config = rate_config();
        change(&mut config);
        assert_eq!(
            RampConfig::from_raw(&config).err(),
            Some(ErrorCode::InvalidConfig)
        );
    };
    reject(|c| c.ramp_time_mode = 3.0);
    reject(|c| c.acceleration = 0.0); // rate mode needs > 0
    reject(|c| c.deceleration = -1.0);
    reject(|c| c.quick_stop_rate = 0.0);
    reject(|c| c.max_value = 0.0);
    reject(|c| c.max_count = 40000.0);
    reject(|c| c.fly_catch = 0.5);
    reject(|c| c.jerk = f64::NAN);
    reject(|c| c.tracking_window = -1.0);
}

#[test]
fn engine_reconfigure_keeps_the_output() {
    use lvdrive::ramp_engine::{RampEngine, RampInputArrays, RampOutputArrays};
    let mut engine = RampEngine::new(2).unwrap();
    engine.configure(1, &rate_config()).unwrap();
    let (mut value, mut counts, mut over, mut state, mut rate) =
        ([0.0; 2], [0i16; 2], [0u8; 2], [0u8; 2], [0.0; 2]);
    let mut run = |engine: &mut RampEngine, now: u32| {
        let inputs = RampInputArrays {
            setpoint: &[0.0, 1000.0],
            actual: &[0.0, 0.0],
            enable: &[1, 1],
            quick_stop: &[0, 0],
            hold: &[0, 0],
            sync: &[0, 0],
        };
        let mut outputs = RampOutputArrays {
            value: &mut value,
            counts: &mut counts,
            ramp_over: &mut over,
            state: &mut state,
            rate: &mut rate,
        };
        engine.execute(now, &inputs, &mut outputs).unwrap();
        value
    };
    run(&mut engine, 0);
    assert!(close(run(&mut engine, 400)[1], 400.0));
    engine.configure(1, &rate_config()).unwrap();
    let after = run(&mut engine, 400);
    assert!(close(after[1], 400.0), "no jump after reconfigure");
    assert_eq!(after[0], 0.0, "unconfigured channel outputs 0");
    assert_eq!(
        engine.configure(2, &rate_config()),
        Err(ErrorCode::InvalidId)
    );
    assert_eq!(RampEngine::new(0).err(), Some(ErrorCode::ArraySize));
}

// ---------------------------------------------------------------------------
// Randomized stress test
// ---------------------------------------------------------------------------

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[(self.next() % values.len() as u64) as usize]
    }
}

#[test]
fn random_ramps_never_overshoot_or_exceed_their_rate() {
    let scenarios: u64 = if cfg!(debug_assertions) { 300 } else { 3000 };
    for seed in 0..scenarios {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let raw = LdrRampConfig {
            ramp_time_mode: random.pick(&[RATE, FULL_RANGE, TIME_TO_TARGET]),
            acceleration: random.pick(&[0.5, 2.0, 300.0, 5000.0]),
            deceleration: random.pick(&[0.5, 2.0, 300.0, 5000.0]),
            quick_stop_rate: random.pick(&[100.0, 10_000.0]),
            jerk: random.pick(&[0.0, 0.0, 500.0, 50_000.0]),
            rate_limit: random.pick(&[0.0, 0.0, 800.0]),
            max_value: random.pick(&[100.0, 3000.0]),
            max_count: random.pick(&[16384.0, 32767.0]),
            fly_catch: random.pick(&[0.0, 1.0]),
            tracking_window: random.pick(&[0.0, 0.0, 30.0]),
        };
        let config = RampConfig::from_raw(&raw).expect("generator makes valid configs");
        let mut ramp = Ramp::new(config, 0.0);
        let mut inputs = RampInputs::default();
        let mut now: u32 = random.pick(&[0, u32::MAX - 2000]);
        let mut previous = ramp.value();

        for cycle in 0..800 {
            let dt_ms = random.pick(&[1u32, 10, 10, 20, 50, 2000]);
            now = now.wrapping_add(dt_ms);
            if random.next() % 20 == 0 {
                inputs.setpoint = random.pick(&[0.0, 500.0, -500.0, 2900.0, -3500.0, f64::NAN]);
            }
            inputs.actual = random.pick(&[0.0, 400.0, -1000.0, f64::NAN, inputs.setpoint]);
            inputs.enable = random.next() % 50 != 0;
            inputs.quick_stop = random.next() % 40 == 0;
            inputs.hold = random.next() % 40 == 0;
            inputs.sync = random.next() % 60 == 0;

            let out = ramp.step(now, &inputs);
            let context = format!("seed {seed} cycle {cycle}");

            assert!(out.value.is_finite(), "{context}");
            assert!(out.rate.is_finite(), "{context}");
            let max_count = raw.max_count as i16;
            assert!((-max_count..=max_count).contains(&out.counts), "{context}");
            if out.state == RampState::Reached {
                assert!(out.ramp_over, "{context}");
            }

            // Normal ramp cycles: the value moves towards the target and never past it.
            let normal = inputs.enable
                && !inputs.hold
                && !inputs.sync
                && matches!(
                    out.state,
                    RampState::Reached
                        | RampState::Accelerating
                        | RampState::Decelerating
                        | RampState::QuickStop
                )
                && raw.fly_catch == 0.0;
            if normal && raw.jerk == 0.0 {
                let target = if inputs.quick_stop {
                    0.0
                } else {
                    inputs.setpoint
                };
                let (low, high) = if previous <= target {
                    (previous, target)
                } else {
                    (target, previous)
                };
                assert!(
                    out.value >= low - 1e-9 && out.value <= high + 1e-9,
                    "overshoot: {previous} -> {} target {target} ({context})",
                    out.value
                );
                if raw.rate_limit > 0.0 && dt_ms <= 1000 {
                    let step = (out.value - previous).abs();
                    let allowed =
                        raw.rate_limit.max(raw.quick_stop_rate) * f64::from(dt_ms) / 1000.0;
                    assert!(
                        step <= allowed + 1e-6,
                        "rate {step} > {allowed} ({context})"
                    );
                }
            }
            previous = out.value;
        }
    }
}
