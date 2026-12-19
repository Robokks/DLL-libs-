//! Stress test: random gearbox tables and random operator actions (start, stop,
//! home, operator ack, mode changes, fault reset, manual set points) with a
//! simulated robot that is sometimes blocked, overloaded or slow.
//!
//! Every cycle checks the invariants of SPEC.md (finite outputs, ranges of flags and
//! codes, velocity limits, state / fault / busy consistency, diagnostics). Separate
//! tests: no allocation in `execute`, determinism, and that every accepted shift on
//! an unblocked robot ends in the target gear.
//!
//! Run: cargo test --release --test stress -- --nocapture

#![allow(clippy::needless_range_loop)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use lvrgs::config::{Config, RgsConfig, RgsRow, ROWS};
use lvrgs::machine::{Machine, RgsInputs, RgsOutputs, UNKNOWN_GEAR};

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

    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u64) as usize]
    }

    fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * (self.below(1_000_001) as f64 / 1_000_000.0)
    }
}

// ---------------------------------------------------------------------------
// Random gearbox
// ---------------------------------------------------------------------------

/// A random but valid gearbox: 2–6 gates, opposite pairs with different lengths,
/// some curve points, reverse gears, two neutrals, random speeds and limits.
fn random_config(random: &mut Random) -> RgsConfig {
    let mut rows = [RgsRow::default(); ROWS];
    let gates = 2 + random.below(5) as usize;
    let neutral_low_y = random.range(-5.0, 5.0);
    let neutral_high_y = neutral_low_y + random.pick(&[0.0, 8.0, -6.0]);
    let z = random.range(5.0, 20.0);
    for gear in 0..12 {
        let gate = gear / 2;
        if gate >= gates || random.chance(80) {
            continue; // gearbox has fewer gears, or a gap
        }
        let high = gate * 2 >= gates; // upper gates are the high range
        let neutral_y = if high { neutral_high_y } else { neutral_low_y };
        let side = if gear % 2 == 0 { 1.0 } else { -1.0 };
        let mut row = RgsRow {
            enabled: 1.0,
            range: f64::from(u8::from(high)),
            x: gate as f64 * 40.0 - 80.0,
            y: neutral_y + side * random.range(15.0, 60.0),
            z: z + random.range(-2.0, 2.0),
            engage_speed: random.pick(&[0.0, 0.0, 40.0]),
            ..RgsRow::default()
        };
        if random.chance(300) {
            let count = 1 + random.below(4) as usize;
            row.curve_count = count as f64;
            for point in 0..count {
                let t = (point + 1) as f64 / (count + 1) as f64;
                row.curve[2 * point] = row.x + random.range(-4.0, 4.0);
                row.curve[2 * point + 1] = neutral_y + (row.y - neutral_y) * t;
            }
        }
        rows[gear] = row;
    }
    rows[12] = RgsRow {
        enabled: 1.0,
        x: 120.0,
        y: neutral_low_y - 40.0,
        z,
        ..RgsRow::default()
    };
    rows[13] = RgsRow {
        enabled: f64::from(u8::from(random.chance(500))),
        x: 120.0,
        y: neutral_low_y + 40.0,
        z,
        ..RgsRow::default()
    };
    rows[14] = RgsRow {
        enabled: 1.0,
        x: 0.0,
        y: neutral_low_y,
        z,
        ..RgsRow::default()
    };
    rows[15] = RgsRow {
        enabled: 1.0,
        range: 1.0,
        x: 0.0,
        y: neutral_high_y,
        z: z + 1.0,
        ..RgsRow::default()
    };
    let neutral_curve_count = random.below(5) as f64;
    let mut neutral_curve = [0.0; 8];
    for point in 0..neutral_curve_count as usize {
        neutral_curve[2 * point] = random.range(-5.0, 5.0);
        neutral_curve[2 * point + 1] = neutral_low_y + (neutral_high_y - neutral_low_y) * 0.5;
    }
    RgsConfig {
        shift_axis: random.pick(&[0.0, 1.0]),
        rows,
        neutral_curve_count,
        neutral_curve,
        speed_disengage: random.range(20.0, 200.0),
        speed_select: random.range(20.0, 200.0),
        speed_engage: random.range(20.0, 200.0),
        max_speed: [
            random.range(50.0, 300.0),
            random.range(50.0, 300.0),
            random.range(20.0, 100.0),
        ],
        step_timeout_ms: random.pick(&[1500.0, 3000.0]),
        manual_speed: random.range(10.0, 100.0),
        limit_min: [-150.0; 3],
        limit_max: [150.0; 3],
        torque_limit: [random.pick(&[0.0, 60.0, 90.0]); 15],
        torque_filter_ms: random.pick(&[0.0, 30.0, 100.0]),
        torque_unit: random.pick(&[0.0, 1.0]),
        retry_count: random.below(4) as f64,
        retry_delay_ms: random.pick(&[0.0, 100.0, 500.0]),
        retry_speed_pct: random.pick(&[25.0, 50.0, 100.0]),
        manual_to_auto: random.pick(&[0.0, 1.0]),
        home_mode: random.pick(&[0.0, 1.0]),
        home_x: random.range(-20.0, 20.0),
        home_y: random.range(-20.0, 20.0),
        homing_speed: random.range(10.0, 60.0),
        neutral_default_enabled: 0.0,
        neutral_default_x: 0.0,
        neutral_default_y: 0.0,
        neutral_default_z: 0.0,
    }
}

