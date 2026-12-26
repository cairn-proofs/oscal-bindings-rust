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

//! Version constants and the error model of the OSCAL 1.x binding.
//!
//! Each constant holds the version text itself, so a caller reads the version
//! with no import, lookup or resource read. The archive hash lives in
//! `openspec/traceability.json`, not in code. The types [`Category`],
//! [`Entry`], [`Error`] and [`Version`] hold the error model of the first
//! OSCAL major version. The public module [`model`] holds the typed model of
//! the naming manifest.

mod error;

#[cfg(test)]
mod corpus;

pub use error::{Category, Entry, Error, Version};

/// The typed model of the naming manifest.
pub mod model;

#[cfg_attr(
    not(any(test, fuzzing)),
    expect(dead_code, reason = "the parse operations of later issues read JSON")
)]
#[cfg_attr(fuzzing, allow(dead_code))]
pub(crate) mod json;

#[cfg_attr(
    not(any(test, fuzzing)),
    expect(
        dead_code,
        reason = "the schema check, element validation and the builders of later issues check datatypes"
    )
)]
#[cfg_attr(fuzzing, allow(dead_code))]
pub(crate) mod datatype;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the schema check and the constraint manifest of later issues match patterns"
    )
)]
pub(crate) mod pattern;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the constraint kinds of a later issue evaluate the manifest queries"
    )
)]
pub(crate) mod query;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the parse operations of later issues check the tree against the schema"
    )
)]
pub(crate) mod schema;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the parse and serialize operations of #13 decode and encode the model"
    )
)]
pub(crate) mod codec;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the back-matter builder and profile resolution of later issues derive identifiers"
    )
)]
pub(crate) mod uuid;

/// The OSCAL release that this binding was generated from.
pub const OSCAL_RELEASE: &str = "1.2.3";

/// The version of the OSCAL bindings spec artifact that this binding pins.
pub const SPEC_VERSION: &str = "0.14.0+oscal.1.2.3";
