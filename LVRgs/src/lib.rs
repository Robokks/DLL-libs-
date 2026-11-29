//! # LVRgs
//!
//! Robotic gear shifter block for LabVIEW: plans the X / Y / Z path from the current
//! gear through neutral to the target gear, and runs it cycle by cycle with homing,
//! Auto / Manual mode, torque monitoring and retry. Behaviour: `SPEC.md` (section
//! numbers in comments refer to it).
//!
//! | Module    | Purpose                                                     |
//! |-----------|-------------------------------------------------------------|
//! | `config`  | Configuration cluster, validation, position table geometry  |
//! | `planner` | Path from one table position to another (section 5.1–5.4)   |
//! | `machine` | State machine run once per cycle (sections 5.5–5.9)         |
//! | `ffi`     | C functions exported to LabVIEW (only unsafe code)          |
//! | `diag`    | Location / interlock IDs, events, trace (section 11)        |
//! | `error`   | Error codes and fault codes                                 |

#![deny(missing_docs)]

pub mod config;
pub mod diag;
pub mod error;
pub mod ffi;
pub mod machine;
pub mod planner;
