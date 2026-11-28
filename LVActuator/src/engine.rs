//! The engine holds all actuators and runs them with one `execute` call.
//!
//! All memory is allocated once in `Engine::new`. `execute` does not allocate,
//! so it is safe to call from a LabVIEW real-time loop.

use crate::actuator::{Actuator, ActuatorInputs, ActuatorOutputs, CycleContext};
use crate::config::{ActuatorConfig, LvaActuatorConfig};
use crate::error::ErrorCode;
use crate::sensor::{LvaSensorConfig, SensorConfig};
use crate::types::Feedback;

/// Maximum number of actuators in one engine.
pub const MAX_ACTUATORS: usize = 256;

/// Inputs of `execute`: arrays indexed by actuator ID, plus common values.
/// Booleans are LabVIEW Booleans (0 = FALSE, any other value = TRUE).
pub struct ExecuteInputs<'a> {
    pub command: &'a [i8],
    pub engaged_feedback: &'a [u8],
    pub disengaged_feedback: &'a [u8],
    pub mid_feedback: &'a [u8],
    /// Common fault reset: rising edge clears the faults of all actuators.
    pub fault_reset: bool,
    pub interlock: &'a [u8],
    pub permissive: &'a [u8],
    /// Raw position sensor values; `None` when called through `LVA_Execute`.
    pub position_raw: Option<&'a [f32]>,
}

impl ExecuteInputs<'_> {
    fn all_have_length(&self, count: usize) -> bool {
        self.command.len() == count
            && [
                self.engaged_feedback,
                self.disengaged_feedback,
                self.mid_feedback,
                self.interlock,
                self.permissive,
            ]
            .iter()
            .all(|array| array.len() == count)
            && self.position_raw.map_or(true, |array| array.len() == count)
    }

    fn for_actuator(&self, index: usize) -> ActuatorInputs {
        ActuatorInputs {
            command: self.command[index],
            feedback: Feedback {
                disengaged: self.disengaged_feedback[index] != 0,
                engaged: self.engaged_feedback[index] != 0,
                mid: self.mid_feedback[index] != 0,
            },
            fault_reset: self.fault_reset,
            interlock_ok: self.interlock[index] != 0,
            permissive: self.permissive[index] != 0,
            position_raw: self.position_raw.map_or(0.0, |array| array[index]),
        }
    }
}

/// Output arrays of `execute`, indexed by actuator ID.
pub struct ExecuteOutputs<'a> {
    pub engage: &'a mut [u8],
    pub disengage: &'a mut [u8],
    pub task_over: &'a mut [u8],
    pub solenoid_timer_ms: &'a mut [u32],
    pub feedback_timer_ms: &'a mut [u32],
    pub position: &'a mut [u8],
    pub travel_time_ms: &'a mut [u32],
    pub cycle_count: &'a mut [u32],
    pub fault_id: &'a mut [u16],
    pub command_error: &'a mut [u8],
    pub retry_attempt: &'a mut [u8],
    pub retry_total: &'a mut [u32],
    pub retry_warning: &'a mut [u8],
    /// Position sensor outputs; `None` when called through `LVA_Execute`.
    pub sensor: Option<SensorOutputs<'a>>,
}

/// Additional output arrays of `LVA_ExecuteSensor` (SPEC.md 15.6).
pub struct SensorOutputs<'a> {
    pub actual_position_pct: &'a mut [f32],
    pub speed_pct_per_s: &'a mut [f32],
    pub sensor_fault: &'a mut [u8],
}

impl ExecuteOutputs<'_> {
    fn all_have_length(&self, count: usize) -> bool {
        [
            self.engage.len(),
            self.disengage.len(),
            self.task_over.len(),
            self.solenoid_timer_ms.len(),
            self.feedback_timer_ms.len(),
            self.position.len(),
            self.travel_time_ms.len(),
            self.cycle_count.len(),
            self.fault_id.len(),
            self.command_error.len(),
            self.retry_attempt.len(),
            self.retry_total.len(),
            self.retry_warning.len(),
        ]
        .iter()
        .all(|&length| length == count)
            && self.sensor.as_ref().map_or(true, |sensor| {
                sensor.actual_position_pct.len() == count
                    && sensor.speed_pct_per_s.len() == count
                    && sensor.sensor_fault.len() == count
            })
    }

    fn write(&mut self, index: usize, outputs: &ActuatorOutputs) {
        self.engage[index] = u8::from(outputs.engage);
        self.disengage[index] = u8::from(outputs.disengage);
        self.task_over[index] = u8::from(outputs.task_over);
        self.solenoid_timer_ms[index] = outputs.solenoid_remaining_ms;
        self.feedback_timer_ms[index] = outputs.feedback_remaining_ms;
        self.position[index] = outputs.position as u8;
        self.travel_time_ms[index] = outputs.travel_time_ms;
        self.cycle_count[index] = outputs.cycle_count;
        self.fault_id[index] = outputs.fault_id;
        self.command_error[index] = outputs.command_error as u8;
        self.retry_attempt[index] = outputs.retry_attempt;
        self.retry_total[index] = outputs.retry_total;
        self.retry_warning[index] = u8::from(outputs.retry_warning);
        if let Some(sensor) = self.sensor.as_mut() {
            sensor.actual_position_pct[index] = outputs.actual_position_pct;
            sensor.speed_pct_per_s[index] = outputs.speed_pct_per_s;
            sensor.sensor_fault[index] = outputs.sensor_fault;
        }
    }
}

