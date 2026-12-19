//! Scenario tests: the block with a simulated robot that follows the commanded
//! position at the commanded velocity (SPEC.md sections 5–5.9, 11).

use lvrgs::config::{Config, RgsConfig, RgsRow, ROWS, ROW_NEUTRAL_DEFAULT};
use lvrgs::machine::{Machine, RgsInputs, RgsOutputs};

const CYCLE_MS: u32 = 10;

/// 6-speed H pattern, shift axis = Y, neutral line Y = 0, Z engaged = 10.
/// Gates X = -40 (1/2), 0 (3/4), 40 (5/6); 1 short (Y +20), others ±50.
fn h_pattern() -> RgsConfig {
    let mut rows = [RgsRow::default(); ROWS];
    let gears = [
        (-40.0, 20.0),
        (-40.0, -50.0),
        (0.0, 50.0),
        (0.0, -50.0),
        (40.0, 50.0),
        (40.0, -50.0),
    ];
    for (row, (x, y)) in rows.iter_mut().zip(gears) {
        *row = RgsRow {
            enabled: 1.0,
            x,
            y,
            z: 10.0,
            ..RgsRow::default()
        };
    }
    rows[12] = RgsRow {
        enabled: 1.0,
        x: 80.0,
        y: -50.0,
        z: 10.0,
        ..RgsRow::default()
    }; // R1
    rows[14] = RgsRow {
        enabled: 1.0,
        x: 0.0,
        y: 0.0,
        z: 10.0,
        ..RgsRow::default()
    }; // N-L
    rows[15] = RgsRow {
        enabled: 1.0,
        range: 1.0,
        x: 0.0,
        y: 5.0,
        z: 12.0,
        ..RgsRow::default()
    }; // N-H
    RgsConfig {
        shift_axis: 1.0,
        rows,
        neutral_curve_count: 0.0,
        neutral_curve: [0.0; 8],
        speed_disengage: 100.0,
        speed_select: 150.0,
        speed_engage: 80.0,
        max_speed: [200.0; 3],
        step_timeout_ms: 3000.0,
        manual_speed: 50.0,
        limit_min: [-200.0; 3],
        limit_max: [200.0; 3],
        torque_limit: [80.0; 15],
        torque_filter_ms: 50.0,
        torque_unit: 0.0,
        retry_count: 3.0,
        retry_delay_ms: 500.0,
        retry_speed_pct: 50.0,
        manual_to_auto: 0.0,
        home_mode: 1.0,
        home_x: 0.0,
        home_y: 0.0,
        homing_speed: 30.0,
        neutral_default_enabled: 0.0,
        neutral_default_x: 0.0,
        neutral_default_y: 0.0,
        neutral_default_z: 0.0,
    }
}

/// Block + simulated robot.
struct Rig {
    machine: Machine,
    now: u32,
    input: RgsInputs,
    out: RgsOutputs,
    /// Simulated torque added while moving towards a blocked point.
    block_engage: u32,
}

impl Rig {
    fn new() -> Rig {
        Rig::with(h_pattern())
    }

    fn with(raw: RgsConfig) -> Rig {
        let mut input = RgsInputs {
            tolerance: [0.2; 3],
            ..RgsInputs::default()
        };
        input.actual = [0.0, 0.0, 10.0];
        Rig {
            machine: Machine::new(Config::from_raw(&raw).unwrap()),
            now: 0,
            input,
            out: RgsOutputs::default(),
            block_engage: 0,
        }
    }

    /// One cycle: robot moves towards the commanded position at the commanded speed.
    fn cycle(&mut self) {
        self.now += CYCLE_MS;
        self.out = self.machine.execute(self.now, &self.input);
        let dt = CYCLE_MS as f64 / 1000.0;
        let engaging = self.out.phase == 3.0;
        for axis in 0..3 {
            let error = self.out.position[axis] - self.input.actual[axis];
            let mut step = self.out.velocity[axis] * dt;
            if engaging && self.block_engage > 0 {
                step = 0.0; // synchronizer blocks
            }
            self.input.actual[axis] += error.clamp(-step, step);
        }
        self.input.torque = if engaging && self.block_engage > 0 {
            [0.0, 95.0, 0.0]
        } else {
            [10.0; 3]
        };
    }

    fn pulse(&mut self, set: fn(&mut RgsInputs, f64)) {
        set(&mut self.input, 1.0);
        self.cycle();
        set(&mut self.input, 0.0);
    }

