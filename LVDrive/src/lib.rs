//! # LVDrive
//!
//! Drive axis blocks for LabVIEW. Behaviour is defined in `SPEC.md`; section
//! numbers in comments refer to it. Built step by step; available now:
//!
//! | Module        | Purpose                                            |
//! |---------------|----------------------------------------------------|
//! | `ramp`        | Ramp block: one ramp-function generator (SPEC 5)   |
//! | `ramp_engine` | Many ramp channels, executed with one call         |
//! | `ffi`         | C functions exported to LabVIEW (only unsafe code) |
//! | `error`       | Error codes                                        |

#![deny(missing_docs)]

pub mod error;
pub mod ffi;
pub mod ramp;
pub mod ramp_engine;
