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
//! the naming manifest. The functions [`parse`], [`parse_file`] and the eight
//! typed parsers read OSCAL JSON, and [`serialize`] and [`serialize_bytes`]
//! write it. [`DocumentFacade`] gives the common fields of each document type,
//! and [`AssessmentPeriod`] holds its assessment bounds.

mod error;

#[cfg(test)]
mod corpus;

pub use error::{Category, Entry, Error, Version};

/// The typed model of the naming manifest.
pub mod model;

mod facade;
mod parse;
mod serialize;

pub use facade::{AssessmentPeriod, DocumentBody, DocumentFacade};
pub use parse::{
    parse, parse_assessment_plan, parse_assessment_results, parse_catalog,
    parse_component_definition, parse_file, parse_mapping_collection,
    parse_plan_of_action_and_milestones, parse_profile, parse_system_security_plan,
};
pub use serialize::{Document, serialize, serialize_bytes};

pub(crate) mod json;

pub(crate) mod datatype;

pub(crate) mod pattern;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "only the constraint check, which no public operation uses yet, evaluates the manifest queries"
    )
)]
// Rust 1.85 reports the expectation above as unfulfilled when only the dead
// constraint module uses `query`. Later compilers do not, and the
// `dead_code` expectation stays meaningful for a module that becomes unused.
#[cfg_attr(not(test), allow(unfulfilled_lint_expectations))]
pub(crate) mod query;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the parse operations and element validation of later issues apply the manifest"
    )
)]
pub(crate) mod constraint;

pub(crate) mod schema;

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
