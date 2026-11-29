//! Randomized stress test: thousands of random configurations and random input
//! sequences. Safety rules (invariants) are checked on every cycle, so a bug
//! in a rarely used combination of features shows up here even when no
//! hand-written scenario covers it.
//!
//! Reproducible: every run uses the same seeds. A failure message prints the
//! seed, cycle and actuator, so the case can be replayed:
//!
//! ```text
//! STRESS_TRACE=<seed>:<actuator> cargo test --release --test stress -- --nocapture
//! STRESS_SCENARIOS=30000 cargo test --release --test stress    (longer bug hunt)
//! ```

use lvactuator::config::{LvaActuatorConfig, LvaCommandSettings};
use lvactuator::engine::{Engine, ExecuteInputs, ExecuteOutputs, SensorOutputs};
use lvactuator::error::ErrorCode;
use lvactuator::sensor::LvaSensorConfig;

/// Number of random scenarios (fewer in debug builds to keep `cargo test` fast).
const DEFAULT_SCENARIOS: u64 = if cfg!(debug_assertions) { 300 } else { 3_000 };

/// `STRESS_SCENARIOS=<n>` runs more scenarios (e.g. for a long bug hunt).
fn scenario_count() -> u64 {
    std::env::var("STRESS_SCENARIOS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_SCENARIOS)
}
const CYCLES: usize = 600;
const ACTUATORS: usize = 4;

// ---------------------------------------------------------------------------
// Small deterministic random generator (xorshift64*)
// ---------------------------------------------------------------------------

struct Random(u64);

impl Random {
    fn new(seed: u64) -> Random {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in 0..n.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// TRUE with probability `percent` %.
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u64) as usize]
    }
}

// ---------------------------------------------------------------------------
// Random configurations (mostly valid, sometimes not)
// ---------------------------------------------------------------------------

fn random_command(random: &mut Random) -> LvaCommandSettings {
    LvaCommandSettings {
        solenoid_on_time_ms: random.pick(&[0, 50, 300, 1_000]),
        feedback_delay_ms: random.pick(&[0, 100, 500, 2_000]),
        feedback_mode: random.pick(&[0, 1, 1, 2]),
        feedback_check_enable: random.pick(&[0, 1, 1]),
        fault_enable: random.pick(&[0, 1, 1]),
        solenoid_mode: random.pick(&[0, 1]),
        simulated_travel_ms: random.pick(&[0, 100, 700]),
        feedback_type: random.pick(&[0, 0, 1]),
        retry_count: random.pick(&[0, 0, 1, 3]),
        retry_delay_ms: random.pick(&[0, 50, 400]),
    }
}

fn random_config(random: &mut Random) -> LvaActuatorConfig {
    LvaActuatorConfig {
        medium: random.pick(&[0, 1]),
        acting_type: random.pick(&[0, 1, 1]),
        feedback_count: random.pick(&[0, 2, 2, 3, 3]),
        max_solenoid_on_ms: random.pick(&[0, 0, 800, 5_000]),
        fault_type_enable: random.pick(&[0xFF, 0xFF, 0x0F, 0]),
        interlock_latch: random.pick(&[0, 1]),
        commands: [
            random_command(random),
            random_command(random),
            random_command(random),
        ],
    }
}

fn random_sensor(random: &mut Random) -> LvaSensorConfig {
    LvaSensorConfig {
        feedback_source: random.pick(&[0, 1, 2]),
        raw_at_disengaged: 4.0,
        raw_at_engaged: random.pick(&[20.0, 0.0]),
        disengaged_limit_pct: 2.0,
        engaged_limit_pct: 98.0,
        mid_center_pct: 50.0,
        mid_window_pct: 3.0,
        range_low_pct: -5.0,
        range_high_pct: 105.0,
        out_of_range_delay_ms: random.pick(&[0, 200]),
        no_movement_distance_pct: 2.0,
        no_movement_time_ms: random.pick(&[0, 300]),
        disagreement_delay_ms: random.pick(&[0, 300]),
        sensor_fault_enable: random.pick(&[0b111, 0]),
    }
}

/// Configuration whose three commands are all Momentary (conveyor rules).
fn is_momentary_drive(config: &LvaActuatorConfig) -> bool {
    config.acting_type == 1 && config.commands.iter().all(|c| c.feedback_type == 1)
}

