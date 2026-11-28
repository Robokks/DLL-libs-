//! Runs many ramp channels with one call (e.g. a speed and a torque ramp per
//! axis). All memory is allocated in `RampEngine::new`; `execute` does not
//! allocate, so it is safe in a LabVIEW real-time loop.

use crate::error::ErrorCode;
use crate::ramp::{LdrRampConfig, Ramp, RampConfig, RampInputs, RampOutputs};

/// Maximum number of ramp channels in one engine.
pub const MAX_CHANNELS: usize = 256;

/// Input arrays of `execute`, indexed by channel ID.
/// Booleans are LabVIEW Booleans (0 = FALSE, any other value = TRUE).
pub struct RampInputArrays<'a> {
    /// Set point per channel.
    pub setpoint: &'a [f64],
    /// Actual value (feedback) per channel.
    pub actual: &'a [f64],
    /// Ramp enable per channel (FALSE = bypass).
    pub enable: &'a [u8],
    /// Quick stop per channel.
    pub quick_stop: &'a [u8],
    /// Hold per channel.
    pub hold: &'a [u8],
    /// Sync to the actual value (rising edge) per channel.
    pub sync: &'a [u8],
}

impl RampInputArrays<'_> {
    fn all_have_length(&self, count: usize) -> bool {
        self.setpoint.len() == count
            && self.actual.len() == count
            && [self.enable, self.quick_stop, self.hold, self.sync]
                .iter()
                .all(|array| array.len() == count)
    }

    fn for_channel(&self, index: usize) -> RampInputs {
        RampInputs {
            setpoint: self.setpoint[index],
            actual: self.actual[index],
            enable: self.enable[index] != 0,
            quick_stop: self.quick_stop[index] != 0,
            hold: self.hold[index] != 0,
            sync: self.sync[index] != 0,
        }
    }
}

/// Output arrays of `execute`, indexed by channel ID.
pub struct RampOutputArrays<'a> {
    /// Ramped value per channel.
    pub value: &'a mut [f64],
    /// Ramped value in drive counts per channel.
    pub counts: &'a mut [i16],
    /// Ramp over (target reached) per channel.
    pub ramp_over: &'a mut [u8],
    /// Ramp state code per channel (see `RampState`).
    pub state: &'a mut [u8],
    /// Rate of change in units/s per channel.
    pub rate: &'a mut [f64],
}

impl RampOutputArrays<'_> {
    fn all_have_length(&self, count: usize) -> bool {
        self.value.len() == count
            && self.counts.len() == count
            && self.ramp_over.len() == count
            && self.state.len() == count
            && self.rate.len() == count
    }

    fn write(&mut self, index: usize, outputs: &RampOutputs) {
        self.value[index] = outputs.value;
        self.counts[index] = outputs.counts;
        self.ramp_over[index] = u8::from(outputs.ramp_over);
        self.state[index] = outputs.state as u8;
        self.rate[index] = outputs.rate;
    }
}

/// All ramp channels. Unconfigured channels output 0.
pub struct RampEngine {
    channels: Vec<Option<Ramp>>,
}

impl RampEngine {
    /// Creates an engine for `count` channels (1..=256).
    pub fn new(count: usize) -> Result<RampEngine, ErrorCode> {
        if !(1..=MAX_CHANNELS).contains(&count) {
            return Err(ErrorCode::ArraySize);
        }
        Ok(RampEngine {
            channels: vec![None; count],
        })
    }

    /// Number of channels.
    pub fn count(&self) -> usize {
        self.channels.len()
    }

    /// Configures a channel. The current output value is kept, so a running
    /// ramp can be retuned without a jump.
    pub fn configure(&mut self, id: usize, raw: &LdrRampConfig) -> Result<(), ErrorCode> {
        let config = RampConfig::from_raw(raw)?;
        let slot = self.channels.get_mut(id).ok_or(ErrorCode::InvalidId)?;
        let value = slot.as_ref().map_or(0.0, Ramp::value);
        *slot = Some(Ramp::new(config, value));
        Ok(())
    }

    /// Sets the output of a configured channel to `value`.
    pub fn preset(&mut self, id: usize, value: f64) -> Result<(), ErrorCode> {
        let ramp = self
            .channels
            .get_mut(id)
            .and_then(Option::as_mut)
            .ok_or(ErrorCode::InvalidId)?;
        ramp.preset(value);
        Ok(())
    }

    /// Runs one cycle for all channels.
    pub fn execute(
        &mut self,
        now_ms: u32,
        inputs: &RampInputArrays,
        outputs: &mut RampOutputArrays,
    ) -> Result<(), ErrorCode> {
        let count = self.count();
        if !inputs.all_have_length(count) || !outputs.all_have_length(count) {
            return Err(ErrorCode::ArraySize);
        }
        for (index, channel) in self.channels.iter_mut().enumerate() {
            let result = match channel {
                Some(ramp) => ramp.step(now_ms, &inputs.for_channel(index)),
                None => RampOutputs::default(),
            };
            outputs.write(index, &result);
        }
        Ok(())
    }
}