/// Status of one actuator as of the last `execute` call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActuatorStatus {
    pub last_command: i8,
    pub outputs: ActuatorOutputs,
}

/// All actuators of the library.
pub struct Engine {
    actuators: Vec<Actuator>,
    simulation: bool,
    first_out_fault_id: u16,
}

impl Engine {
    /// Creates an engine for `count` actuators (1..=256).
    pub fn new(count: usize) -> Result<Engine, ErrorCode> {
        if !(1..=MAX_ACTUATORS).contains(&count) {
            return Err(ErrorCode::ArraySize);
        }
        // count <= 256, so every ID fits in u16.
        let actuators = (0..count as u16).map(Actuator::new).collect();
        Ok(Engine {
            actuators,
            simulation: false,
            first_out_fault_id: 0,
        })
    }

    pub fn count(&self) -> usize {
        self.actuators.len()
    }

    /// Configures an actuator without position sensor (removes any sensor).
    pub fn configure(&mut self, id: usize, raw: &LvaActuatorConfig) -> Result<(), ErrorCode> {
        self.configure_with_sensor(id, raw, None)
    }

    /// Configures an actuator with position sensor settings (SPEC.md 15).
    pub fn configure_sensor(
        &mut self,
        id: usize,
        raw: &LvaActuatorConfig,
        sensor: &LvaSensorConfig,
    ) -> Result<(), ErrorCode> {
        self.configure_with_sensor(id, raw, Some(sensor))
    }

    fn configure_with_sensor(
        &mut self,
        id: usize,
        raw: &LvaActuatorConfig,
        sensor: Option<&LvaSensorConfig>,
    ) -> Result<(), ErrorCode> {
        let config = ActuatorConfig::from_raw(raw)?;
        let sensor = match sensor {
            Some(sensor) => SensorConfig::from_raw(sensor, config.feedback_count)?,
            None => None,
        };
        let actuator = self.actuators.get_mut(id).ok_or(ErrorCode::InvalidId)?;
        actuator.configure(config, sensor);
        if self.simulation {
            actuator.start_simulation();
        }
        Ok(())
    }

    /// Runs one cycle for all actuators. Unconfigured actuators output zeros.
    pub fn execute(
        &mut self,
        now_ms: u32,
        system_healthy: bool,
        inputs: &ExecuteInputs,
        outputs: &mut ExecuteOutputs,
    ) -> Result<(), ErrorCode> {
        let count = self.count();
        if !inputs.all_have_length(count) || !outputs.all_have_length(count) {
            return Err(ErrorCode::ArraySize);
        }

        let cycle = CycleContext {
            now_ms,
            system_healthy,
            simulation: self.simulation,
        };
        let mut any_fault = false;

        for (index, actuator) in self.actuators.iter_mut().enumerate() {
            let result = actuator.execute(&inputs.for_actuator(index), &cycle);
            outputs.write(index, &result);

            if result.fault_id != 0 {
                any_fault = true;
                if self.first_out_fault_id == 0 {
                    self.first_out_fault_id = result.fault_id;
                }
            }
        }

        // First-out clears once all faults have been reset (SPEC.md 14.6).
        if !any_fault {
            self.first_out_fault_id = 0;
        }
        Ok(())
    }

    /// First fault since the last time no fault was active (0 = none).
    pub fn first_out_fault_id(&self) -> u16 {
        self.first_out_fault_id
    }

    pub fn reset(&mut self, id: usize) -> Result<(), ErrorCode> {
        self.configured_mut(id)?.reset_fault();
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.actuators.iter_mut().for_each(Actuator::reset_fault);
    }

    pub fn status(&self, id: usize) -> Result<ActuatorStatus, ErrorCode> {
        let actuator = self
            .actuators
            .get(id)
            .filter(|actuator| actuator.is_configured())
            .ok_or(ErrorCode::InvalidId)?;
        Ok(ActuatorStatus {
            last_command: actuator.last_command(),
            outputs: actuator.last_outputs(),
        })
    }

    pub fn set_cycle_count(&mut self, id: usize, value: u32) -> Result<(), ErrorCode> {
        self.configured_mut(id)?.set_cycle_count(value);
        Ok(())
    }

    pub fn set_simulation(&mut self, enabled: bool) {
        if enabled && !self.simulation {
            self.actuators
                .iter_mut()
                .for_each(Actuator::start_simulation);
        }
        self.simulation = enabled;
    }

    fn configured_mut(&mut self, id: usize) -> Result<&mut Actuator, ErrorCode> {
        self.actuators
            .get_mut(id)
            .filter(|actuator| actuator.is_configured())
            .ok_or(ErrorCode::InvalidId)
    }
}