// ---------------------------------------------------------------------------
// Arrays passed to Engine::execute
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Arrays {
    command: Vec<i8>,
    engaged: Vec<u8>,
    disengaged: Vec<u8>,
    mid: Vec<u8>,
    interlock: Vec<u16>,
    permissive: Vec<u8>,
    position_raw: Vec<f32>,
    engage: Vec<u8>,
    disengage: Vec<u8>,
    task_over: Vec<u8>,
    solenoid_timer: Vec<u32>,
    feedback_timer: Vec<u32>,
    position: Vec<u8>,
    travel_time: Vec<u32>,
    cycle_count: Vec<u32>,
    fault_id: Vec<u16>,
    command_error: Vec<u8>,
    retry_attempt: Vec<u8>,
    retry_total: Vec<u32>,
    retry_warning: Vec<u8>,
    actual_position: Vec<f32>,
    speed: Vec<f32>,
    sensor_fault: Vec<u8>,
}

impl Arrays {
    fn new(n: usize) -> Arrays {
        Arrays {
            command: vec![-1; n],
            engaged: vec![0; n],
            disengaged: vec![0; n],
            mid: vec![0; n],
            interlock: vec![0; n],
            permissive: vec![1; n],
            position_raw: vec![4.0; n],
            engage: vec![0; n],
            disengage: vec![0; n],
            task_over: vec![0; n],
            solenoid_timer: vec![0; n],
            feedback_timer: vec![0; n],
            position: vec![0; n],
            travel_time: vec![0; n],
            cycle_count: vec![0; n],
            fault_id: vec![0; n],
            command_error: vec![0; n],
            retry_attempt: vec![0; n],
            retry_total: vec![0; n],
            retry_warning: vec![0; n],
            actual_position: vec![0.0; n],
            speed: vec![0.0; n],
            sensor_fault: vec![0; n],
        }
    }

    fn execute(&mut self, engine: &mut Engine, now_ms: u32, healthy: bool, reset: bool) {
        let inputs = ExecuteInputs {
            command: &self.command,
            engaged_feedback: &self.engaged,
            disengaged_feedback: &self.disengaged,
            mid_feedback: &self.mid,
            fault_reset: reset,
            interlock: &self.interlock,
            permissive: &self.permissive,
            position_raw: Some(&self.position_raw),
        };
        let mut outputs = ExecuteOutputs {
            engage: &mut self.engage,
            disengage: &mut self.disengage,
            task_over: &mut self.task_over,
            solenoid_timer_ms: &mut self.solenoid_timer,
            feedback_timer_ms: &mut self.feedback_timer,
            position: &mut self.position,
            travel_time_ms: &mut self.travel_time,
            cycle_count: &mut self.cycle_count,
            fault_id: &mut self.fault_id,
            command_error: &mut self.command_error,
            retry_attempt: &mut self.retry_attempt,
            retry_total: &mut self.retry_total,
            retry_warning: &mut self.retry_warning,
            sensor: Some(SensorOutputs {
                actual_position_pct: &mut self.actual_position,
                speed_pct_per_s: &mut self.speed,
                sensor_fault: &mut self.sensor_fault,
            }),
        };
        engine
            .execute(now_ms, healthy, &inputs, &mut outputs)
            .expect("execute must accept correctly sized arrays");
    }
}

// ---------------------------------------------------------------------------
// The stress test
// ---------------------------------------------------------------------------

#[test]
fn random_scenarios_keep_all_safety_rules() {
    let mut accepted_configs = 0;

    for seed in 0..scenario_count() {
        let mut random = Random::new(seed);
        let mut engine = Engine::new(ACTUATORS).unwrap();
        let mut arrays = Arrays::new(ACTUATORS);

        // Configure: some actuators get invalid settings and stay unconfigured.
        let mut configs: Vec<Option<LvaActuatorConfig>> = vec![None; ACTUATORS];
        let mut with_sensor = vec![false; ACTUATORS];
        for id in 0..ACTUATORS {
            let config = random_config(&mut random);
            let result = if random.chance(30) {
                let sensor = random_sensor(&mut random);
                // Switches drive the logic unless the source is "sensor only".
                with_sensor[id] = sensor.feedback_source == 1;
                engine.configure_sensor(id, &config, &sensor)
            } else {
                engine.configure(id, &config)
            };
            match result {
                Ok(()) => {
                    configs[id] = Some(config);
                    accepted_configs += 1;
                }
                Err(error) => assert_eq!(error, ErrorCode::InvalidConfig, "seed {seed}"),
            }
        }
        let simulation = random.chance(10);
        engine.set_simulation(simulation);

        let mut now_ms: u32 = if random.chance(20) {
            u32::MAX - 3_000 // cross the tick roll-over
        } else {
            0
        };

        for cycle in 0..CYCLES {
            now_ms = now_ms.wrapping_add(random.pick(&[1, 10, 10, 20, 50, 400]) as u32);
            let healthy = !random.chance(2);
            let reset = random.chance(3);

            for id in 0..ACTUATORS {
                if random.chance(5) {
                    arrays.command[id] = random.pick(&[-1, 0, 1, 2, 2, 7]);
                }
                if random.chance(15) {
                    arrays.engaged[id] = random.pick(&[0, 0, 1]);
                    arrays.disengaged[id] = random.pick(&[0, 0, 1]);
                    arrays.mid[id] = random.pick(&[0, 0, 0, 1]);
                }
                if random.chance(3) {
                    arrays.interlock[id] = random.pick(&[5, 0, 0, 0, 65535]);
                }
                if random.chance(3) {
                    arrays.permissive[id] = random.pick(&[0, 1, 1, 1]);
                }
                if random.chance(20) {
                    arrays.position_raw[id] =
                        random.pick(&[4.0, 12.0, 20.0, 19.8, 0.0, 25.0, f32::NAN, f32::INFINITY]);
                }
            }

            arrays.execute(&mut engine, now_ms, healthy, reset);
            if cycle == 0 {
                // Start-up: the DLL reads the position and drives nothing.
                assert!(
                    arrays
                        .engage
                        .iter()
                        .chain(&arrays.disengage)
                        .all(|&on| on == 0),
                    "output ON in the first cycle (seed {seed})"
                );
            }
            let moment = Moment {
                seed,
                cycle,
                now_ms,
                healthy,
                reset,
            };
            trace(&moment, &arrays, &configs, &with_sensor);

            for id in 0..ACTUATORS {
                let context = format!("seed {seed}, cycle {cycle}, actuator {id}");
                let switches_drive = !with_sensor[id] && !simulation;
                check_invariants(
                    &arrays,
                    id,
                    configs[id].as_ref(),
                    healthy,
                    switches_drive,
                    &context,
                );
            }
        }
    }

    assert!(
        accepted_configs > 0,
        "the generator must produce valid configurations"
    );
}