    fn run_until(&mut self, done: impl Fn(&RgsOutputs) -> bool, limit_s: u32) {
        for _ in 0..limit_s * 1000 / CYCLE_MS {
            self.cycle();
            if done(&self.out) {
                return;
            }
        }
        panic!("not reached; outputs {:?}", self.out);
    }

    fn home(&mut self) {
        self.pulse(|i, v| i.home = v);
        self.run_until(|o| o.home_done == 1.0, 20);
        self.pulse(|i, v| i.operator_ack = v);
        self.run_until(|o| o.homed == 1.0, 20);
    }

    fn shift(&mut self, gear: f64, range: f64) {
        self.input.target_gear = gear;
        self.input.target_range = range;
        self.pulse(|i, v| i.start = v);
        self.run_until(|o| o.busy == 0.0, 30);
    }
}

#[test]
fn homing_then_shifts_through_the_h_pattern() {
    let mut rig = Rig::new();
    assert_eq!(
        rig.machine.execute(0, &rig.input).interlock,
        20.0,
        "not homed"
    );
    rig.home();
    assert_eq!((rig.out.current_gear, rig.out.current_range), (0.0, 0.0));
    for (gear, x, y) in [(1.0, -40.0, 20.0), (4.0, 0.0, -50.0), (2.0, -40.0, -50.0)] {
        rig.shift(gear, 0.0);
        assert_eq!(rig.out.fault_code, 0.0, "{:?}", rig.out);
        assert_eq!(rig.out.current_gear, gear);
        assert!((rig.input.actual[0] - x).abs() <= 0.2 && (rig.input.actual[1] - y).abs() <= 0.2);
    }
}

#[test]
fn engage_blocked_retries_then_faults_at_gate_neutral() {
    let mut rig = Rig::new();
    rig.home();
    rig.block_engage = 1;
    rig.shift(3.0, 0.0);
    assert_eq!(rig.out.fault_code, 9.0, "engage failed");
    assert_eq!(rig.out.total_retries, 3.0);
    assert!(
        rig.input.actual[1].abs() <= 0.2,
        "stopped at the gate neutral line"
    );
    assert_eq!(rig.out.location, 30.0);
}

#[test]
fn fault_reset_on_the_path_shifts_via_neutral_without_homing() {
    let mut rig = Rig::new();
    rig.home();
    rig.block_engage = 1;
    rig.shift(3.0, 0.0);
    assert_eq!(rig.out.fault_code, 9.0);
    rig.block_engage = 0;
    rig.pulse(|i, v| i.fault_reset = v);
    assert_eq!(rig.out.homed, 1.0, "position known: no homing");
    assert_eq!(rig.out.interlock, 0.0);
    rig.shift(1.0, 0.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear), (0.0, 1.0));
}

#[test]
fn lever_moved_by_hand_needs_homing() {
    for during_fault in [false, true] {
        let mut rig = Rig::new();
        rig.home();
        if during_fault {
            rig.block_engage = 1;
            rig.shift(3.0, 0.0);
            rig.block_engage = 0;
        } else {
            rig.shift(1.0, 0.0);
        }
        rig.input.actual[0] += 5.0; // pushed off the select position
        rig.cycle();
        rig.pulse(|i, v| i.fault_reset = v);
        assert_eq!(rig.out.homed, 0.0, "during fault {during_fault}");
        assert_eq!(rig.out.interlock, 20.0);
    }
}

// ---------------------------------------------------------------------------
// Default neutral N-D (third neutral, gear 0 + range 2)
// ---------------------------------------------------------------------------

/// Default neutral of `nd_pattern`.
const ND: [f64; 3] = [0.0, 2.5, 11.0];

/// `h_pattern` + gear 7 in the high range (X 80, Y +50) + N-D enabled, home mode 2.
fn nd_pattern() -> RgsConfig {
    let mut raw = h_pattern();
    raw.rows[6] = RgsRow {
        enabled: 1.0,
        range: 1.0,
        x: 80.0,
        y: 50.0,
        z: 12.0,
        ..RgsRow::default()
    };
    raw.neutral_default_enabled = 1.0;
    raw.neutral_default_x = ND[0];
    raw.neutral_default_y = ND[1];
    raw.neutral_default_z = ND[2];
    raw.home_mode = 2.0;
    raw
}

fn at(rig: &Rig, point: [f64; 3]) -> bool {
    (0..3).all(|a| (rig.input.actual[a] - point[a]).abs() <= 0.2)
}

