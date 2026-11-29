//! Stress test: many cycles over 16 stations with every rig type, random and abusive
//! inputs, reconfiguration, reset and diff lock changes during the run.
//!
//! Every cycle checks the invariants of SPEC.md (no NaN / inf in any output, flags
//! in range, power balance, gear indexes inside the tables). Separate tests check
//! that `execute` never allocates, that results are deterministic, that averaging
//! converges, and that the C interface is safe when called from several threads.
//!
//! Run: cargo test --release --test stress -- --nocapture

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

use lvrigcalc::calc::LrcResult;
use lvrigcalc::config::{LrcShaftConfig, LrcStationConfig, SHAFTS};
use lvrigcalc::engine::{Engine, InputArrays, OutputArrays, MAX_STATIONS};
use lvrigcalc::error::ErrorCode;
use lvrigcalc::ffi;

// ---------------------------------------------------------------------------
// Allocation counter (counts only on the thread that switched it on)
// ---------------------------------------------------------------------------

struct CountingAllocator;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // try_with: no panic while thread-local storage is being torn down.
        let _ = COUNTING.try_with(|on| {
            if on.get() {
                let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
            }
        });
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Allocations made by `body` on this thread.
fn allocations_in(body: impl FnOnce()) -> u64 {
    ALLOCATIONS.with(|n| n.set(0));
    COUNTING.with(|on| on.set(true));
    body();
    COUNTING.with(|on| on.set(false));
    ALLOCATIONS.with(|n| n.get())
}

// ---------------------------------------------------------------------------
// Random numbers (xorshift, reproducible)
// ---------------------------------------------------------------------------

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u64) as usize]
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

// ---------------------------------------------------------------------------
// Configurations and inputs
// ---------------------------------------------------------------------------

/// A valid random configuration for `rig_type`.
fn random_config(random: &mut Random, rig_type: u64) -> LrcStationConfig {
    let mut gear_ratios = [0.0; 12];
    let gear_count = random.below(13) as usize;
    for ratio in gear_ratios.iter_mut().take(gear_count) {
        *ratio = random.pick(&[12.0, 8.0, 4.0, 2.8, 1.5, 1.0, 0.8, -10.0, -3.5]);
    }
    let mut gear_ratios_2 = [0.0; 12];
    let gear_count_2 = random.below(13) as usize;
    for ratio in gear_ratios_2.iter_mut().take(gear_count_2) {
        *ratio = random.pick(&[5.0, 2.5, 1.0, -4.0]);
    }
    let mut shafts = [LrcShaftConfig {
        torque_source: 1.0,
        torque_sign: 1.0,
        speed_sign: 1.0,
        sgb_count: 0.0,
        sgb_ratio: [0.0; 8],
        sgb_eff_to_motor: [1.0; 8],
        sgb_eff_to_uut: [1.0; 8],
        friction_torque: 0.0,
    }; SHAFTS];
    for shaft in shafts.iter_mut() {
        shaft.torque_source = random.pick(&[0.0, 1.0, 2.0, 2.0]);
        shaft.torque_sign = random.pick(&[1.0, -1.0]);
        shaft.speed_sign = random.pick(&[1.0, -1.0]);
        shaft.friction_torque = random.pick(&[0.0, 3.0, 25.0]);
        let sgb_count = random.pick(&[0, 0, 1, 2, 8]);
        shaft.sgb_count = sgb_count as f64;
        for gear in 0..sgb_count {
            shaft.sgb_ratio[gear] = random.pick(&[1.0, 2.5, 3.0, 0.5]);
            shaft.sgb_eff_to_motor[gear] = random.pick(&[0.5, 0.9, 0.97, 1.0]);
            shaft.sgb_eff_to_uut[gear] = random.pick(&[0.5, 0.92, 0.96, 1.0]);
        }
    }
    LrcStationConfig {
        rig_type: rig_type as f64,
        pto_present: f64::from(u8::from((8..=10).contains(&rig_type) && random.chance(50))),
        gear_count: gear_count as f64,
        gear_ratios,
        downstream_ratio: random.pick(&[0.0, 1.0, 2.0, 4.0, 8.0]),
        expected_front_ratio: random.pick(&[0.0, 4.0, 16.0]),
        expected_rear_ratio: random.pick(&[0.0, 4.0, 16.0]),
        expected_pto_ratio: random.pick(&[0.0, 2.0]),
        ratio_tolerance_pct: random.pick(&[0.1, 2.0, 50.0]),
        min_speed_rpm: random.pick(&[0.0, 50.0]),
        min_power_kw: random.pick(&[0.0, 0.5]),
        averaging_samples: random.pick(&[1.0, 1.0, 5.0, 100.0]),
        mid_speed_measured: random.pick(&[0.0, 1.0]),
        b2b_first_ratio: random.pick(&[0.0, 2.0, -4.0]),
        agb_rear_share_pct: random.pick(&[0.0, 60.0, 99.0]),
        split_tolerance_pct: random.pick(&[0.0, 0.5, 50.0]),
        gear_count_2: gear_count_2 as f64,
        gear_ratios_2,
        shafts,
    }
}