/// One cycle of one scenario (for the trace).
#[derive(Clone, Copy)]
struct Moment {
    seed: u64,
    cycle: usize,
    now_ms: u32,
    healthy: bool,
    reset: bool,
}

/// Replay aid: `STRESS_TRACE=<seed>:<actuator>` prints every cycle of that case.
fn trace(
    moment: &Moment,
    arrays: &Arrays,
    configs: &[Option<LvaActuatorConfig>],
    with_sensor: &[bool],
) {
    let Moment {
        seed,
        cycle,
        now_ms,
        healthy,
        reset,
    } = *moment;
    let Ok(wanted) = std::env::var("STRESS_TRACE") else {
        return;
    };
    let Some((wanted_seed, wanted_id)) = wanted.split_once(':') else {
        return;
    };
    if wanted_seed.parse() != Ok(seed) {
        return;
    }
    let id: usize = wanted_id.parse().unwrap_or(0);
    if cycle == 0 {
        eprintln!("config {:?}\nsensor only {}", configs[id], with_sensor[id]);
    }
    eprintln!(
        "c{cycle:3} t{now_ms:10} ok{} rst{} cmd{:2} fb(d{} e{} m{}) il{} pm{} -> eng{} dis{} \
         over{} pos{} fault{} err{} try{} sfault{}",
        u8::from(healthy),
        u8::from(reset),
        arrays.command[id],
        arrays.disengaged[id],
        arrays.engaged[id],
        arrays.mid[id],
        arrays.interlock[id],
        arrays.permissive[id],
        arrays.engage[id],
        arrays.disengage[id],
        arrays.task_over[id],
        arrays.position[id],
        arrays.fault_id[id],
        arrays.command_error[id],
        arrays.retry_attempt[id],
        arrays.sensor_fault[id],
    );
}

