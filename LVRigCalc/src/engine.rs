//! All stations, calculated with one call. Memory (including the moving-average
//! buffers) is allocated in `Engine::new`; `execute` does not allocate.

use crate::calc::{calculate, LrcResult, ShaftInput, ShaftResult};
use crate::config::{LrcStationConfig, StationConfig, MAX_AVERAGING, SHAFTS};
use crate::error::ErrorCode;

/// Maximum number of stations in one engine.
pub const MAX_STATIONS: usize = 16;

/// Input arrays, `stations x 8` values in shaft order (SPEC.md section 5).
pub struct InputArrays<'a> {
    /// Shaft speed, rpm.
    pub speed: &'a [f64],
    /// Motor torque, Nm.
    pub motor_torque: &'a [f64],
    /// RTS torque, Nm.
    pub rts_torque: &'a [f64],
    /// Selected SGB gear (0 = single / detect).
    pub sgb_gear: &'a [f64],
}

/// Output arrays: per shaft (`stations x 8`) and one result cluster per station.
pub struct OutputArrays<'a> {
    /// Torque at the UUT, Nm.
    pub shaft_torque: &'a mut [f64],
    /// Speed at the UUT, rpm.
    pub shaft_speed: &'a mut [f64],
    /// Power, kW.
    pub shaft_power: &'a mut [f64],
    /// Torque source used (0 none, 1 RTS, 2 motor).
    pub shaft_source: &'a mut [u8],
    /// SGB gear used (0 = no SGB).
    pub sgb_gear_used: &'a mut [u8],
    /// One result cluster per station.
    pub results: &'a mut [LrcResult],
}

/// Moving average of speed, motor torque and RTS torque per shaft.
#[derive(Clone)]
struct Averager {
    samples: Vec<[[f64; 3]; SHAFTS]>,
    next: usize,
    filled: usize,
}

impl Averager {
    fn new() -> Averager {
        Averager {
            samples: vec![[[0.0; 3]; SHAFTS]; MAX_AVERAGING],
            next: 0,
            filled: 0,
        }
    }

    fn reset(&mut self) {
        self.next = 0;
        self.filled = 0;
    }

    /// Adds one cycle and returns the averaged inputs. Non-finite samples are
    /// kept as they are so the calculation can mark the shaft invalid.
    fn average(&mut self, length: usize, inputs: &mut [ShaftInput; SHAFTS]) {
        if length <= 1 {
            return;
        }
        let slot = &mut self.samples[self.next];
        for (values, input) in slot.iter_mut().zip(inputs.iter()) {
            *values = [input.speed, input.motor_torque, input.rts_torque];
        }
        self.next = (self.next + 1) % length;
        self.filled = (self.filled + 1).min(length);
        for (shaft, input) in inputs.iter_mut().enumerate() {
            let mut sums = [0.0; 3];
            for sample in &self.samples[..self.filled] {
                for (sum, value) in sums.iter_mut().zip(sample[shaft]) {
                    *sum += value;
                }
            }
            let n = self.filled as f64;
            input.speed = sums[0] / n;
            input.motor_torque = sums[1] / n;
            input.rts_torque = sums[2] / n;
        }
    }
}

#[derive(Clone)]
struct Station {
    config: Option<StationConfig>,
    averager: Averager,
    diff_lock: bool,
}

/// All stations.
pub struct Engine {
    stations: Vec<Station>,
}

impl Engine {
    /// Creates an engine for `count` stations (1..=16).
    pub fn new(count: usize) -> Result<Engine, ErrorCode> {
        if !(1..=MAX_STATIONS).contains(&count) {
            return Err(ErrorCode::ArraySize);
        }
        let station = Station {
            config: None,
            averager: Averager::new(),
            diff_lock: false,
        };
        Ok(Engine {
            stations: vec![station; count],
        })
    }

    /// Number of stations.
    pub fn count(&self) -> usize {
        self.stations.len()
    }

    /// Configures a station and clears its averaging buffer.
    pub fn configure(&mut self, id: usize, raw: &LrcStationConfig) -> Result<(), ErrorCode> {
        let mut config = StationConfig::from_raw(raw)?;
        let station = self.stations.get_mut(id).ok_or(ErrorCode::InvalidId)?;
        config.diff_lock = station.diff_lock;
        station.config = Some(config);
        station.averager.reset();
        Ok(())
    }

    /// Sets the AGB diff lock state of a station (kept over `configure`).
    pub fn set_diff_lock(&mut self, id: usize, locked: bool) -> Result<(), ErrorCode> {
        let station = self.stations.get_mut(id).ok_or(ErrorCode::InvalidId)?;
        station.diff_lock = locked;
        if let Some(config) = station.config.as_mut() {
            config.diff_lock = locked;
        }
        Ok(())
    }

    /// Clears the averaging buffer of a configured station.
    pub fn reset(&mut self, id: usize) -> Result<(), ErrorCode> {
        let station = self
            .stations
            .get_mut(id)
            .filter(|station| station.config.is_some())
            .ok_or(ErrorCode::InvalidId)?;
        station.averager.reset();
        Ok(())
    }

    /// Calculates all stations. Unconfigured stations output 0.
    pub fn execute(
        &mut self,
        inputs: &InputArrays,
        outputs: &mut OutputArrays,
    ) -> Result<(), ErrorCode> {
        let count = self.count();
        let per_shaft = count * SHAFTS;
        let lengths_ok = [
            inputs.speed,
            inputs.motor_torque,
            inputs.rts_torque,
            inputs.sgb_gear,
        ]
        .iter()
        .all(|array| array.len() == per_shaft)
            && [
                &*outputs.shaft_torque,
                &*outputs.shaft_speed,
                &*outputs.shaft_power,
            ]
            .iter()
            .all(|array| array.len() == per_shaft)
            && outputs.shaft_source.len() == per_shaft
            && outputs.sgb_gear_used.len() == per_shaft
            && outputs.results.len() == count;
        if !lengths_ok {
            return Err(ErrorCode::ArraySize);
        }

        for (id, station) in self.stations.iter_mut().enumerate() {
            let base = id * SHAFTS;
            let (shafts, result) = match &station.config {
                Some(config) => {
                    let mut shaft_inputs = [ShaftInput::default(); SHAFTS];
                    for (shaft, input) in shaft_inputs.iter_mut().enumerate() {
                        *input = ShaftInput {
                            speed: inputs.speed[base + shaft],
                            motor_torque: inputs.motor_torque[base + shaft],
                            rts_torque: inputs.rts_torque[base + shaft],
                            sgb_gear: inputs.sgb_gear[base + shaft],
                        };
                    }
                    station
                        .averager
                        .average(config.averaging, &mut shaft_inputs);
                    calculate(config, &shaft_inputs)
                }
                None => ([ShaftResult::default(); SHAFTS], LrcResult::default()),
            };
            for (shaft, values) in shafts.iter().enumerate() {
                outputs.shaft_torque[base + shaft] = values.torque;
                outputs.shaft_speed[base + shaft] = values.speed;
                outputs.shaft_power[base + shaft] = values.power;
                outputs.shaft_source[base + shaft] = values.source;
                outputs.sgb_gear_used[base + shaft] = values.sgb_gear_used;
            }
            outputs.results[id] = result;
        }
        Ok(())
    }
}
