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

//! Unit tests of the public surface check.
//!
//! The tests use inline listings, so they need no nightly toolchain and no
//! `cargo-public-api`.

use std::fs;
use std::path::Path;

use super::*;

/// The six operation entries of the traceability record at the start of this
/// change.
const CURRENT_ENTRIES: [&str; 6] = [
    "oscal_bindings::v1::OSCAL_RELEASE",
    "oscal_bindings::v1::SPEC_VERSION",
    "oscal_bindings::v1::Category",
    "oscal_bindings::v1::Entry",
    "oscal_bindings::v1::Error",
    "oscal_bindings::v1::Version",
];

/// The operation entries of the traceability record.
const PUBLIC_OPERATIONS: [&str; 47] = [
    "oscal_bindings::v1::OSCAL_RELEASE",
    "oscal_bindings::v1::SPEC_VERSION",
    "oscal_bindings::v1::DocumentFacade",
    "oscal_bindings::v1::DocumentBody",
    "oscal_bindings::v1::AssessmentPeriod",
    "oscal_bindings::v1::Category",
    "oscal_bindings::v1::Entry",
    "oscal_bindings::v1::Error",
    "oscal_bindings::v1::Version",
    "oscal_bindings::v1::parse",
    "oscal_bindings::v1::parse_file",
    "oscal_bindings::v1::parse_assessment_plan",
    "oscal_bindings::v1::parse_assessment_results",
    "oscal_bindings::v1::parse_catalog",
    "oscal_bindings::v1::parse_component_definition",
    "oscal_bindings::v1::parse_mapping_collection",
    "oscal_bindings::v1::parse_plan_of_action_and_milestones",
    "oscal_bindings::v1::parse_profile",
    "oscal_bindings::v1::parse_system_security_plan",
    "oscal_bindings::v1::is_valid",
    "oscal_bindings::v1::Report",
    "oscal_bindings::v1::parse_report",
    "oscal_bindings::v1::parse_report_file",
    "oscal_bindings::v1::parse_report_assessment_plan",
    "oscal_bindings::v1::parse_report_assessment_results",
    "oscal_bindings::v1::parse_report_catalog",
    "oscal_bindings::v1::parse_report_component_definition",
    "oscal_bindings::v1::parse_report_mapping_collection",
    "oscal_bindings::v1::parse_report_plan_of_action_and_milestones",
    "oscal_bindings::v1::parse_report_profile",
    "oscal_bindings::v1::parse_report_system_security_plan",
    "oscal_bindings::v1::Document",
    "oscal_bindings::v1::serialize",
    "oscal_bindings::v1::serialize_bytes",
    "oscal_bindings::v1::ElementValidation",
    "oscal_bindings::v1::validate_element",
    "oscal_bindings::v1::element_types",
    "oscal_bindings::v1::HashBuilder",
    "oscal_bindings::v1::RlinkBuilder",
    "oscal_bindings::v1::ResourceBuilder",
    "oscal_bindings::v1::DocumentIdInput",
    "oscal_bindings::v1::resolve_import",
    "oscal_bindings::v1::Resolver",
    "oscal_bindings::v1::Retrieved",
    "oscal_bindings::v1::ResolverError",
    "oscal_bindings::v1::ImportReference",
    "oscal_bindings::v1::ResolvedImport",
];

/// Builds a record with the given operation names.
fn record(names: &[&str]) -> String {
    let entries: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"name":"{name}","requirements":[]}}"#))
        .collect();
    format!(r#"{{"operations":[{}]}}"#, entries.join(","))
}

/// Reads the traceability record of the repository.
fn record_text() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent");
    fs::read_to_string(root.join(crate::RECORD)).expect("the record is read")
}

/// A new public function with no entry fails the check (CRL-001.03).
#[test]
fn srf_003_04_new_function_without_an_entry_fails() {
    let failures = check(
        "pub fn oscal_bindings::v1::parse(bytes: &[u8])\n",
        &record(&CURRENT_ENTRIES),
    )
    .expect_err("the new function has no entry");
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("oscal_bindings::v1::parse")),
        "{failures:?}"
    );
}

/// The entry of a type covers its methods, variants, fields, inherent
/// implementations and trait implementations (CRL-001.01, CRL-001.02).
/// spec: SRF-003.03
#[test]
fn members_and_implementations_are_covered_by_their_type() {
    let listing = "\
pub struct oscal_bindings::v1::Error
pub enum oscal_bindings::v1::Category
pub fn oscal_bindings::v1::Error::category(&self) -> oscal_bindings::v1::Category
pub oscal_bindings::v1::Category::Parse
pub oscal_bindings::v1::Error::limit: Option<u64>
impl oscal_bindings::v1::Error
impl core::fmt::Display for oscal_bindings::v1::Error
";
    let report = check(
        listing,
        &record(&["oscal_bindings::v1::Error", "oscal_bindings::v1::Category"]),
    )
    .expect("the entries of the types cover their members");
    assert_eq!(report.entries, 2);
}