/// Safety rules that must hold after every cycle.
fn check_invariants(
    arrays: &Arrays,
    id: usize,
    config: Option<&LvaActuatorConfig>,
    healthy: bool,
    switches_drive_logic: bool,
    context: &str,
) {
    let engage = arrays.engage[id] != 0;
    let disengage = arrays.disengage[id] != 0;
    let any_output = engage || disengage;

    // Never both outputs at the same time.
    assert!(!(engage && disengage), "both outputs ON ({context})");

    let Some(config) = config else {
        // Unconfigured actuators drive nothing.
        assert!(!any_output, "unconfigured actuator drives ({context})");
        assert_eq!(arrays.fault_id[id], 0, "{context}");
        return;
    };

    // Outputs OFF when unhealthy, interlocked or faulted.
    if !healthy {
        assert!(
            !any_output,
            "output ON with System Health FALSE ({context})"
        );
    }
    if arrays.interlock[id] != 0 {
        assert!(
            !any_output,
            "output ON with an interlock active ({context})"
        );
    }
    if arrays.fault_id[id] != 0 || arrays.sensor_fault[id] != 0 {
        assert!(!any_output, "output ON while faulted ({context})");
        assert_eq!(
            arrays.task_over[id], 0,
            "Task Over while faulted ({context})"
        );
    }

    // Fault ID belongs to this actuator: ID x 8 + n, n = 1..8.
    let fault_id = arrays.fault_id[id];
    if fault_id != 0 {
        let owner = (fault_id - 1) / 8;
        let fault_type = (fault_id - 1) % 8 + 1;
        assert_eq!(
            owner as usize, id,
            "fault ID of another actuator ({context})"
        );
        assert!((1..=8).contains(&fault_type), "{context}");
    }

    // Value ranges.
    assert!(arrays.position[id] <= 4, "position code ({context})");
    assert!(arrays.command_error[id] <= 10, "error code ({context})");
    assert!(
        arrays.sensor_fault[id] <= 3,
        "sensor fault code ({context})"
    );
    assert!(arrays.retry_attempt[id] <= 10, "retry attempt ({context})");

    // Moving means a command is running, so it is not completed.
    if arrays.position[id] == 4 {
        assert_eq!(arrays.task_over[id], 0, "Moving with Task Over ({context})");
    }

    // Single acting: there is no disengage solenoid.
    if config.acting_type == 0 {
        assert!(!disengage, "single acting drives disengage ({context})");
    }

    // Timers never exceed the longest configured time.
    let longest = config
        .commands
        .iter()
        .map(|c| c.solenoid_on_time_ms.max(c.feedback_delay_ms))
        .max()
        .unwrap_or(0);
    assert!(
        arrays.solenoid_timer[id] <= longest,
        "solenoid timer ({context})"
    );
    assert!(
        arrays.feedback_timer[id] <= longest,
        "feedback timer ({context})"
    );

    // Momentary drive (conveyor) without position sensor: never run towards an
    // end whose sensor is ON, that is where the stopper is (SPEC.md 16).
    // Only when the switch inputs drive the logic (not in simulation mode and
    // not with "sensor only" feedback, where the DLL ignores them).
    if is_momentary_drive(config) && switches_drive_logic {
        assert!(
            !(engage && arrays.engaged[id] != 0),
            "momentary: engage ON with the top sensor ON ({context})"
        );
        assert!(
            !(disengage && arrays.disengaged[id] != 0),
            "momentary: disengage ON with the bottom sensor ON ({context})"
        );
    }
}

/// Completely random raw values must never crash the configuration check.
#[test]
fn garbage_configurations_never_panic() {
    let mut random = Random::new(0xBAD);
    let mut engine = Engine::new(1).unwrap();
    for _ in 0..20_000 {
        let mut raw = [0u32; 30];
        for value in raw.iter_mut() {
            *value = match random.below(4) {
                0 => 0,
                1 => 1,
                2 => random.below(5) as u32,
                _ => random.next() as u32,
            };
        }
        let command = |offset: usize| LvaCommandSettings {
            solenoid_on_time_ms: raw[offset],
            feedback_delay_ms: raw[offset + 1],
            feedback_mode: raw[offset + 2],
            feedback_check_enable: raw[offset + 3],
            fault_enable: raw[offset + 4],
            solenoid_mode: raw[offset + 5],
            simulated_travel_ms: raw[offset + 6],
            feedback_type: raw[offset + 7],
            retry_count: raw[offset + 8],
            retry_delay_ms: raw[offset + 9] % 1_000,
        };
        let config = LvaActuatorConfig {
            medium: raw[0] % 3,
            acting_type: raw[1] % 3,
            feedback_count: raw[2] % 5,
            max_solenoid_on_ms: raw[3],
            fault_type_enable: raw[4],
            interlock_latch: raw[5] % 3,
            commands: [command(0), command(6), command(10)],
        };
        let float = |random: &mut Random| {
            random.pick(&[
                0.0,
                2.0,
                50.0,
                98.0,
                -5.0,
                105.0,
                f32::NAN,
                f32::INFINITY,
                -1e30,
            ])
        };
        let sensor = LvaSensorConfig {
            feedback_source: raw[6] % 4,
            raw_at_disengaged: float(&mut random),
            raw_at_engaged: float(&mut random),
            disengaged_limit_pct: float(&mut random),
            engaged_limit_pct: float(&mut random),
            mid_center_pct: float(&mut random),
            mid_window_pct: float(&mut random),
            range_low_pct: float(&mut random),
            range_high_pct: float(&mut random),
            out_of_range_delay_ms: raw[7],
            no_movement_distance_pct: float(&mut random),
            no_movement_time_ms: raw[8],
            disagreement_delay_ms: raw[9],
            sensor_fault_enable: raw[10] % 16,
        };
        let _ = engine.configure(0, &config);
        let _ = engine.configure_sensor(0, &config, &sensor);
    }
}
