//! # LVRigCalc
//!
//! Drivetrain test rig calculations for LabVIEW: power, losses, efficiency,
//! gear ratios, gear detection, torque split. Behaviour: `SPEC.md` (section
//! numbers in comments refer to it).
//!
//! | Module   | Purpose                                                   |
//! |----------|-----------------------------------------------------------|
//! | `config` | Configuration cluster, validation, rig layouts            |
//! | `calc`   | Calculation of one station for one cycle                  |
//! | `engine` | All stations with averaging, one call per loop            |
//! | `ffi`    | C functions exported to LabVIEW (only unsafe code)        |
//! | `error`  | Error codes                                               |

#![deny(missing_docs)]

pub mod calc;
pub mod config;
pub mod engine;
pub mod error;
pub mod ffi;
