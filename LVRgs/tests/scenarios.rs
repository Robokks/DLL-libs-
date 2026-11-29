//! Scenario tests: the block with a simulated robot that follows the commanded
//! position at the commanded velocity (SPEC.md sections 5–5.9, 11).

use lvrgs::config::{Config, RgsConfig, RgsRow, ROWS};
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
        let mut input = RgsInputs {
            tolerance: [0.2; 3],
            ..RgsInputs::default()
        };
        input.actual = [0.0, 0.0, 10.0];
        Rig {
            machine: Machine::new(Config::from_raw(&h_pattern()).unwrap()),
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
