//! Actuator configuration: the C layout passed by LabVIEW and its validation.
//!
//! LabVIEW passes `LvaActuatorConfig` as a cluster. Every field is a U32 so the
//! layout has no padding and is identical on Windows x86 / x64 and Linux.
//! `ActuatorConfig::from_raw` checks all rules of SPEC.md section 11 and
//! converts the raw numbers into typed values used by the logic.

use crate::error::ErrorCode;
use crate::types::{
    ActingType, FeedbackCount, FeedbackMode, FeedbackType, Medium, SolenoidMode, Target,
};

// ---------------------------------------------------------------------------
// C layout (must match lvactuator.h)
// ---------------------------------------------------------------------------

/// Settings for one command (disengage, engage or mid).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LvaCommandSettings {
    /// Pulse length of the solenoid in ms (also the Bypass completion time).
    pub solenoid_on_time_ms: u32,
    /// Maximum time to wait for the feedback in ms.
    pub feedback_delay_ms: u32,
    /// 0 = Bypass, 1 = Feedback only, 2 = Feedback + Time.
    pub feedback_mode: u32,
    /// 0 = feedback not checked (behaves as Bypass), 1 = checked.
    pub feedback_check_enable: u32,
    /// 0 = no fault generated for this command, 1 = faults enabled.
    pub fault_enable: u32,
    /// 0 = Pulse, 1 = Hold until feedback (double acting only).
    pub solenoid_mode: u32,
    /// Simulated travel time in ms (simulation mode only).
    pub simulated_travel_ms: u32,
    /// 0 = Continuous, 1 = Momentary (SPEC.md section 16).
    pub feedback_type: u32,
    /// Extra attempts before the fault, 0..=10 (SPEC.md section 17).
    pub retry_count: u32,
    /// Pause with outputs OFF between attempts.
    pub retry_delay_ms: u32,
}

/// Complete configuration of one actuator.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LvaActuatorConfig {
    /// 0 = Hydraulic, 1 = Pneumatic.
    pub medium: u32,
    /// 0 = Single acting (spring return), 1 = Double acting.
    pub acting_type: u32,
    /// Number of feedback signals: 0, 2 or 3.
    pub feedback_count: u32,
    /// Coil protection in ms, 0 = disabled.
    pub max_solenoid_on_ms: u32,
    /// Bit mask, bit 0 = fault type 1 ... bit 7 = fault type 8.
    pub fault_type_enable: u32,
    /// 1 = an interlock trip is latched as fault type 8.
    pub interlock_latch: u32,
    /// Settings per command: index 0 disengage, 1 engage, 2 mid.
    pub commands: [LvaCommandSettings; 3],
}

// ---------------------------------------------------------------------------
// Validated configuration used by the logic
// ---------------------------------------------------------------------------

/// Validated settings for one command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSettings {
    /// Pulse length of the solenoid in ms (also the Bypass completion time).
    pub solenoid_on_time_ms: u32,
    /// Maximum time to wait for the feedback in ms (maximum run time for Momentary).
    pub feedback_delay_ms: u32,
    /// Effective mode: Bypass when feedback check is disabled.
    pub feedback_mode: FeedbackMode,
    /// Faults are generated for this command only when TRUE.
    pub fault_enable: bool,
    /// Pulse or hold until feedback (double acting).
    pub solenoid_mode: SolenoidMode,
    /// Travel time used in simulation mode.
    pub simulated_travel_ms: u32,
    /// Continuous or Momentary feedback (SPEC.md section 16).
    pub feedback_type: FeedbackType,
    /// Extra attempts before the fault (SPEC.md section 17).
    pub retry_count: u8,
    /// Pause with outputs OFF between attempts.
    pub retry_delay_ms: u32,
}

impl CommandSettings {
    /// Is the feedback checked for this command?
    pub fn checks_feedback(&self) -> bool {
        self.feedback_mode != FeedbackMode::Bypass
    }
}

/// Validated configuration of one actuator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActuatorConfig {
    /// Hydraulic or pneumatic (does not change the logic).
    pub medium: Medium,
    /// Single acting (spring return) or double acting.
    pub acting_type: ActingType,
    /// Number of feedback signals: none, 2 or 3 (3 = mid position exists).
    pub feedback_count: FeedbackCount,
    /// Coil protection: maximum continuous solenoid ON time in ms, 0 = disabled.
    pub max_solenoid_on_ms: u32,
    /// Bit mask: bit 0 = fault type 1 ... bit 7 = fault type 8.
    pub fault_type_enable: u8,
    /// An interlock trip is latched as fault type 8 when TRUE.
    pub interlock_latch: bool,
    commands: [CommandSettings; 3],
}

impl ActuatorConfig {
    /// Settings for a command.
    pub fn settings(&self, target: Target) -> &CommandSettings {
        &self.commands[target.index()]
    }

    /// Can this actuator go to the mid position?
    pub fn supports_mid(&self) -> bool {
        self.acting_type == ActingType::Double && self.feedback_count == FeedbackCount::Three
    }