/// One random input value, normal most of the time, abusive sometimes.
fn random_value(random: &mut Random, normal: &[f64]) -> f64 {
    if random.chance(90) {
        random.pick(normal) * (1.0 + (random.below(2001) as f64 - 1000.0) / 100_000.0)
    } else {
        random.pick(&[
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e300,
            -1e300,
            f64::MIN_POSITIVE,
            0.0,
            -0.0,
            1e9,
        ])
    }
}

/// Input arrays for `MAX_STATIONS` stations.
struct Inputs {
    speed: Vec<f64>,
    motor_torque: Vec<f64>,
    rts_torque: Vec<f64>,
    sgb_gear: Vec<f64>,
}

impl Inputs {
    fn new(count: usize) -> Inputs {
        let n = count * SHAFTS;
        Inputs {
            speed: vec![0.0; n],
            motor_torque: vec![0.0; n],
            rts_torque: vec![0.0; n],
            sgb_gear: vec![0.0; n],
        }
    }

    fn randomize(&mut self, random: &mut Random) {
        for i in 0..self.speed.len() {
            self.speed[i] = random_value(random, &[2000.0, 500.0, 125.0, -800.0, 1250.0, 30.0]);
            self.motor_torque[i] = random_value(random, &[300.0, -300.0, 1100.0, 40.0]);
            self.rts_torque[i] = random_value(random, &[300.0, -191.0, 1700.0, 618.0]);
            self.sgb_gear[i] = random.pick(&[0.0, 0.0, 1.0, 2.0, 8.0, 9.0, -1.0, 1.5, f64::NAN]);
        }
    }

    fn arrays(&self) -> InputArrays<'_> {
        InputArrays {
            speed: &self.speed,
            motor_torque: &self.motor_torque,
            rts_torque: &self.rts_torque,
            sgb_gear: &self.sgb_gear,
        }
    }
}

/// Output arrays for `count` stations.
struct Outputs {
    shaft_torque: Vec<f64>,
    shaft_speed: Vec<f64>,
    shaft_power: Vec<f64>,
    shaft_source: Vec<u8>,
    sgb_gear_used: Vec<u8>,
    results: Vec<LrcResult>,
}

impl Outputs {
    fn new(count: usize) -> Outputs {
        let n = count * SHAFTS;
        Outputs {
            shaft_torque: vec![0.0; n],
            shaft_speed: vec![0.0; n],
            shaft_power: vec![0.0; n],
            shaft_source: vec![0; n],
            sgb_gear_used: vec![0; n],
            results: vec![LrcResult::default(); count],
        }
    }

    fn execute(&mut self, engine: &mut Engine, inputs: &Inputs) -> Result<(), ErrorCode> {
        engine.execute(
            &inputs.arrays(),
            &mut OutputArrays {
                shaft_torque: &mut self.shaft_torque,
                shaft_speed: &mut self.shaft_speed,
                shaft_power: &mut self.shaft_power,
                shaft_source: &mut self.shaft_source,
                sgb_gear_used: &mut self.sgb_gear_used,
                results: &mut self.results,
            },
        )
    }
}

// ---------------------------------------------------------------------------
// Invariants
// ---------------------------------------------------------------------------

