//! # LVActuator
//!
//! Hydraulic / pneumatic actuator control library for LabVIEW.
//! Behaviour is defined in `SPEC.md`; section numbers in comments refer to it.
//!
//! Module overview:
//!
//! | Module     | Purpose                                              |
//! |------------|------------------------------------------------------|
//! | `types`    | Commands, positions, feedback, fault types, enums    |
//! | `config`   | C configuration layout and validation                |
//! | `timer`    | Roll-over safe millisecond timer                     |
//! | `actuator` | State machine of one actuator                        |
//! | `engine`   | All actuators, executed with one call                |
//! | `sensor`   | Analog position sensor (scaling, signals, faults)    |
//! | `ffi`      | C functions exported to LabVIEW (only unsafe code)   |
//! | `error`    | Error codes                                          |

#![deny(missing_docs)]

pub mod actuator;
pub mod config;
pub mod engine;
pub mod error;
pub mod ffi;
pub mod probe;
pub mod sensor;
pub mod timer;
pub mod types;