/// Starts a shift and returns the planned rows (table row 1.., 0 intermediate) and phases.
fn start_and_plan(rig: &mut Rig, gear: f64, range: f64) -> Vec<(usize, u32)> {
    rig.input.target_gear = gear;
    rig.input.target_range = range;
    rig.pulse(|i, v| i.start = v);
    let (_, steps) = rig.machine.path();
    steps
        .iter()
        .map(|s| (s.row.map_or(0, |r| r + 1), s.phase.map_or(0, |p| p as u32 + 1)))
        .collect()
}

#[test]
fn home_mode_2_ends_engaged_at_the_default_neutral() {
    let mut rig = Rig::with(nd_pattern());
    rig.pulse(|i, v| i.home = v);
    rig.run_until(|o| o.home_done == 1.0, 20);
    assert!((rig.input.actual[0] - ND[0]).abs() <= 0.2 && (rig.input.actual[1] - ND[1]).abs() <= 0.2);
    assert!(rig.input.actual[2].abs() <= 0.2, "Z lifted");
    rig.pulse(|i, v| i.operator_ack = v);
    let mut locations = Vec::new();
    for _ in 0..2000 {
        rig.cycle();
        locations.push(rig.out.location);
        if rig.out.homed == 1.0 {
            break;
        }
    }
    assert_eq!(rig.out.homed, 1.0);
    assert!(locations.contains(&1115.0), "own location while engaging at N-D");
    assert!(!locations.contains(&1105.0));
    assert_eq!((rig.out.current_gear, rig.out.current_range), (0.0, 2.0));
    assert!(at(&rig, ND), "engaged at N-D: {:?}", rig.input.actual);
    assert_eq!(rig.out.state, 4.0);
}

#[test]
fn default_neutral_to_gears_goes_via_the_range_neutral() {
    // N-D → gear 1 (low): first move N-D → N-L (row 15), select phase.
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    let plan = start_and_plan(&mut rig, 1.0, 0.0);
    assert_eq!(plan.first(), Some(&(15, 2)), "N-D → N-L first: {plan:?}");
    assert_eq!(plan.last(), Some(&(1, 3)), "{plan:?}");
    rig.run_until(|o| o.busy == 0.0, 30);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 1.0, 0.0));
    assert!(at(&rig, [-40.0, 20.0, 10.0]));

    // N-D → gear 7 (high): N-D → N-H (row 16).
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    let plan = start_and_plan(&mut rig, 7.0, 1.0);
    assert_eq!(plan.first(), Some(&(16, 2)), "N-D → N-H first: {plan:?}");
    assert!(!plan.iter().any(|&(row, _)| row == 15), "not via N-L: {plan:?}");
    rig.run_until(|o| o.busy == 0.0, 30);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 7.0, 1.0));
    assert!(at(&rig, [80.0, 50.0, 12.0]));

    // N-D → N-H (gear 0 + high): one select step.
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    assert_eq!(start_and_plan(&mut rig, 0.0, 1.0), vec![(16, 2)]);
    rig.run_until(|o| o.busy == 0.0, 30);
    assert_eq!((rig.out.current_gear, rig.out.current_range), (0.0, 1.0));
}

#[test]
fn gear_to_default_neutral_goes_via_its_range_neutral() {
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    rig.shift(7.0, 1.0);
    assert_eq!(rig.out.current_gear, 7.0);
    let plan = start_and_plan(&mut rig, 0.0, 2.0);
    assert_eq!(plan.first().map(|p| p.1), Some(1), "disengage first: {plan:?}");
    let tail: Vec<_> = plan.iter().rev().take(2).rev().copied().collect();
    assert_eq!(tail, vec![(16, 2), (ROW_NEUTRAL_DEFAULT + 1, 2)], "N-H then N-D: {plan:?}");
    rig.run_until(|o| o.busy == 0.0, 30);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 0.0, 2.0));
    assert!(at(&rig, ND));
    // Already there.
    rig.shift(0.0, 2.0);
    assert_eq!((rig.out.done, rig.out.current_range), (1.0, 2.0));
}

#[test]
fn range_2_selects_n_d_only_for_gear_0() {
    // A gear with range 2 takes its range from the table.
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    rig.shift(7.0, 2.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 7.0, 1.0));
    rig.shift(3.0, 2.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 3.0, 0.0));
    // N-D disabled: gear 0 + range 2 is rejected with "gear not enabled".
    let mut rig = Rig::new();
    rig.home();
    rig.shift(0.0, 2.0);
    assert_eq!(rig.out.fault_code, 2.0);
}

