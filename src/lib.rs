//! Rust binding of the OSCAL bindings contract.
//!
//! The crate exposes one module per OSCAL major version. The module [`v1`] holds
//! the version constants and the error model of the first OSCAL major version.

#![forbid(unsafe_code)]

pub mod v1;

/// The entry points of the fuzz targets, present only in a build with
/// `--cfg fuzzing`.
#[cfg(fuzzing)]
#[doc(hidden)]
pub mod fuzzing;