/// Generated model types below `oscal_bindings::v1::model` need no entry. An
/// implementation for a type outside that module still needs an entry
/// (CRL-004.01, CRL-004.02).
/// spec: SRF-001.03, SRF-003.05
#[test]
fn model_items_need_no_entry() {
    let listing = "\
pub struct oscal_bindings::v1::model::Catalog
pub oscal_bindings::v1::model::Catalog::metadata: oscal_bindings::v1::model::Metadata
impl oscal_bindings::v1::model::Catalog
impl core::convert::From<oscal_bindings::v1::model::Catalog> for oscal_bindings::v1::Error
";
    let failures =
        check(listing, &record(&[])).expect_err("the implementation for Error has no entry");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("oscal_bindings::v1::Error"),
        "{failures:?}"
    );
}

/// An entry that names no public item fails (CRL-002.01).
#[test]
fn entry_without_an_item_fails() {
    let failures = check(
        "pub struct oscal_bindings::v1::Error\n",
        &record(&["oscal_bindings::v1::Removed"]),
    )
    .expect_err("the entry names no item");
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("oscal_bindings::v1::Removed")),
        "{failures:?}"
    );
}

/// A name in two entries fails once, with the count (CRL-002.02).
#[test]
fn name_in_two_entries_fails() {
    let failures = check(
        "pub struct oscal_bindings::v1::Error\n",
        &record(&["oscal_bindings::v1::Error", "oscal_bindings::v1::Error"]),
    )
    .expect_err("the name occurs twice");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains('2'), "{failures:?}");
    assert!(
        failures[0].contains("oscal_bindings::v1::Error"),
        "{failures:?}"
    );
}

/// A public item outside `oscal_bindings::v1` fails (CRL-003.01).
#[test]
fn item_outside_v1_fails() {
    let failures = check("pub fn oscal_bindings::parse()\n", &record(&[]))
        .expect_err("the function is outside v1");
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("oscal_bindings::parse")),
        "{failures:?}"
    );
}

/// The modules `oscal_bindings` and `oscal_bindings::v1` need no entry
/// (CRL-003.02).
#[test]
fn modules_need_no_entry() {
    let listing = "\
pub mod oscal_bindings
pub mod oscal_bindings::v1
pub mod oscal_bindings::v1::model
";
    let report = check(listing, &record(&[])).expect("modules need no entry");
    assert_eq!(report.items, 3);
    assert_eq!(report.entries, 0);
}

/// A line with no crate path fails and holds the line (CRL-002.03).
#[test]
fn line_without_a_crate_path_fails() {
    let failures = check("pub fn parse()\n", &record(&[])).expect_err("the line has no crate path");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("pub fn parse()"), "{failures:?}");
}

/// The reader removes each leading attribute, including one with a bracket in
/// a string literal, before it reads the crate path (CRL-002.03).
#[test]
fn attributes_are_removed_before_the_path() {
    let listing = "\
#[doc = \"a]b\"]
#[non_exhaustive]
pub struct oscal_bindings::v1::Error
";
    let report = check(listing, &record(&["oscal_bindings::v1::Error"]))
        .expect("the attributes do not hide the path");
    assert_eq!(report.items, 1);
}