// ---------------------------------------------------------------------------
// Simulated robot and operator
// ---------------------------------------------------------------------------

const CYCLE_MS: u32 = 10;

struct Robot {
    actual: [f64; 3],
    /// Cycles the robot stays blocked (does not move, torque high).
    blocked: u32,
    /// Speed factor of the robot (slow drive).
    speed: f64,
}

impl Robot {
    fn follow(&mut self, out: &RgsOutputs, random: &mut Random) -> [f64; 3] {
        let dt = CYCLE_MS as f64 / 1000.0;
        // Synchronizer sometimes blocks the engage phase.
        if out.phase == 3.0 && self.blocked == 0 && random.chance(4) {
            self.blocked = random.below(400) as u32;
        }
        if self.blocked > 0 {
            self.blocked -= 1;
            return [random.range(70.0, 120.0); 3];
        }
        for (axis, actual) in self.actual.iter_mut().enumerate() {
            let error = out.position[axis] - *actual;
            let step = out.velocity[axis] * dt * self.speed;
            *actual += error.clamp(-step, step);
        }
        [random.range(0.0, 40.0); 3]
    }
}

/// Random operator / sequence inputs for one cycle.
fn operate(random: &mut Random, input: &mut RgsInputs, robot: &mut Robot) {
    // Bits are pulses: clear last cycle's.
    input.start = 0.0;
    input.home = 0.0;
    input.operator_ack = 0.0;
    input.fault_reset = 0.0;
    if random.chance(8) {
        input.start = 1.0;
        input.target_gear = random.pick(&[
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 9.0, 12.0, 0.0, -1.0, -2.0, 7.5, 13.0,
        ]);
        input.target_range = random.pick(&[0.0, 1.0]);
    }
    if random.chance(2) {
        input.home = 1.0;
    }
    if random.chance(20) {
        input.operator_ack = 1.0;
    }
    if random.chance(10) {
        input.fault_reset = 1.0;
    }
    if random.chance(1) {
        input.mode = 1.0 - input.mode;
    }
    if random.chance(3) {
        input.stop = 1.0;
    } else if input.stop == 1.0 && random.chance(100) {
        input.stop = 0.0;
    }
    if random.chance(5) {
        input.set_position = [
            random.range(-180.0, 180.0),
            random.range(-100.0, 100.0),
            random.range(0.0, 30.0),
        ];
    }
    if random.chance(2) {
        robot.blocked = random.below(300) as u32;
    }
    if random.chance(2) {
        robot.speed = random.pick(&[1.0, 1.0, 0.3, 0.0]);
    }
    input.last_range = random.pick(&[input.last_range, 0.0, 1.0]);
}

// ---------------------------------------------------------------------------
// Invariants
// ---------------------------------------------------------------------------

fn values(o: &RgsOutputs) -> [f64; 28] {
    let mut all = [0.0; 28];
    let flat = [
        o.position_index,
        o.step,
        o.step_count,
        o.position[0],
        o.position[1],
        o.position[2],
        o.velocity[0],
        o.velocity[1],
        o.velocity[2],
        o.torque_limit[0],
        o.torque_limit[1],
        o.torque_limit[2],
        o.current_gear,
        o.current_range,
        o.busy,
        o.in_position,
        o.done,
        o.home_done,
        o.homed,
        o.state,
        o.fault_code,
        o.retry_count,
        o.total_retries,
        o.phase,
        o.location,
        o.interlock,
        o.location_time_ms,
        o.last_event,
    ];
    all.copy_from_slice(&flat);
    all
}