#[test]
fn fault_reset_at_the_default_neutral_is_ready() {
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    rig.shift(3.0, 1.0); // gear 3 is low: range mismatch, lever stays at N-D
    assert_eq!(rig.out.fault_code, 3.0);
    rig.pulse(|i, v| i.fault_reset = v);
    assert_eq!((rig.out.state, rig.out.homed, rig.out.interlock), (4.0, 1.0, 0.0));
    assert_eq!((rig.out.current_gear, rig.out.current_range), (0.0, 2.0));
    rig.shift(1.0, 0.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear), (0.0, 1.0));
}

#[test]
fn lever_moved_by_hand_at_the_default_neutral_needs_homing() {
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    rig.input.actual[0] += 5.0;
    rig.cycle();
    assert_eq!((rig.out.homed, rig.out.last_event), (0.0, 83.0));
    assert_eq!((rig.out.current_gear, rig.out.current_range), (-99.0, -1.0));
    assert_eq!(rig.out.interlock, 20.0);
}

#[test]
fn manual_to_auto_matches_the_default_neutral() {
    let mut raw = nd_pattern();
    raw.manual_to_auto = 1.0;
    let mut rig = Rig::with(raw);
    rig.home();
    rig.shift(1.0, 0.0);
    rig.input.mode = 1.0;
    rig.input.set_position = ND;
    rig.pulse(|i, v| i.start = v);
    rig.run_until(|o| o.busy == 0.0, 30);
    rig.input.mode = 0.0;
    rig.cycle();
    assert_eq!((rig.out.homed, rig.out.current_gear, rig.out.current_range), (1.0, 0.0, 2.0));
}

#[test]
fn home_mode_1_with_n_d_enabled_still_ends_at_the_range_neutral() {
    let mut raw = nd_pattern();
    raw.home_mode = 1.0;
    let mut rig = Rig::with(raw);
    rig.home();
    assert_eq!((rig.out.current_gear, rig.out.current_range), (0.0, 0.0));
    assert!(at(&rig, [0.0, 0.0, 10.0]));
}

#[test]
fn n_d_beyond_the_software_limits_configures_and_homes_there() {
    // Like the machine: Z maximum below the engaged Z of the table rows and of N-D.
    let mut raw = nd_pattern();
    raw.limit_max[2] = 5.0;
    assert!(ND[2] > raw.limit_max[2]);
    let mut rig = Rig::with(raw);
    rig.home();
    assert_eq!((rig.out.homed, rig.out.current_gear, rig.out.current_range), (1.0, 0.0, 2.0));
    assert!(at(&rig, ND));
    rig.shift(7.0, 1.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear), (0.0, 7.0));
    rig.shift(0.0, 2.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 0.0, 2.0));
    assert!(at(&rig, ND));
}

#[test]
fn default_neutral_configuration_is_checked() {
    assert!(Config::from_raw(&nd_pattern()).is_ok());
    let mut raw = nd_pattern();
    raw.neutral_default_enabled = 0.0;
    assert!(Config::from_raw(&raw).is_err(), "home mode 2 needs N-D");
    raw.home_mode = 1.0;
    assert!(Config::from_raw(&raw).is_ok());
    raw.neutral_default_x = f64::NAN;
    assert!(Config::from_raw(&raw).is_err(), "not finite");
    let mut raw = nd_pattern();
    raw.neutral_default_y = 250.0; // limits ±200: N-D is not checked against them
    assert!(Config::from_raw(&raw).is_ok(), "N-D outside the software limits is allowed");
    raw.neutral_default_z = f64::INFINITY;
    assert!(Config::from_raw(&raw).is_err(), "not finite");
    raw.neutral_default_enabled = 0.0;
    raw.home_mode = 0.0;
    assert!(Config::from_raw(&raw).is_err(), "finite even when disabled, like the table rows");
    let mut raw = nd_pattern();
    raw.neutral_default_enabled = 0.5;
    assert!(Config::from_raw(&raw).is_err());
    raw.neutral_default_enabled = 1.0;
    raw.home_mode = 3.0;
    assert!(Config::from_raw(&raw).is_err());
}

#[test]
fn blocked_engage_from_the_default_neutral_recovers_back_to_it() {
    let mut rig = Rig::with(nd_pattern());
    rig.home();
    rig.block_engage = 1;
    rig.shift(3.0, 0.0);
    assert_eq!(rig.out.fault_code, 9.0, "engage failed");
    rig.block_engage = 0;
    rig.pulse(|i, v| i.fault_reset = v);
    assert_eq!((rig.out.homed, rig.out.state), (1.0, 4.0));
    rig.shift(0.0, 2.0);
    assert_eq!((rig.out.fault_code, rig.out.current_gear, rig.out.current_range), (0.0, 0.0, 2.0));
    assert!(at(&rig, ND));
}
