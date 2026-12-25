//! Version constants of the OSCAL 1.x binding.
//!
//! Each constant holds the version text itself, so a caller reads the version
//! with no import, lookup or resource read. The archive hash lives in
//! `openspec/traceability.json`, not in code.

/// The OSCAL release that this binding was generated from.
pub const OSCAL_RELEASE: &str = "1.2.3";

/// The version of the OSCAL bindings spec artifact that this binding pins.
pub const SPEC_VERSION: &str = "0.14.0+oscal.1.2.3";