    /// Checks and converts the configuration received from LabVIEW.
    pub fn from_raw(raw: &LvaActuatorConfig) -> Result<ActuatorConfig, ErrorCode> {
        let medium = match raw.medium {
            0 => Medium::Hydraulic,
            1 => Medium::Pneumatic,
            _ => return Err(ErrorCode::InvalidConfig),
        };
        let acting_type = match raw.acting_type {
            0 => ActingType::Single,
            1 => ActingType::Double,
            _ => return Err(ErrorCode::InvalidConfig),
        };
        let feedback_count = match raw.feedback_count {
            0 => FeedbackCount::None,
            2 => FeedbackCount::Two,
            3 => FeedbackCount::Three,
            _ => return Err(ErrorCode::InvalidConfig),
        };

        // A mid position needs a double acting actuator.
        if acting_type == ActingType::Single && feedback_count == FeedbackCount::Three {
            return Err(ErrorCode::InvalidConfig);
        }

        let fault_type_enable =
            u8::try_from(raw.fault_type_enable).map_err(|_| ErrorCode::InvalidConfig)?;

        let mut config = ActuatorConfig {
            medium,
            acting_type,
            feedback_count,
            max_solenoid_on_ms: raw.max_solenoid_on_ms,
            fault_type_enable,
            interlock_latch: parse_bool(raw.interlock_latch)?,
            commands: [UNUSED_COMMAND; 3],
        };

        for target in Target::ALL {
            // Mid settings are ignored when the actuator has no mid position.
            if target == Target::Mid && !config.supports_mid() {
                continue;
            }
            config.commands[target.index()] =
                validate_command(&raw.commands[target.index()], target, &config)?;
        }

        Ok(config)
    }
}

/// Maximum Retry Count per command.
const MAX_RETRY_COUNT: u8 = 10;

/// Placeholder for commands the actuator cannot execute.
const UNUSED_COMMAND: CommandSettings = CommandSettings {
    solenoid_on_time_ms: 0,
    feedback_delay_ms: 0,
    feedback_mode: FeedbackMode::Bypass,
    fault_enable: false,
    solenoid_mode: SolenoidMode::Pulse,
    simulated_travel_ms: 0,
    feedback_type: FeedbackType::Continuous,
    retry_count: 0,
    retry_delay_ms: 0,
};

/// Validates the settings of one command (SPEC.md section 11, config validation).
fn validate_command(
    raw: &LvaCommandSettings,
    target: Target,
    config: &ActuatorConfig,
) -> Result<CommandSettings, ErrorCode> {
    let requested_mode = match raw.feedback_mode {
        0 => FeedbackMode::Bypass,
        1 => FeedbackMode::FeedbackOnly,
        2 => FeedbackMode::FeedbackAndTime,
        _ => return Err(ErrorCode::InvalidConfig),
    };
    let solenoid_mode = match raw.solenoid_mode {
        0 => SolenoidMode::Pulse,
        1 => SolenoidMode::HoldUntilFeedback,
        _ => return Err(ErrorCode::InvalidConfig),
    };
    let feedback_type = match raw.feedback_type {
        0 => FeedbackType::Continuous,
        1 => FeedbackType::Momentary,
        _ => return Err(ErrorCode::InvalidConfig),
    };
    let check_enable = parse_bool(raw.feedback_check_enable)?;
    let fault_enable = parse_bool(raw.fault_enable)?;

    // Feedback check disabled -> always Bypass (SPEC.md section 5).
    let mut feedback_mode = if check_enable {
        requested_mode
    } else {
        FeedbackMode::Bypass
    };

    // Mid does not use Feedback + Time: it always stops at the mid feedback.
    if target == Target::Mid && feedback_mode == FeedbackMode::FeedbackAndTime {
        feedback_mode = FeedbackMode::FeedbackOnly;
    }

    let checks_feedback = feedback_mode != FeedbackMode::Bypass;

    // Feedback can only be checked when feedback signals exist.
    if checks_feedback && config.feedback_count == FeedbackCount::None {
        return Err(ErrorCode::InvalidConfig);
    }
    // A checked feedback needs a timeout.
    if checks_feedback && raw.feedback_delay_ms == 0 {
        return Err(ErrorCode::InvalidConfig);
    }
    // Hold until feedback needs a feedback to stop on.
    if solenoid_mode == SolenoidMode::HoldUntilFeedback && !checks_feedback {
        return Err(ErrorCode::InvalidConfig);
    }
    // Momentary: double acting, held until the sensor edge (SPEC.md 16.1).
    if feedback_type == FeedbackType::Momentary {
        let holds_until_feedback =
            target == Target::Mid || solenoid_mode == SolenoidMode::HoldUntilFeedback;
        let valid = config.acting_type == ActingType::Double
            && feedback_mode == FeedbackMode::FeedbackOnly
            && holds_until_feedback;
        if !valid {
            return Err(ErrorCode::InvalidConfig);
        }
    }

    // Retry count limit (SPEC.md 17.1).
    let retry_count = u8::try_from(raw.retry_count)
        .ok()
        .filter(|&count| count <= MAX_RETRY_COUNT)
        .ok_or(ErrorCode::InvalidConfig)?;

    // A double acting pulse of 0 ms would never move the actuator.
    let uses_pulse = match feedback_mode {
        FeedbackMode::Bypass => true,
        FeedbackMode::FeedbackOnly => target != Target::Mid && solenoid_mode == SolenoidMode::Pulse,
        FeedbackMode::FeedbackAndTime => false,
    };
    if config.acting_type == ActingType::Double && uses_pulse && raw.solenoid_on_time_ms == 0 {
        return Err(ErrorCode::InvalidConfig);
    }

    Ok(CommandSettings {
        solenoid_on_time_ms: raw.solenoid_on_time_ms,
        feedback_delay_ms: raw.feedback_delay_ms,
        feedback_mode,
        fault_enable,
        solenoid_mode,
        simulated_travel_ms: raw.simulated_travel_ms,
        feedback_type,
        retry_count,
        retry_delay_ms: raw.retry_delay_ms,
    })
}

/// Accepts only 0 or 1 for boolean settings.
fn parse_bool(value: u32) -> Result<bool, ErrorCode> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(ErrorCode::InvalidConfig),
    }
}