/// The operation entries of the record cover their public items, members
/// and trait implementations.
/// spec: SRF-001
#[test]
fn current_operations_cover_their_items() {
    let listing = "\
pub mod oscal_bindings
pub mod oscal_bindings::v1
pub const oscal_bindings::v1::OSCAL_RELEASE: &str
pub const oscal_bindings::v1::SPEC_VERSION: &str
pub struct oscal_bindings::v1::DocumentFacade
pub enum oscal_bindings::v1::DocumentBody
pub struct oscal_bindings::v1::AssessmentPeriod
pub enum oscal_bindings::v1::Category
pub oscal_bindings::v1::Category::Parse
pub struct oscal_bindings::v1::Entry
pub struct oscal_bindings::v1::Error
pub struct oscal_bindings::v1::Version
pub fn oscal_bindings::v1::Error::category(&self) -> oscal_bindings::v1::Category
pub fn oscal_bindings::v1::parse
pub fn oscal_bindings::v1::parse_file
pub fn oscal_bindings::v1::parse_assessment_plan
pub fn oscal_bindings::v1::parse_assessment_results
pub fn oscal_bindings::v1::parse_catalog
pub fn oscal_bindings::v1::parse_component_definition
pub fn oscal_bindings::v1::parse_mapping_collection
pub fn oscal_bindings::v1::parse_plan_of_action_and_milestones
pub fn oscal_bindings::v1::parse_profile
pub fn oscal_bindings::v1::parse_system_security_plan
pub fn oscal_bindings::v1::is_valid
pub struct oscal_bindings::v1::Report<D>
pub fn oscal_bindings::v1::parse_report
pub fn oscal_bindings::v1::parse_report_file
pub fn oscal_bindings::v1::parse_report_assessment_plan
pub fn oscal_bindings::v1::parse_report_assessment_results
pub fn oscal_bindings::v1::parse_report_catalog
pub fn oscal_bindings::v1::parse_report_component_definition
pub fn oscal_bindings::v1::parse_report_mapping_collection
pub fn oscal_bindings::v1::parse_report_plan_of_action_and_milestones
pub fn oscal_bindings::v1::parse_report_profile
pub fn oscal_bindings::v1::parse_report_system_security_plan
pub trait oscal_bindings::v1::Document
pub fn oscal_bindings::v1::serialize
pub fn oscal_bindings::v1::serialize_bytes
pub struct oscal_bindings::v1::ElementValidation
pub fn oscal_bindings::v1::validate_element
pub fn oscal_bindings::v1::element_types
pub struct oscal_bindings::v1::HashBuilder
pub struct oscal_bindings::v1::RlinkBuilder
pub struct oscal_bindings::v1::ResourceBuilder
pub struct oscal_bindings::v1::DocumentIdInput
pub fn oscal_bindings::v1::resolve_import
pub trait oscal_bindings::v1::Resolver
pub struct oscal_bindings::v1::Retrieved
pub struct oscal_bindings::v1::ResolverError
pub enum oscal_bindings::v1::ImportReference
pub struct oscal_bindings::v1::ResolvedImport
impl oscal_bindings::v1::Error
impl core::fmt::Display for oscal_bindings::v1::Error
impl core::error::Error for oscal_bindings::v1::Error
";
    let report = check(listing, &record_text()).expect("the record covers the current items");
    assert_eq!(report.entries, PUBLIC_OPERATIONS.len());
}

/// The reader of `operations` accepts a record with an operation name and
/// rejects a record with no `operations` array and an entry with no string
/// `name`.
#[test]
fn entry_names_reads_the_operations_member() {
    let entries = operations(r#"{"operations":[{"name":"oscal_bindings::v1::Error"}]}"#)
        .expect("the name is present");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "oscal_bindings::v1::Error");

    let error = operations("{}").expect_err("the operations array is missing");
    assert!(error.contains("operations"), "{error}");
    let error = operations(r#"{"operations":[{}]}"#).expect_err("the name is missing");
    assert!(error.contains("name"), "{error}");
    let error = operations("{not json").expect_err("the record is not JSON");
    assert!(error.contains("not JSON"), "{error}");
    let error = operations(r#"{"operations":[7]}"#).expect_err("the entry is not an object");
    assert!(error.contains("not an object"), "{error}");
}

/// An entry covers the item that it names and the items below it, but not an
/// item whose path only shares the text of the name.
#[test]
fn entry_covers_only_whole_path_segments() {
    let listing = "\
pub struct oscal_bindings::v1::Error
pub struct oscal_bindings::v1::ErrorExtra
";
    let failures = check(listing, &record(&["oscal_bindings::v1::Error"]))
        .expect_err("ErrorExtra is not covered");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("oscal_bindings::v1::ErrorExtra"),
        "{failures:?}"
    );
}

/// An entry name must be the path of a non-module, non-implementation item.
#[test]
fn entry_of_a_module_or_implementation_fails() {
    let failures = check(
        "pub mod oscal_bindings::v1\n",
        &record(&["oscal_bindings::v1"]),
    )
    .expect_err("a module is not an operation item");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("oscal_bindings::v1"), "{failures:?}");
    assert!(failures[0].contains("not a public item"), "{failures:?}");

    let failures = check(
        "impl oscal_bindings::v1::Error\n",
        &record(&["oscal_bindings::v1::Error"]),
    )
    .expect_err("an implementation is not an operation item");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("oscal_bindings::v1::Error"),
        "{failures:?}"
    );
}

/// A module outside `oscal_bindings::v1` fails.
#[test]
fn module_outside_v1_fails() {
    let failures = check("pub mod oscal_bindings::other\n", &record(&[]))
        .expect_err("the module is outside v1");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("oscal_bindings::other"),
        "{failures:?}"
    );
    assert!(failures[0].contains("module is outside"), "{failures:?}");
}

/// A crate path must be a complete identifier, not a substring of a longer
/// name or a path below another crate.
#[test]
fn crate_path_must_be_a_complete_identifier() {
    for line in [
        "pub fn xoscal_bindings::v1::parse()\n",
        "pub fn oscal_bindings_extra::v1::parse()\n",
        "pub fn other::oscal_bindings::v1::parse()\n",
    ] {
        let failures = check(line, &record(&[])).expect_err("the line has no crate path");
        assert_eq!(failures.len(), 1, "{line}: {failures:?}");
        assert!(
            failures[0].contains("no crate path"),
            "{line}: {failures:?}"
        );
    }
}
