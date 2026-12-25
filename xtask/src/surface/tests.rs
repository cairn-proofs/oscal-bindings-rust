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

/// The six operation entries of the record cover their public items, members
/// and trait implementations.
/// spec: SRF-001
#[test]
fn current_operations_cover_their_items() {
    let listing = "\
pub mod oscal_bindings
pub mod oscal_bindings::v1
pub const oscal_bindings::v1::OSCAL_RELEASE: &str
pub const oscal_bindings::v1::SPEC_VERSION: &str
pub enum oscal_bindings::v1::Category
pub oscal_bindings::v1::Category::Parse
pub struct oscal_bindings::v1::Entry
pub struct oscal_bindings::v1::Error
pub struct oscal_bindings::v1::Version
pub fn oscal_bindings::v1::Error::category(&self) -> oscal_bindings::v1::Category
impl oscal_bindings::v1::Error
impl core::fmt::Display for oscal_bindings::v1::Error
impl core::error::Error for oscal_bindings::v1::Error
";
    let report = check(listing, &record_text()).expect("the record covers the current items");
    assert_eq!(report.entries, 6);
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
}
