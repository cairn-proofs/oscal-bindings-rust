//! The typed model of OSCAL 1.2.3, generated from the naming manifest.
//!
//! `cargo xtask gen` writes the files below this module from `names.json` and
//! the vendored schema. The module holds the 244 manifest types and the 15
//! constrained scalar types. The two `control-implementation` types have the
//! names `ComponentDefinitionControlImplementation` and
//! `SspControlImplementation`.
//!
//! Each struct and enum is `#[non_exhaustive]`. A caller builds a struct with
//! its `new` constructor and sets the optional fields, and builds an enum,
//! a union or a document union with a variant. A caller builds a scalar with
//! the checked `new` of its type. The namespace `v1` can then hold a later
//! OSCAL 1.x release that adds an optional member or an allowed value.
//!
//! The generator keeps the files byte for byte. `cargo xtask gen --check`
//! compares them with a fresh generation.

#[rustfmt::skip]
#[allow(
    clippy::large_enum_variant,
    clippy::enum_variant_names,
    reason = "the variants and their names come from the manifest and the allowed values of OSCAL"
)]
mod types;
#[rustfmt::skip]
mod scalar;
#[rustfmt::skip]
#[cfg_attr(not(test), expect(dead_code, reason = "the codec of #12 reads the OSCAL keys"))]
mod keys;
#[cfg(test)]
mod tests;

pub use scalar::*;
pub use types::*;
