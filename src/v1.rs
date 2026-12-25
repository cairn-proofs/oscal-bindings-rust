//! Version constants and the error model of the OSCAL 1.x binding.
//!
//! Each constant holds the version text itself, so a caller reads the version
//! with no import, lookup or resource read. The archive hash lives in
//! `openspec/traceability.json`, not in code. The types [`Category`],
//! [`Entry`], [`Error`] and [`Version`] hold the error model of the first
//! OSCAL major version.

mod error;

pub use error::{Category, Entry, Error, Version};

/// The OSCAL release that this binding was generated from.
pub const OSCAL_RELEASE: &str = "1.2.3";

/// The version of the OSCAL bindings spec artifact that this binding pins.
pub const SPEC_VERSION: &str = "0.14.0+oscal.1.2.3";
