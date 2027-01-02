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
//! typed parsers read OSCAL JSON, [`is_valid`] tells whether an input parses,
//! and [`serialize`] and [`serialize_bytes`] write OSCAL JSON.
//! The report forms [`parse_report`], [`parse_report_file`] and the eight
//! typed report forms return a [`Report`] with the document and one [`Entry`]
//! for each constraint failure.
//! [`DocumentFacade`] gives the common fields of each document type,
//! and [`AssessmentPeriod`] holds its assessment bounds.
//!
//! [`validate_element`] checks one standalone element of a named type and
//! returns an [`ElementValidation`] with one [`Entry`] for each failure.
//! [`element_types`] lists the element-type names in code-point order.
//! [`HashBuilder`], [`RlinkBuilder`] and [`ResourceBuilder`] build validated
//! back-matter elements, and [`DocumentIdInput`] holds one raw document
//! identifier for a resource.
//! [`resolve_import`] reads the target of one import reference of a document
//! through the [`Resolver`] of the caller, and [`ImportReference`] names the
//! import.

mod error;

#[cfg(test)]
mod corpus;

pub use error::{Category, Entry, Error, Version};

/// The typed model of the naming manifest.
pub mod model;

mod builder;
mod element;
mod facade;
mod parse;
mod resolve;
mod serialize;

pub use builder::{DocumentIdInput, HashBuilder, ResourceBuilder, RlinkBuilder};
pub use element::{ElementValidation, element_types, validate_element};
pub use facade::{AssessmentPeriod, DocumentBody, DocumentFacade};
pub use parse::{
    Report, is_valid, parse, parse_assessment_plan, parse_assessment_results, parse_catalog,
    parse_component_definition, parse_file, parse_mapping_collection,
    parse_plan_of_action_and_milestones, parse_profile, parse_report, parse_report_assessment_plan,
    parse_report_assessment_results, parse_report_catalog, parse_report_component_definition,
    parse_report_file, parse_report_mapping_collection, parse_report_plan_of_action_and_milestones,
    parse_report_profile, parse_report_system_security_plan, parse_system_security_plan,
};
pub use resolve::{
    ImportReference, ResolvedImport, Resolver, ResolverError, Retrieved, resolve_import,
};
pub use serialize::{Document, serialize, serialize_bytes};

pub(crate) mod json;

pub(crate) mod datatype;

pub(crate) mod pattern;

pub(crate) mod query;

pub(crate) mod constraint;

pub(crate) mod schema;

pub(crate) mod codec;

pub(crate) mod uuid;

/// The OSCAL release that this binding was generated from.
pub const OSCAL_RELEASE: &str = "1.2.3";

/// The version of the OSCAL bindings spec artifact that this binding pins.
pub const SPEC_VERSION: &str = "0.14.0+oscal.1.2.3";
