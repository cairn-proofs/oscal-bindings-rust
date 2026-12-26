// Copyright 2026 Always August, LLC
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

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