fn result_values(r: &LrcResult) -> [f64; 36] {
    [
        r.power_in,
        r.power_out,
        r.power_loss,
        r.efficiency,
        r.efficiency_valid,
        r.efficiency_plausible,
        r.flow_mode,
        r.efficiency_1,
        r.efficiency_2,
        r.efficiency_estimated,
        r.ratio_valid,
        r.ratio_overall,
        r.detected_gear,
        r.gear_ratio_error,
        r.ratio_front,
        r.ratio_front_error,
        r.ratio_rear,
        r.ratio_rear_error,
        r.ratio_pto,
        r.ratio_pto_error,
        r.diff_speed_front,
        r.diff_speed_rear,
        r.split_left_front,
        r.split_left_rear,
        r.split_front,
        r.pto_power,
        r.pto_share,
        r.torque_ratio,
        r.ratio_t1,
        r.ratio_t2,
        r.detected_gear_2,
        r.gear_ratio_error_2,
        r.expected_split_front,
        r.split_error,
        r.split_check,
        r.configured,
    ]
}

/// Checks one station after a cycle. `config` is `None` for an unconfigured station.
fn check_station(cycle: usize, id: usize, config: Option<&LrcStationConfig>, outputs: &Outputs) {
    let at = |what: &str| format!("cycle {cycle}, station {id}: {what}");
    let r = &outputs.results[id];
    let base = id * SHAFTS;
    let shaft_values = outputs.shaft_torque[base..base + SHAFTS]
        .iter()
        .chain(&outputs.shaft_speed[base..base + SHAFTS])
        .chain(&outputs.shaft_power[base..base + SHAFTS]);

    let Some(config) = config else {
        assert_eq!(
            *r,
            LrcResult::default(),
            "{}",
            at("unconfigured station not zero")
        );
        assert!(
            shaft_values.clone().all(|v| *v == 0.0),
            "{}",
            at("unconfigured shafts")
        );
        return;
    };

    // No NaN or infinity anywhere.
    for (index, value) in result_values(r).iter().enumerate() {
        assert!(
            value.is_finite(),
            "{}",
            at(&format!("result {index} = {value}"))
        );
    }
    assert!(
        shaft_values.clone().all(|v| v.is_finite()),
        "{}",
        at("shaft value not finite")
    );

    // Flags and enumerations in range.
    let flag = |v: f64| v == 0.0 || v == 1.0;
    for (name, value) in [
        ("efficiency_valid", r.efficiency_valid),
        ("efficiency_plausible", r.efficiency_plausible),
        ("efficiency_estimated", r.efficiency_estimated),
        ("ratio_valid", r.ratio_valid),
    ] {
        assert!(flag(value), "{}", at(&format!("{name} = {value}")));
    }
    assert_eq!(r.configured, 1.0, "{}", at("configured"));
    assert!(
        [0.0, 1.0, 2.0].contains(&r.flow_mode),
        "{}",
        at("flow_mode")
    );
    assert!(
        [0.0, 1.0, 2.0].contains(&r.split_check),
        "{}",
        at("split_check")
    );

    // Logical consistency.
    if r.efficiency_valid == 1.0 {
        assert_ne!(r.flow_mode, 0.0, "{}", at("efficiency valid while idle"));
    } else {
        assert_eq!(
            r.efficiency_plausible,
            0.0,
            "{}",
            at("plausible without valid")
        );
    }
    let gear_ok = |gear: f64, count: f64| gear.fract() == 0.0 && (0.0..=count).contains(&gear);
    assert!(
        gear_ok(r.detected_gear, config.gear_count),
        "{}",
        at("detected_gear")
    );
    assert!(
        gear_ok(r.detected_gear_2, config.gear_count_2),
        "{}",
        at("detected_gear_2")
    );
    if r.ratio_valid == 0.0 {
        assert_eq!(r.detected_gear, 0.0, "{}", at("gear without valid ratio"));
        assert_eq!(
            r.detected_gear_2,
            0.0,
            "{}",
            at("gear 2 without valid ratio")
        );
    }
    let agb = config.rig_type == 12.0 || config.rig_type == 15.0;
    if !agb {
        assert_eq!(r.split_check, 0.0, "{}", at("split check on a non-AGB rig"));
    }
    if config.pto_present == 0.0 {
        assert_eq!(r.pto_power, 0.0, "{}", at("PTO power without PTO"));
    }

    // Power balance: loss = in - out whenever the difference is representable.
    let difference = r.power_in - r.power_out;
    let scale = 1.0_f64.max(r.power_in.abs()).max(r.power_out.abs());
    if difference.is_finite() {
        assert!(
            (r.power_loss - difference).abs() <= 1e-9 * scale,
            "{}",
            at("power balance")
        );
    }

    // Shaft source and SGB gear used.
    for shaft in 0..SHAFTS {
        let source = outputs.shaft_source[base + shaft];
        let sgb = outputs.sgb_gear_used[base + shaft];
        assert!(source <= 2, "{}", at("shaft_source"));
        assert!(
            f64::from(sgb) <= config.shafts[shaft].sgb_count,
            "{}",
            at(&format!("sgb_gear_used {sgb} on shaft {shaft}"))
        );
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

const CYCLES: usize = 100_000;

/// Long run: 16 stations, all rig types, random inputs, changes during the run.
#[test]
fn long_run_with_random_inputs_and_changes() {
    let mut random = Random(0x5EED_1234_ABCD_0001);
    let mut engine = Engine::new(MAX_STATIONS).unwrap();
    let mut configs: Vec<Option<LrcStationConfig>> = vec![None; MAX_STATIONS];
    let mut inputs = Inputs::new(MAX_STATIONS);
    let mut outputs = Outputs::new(MAX_STATIONS);

    // Stations 0..14 get rig types 1..15, station 15 stays unconfigured at first.
    for (id, config) in configs.iter_mut().enumerate().take(15) {
        let raw = random_config(&mut random, id as u64 + 1);
        engine.configure(id, &raw).unwrap();
        *config = Some(raw);
    }

    let (mut reconfigured, mut resets, mut lock_changes, mut rejected) = (0, 0, 0, 0);
    let mut slowest = 0.0_f64;
    // Coverage: how often the meaningful paths were reached.
    let mut coverage = [0usize; 6];
    let started = Instant::now();
    for cycle in 0..CYCLES {
        inputs.randomize(&mut random);

        // Changes during the run, like an operator or a sequence would make them.
        if random.chance(2) {
            let id = random.below(MAX_STATIONS as u64) as usize;
            let raw = {
                let rig = random.below(15) + 1;
                random_config(&mut random, rig)
            };
            engine.configure(id, &raw).unwrap();
            configs[id] = Some(raw);
            reconfigured += 1;
        }
        if random.chance(1) {
            // An invalid configuration must be rejected and leave the station as it was.
            let id = random.below(MAX_STATIONS as u64) as usize;
            let mut raw = random_config(&mut random, 12);
            raw.pto_present = 1.0;
            assert_eq!(engine.configure(id, &raw), Err(ErrorCode::InvalidConfig));
            rejected += 1;
        }
        if random.chance(2) {
            let id = random.below(MAX_STATIONS as u64) as usize;
            let expected = if configs[id].is_some() {
                Ok(())
            } else {
                Err(ErrorCode::InvalidId)
            };
            assert_eq!(engine.reset(id), expected);
            resets += 1;
        }
        if random.chance(3) {
            let id = random.below(MAX_STATIONS as u64) as usize;
            engine.set_diff_lock(id, random.chance(50)).unwrap();
            lock_changes += 1;
        }

        let cycle_start = Instant::now();
        outputs.execute(&mut engine, &inputs).unwrap();
        slowest = slowest.max(cycle_start.elapsed().as_secs_f64());

        for (id, config) in configs.iter().enumerate() {
            check_station(cycle, id, config.as_ref(), &outputs);
            let r = &outputs.results[id];
            let reached = [
                r.efficiency_valid == 1.0,
                r.detected_gear > 0.0,
                r.detected_gear_2 > 0.0,
                r.split_check == 1.0,
                r.split_check == 2.0,
                r.efficiency_1 != 0.0,
            ];
            for (count, hit) in coverage.iter_mut().zip(reached) {
                *count += usize::from(hit);
            }
        }
    }
    let total = started.elapsed().as_secs_f64();
    println!(
        "{CYCLES} cycles x 16 stations: {reconfigured} reconfigurations, {rejected} rejected, \
         {resets} resets, {lock_changes} diff lock changes; total {total:.2} s \
         (incl. checks), slowest execute {:.1} µs",
        slowest * 1e6
    );
    println!(
        "reached: efficiency valid {}, gear {}, gear T2 {}, split OK {}, split outside {}, \
         back-to-back efficiency {}",
        coverage[0], coverage[1], coverage[2], coverage[3], coverage[4], coverage[5]
    );
    assert!(
        coverage.iter().all(|&n| n > 0),
        "a path was never reached: {coverage:?}"
    );
}

/// `execute` must not allocate: safe in an RT timed loop.
#[test]
fn execute_never_allocates() {
    let mut random = Random(0xA110_C000_0000_0002);
    let mut engine = Engine::new(MAX_STATIONS).unwrap();
    for id in 0..MAX_STATIONS {
        let mut raw = random_config(&mut random, id as u64 % 15 + 1);
        raw.averaging_samples = 100.0;
        engine.configure(id, &raw).unwrap();
    }
    let mut inputs = Inputs::new(MAX_STATIONS);
    let mut outputs = Outputs::new(MAX_STATIONS);
    inputs.randomize(&mut random);
    let count = allocations_in(|| {
        for _ in 0..2_000 {
            outputs.execute(&mut engine, &inputs).unwrap();
            engine.set_diff_lock(3, true).unwrap();
            engine.reset(5).unwrap();
        }
    });
    assert_eq!(count, 0, "execute / set_diff_lock / reset allocated memory");
}

/// The same configuration and inputs give bit-identical results.
#[test]
fn results_are_deterministic() {
    let mut random = Random(0xDE7E_0000_0000_0003);
    let mut first = Engine::new(MAX_STATIONS).unwrap();
    let mut second = Engine::new(MAX_STATIONS).unwrap();
    for id in 0..MAX_STATIONS {
        let raw = random_config(&mut random, id as u64 % 15 + 1);
        first.configure(id, &raw).unwrap();
        second.configure(id, &raw).unwrap();
    }
    let mut inputs = Inputs::new(MAX_STATIONS);
    let (mut a, mut b) = (Outputs::new(MAX_STATIONS), Outputs::new(MAX_STATIONS));
    for _ in 0..2_000 {
        inputs.randomize(&mut random);
        a.execute(&mut first, &inputs).unwrap();
        b.execute(&mut second, &inputs).unwrap();
        for id in 0..MAX_STATIONS {
            let (x, y) = (result_values(&a.results[id]), result_values(&b.results[id]));
            assert!(x.iter().zip(&y).all(|(p, q)| p.to_bits() == q.to_bits()));
        }
        assert_eq!(a.shaft_power, b.shaft_power);
    }
}

/// With constant inputs, averaging over N samples gives the single-sample result.
#[test]
fn averaging_converges_to_the_constant_input() {
    let mut random = Random(0xA7E5_0000_0000_0004);
    for rig in 1..=15 {
        let mut raw = random_config(&mut random, rig);
        let mut inputs = Inputs::new(1);
        for i in 0..SHAFTS {
            inputs.speed[i] = [2000.0, 500.0, 1250.0, 125.0, 125.0, 500.0, 500.0, 1000.0][i];
            inputs.motor_torque[i] = 300.0 + i as f64 * 10.0;
            inputs.rts_torque[i] = 250.0 + i as f64 * 20.0;
        }
        raw.averaging_samples = 1.0;
        let mut single = Engine::new(1).unwrap();
        single.configure(0, &raw).unwrap();
        let mut reference = Outputs::new(1);
        reference.execute(&mut single, &inputs).unwrap();

        raw.averaging_samples = 37.0;
        let mut averaged = Engine::new(1).unwrap();
        averaged.configure(0, &raw).unwrap();
        let mut outputs = Outputs::new(1);
        for _ in 0..37 {
            outputs.execute(&mut averaged, &inputs).unwrap();
        }
        let (x, y) = (
            result_values(&reference.results[0]),
            result_values(&outputs.results[0]),
        );
        for (index, (p, q)) in x.iter().zip(&y).enumerate() {
            let scale = 1.0_f64.max(p.abs());
            assert!(
                (p - q).abs() <= 1e-9 * scale,
                "rig {rig}, result {index}: {p} vs {q}"
            );
        }
    }
}

/// Wrong lengths, counts and ids return errors and never panic.
#[test]
fn wrong_arguments_are_rejected() {
    let mut engine = Engine::new(4).unwrap();
    let mut random = Random(0xBAD0_0000_0000_0005);
    engine.configure(0, &random_config(&mut random, 1)).unwrap();
    let inputs = Inputs::new(4);
    let mut short = Outputs::new(3);
    assert_eq!(
        short.execute(&mut engine, &inputs),
        Err(ErrorCode::ArraySize)
    );
    let mut outputs = Outputs::new(4);
    assert_eq!(
        outputs.execute(&mut engine, &Inputs::new(5)),
        Err(ErrorCode::ArraySize)
    );
    assert_eq!(
        engine.configure(4, &random_config(&mut random, 1)),
        Err(ErrorCode::InvalidId)
    );
    assert_eq!(engine.set_diff_lock(9, true), Err(ErrorCode::InvalidId));
    assert!(Engine::new(0).is_err() && Engine::new(17).is_err());
}

/// The C interface from several threads at once: init, configure, execute, close.
/// Every call returns a defined code; nothing crashes or deadlocks.
#[test]
fn c_interface_from_several_threads() {
    const STATIONS: i32 = 4;
    const OK: i32 = 0;
    let threads: Vec<_> = (0..6u64)
        .map(|thread| {
            std::thread::spawn(move || {
                let mut random = Random(0xC0DE_0000_0000_0100 + thread);
                let n = STATIONS as usize * SHAFTS;
                let mut speed = vec![0.0; n];
                let mut torque = vec![0.0; n];
                let sgb = vec![0.0; n];
                let (mut tq, mut sp, mut pw) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                let (mut src, mut used) = (vec![0u8; n], vec![0u8; n]);
                let mut results = vec![LrcResult::default(); STATIONS as usize];
                let mut codes = [0usize; 11];
                for _ in 0..3_000 {
                    for i in 0..n {
                        speed[i] = random_value(&mut random, &[2000.0, 500.0]);
                        torque[i] = random_value(&mut random, &[300.0, 1100.0]);
                    }
                    let code = match random.below(100) {
                        0 => ffi::LRC_Init(STATIONS),
                        1 => ffi::LRC_Close(),
                        2..=9 => {
                            let raw = {
                                let rig = random.below(15) + 1;
                                random_config(&mut random, rig)
                            };
                            unsafe { ffi::LRC_Configure(random.below(4) as i32, &raw) }
                        }
                        10..=14 => {
                            ffi::LRC_SetDiffLock(random.below(4) as i32, random.below(2) as i32)
                        }
                        _ => unsafe {
                            ffi::LRC_Execute(
                                STATIONS,
                                speed.as_ptr(),
                                torque.as_ptr(),
                                torque.as_ptr(),
                                sgb.as_ptr(),
                                tq.as_mut_ptr(),
                                sp.as_mut_ptr(),
                                pw.as_mut_ptr(),
                                src.as_mut_ptr(),
                                used.as_mut_ptr(),
                                results.as_mut_ptr(),
                            )
                        },
                    };
                    // OK, INVALID_ID (unconfigured after a re-init), ARRAY_SIZE (another
                    // thread initialised a different size: not here), NOT_INITIALIZED.
                    assert!([OK, 1, 9].contains(&code), "thread {thread}: code {code}");
                    codes[code as usize] += 1;
                    if code == OK {
                        assert!(results
                            .iter()
                            .all(|r| result_values(r).iter().all(|v| v.is_finite())));
                    }
                }
                codes
            })
        })
        .collect();
    let mut totals = [0usize; 11];
    for thread in threads {
        let codes = thread.join().expect("a thread panicked");
        for (total, n) in totals.iter_mut().zip(codes) {
            *total += n;
        }
    }
    println!(
        "C interface, 6 threads x 3000 calls: OK {}, INVALID_ID {}, NOT_INITIALIZED {}",
        totals[0], totals[1], totals[9]
    );
    assert!(totals[0] > 0);
    ffi::LRC_Close();
}

/// Execute time for 16 stations (release build): printed, with a generous limit.
#[test]
fn execute_time_for_16_stations() {
    let mut random = Random(0x7111_0000_0000_0006);
    let mut engine = Engine::new(MAX_STATIONS).unwrap();
    for id in 0..MAX_STATIONS {
        let mut raw = random_config(&mut random, id as u64 % 15 + 1);
        raw.averaging_samples = 100.0; // worst case
        engine.configure(id, &raw).unwrap();
    }
    let mut inputs = Inputs::new(MAX_STATIONS);
    inputs.randomize(&mut random);
    let mut outputs = Outputs::new(MAX_STATIONS);
    let runs = 5_000;
    let started = Instant::now();
    for _ in 0..runs {
        outputs.execute(&mut engine, &inputs).unwrap();
    }
    let mean = started.elapsed().as_secs_f64() / runs as f64;
    println!(
        "execute, 16 stations, averaging 100: {:.1} µs per call",
        mean * 1e6
    );
    // A 1 ms loop must have room even in a debug build or under an emulator.
    assert!(mean < 1e-3, "execute took {:.1} µs", mean * 1e6);
}
