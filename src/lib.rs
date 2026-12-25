//! Rust binding of the OSCAL bindings contract.
//!
//! The crate exposes one module per OSCAL major version. The module [`v1`] holds
//! the version constants and the error model of the first OSCAL major version.

#![forbid(unsafe_code)]

pub mod v1;