fn check(cycle: usize, config: &RgsConfig, o: &RgsOutputs, previous_total: f64) {
    let at = |what: &str| format!("cycle {cycle}: {what}; outputs {o:?}");
    assert!(
        values(o).iter().all(|v| v.is_finite()),
        "{}",
        at("not finite")
    );
    let flag = |v: f64| v == 0.0 || v == 1.0;
    for (name, v) in [
        ("busy", o.busy),
        ("in_position", o.in_position),
        ("done", o.done),
        ("home_done", o.home_done),
        ("homed", o.homed),
    ] {
        assert!(flag(v), "{}", at(name));
    }
    assert!(
        (0.0..=6.0).contains(&o.state) && o.state.fract() == 0.0,
        "{}",
        at("state")
    );
    assert!((0.0..=10.0).contains(&o.fault_code), "{}", at("fault code"));
    assert!((0.0..=5.0).contains(&o.phase), "{}", at("phase"));
    assert!(
        (0.0..=16.0).contains(&o.position_index),
        "{}",
        at("position index")
    );

    // State, fault and busy agree.
    assert_eq!(
        o.state == 6.0,
        o.fault_code != 0.0,
        "{}",
        at("fault vs state")
    );
    let moving_state = [1.0, 3.0, 5.0].contains(&o.state);
    assert_eq!(o.busy == 1.0, moving_state, "{}", at("busy vs state"));
    assert_eq!(
        o.home_done == 1.0,
        o.state == 2.0,
        "{}",
        at("home done vs state")
    );
    if o.homed == 0.0 {
        assert_eq!(
            o.current_gear,
            UNKNOWN_GEAR,
            "{}",
            at("gear known while not homed")
        );
    }

    // Motion outputs.
    if o.busy == 0.0 {
        assert_eq!(o.velocity, [0.0; 3], "{}", at("velocity while idle"));
        assert_eq!(
            (o.step, o.step_count),
            (0.0, 0.0),
            "{}",
            at("steps while idle")
        );
    } else {
        assert!(
            o.step >= 1.0 && o.step <= o.step_count,
            "{}",
            at("step outside path")
        );
    }
    for axis in 0..3 {
        let v = o.velocity[axis];
        assert!(
            v >= 0.0 && v <= config.max_speed[axis] * (1.0 + 1e-9),
            "{}",
            at("velocity limit")
        );
    }
    assert!(o.retry_count <= config.retry_count, "{}", at("retry count"));
    assert!(
        o.total_retries >= previous_total,
        "{}",
        at("total retries decreased")
    );

    // Diagnostics.
    assert!(o.location > 0.0, "{}", at("location"));
    if o.state == 6.0 && o.interlock != 32.0 {
        assert_eq!(o.interlock, 40.0, "{}", at("fault without interlock 40"));
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Long random run over many random gearboxes.
#[test]
fn random_gearboxes_and_operators() {
    let mut random = Random(0x5EED_0000_0000_0001);
    let mut coverage = std::collections::BTreeMap::<&str, usize>::new();
    let mut cycles = 0;
    for _gearbox in 0..60 {
        let raw = random_config(&mut random);
        let mut machine = Machine::new(Config::from_raw(&raw).expect("valid random config"));
        let mut robot = Robot {
            actual: [0.0, 0.0, 10.0],
            blocked: 0,
            speed: 1.0,
        };
        let mut input = RgsInputs {
            tolerance: [0.2; 3],
            ..RgsInputs::default()
        };
        let mut now = random.next() as u32; // includes the u32 roll-over
        let mut total = 0.0;
        for _ in 0..6_000 {
            operate(&mut random, &mut input, &mut robot);
            now = now.wrapping_add(CYCLE_MS);
            let out = machine.execute(now, &input);
            check(cycles, &raw, &out, total);
            total = out.total_retries;
            input.torque = robot.follow(&out, &mut random);
            input.actual = robot.actual;
            cycles += 1;
            for (name, hit) in [
                ("homed", out.homed == 1.0),
                (
                    "shift done",
                    out.done == 1.0 && out.current_gear != UNKNOWN_GEAR,
                ),
                (
                    "range change step",
                    out.position_index == 15.0 || out.position_index == 16.0,
                ),
                ("retry", out.location == 2501.0 || out.location == 2502.0),
                ("engage failed", out.fault_code == 9.0),
                (
                    "timeout / torque fault",
                    out.fault_code == 5.0 || out.fault_code == 10.0,
                ),
                ("manual move", out.location == 3001.0),
                ("waiting operator", out.state == 2.0),
                ("stopped", out.location == 40.0),
            ] {
                *coverage.entry(name).or_default() += usize::from(hit);
            }
        }
        assert!(machine.trace().len() <= 256);
    }
    println!("{cycles} cycles over 60 random gearboxes; reached: {coverage:?}");
    assert!(
        coverage.values().all(|&n| n > 0),
        "a path was never reached: {coverage:?}"
    );
}

/// On a robot that is never blocked, every accepted shift ends in the target gear.
#[test]
fn every_shift_on_a_free_robot_reaches_its_gear() {
    let mut random = Random(0x600D_0000_0000_0002);
    let mut shifts = 0;
    for _ in 0..40 {
        let raw = random_config(&mut random);
        let config = Config::from_raw(&raw).unwrap();
        let mut machine = Machine::new(config);
        let mut actual = [0.0, 0.0, 10.0];
        let mut input = RgsInputs {
            tolerance: [0.2; 3],
            last_range: 0.0,
            ..RgsInputs::default()
        };
        let mut now = 0u32;
        let mut run = |input: &mut RgsInputs,
                       machine: &mut Machine,
                       cycles: usize|
         -> (RgsOutputs, [f64; 3]) {
            let mut out = RgsOutputs::default();
            for _ in 0..cycles {
                now = now.wrapping_add(CYCLE_MS);
                input.actual = actual;
                out = machine.execute(now, input);
                for axis in 0..3 {
                    let step = out.velocity[axis] * 0.01;
                    actual[axis] += (out.position[axis] - actual[axis]).clamp(-step, step);
                }
                input.start = 0.0;
                input.home = 0.0;
                input.operator_ack = 0.0;
                if out.busy == 0.0 && out.state != 2.0 && cycles > 1 && out.state != 1.0 {
                    break;
                }
            }
            (out, actual)
        };
        input.home = 1.0;
        let (out, _) = run(&mut input, &mut machine, 5000);
        assert_eq!(out.state, 2.0, "waiting for operator");
        input.operator_ack = 1.0;
        let (out, _) = run(&mut input, &mut machine, 5000);
        assert_eq!(out.homed, 1.0);
        for _ in 0..15 {
            let row = random.below(16) as usize;
            if !config.rows[row].enabled {
                continue;
            }
            input.target_gear = Config::gear_id(row);
            input.target_range = f64::from(u8::from(config.rows[row].high));
            // A start pulse needs one cycle low before it (rising edge).
            run(&mut input, &mut machine, 1);
            input.start = 1.0;
            let (out, actual) = run(&mut input, &mut machine, 20_000);
            assert_eq!(out.fault_code, 0.0, "shift to row {row}: {out:?}");
            assert_eq!(out.current_gear, Config::gear_id(row), "row {row}");
            assert!(config.rows[row]
                .point
                .same_as(lvrgs::config::Point::from_array(actual), 0.2));
            shifts += 1;
        }
    }
    println!("{shifts} shifts, all reached their gear");
}

/// `execute` never allocates (RT timed loop).
#[test]
fn execute_never_allocates() {
    let mut random = Random(0xA110_0000_0000_0003);
    let raw = random_config(&mut random);
    let mut machine = Machine::new(Config::from_raw(&raw).unwrap());
    let mut robot = Robot {
        actual: [0.0, 0.0, 10.0],
        blocked: 0,
        speed: 1.0,
    };
    let mut input = RgsInputs {
        tolerance: [0.2; 3],
        ..RgsInputs::default()
    };
    ALLOCATIONS.with(|n| n.set(0));
    COUNTING.with(|on| on.set(true));
    for cycle in 0..50_000u32 {
        operate(&mut random, &mut input, &mut robot);
        let out = machine.execute(cycle * CYCLE_MS, &input);
        input.torque = robot.follow(&out, &mut random);
        input.actual = robot.actual;
    }
    COUNTING.with(|on| on.set(false));
    assert_eq!(ALLOCATIONS.with(|n| n.get()), 0, "execute allocated memory");
}

/// The same inputs give bit-identical outputs.
#[test]
fn deterministic() {
    let run = || {
        let mut random = Random(0xDE7E_0000_0000_0004);
        let raw = random_config(&mut random);
        let mut machine = Machine::new(Config::from_raw(&raw).unwrap());
        let mut robot = Robot {
            actual: [0.0, 0.0, 10.0],
            blocked: 0,
            speed: 1.0,
        };
        let mut input = RgsInputs {
            tolerance: [0.2; 3],
            ..RgsInputs::default()
        };
        let mut log = Vec::new();
        for cycle in 0..20_000u32 {
            operate(&mut random, &mut input, &mut robot);
            let out = machine.execute(cycle * CYCLE_MS, &input);
            log.push(values(&out).map(f64::to_bits));
            input.torque = robot.follow(&out, &mut random);
            input.actual = robot.actual;
        }
        log
    };
    assert!(run() == run());
}
