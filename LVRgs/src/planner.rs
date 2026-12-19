//! Path from one table position to another (SPEC.md sections 5.1–5.4).
//!
//! The path is a fixed-size list of steps (no allocation). Each step is a target
//! point with its phase, table row (if the point is a table position) and speed.

use crate::config::{Config, Phase, Point, MAX_CURVE, ROW_NEUTRAL_DEFAULT};

/// Maximum steps of one path.
pub const MAX_STEPS: usize = 2 * (MAX_CURVE + 1) + MAX_CURVE + 4;
/// Points closer than this are merged, mm.
const SAME_POINT: f64 = 1e-9;

/// One step of a path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    /// Target point.
    pub target: Point,
    /// Phase of the step.
    pub phase: Option<Phase>,
    /// Table row reached at the end of this step (`None` = intermediate point).
    pub row: Option<usize>,
    /// Phase speed, mm/s (before the retry factor).
    pub speed: f64,
}

/// A planned path.
#[derive(Clone, Copy, Debug, Default)]
pub struct Path {
    steps: [Step; MAX_STEPS],
    len: usize,
}

impl Path {
    /// The steps.
    pub fn steps(&self) -> &[Step] {
        &self.steps[..self.len]
    }

    /// Adds a step unless it is the same point as the previous one (or `start`).
    pub fn push(&mut self, start: Point, step: Step) {
        let previous = self.steps().last().map_or(start, |s| s.target);
        if previous.same_as(step.target, SAME_POINT) {
            // Keep the table row of a merged point (e.g. gate neutral = neutral).
            if let (Some(last), Some(row)) = (self.steps[..self.len].last_mut(), step.row) {
                last.row = Some(row);
            }
            return;
        }
        if self.len < MAX_STEPS {
            self.steps[self.len] = step;
            self.len += 1;
        }
    }

    /// Index of the first step of the phase that step `index` belongs to.
    pub fn phase_start(&self, index: usize) -> usize {
        let phase = self.steps[index].phase;
        (0..=index)
            .rev()
            .take_while(|&i| self.steps[i].phase == phase)
            .last()
            .unwrap_or(index)
    }
}

/// Plans the path from position `from` (lever at `start`) to position `to`.
///
/// The default neutral N-D is joined to the table by a straight select move to /
/// from the neutral of a range (SPEC.md 5.1):
/// - from N-D: N-D → neutral of the target's range → normal path from that neutral;
/// - to N-D: normal path to the neutral of the start's range → N-D.
pub fn plan(config: &Config, from: usize, start: Point, to: usize) -> Path {
    let to_default = to == ROW_NEUTRAL_DEFAULT;
    if from != ROW_NEUTRAL_DEFAULT && !to_default {
        return plan_rows(config, from, start, to);
    }
    let mut path = Path::default();
    if from == ROW_NEUTRAL_DEFAULT && !to_default {
        let neutral = Config::neutral_row(config.rows[to].high);
        path.push(start, neutral_step(config, neutral));
        let point = config.rows[neutral].point;
        for &step in plan_rows(config, neutral, point, to).steps() {
            path.push(start, step);
        }
    } else {
        if from != ROW_NEUTRAL_DEFAULT {
            let neutral = Config::neutral_row(config.rows[from].high);
            path = plan_rows(config, from, start, neutral);
        }
        // N-D → N-D only happens when recovering (lever on the way to / from N-D).
        path.push(start, neutral_step(config, ROW_NEUTRAL_DEFAULT));
    }
    path
}

/// Straight select move to a neutral position (N-L, N-H or N-D).
fn neutral_step(config: &Config, row: usize) -> Step {
    Step {
        target: config.rows[row].point,
        phase: Some(Phase::Select),
        row: Some(row),
        speed: config.speed[1],
    }
}

/// Path between two table rows (never the default neutral).
fn plan_rows(config: &Config, from: usize, start: Point, to: usize) -> Path {
    let mut path = Path::default();
    let from_row = config.rows[from];
    let to_row = config.rows[to];
    let from_gate = config.gate_neutral(from);
    let to_gate = config.gate_neutral(to);

    // 1. Disengage: curve points in reverse, then the gate neutral.
    let mut points = [(0.0, 0.0); MAX_CURVE + 1];
    let mut count = 0;
    for &(x, y) in from_row.curve[..from_row.curve_count].iter().rev() {
        points[count] = (x, y);
        count += 1;
    }
    points[count] = (from_gate.x, from_gate.y);
    count += 1;
    let rows = row_marks(count, from_gate_row(config, from));
    add_phase(
        &mut path,
        start,
        start.z,
        from_gate.z,
        &points[..count],
        &rows,
        Phase::Disengage,
        config.speed[0],
    );

    // 2. Select: across the gate, or neutral → neutral on a range change.
    let mut points = [(0.0, 0.0); MAX_CURVE + 3];
    let mut rows = [None; MAX_CURVE + 3];
    let mut count = 0;
    if from_row.high != to_row.high {
        let own = config.rows[Config::neutral_row(from_row.high)].point;
        let other = config.rows[Config::neutral_row(to_row.high)].point;
        points[count] = (own.x, own.y);
        rows[count] = Some(Config::neutral_row(from_row.high));
        count += 1;
        let curve = &config.neutral_curve[..config.neutral_curve_count];
        // The neutral curve is stored from N-L towards N-H.
        let mut add = |&(x, y): &(f64, f64)| {
            points[count] = (x, y);
            count += 1;
        };
        if to_row.high {
            curve.iter().for_each(&mut add);
        } else {
            curve.iter().rev().for_each(&mut add);
        }
        points[count] = (other.x, other.y);
        rows[count] = Some(Config::neutral_row(to_row.high));
        count += 1;
    }
    points[count] = (to_gate.x, to_gate.y);
    rows[count] = from_gate_row(config, to);
    count += 1;
    let select_start = path.steps().last().map_or(start, |s| s.target);
    let select_end_z = to_gate.z;
    add_phase(
        &mut path,
        start,
        select_start.z,
        select_end_z,
        &points[..count],
        &rows[..count],
        Phase::Select,
        config.speed[1],
    );

    // 3. Engage: curve points in order, then the gear (not for a neutral target).
    if !is_neutral(to) {
        let mut points = [(0.0, 0.0); MAX_CURVE + 1];
        let mut count = 0;
        for &(x, y) in &to_row.curve[..to_row.curve_count] {
            points[count] = (x, y);
            count += 1;
        }
        points[count] = (to_row.point.x, to_row.point.y);
        count += 1;
        let rows = row_marks(count, Some(to));
        let speed = if to_row.engage_speed > 0.0 {
            to_row.engage_speed
        } else {
            config.speed[2]
        };
        add_phase(
            &mut path,
            start,
            to_gate.z,
            to_row.point.z,
            &points[..count],
            &rows,
            Phase::Engage,
            speed,
        );
    }
    path
}

/// Adds the points of one phase; Z goes from `z_start` to `z_end` in equal steps (5.3).
#[allow(clippy::too_many_arguments)]
fn add_phase(
    path: &mut Path,
    start: Point,
    z_start: f64,
    z_end: f64,
    points: &[(f64, f64)],
    rows: &[Option<usize>],
    phase: Phase,
    speed: f64,
) {
    let n = points.len() as f64;
    for (index, (&(x, y), &row)) in points.iter().zip(rows).enumerate() {
        let z = z_start + (z_end - z_start) * (index as f64 + 1.0) / n;
        path.push(
            start,
            Step {
                target: Point { x, y, z },
                phase: Some(phase),
                row,
                speed,
            },
        );
    }
}

/// Table row marks: only the last point of a phase is a table position.
fn row_marks(count: usize, last: Option<usize>) -> [Option<usize>; MAX_CURVE + 1] {
    let mut rows = [None; MAX_CURVE + 1];
    rows[count - 1] = last;
    rows
}

/// The gate neutral of a neutral row is the neutral itself; of a gear, no table row.
fn from_gate_row(config: &Config, row: usize) -> Option<usize> {
    let neutral = Config::neutral_row(config.rows[row].high);
    config
        .gate_neutral(row)
        .same_as(config.rows[neutral].point, SAME_POINT)
        .then_some(neutral)
}

fn is_neutral(row: usize) -> bool {
    row == Config::neutral_row(false) || row == Config::neutral_row(true)
}

/// Speed per axis so all axes arrive together (5.4): the longest axis moves at
/// `speed`, every axis is also limited by its maximum speed.
pub fn axis_velocity(from: Point, to: Point, speed: f64, max_speed: [f64; 3]) -> [f64; 3] {
    let distance = [
        (to.x - from.x).abs(),
        (to.y - from.y).abs(),
        (to.z - from.z).abs(),
    ];
    let longest = distance.iter().copied().fold(0.0, f64::max);
    if longest <= 0.0 || speed <= 0.0 {
        return [0.0; 3];
    }
    let time = distance
        .iter()
        .zip(max_speed)
        .map(|(d, max)| d / max)
        .fold(longest / speed, f64::max);
    distance.map(|d| d / time)
}
