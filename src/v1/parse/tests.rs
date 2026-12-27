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

//! Tests of the public parse operations.
//!
//! The tests read documents of the pinned corpus and build small documents
//! in memory. Each scenario citation is in a `spec:` line, so the requirement
//! scan can derive the implemented requirements.

use std::fs;
use std::path::PathBuf;

use super::{
    is_valid, parse, parse_assessment_plan, parse_assessment_results, parse_catalog,
    parse_component_definition, parse_file, parse_mapping_collection,
    parse_plan_of_action_and_milestones, parse_profile, parse_system_security_plan,
};
use crate::v1::constraint;
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::read;
use crate::v1::model::OscalDocument;
use crate::v1::pattern::tests::pinned_archive;
use crate::v1::{Category, Entry, Error, serialize};

/// The UUID of the synthetic documents.
const UUID: &str = "74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9";

/// The last-modified value of the synthetic documents.
const LAST_MODIFIED: &str = "2026-01-01T00:00:00Z";

/// Reads one file of the pinned corpus.
pub(super) fn corpus_file(path: impl AsRef<str>) -> Vec<u8> {
    let archive = pinned_archive();
    let path = format!("corpus/1.2.3/documents/{}", path.as_ref());
    archive
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has no {path}"))
        .to_vec()
}

/// Builds metadata with the supplied declared version, last-modified value,
/// and additional members.
fn metadata_with(version: &str, last_modified: &str, extra: &str) -> String {
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(",{extra}")
    };
    format!(
        r#"{{"title":"T","last-modified":"{last_modified}","version":"1","oscal-version":"{version}"{extra}}}"#
    )
}

/// Builds metadata of the active release with additional members.
fn metadata(extra: &str) -> String {
    metadata_with("1.2.3", LAST_MODIFIED, extra)
}

/// Builds a catalog around the supplied metadata and additional catalog
/// members.
fn catalog_with_metadata(metadata_json: &str, extra: &str) -> String {
    let extra = if extra.is_empty() {
        String::new()
    } else {
        format!(",{extra}")
    };
    format!(r#"{{"catalog":{{"uuid":"{UUID}","metadata":{metadata_json}{extra}}}}}"#)
}

/// Builds a minimal catalog with additional catalog members.
pub(super) fn catalog(extra: &str) -> String {
    catalog_with_metadata(&metadata(""), extra)
}

/// Builds the minimal catalog with no additional member.
fn minimal_catalog() -> String {
    catalog("")
}

/// Returns the canonical form of a JSON byte sequence.
pub(super) fn canonical(bytes: &[u8]) -> String {
    let tree = read(bytes).expect("the test input is JSON");
    canonical_form(&tree).expect("the test JSON has a canonical form")
}

/// Asserts that parsing and serializing `bytes` keeps the canonical form.
fn assert_round_trip(bytes: &[u8]) {
    let document = parse(bytes).expect("the document parses");
    let encoded = serialize(&document);
    assert_eq!(canonical(encoded.as_bytes()), canonical(bytes));
}

/// Runs `parse` and returns its error.
pub(super) fn parse_error(input: impl AsRef<[u8]>) -> Error {
    match parse(input) {
        Ok(_) => panic!("the input unexpectedly parses"),
        Err(error) => error,
    }
}

/// Returns a temporary directory that is unique to this test process and
/// `name`. The caller removes it.
pub(super) fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "oscal-bindings-parse-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}

/// Text and bytes each reach the same document.
///
/// spec: PRS-001.01, PRS-001.02
#[test]
fn parses_text_and_bytes() {
    let bytes = corpus_file("valid/catalog.json");
    let text = String::from_utf8(bytes.clone()).expect("the corpus document is UTF-8");
    let expected = parse(&bytes).expect("the corpus document parses");

    assert_eq!(parse(&text).expect("&str parses"), expected);
    assert_eq!(parse(text.clone()).expect("String parses"), expected);
    assert_eq!(parse(&bytes[..]).expect("a byte slice parses"), expected);
    assert_eq!(
        parse(bytes.clone()).expect("a byte vector parses"),
        expected
    );
    assert!(matches!(expected, OscalDocument::Catalog(_)));
}

/// Invalid UTF-8 and invalid JSON are parse errors without a version.
///
/// spec: PRS-001.03, PRS-001.04, PRS-027.04
#[test]
fn rejects_invalid_encoding_and_invalid_json() {
    let mut bytes = minimal_catalog().into_bytes();
    let title = bytes
        .iter()
        .position(|byte| *byte == b'T')
        .expect("the title has a T");
    bytes[title] = 0xff;

    let error = parse_error(&bytes);
    assert_eq!(error.category(), Category::Parse);
    assert!(error.message().starts_with("input is not valid UTF-8"));
    assert!(std::error::Error::source(&error).is_none());
    assert!(error.version().is_none());

    let error = parse_error(corpus_file("invalid/not-json.json"));
    assert_eq!(error.category(), Category::Parse);
    assert!(error.version().is_none());
}

/// A file parse gives the same document, and a missing path gives not-found.
///
/// spec: PRS-002.01, PRS-002.02, PRS-002.03
#[test]
fn parses_a_file_and_reports_a_missing_file() {
    let directory = temp_dir("file");
    let path = directory.join("catalog.json");
    let bytes = corpus_file("valid/catalog.json");
    fs::write(&path, &bytes).expect("the test file is written");

    let expected = parse(&bytes).expect("the corpus document parses");
    assert_eq!(parse_file(&path).expect("the file parses"), expected);

    let missing = directory.join("missing.json");
    let error = parse_file(&missing).expect_err("the path is missing");
    assert_eq!(error.category(), Category::NotFound);
    assert_eq!(error.path(), Some(missing.as_path()));
    assert!(error.message().contains(&missing.display().to_string()));
    assert!(!error.is(Category::Parse));

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// A directory, a file without read permission, and a symbolic-link loop are
/// read errors. The test needs a user that is not root.
///
/// spec: ERR-012.01, ERR-012.02, ERR-012.03
#[cfg(unix)]
#[test]
fn unreadable_paths_are_read_errors() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let directory = temp_dir("unreadable");
    let denied = directory.join("denied.json");
    fs::write(&denied, b"{}").expect("the test file is written");
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o000)).expect("the permission is set");

    let first = directory.join("first.json");
    let second = directory.join("second.json");
    symlink("second.json", &first).expect("the first link is made");
    symlink("first.json", &second).expect("the second link is made");

    for path in [directory.as_path(), denied.as_path(), first.as_path()] {
        let error = parse_file(path).expect_err("the path cannot be read");
        assert_eq!(error.category(), Category::Read, "{}", path.display());
        assert_eq!(error.path(), Some(path));
        assert!(!error.is(Category::Parse));
        assert!(!error.is(Category::NotFound));
    }

    fs::set_permissions(&denied, fs::Permissions::from_mode(0o600))
        .expect("the permission is restored");
    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// Each typed parser returns the wrapper of its document type.
///
/// spec: PRS-003.01
#[test]
fn typed_parsers_return_their_wrapper() {
    macro_rules! check {
        ($parse:path, $variant:ident, $key:literal) => {{
            let bytes = corpus_file(concat!("valid/", $key, ".json"));
            let document = match parse(&bytes).expect("the document parses") {
                OscalDocument::$variant(document) => document,
                _ => panic!("the document has the wrong variant"),
            };
            let typed = $parse(&bytes).expect("the typed parser accepts its type");
            assert_eq!(typed, document, $key);
        }};
    }

    check!(parse_assessment_plan, AssessmentPlan, "assessment-plan");
    check!(
        parse_assessment_results,
        AssessmentResults,
        "assessment-results"
    );
    check!(parse_catalog, Catalog, "catalog");
    check!(
        parse_component_definition,
        ComponentDefinition,
        "component-definition"
    );
    check!(
        parse_mapping_collection,
        MappingCollection,
        "mapping-collection"
    );
    check!(
        parse_plan_of_action_and_milestones,
        PlanOfActionAndMilestones,
        "plan-of-action-and-milestones"
    );
    check!(parse_profile, Profile, "profile");
    check!(
        parse_system_security_plan,
        SystemSecurityPlan,
        "system-security-plan"
    );
}

/// A typed parser compares the type after the parse and reports the actual
/// type.
///
/// spec: PRS-003.02
#[test]
fn typed_parsers_reject_another_type() {
    let profile = corpus_file("valid/profile.json");
    let error = parse_catalog(&profile).expect_err("a profile is not a catalog");
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
    assert!(error.is(Category::Parse));
    assert_eq!(
        error.message(),
        "the document is not a catalog: it is a profile"
    );
    let version = error.version().expect("the profile declares 1.2.2");
    assert_eq!(version.declared(), "1.2.2");
    assert_eq!(version.active(), "1.2.3");

    let catalog = corpus_file("valid/catalog.json");
    macro_rules! check {
        ($parse:path, $requested:literal) => {{
            let error = $parse(&catalog).expect_err("a catalog is not the requested type");
            assert_eq!(error.category(), Category::DocumentTypeMismatch);
            assert_eq!(
                error.message(),
                format!("the document is not a {}: it is a catalog", $requested)
            );
        }};
    }
    check!(parse_assessment_plan, "assessment-plan");
    check!(parse_assessment_results, "assessment-results");
    check!(parse_component_definition, "component-definition");
    check!(parse_mapping_collection, "mapping-collection");
    check!(
        parse_plan_of_action_and_milestones,
        "plan-of-action-and-milestones"
    );
    check!(parse_profile, "profile");
    check!(parse_system_security_plan, "system-security-plan");
}

/// A declared major number other than the active major number is one fault
/// with D-014.
///
/// spec: PRS-026.01, PRS-026.02
#[test]
fn another_major_version_is_one_fault() {
    for version in ["2.0.0", "0.9.0", "10.0.0", "2.0.0-rc1", "2"] {
        let text = catalog_with_metadata(&metadata_with(version, LAST_MODIFIED, ""), "");
        let error = parse_error(text);
        assert_eq!(error.entries().len(), 1, "{version}");
        let entry = &error.entries()[0];
        assert_eq!(
            entry.location(),
            "$['catalog']['metadata']['oscal-version']",
            "{version}"
        );
        assert_eq!(entry.departure(), Some("D-014"), "{version}");
    }
}

/// The active major number, no major number, and revisions are accepted.
///
/// spec: PRS-026.03, PRS-026.04, PRS-026.06
#[test]
fn same_or_no_major_number_parses() {
    for version in [
        "1.0.0",
        "1.1.3",
        "1.3.0",
        "1.0.0-rc2",
        "1.0.0-milestone1",
        "1.2",
        "abc",
    ] {
        let text = catalog_with_metadata(&metadata_with(version, LAST_MODIFIED, ""), "");
        assert!(parse(text).is_ok(), "{version}");
    }

    let text = catalog_with_metadata(
        &metadata_with(
            "1.2.3",
            LAST_MODIFIED,
            r#""revisions":[{"version":"1","oscal-version":"2.0.0"}]"#,
        ),
        "",
    );
    assert!(
        parse(text).is_ok(),
        "a revision does not declare the document"
    );
}

/// A parse error carries the declared version only when the declaration
/// differs from the active release.
///
/// spec: PRS-027.01, PRS-027.02, PRS-027.03, PRS-027.05
#[test]
fn parse_errors_carry_the_version_property() {
    let text = catalog_with_metadata(&metadata_with("2.0.0", LAST_MODIFIED, ""), "");
    let error = parse_error(text);
    let version = error.version().expect("the declaration is present");
    assert_eq!(version.declared(), "2.0.0");
    assert_eq!(version.active(), "1.2.3");

    let extra = r#""unknown-member":true"#;
    let text = catalog_with_metadata(&metadata_with("1.2.2", LAST_MODIFIED, ""), extra);
    let error = parse_error(text);
    assert_eq!(
        error.version().map(|version| version.declared()),
        Some("1.2.2")
    );

    let text = catalog_with_metadata(&metadata_with("1.2.3", LAST_MODIFIED, ""), extra);
    assert!(parse_error(text).version().is_none());

    let text = catalog_with_metadata(
        r#"{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1"}"#,
        "",
    );
    assert!(parse_error(text).version().is_none());
}

/// The reader stops an input at the depth limit before the version is known.
///
/// spec: PRS-010.02, PRS-027.06
#[test]
fn depth_limit_stops_the_parse() {
    let nested = format!("{}0{}", "[".repeat(129), "]".repeat(129));
    let text = catalog_with_metadata(
        &metadata_with("2.0.0", LAST_MODIFIED, ""),
        &format!(r#""deep":{nested}"#),
    );
    let error = parse_error(text);
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.limit(), Some("max-depth"));
    assert!(error.version().is_none());
}

/// Each undefined member is a schema fault.
///
/// spec: PRS-004.01, PRS-004.02
#[test]
fn undefined_members_are_faults() {
    for name in ["unknown-field-top.json", "unknown-field-nested.json"] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert!(!error.entries().is_empty(), "{name}");
    }
}

/// Two faults give two entries at their shared object.
///
/// spec: PRS-006.01, PRS-022.01
#[test]
fn each_fault_gives_one_entry() {
    let error = parse_error(corpus_file("invalid/two-failures.json"));
    assert_eq!(error.entries().len(), 2);
    for entry in error.entries() {
        assert_eq!(entry.location(), "$['catalog']['metadata']");
    }
}

/// More than one hundred faults give an entry for each fault.
///
/// spec: PRS-012.01
#[test]
fn many_faults_give_each_entry() {
    let links = std::iter::repeat_n(r#"{"href":"a b"}"#, 101)
        .collect::<Vec<_>>()
        .join(",");
    let text = catalog_with_metadata(&metadata(&format!(r#""links":[{links}]"#)), "");
    let error = parse_error(text);
    assert_eq!(error.entries().len(), 101);
    assert!(!error.entries_incomplete());
    assert!(error.limit().is_none());
}

/// The root key selects the document type, and no root key gives no entry.
///
/// spec: PRS-013.01, PRS-013.02
#[test]
fn root_key_selects_the_document_type() {
    let error = parse_error(corpus_file("invalid/name-keyed-field.json"));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        error.entries()[0].location(),
        "$['catalog']['back-matter']['resources'][0]['rlinks'][0]"
    );

    let error = parse_error(r#"{"not-an-oscal-document":{}}"#);
    assert_eq!(error.message(), crate::v1::schema::NO_DOCUMENT_TYPE);
    assert!(error.entries().is_empty());
}

/// A distinguishing property selects the union branch.
///
/// spec: PRS-014.01, PRS-014.02
#[test]
fn distinguishing_property_selects_the_branch() {
    let error = parse_error(corpus_file("invalid/closed-enum-out-of-set.json"));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        error.entries()[0].location(),
        "$['catalog']['params'][0]['select']['how-many']"
    );

    assert!(
        parse(corpus_file(
            "valid/group-without-distinguishing-property.json"
        ))
        .is_ok()
    );
}

/// Each fault has the location of the node that fails.
///
/// spec: PRS-021.01, PRS-021.02, PRS-021.03, PRS-021.04
#[test]
fn faults_have_the_location_of_the_failing_node() {
    for last_modified in ["2026-01-01T00:00:00z", "2024-01-02T03:04:05"] {
        let text = catalog_with_metadata(&metadata_with("1.2.3", last_modified, ""), "");
        let error = parse_error(text);
        assert_eq!(error.entries().len(), 1);
        assert_eq!(
            error.entries()[0].location(),
            "$['catalog']['metadata']['last-modified']"
        );
    }

    let error = parse_error(catalog(r#""unknown-member":true"#));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(error.entries()[0].location(), "$['catalog']");

    let error = parse_error(catalog_with_metadata(
        r#"{"last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}"#,
        "",
    ));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(error.entries()[0].location(), "$['catalog']['metadata']");
}

/// Schema faults carry the departure of the contract rule that adds them.
///
/// spec: PRS-030.01, PRS-030.02, PRS-030.04, PRS-030.05, PRS-030.08
#[test]
fn schema_faults_carry_their_departures() {
    for (name, departure) in [
        ("datetime-two-digit-year.json", Some("D-012")),
        ("uri-reference-space.json", Some("D-008")),
        ("datetime-leap-day-1997.json", None),
        ("string-interior-carriage-return.json", None),
    ] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert_eq!(error.entries().len(), 1, "{name}");
        assert_eq!(error.entries()[0].departure(), departure, "{name}");
    }

    let error = parse_error(corpus_file("invalid/departures-three-faults.json"));
    let mut actual = error
        .entries()
        .iter()
        .map(|entry| (entry.location(), entry.departure()))
        .collect::<Vec<_>>();
    actual.sort();
    let mut expected = vec![
        ("$['catalog']", None),
        ("$['catalog']['metadata']['last-modified']", Some("D-012")),
        (
            "$['catalog']['metadata']['links'][0]['href']",
            Some("D-008"),
        ),
    ];
    expected.sort();
    assert_eq!(actual, expected);
}

/// Each required OSCAL flag gives one D-030 fault.
///
/// spec: PRS-032.01, PRS-032.02, PRS-032.03, PRS-032.04, PRS-032.05,
/// PRS-032.06
#[test]
fn required_flags_are_faults() {
    for (name, location) in [
        (
            "party-without-uuid.json",
            "$['catalog']['metadata']['parties'][0]",
        ),
        (
            "party-without-type.json",
            "$['catalog']['metadata']['parties'][0]",
        ),
        (
            "parameter-without-id.json",
            "$['catalog']['groups'][0]['groups'][0]['controls'][0]['params'][0]",
        ),
        ("import-without-href.json", "$['profile']['imports'][0]"),
        (
            "set-parameter-without-param-id.json",
            "$['profile']['modify']['set-parameters'][0]",
        ),
        (
            "assessment-subject-without-type.json",
            "$['assessment-plan']['assessment-subjects'][0]",
        ),
    ] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert_eq!(error.entries().len(), 1, "{name}");
        let entry = &error.entries()[0];
        assert_eq!(entry.location(), location, "{name}");
        assert_eq!(entry.departure(), Some("D-030"), "{name}");
    }
}

/// XSD white-space and line-end rules decide the values.
///
/// spec: PRS-007.04, PRS-007.05, PRS-007.06
#[test]
fn xsd_white_space_and_line_ends() {
    assert_round_trip(&corpus_file("valid/xsd-white-space.json"));

    let error = parse_error(corpus_file("invalid/string-interior-carriage-return.json"));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        error.entries()[0].location(),
        "$['catalog']['metadata']['version']"
    );
}

/// A parsed datetime keeps each fraction digit.
///
/// spec: PRS-008.02
#[test]
fn datetime_keeps_seven_fraction_digits() {
    let document = parse_catalog(corpus_file("valid/seven-fraction-digits.json"))
        .expect("the document parses");
    assert_eq!(
        &*document.catalog.metadata.last_modified,
        "2024-01-02T03:04:05.1234567Z"
    );
}

/// An open enum keeps a value that is not in its list.
///
/// spec: PRS-009.02
#[test]
fn open_enum_keeps_an_unlisted_value() {
    let bytes = corpus_file("valid/open-enum-off-list.json");
    let document = parse(&bytes).expect("the document parses");
    let encoded = serialize(&document);
    assert!(encoded.contains(r#""BLAKE3""#));
    assert_eq!(canonical(encoded.as_bytes()), canonical(&bytes));
}

/// Pattern rules accept valid values and reject invalid values.
///
/// spec: PRS-016.01, PRS-016.02
#[test]
fn patterns_decide_a_value() {
    let text = catalog_with_metadata(
        &metadata(
            r#""parties":[{"uuid":"11111111-1111-4111-8111-111111111111","type":"person","email-addresses":["a@b"]}]"#,
        ),
        "",
    );
    assert!(parse(text).is_ok());

    let text = catalog_with_metadata(&metadata_with("1.2.3", "2026-01-01T00:00:00z", ""), "");
    assert!(parse(text).is_err());
}

/// URI values follow RFC 3986.
///
/// spec: PRS-017.01, PRS-017.02, PRS-017.03, PRS-017.04, PRS-017.05,
/// PRS-017.06, PRS-017.07, PRS-017.10, PRS-017.11, PRS-017.12, PRS-017.13
#[test]
fn uri_values_follow_rfc_3986() {
    for name in [
        "uri-reference-space.json",
        "uri-reference-invalid-escape.json",
        "uri-reference-open-bracket.json",
        "uri-reference-trailing-space.json",
        "uri-reference-control-character.json",
        "uri-space.json",
        "uri-reference-non-ascii.json",
        "uri-reference-backslash.json",
        "uri-reference-trailing-line-feed.json",
        "uri-no-path-after-scheme.json",
    ] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert_eq!(error.entries().len(), 1, "{name}");
    }
    assert_round_trip(&corpus_file("valid/uri-forms.json"));
}

/// Email addresses hold no control character.
///
/// spec: PRS-018.01, PRS-018.02, PRS-018.03
#[test]
fn email_addresses_hold_no_control_character() {
    for name in [
        "email-control-character.json",
        "email-delete-character.json",
    ] {
        assert!(
            parse(corpus_file(format!("invalid/{name}"))).is_err(),
            "{name}"
        );
    }
    assert_round_trip(&corpus_file("valid/email-forms.json"));
}

/// A datetime with a two-digit year is a parse error.
///
/// spec: PRS-019.01
#[test]
fn datetime_with_a_two_digit_year() {
    assert!(parse(corpus_file("invalid/datetime-two-digit-year.json")).is_err());
}

/// The date, leap-day, and offset rules accept valid values and reject invalid
/// values.
///
/// spec: PRS-028.01, PRS-028.02, PRS-028.03, PRS-028.04, PRS-028.05,
/// PRS-028.06, PRS-028.07, PRS-028.08, PRS-028.09, PRS-028.10, PRS-028.11,
/// PRS-028.12, PRS-028.13
#[test]
fn dates_and_offsets() {
    for name in [
        "leap-day-date-time.json",
        "leap-day-date.json",
        "leap-day-date-1904.json",
        "offset-minus-0230.json",
        "offset-plus-1345-date.json",
        "offset-minus-1400.json",
        "leap-day-offset.json",
    ] {
        assert_round_trip(&corpus_file(format!("valid/{name}")));
    }

    for name in [
        "datetime-leap-day-1997.json",
        "date-two-digit-year.json",
        "date-leap-day-1997.json",
        "date-leap-day-1900.json",
        "datetime-leap-day-2100.json",
        "offset-plus-1430.json",
    ] {
        assert!(
            parse(corpus_file(format!("invalid/{name}"))).is_err(),
            "{name}"
        );
    }
}

/// Base64 values follow RFC 4648.
///
/// spec: PRS-033.01, PRS-033.02, PRS-033.03
#[test]
fn base64_values_follow_rfc_4648() {
    for name in ["base64-without-padding.json", "base64-pad-bits.json"] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert_eq!(error.entries().len(), 1, "{name}");
        assert_eq!(
            error.entries()[0].location(),
            "$['catalog']['back-matter']['resources'][0]['base64']['value']",
            "{name}"
        );
    }
    assert_round_trip(&corpus_file("valid/base64-padded.json"));
}

/// Duplicate keys are parse errors without an entry.
///
/// spec: PRS-020.01, PRS-020.02
#[test]
fn duplicate_keys_are_parse_errors() {
    for name in ["duplicate-key.json", "duplicate-key-escaped.json"] {
        let error = parse_error(corpus_file(format!("invalid/{name}")));
        assert_eq!(error.category(), Category::Parse, "{name}");
        assert!(error.entries().is_empty(), "{name}");
    }
}

/// A lone surrogate escape is a parse error, and a valid pair gives its
/// character.
///
/// spec: PRS-023.01, PRS-023.02, PRS-023.03
#[test]
fn surrogate_escapes() {
    for name in ["lone-high-surrogate.json", "lone-low-surrogate.json"] {
        assert!(
            parse(corpus_file(format!("invalid/{name}"))).is_err(),
            "{name}"
        );
    }

    let document =
        parse_catalog(corpus_file("valid/surrogate-pair.json")).expect("the document parses");
    assert_eq!(&*document.catalog.metadata.title, "\u{1F600}");
}

/// Returns the corpus control-property document with the name `priority` and
/// no namespace.
fn priority_control_property() -> String {
    String::from_utf8(corpus_file(
        "invalid/constraints/oscal-control-prop-name.json",
    ))
    .expect("the corpus document is UTF-8")
    .replace(r#""zz-invalid""#, r#""priority""#)
}

/// Builds a catalog of `count` nested controls, each with a statement part.
///
/// The part of the innermost control is at depth `2 * count + 4`: the root
/// object, the catalog object, then a `controls` array and a control object
/// for each level, then the `parts` array and the part object.
fn nested_control_catalog(count: usize) -> String {
    let mut controls = String::new();
    for number in (0..count).rev() {
        let children = if controls.is_empty() {
            String::new()
        } else {
            format!(r#","controls":[{controls}]"#)
        };
        controls = format!(
            r#"{{"id":"c{number}","title":"T","parts":[{{"name":"statement"}}]{children}}}"#
        );
    }
    format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{},"controls":[{controls}]}}}}"#,
        metadata("")
    )
}

/// Asserts that `entry` carries the departure of its manifest entry.
fn assert_manifest_departure(entry: &Entry) {
    let id = entry.id().expect("a constraint entry has an id");
    let manifest_entry = constraint::vendored()
        .entries()
        .iter()
        .find(|candidate| candidate.id() == Some(id))
        .unwrap_or_else(|| panic!("the manifest has an entry {id}"));
    assert_eq!(entry.departure(), manifest_entry.departure(), "{id}");
}

/// A document that conforms to the schema and fails the manifest is a parse
/// error with one entry for each constraint failure.
///
/// spec: PRS-015.01, PRS-015.04, PRS-029.02
#[test]
fn constraint_failures_are_parse_errors() {
    let error = parse_error(priority_control_property());
    assert_eq!(error.category(), Category::Parse);
    assert!(error.limit().is_none());
    assert!(!error.entries().is_empty());
    for entry in error.entries() {
        assert!(entry.id().is_some());
        assert_eq!(
            entry.location(),
            "$['catalog']['controls'][0]['props'][0]['name']"
        );
    }
    let entry = error
        .entries()
        .iter()
        .find(|entry| entry.id() == Some("oscal-control-prop-name"))
        .expect("the allowed-values failure is present");
    assert_eq!(entry.departure(), None);
    assert_eq!(
        entry.message(),
        "the node does not meet the allowed-values constraint oscal-control-prop-name"
    );
}

/// A schema failure gives no constraint entry.
///
/// spec: PRS-015.02
#[test]
fn schema_failure_gives_no_constraint_entry() {
    let error = parse_error(corpus_file("invalid/schema-and-constraint-failure.json"));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(error.entries()[0].id(), None);
    assert_eq!(error.entries()[0].location(), "$['catalog']['metadata']");
}

/// The validity check rejects a document that fails the manifest.
///
/// spec: PRS-015.03
#[test]
fn validity_check_of_a_constraint_failure() {
    assert!(!is_valid(priority_control_property()));
    assert!(!is_valid(corpus_file(
        "invalid/constraints/oscal-control-prop-name.json"
    )));
}

/// A constraint entry carries the departure of its manifest entry.
///
/// spec: PRS-029.01, PRS-029.03
#[test]
fn constraint_failures_carry_their_departures() {
    let error = parse_error(corpus_file(
        "invalid/constraints/oscal-system-implementation-component-depends-on-link-index.json",
    ));
    let entry = error
        .entries()
        .iter()
        .find(|entry| {
            entry.id() == Some("oscal-system-implementation-component-depends-on-link-index")
        })
        .expect("the index-has-key failure is present");
    assert_eq!(
        entry.location(),
        "$['system-security-plan']['system-implementation']['components'][0]['links'][0]"
    );
    assert_eq!(entry.departure(), Some("D-007"));
    assert_manifest_departure(entry);

    let error = parse_error(corpus_file(
        "invalid/constraints/oscal-component-release-date-value-datatype-defined-component.json",
    ));
    let entry = error
        .entries()
        .iter()
        .find(|entry| entry.id() == Some("oscal-component-release-date-value-datatype"))
        .expect("the matches failure is present");
    assert_eq!(
        entry.location(),
        "$['component-definition']['components'][0]['props'][0]['value']"
    );
    assert_eq!(entry.departure(), Some("D-012"));
    assert_manifest_departure(entry);
}

/// A constraint error carries the version property under the same conditions
/// as a schema error.
///
/// spec: PRS-027
#[test]
fn constraint_errors_carry_the_version_property() {
    let text = priority_control_property()
        .replace(r#""oscal-version": "1.2.3""#, r#""oscal-version": "1.2.2""#);
    let error = parse_error(text);
    assert!(error.entries().iter().any(|entry| entry.id().is_some()));
    let version = error
        .version()
        .expect("the declaration differs from the active release");
    assert_eq!(version.declared(), "1.2.2");
    assert_eq!(version.active(), "1.2.3");

    let error = parse_error(priority_control_property());
    assert!(error.version().is_none());
}

/// The validity check accepts a conformant document.
///
/// spec: ERR-002.01, PRS-026.07
#[test]
fn validity_check_accepts_conformant_documents() {
    assert!(is_valid(corpus_file("valid/catalog.json")));
    assert!(is_valid(corpus_file("valid/minimal-catalog.json")));
    let text = catalog_with_metadata(&metadata_with("abc", LAST_MODIFIED, ""), "");
    assert!(is_valid(text.as_bytes()));
}

/// The validity check rejects each input that the parse rejects.
///
/// spec: ERR-002.02, PRS-026.05
#[test]
fn validity_check_rejects_invalid_input() {
    for name in [
        "not-json.json",
        "duplicate-key.json",
        "lone-high-surrogate.json",
        "oscal-version-major-2.json",
        "two-failures.json",
    ] {
        assert!(!is_valid(corpus_file(format!("invalid/{name}"))), "{name}");
    }
    assert!(!is_valid([0xff]));
}

/// The validity check returns false for an input over the `max-depth` limit.
///
/// spec: ERR-002.03
#[test]
fn validity_check_over_the_depth_limit() {
    let at_limit = nested_control_catalog(62);
    assert!(is_valid(at_limit.as_bytes()));

    let over_limit = nested_control_catalog(63);
    let error = parse_error(&over_limit);
    assert_eq!(error.limit(), Some("max-depth"));
    assert!(!is_valid(over_limit.as_bytes()));
}

/// Each departure of the vendored manifest has the form `D-` and three
/// digits, so `Entry::with_departure` accepts it.
#[test]
fn vendored_departures_have_the_entry_form() {
    let mut count = 0;
    for entry in constraint::vendored().entries() {
        if let Some(departure) = entry.departure() {
            Entry::new("$", "departure").with_departure(departure);
            count += 1;
        }
    }
    assert!(count > 0, "the manifest has a departure");
}

/// Each typed parser applies the constraint step before it compares the type.
///
/// spec: PRS-015.01
#[test]
fn typed_parsers_apply_the_constraint_step() {
    let text = priority_control_property();
    let expected = parse_error(text.as_bytes());
    assert_eq!(expected.category(), Category::Parse);
    assert!(
        expected
            .entries()
            .iter()
            .any(|entry| entry.id() == Some("oscal-control-prop-name"))
    );

    macro_rules! check {
        ($parse:path) => {{
            let actual = $parse(text.as_bytes())
                .expect_err("the typed parser rejects the constraint failure");
            assert_eq!(actual.category(), Category::Parse, stringify!($parse));
            assert_eq!(actual.message(), expected.message(), stringify!($parse));
            assert_eq!(actual.entries(), expected.entries(), stringify!($parse));
            assert_eq!(actual.version(), expected.version(), stringify!($parse));
        }};
    }

    check!(parse_assessment_plan);
    check!(parse_assessment_results);
    check!(parse_catalog);
    check!(parse_component_definition);
    check!(parse_mapping_collection);
    check!(parse_plan_of_action_and_milestones);
    check!(parse_profile);
    check!(parse_system_security_plan);
}

/// A parse-file error retains the entries of a constraint failure and names
/// the file.
///
/// spec: PRS-015.01
#[test]
fn parse_file_preserves_constraint_failures() {
    let directory = temp_dir("constraint-manifest-file");
    let path = directory.join("catalog.json");
    let text = priority_control_property();
    fs::write(&path, text.as_bytes()).expect("the test file is written");

    let expected = parse_error(text.as_bytes());
    let actual = parse_file(&path).expect_err("the file fails the manifest");
    assert_eq!(actual.category(), Category::Parse);
    assert_eq!(actual.path(), Some(path.as_path()));
    assert_eq!(actual.message(), expected.message());
    assert_eq!(actual.entries(), expected.entries());
    assert_eq!(actual.version(), expected.version());
    assert_eq!(actual.limit(), expected.limit());

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// A constraint error message states the number of failures with the right
/// singular or plural noun.
#[test]
fn constraint_error_message_counts_failures() {
    let one = parse_error(corpus_file(
        "invalid/constraints/oscal-activity-type-cardinality.json",
    ));
    assert_eq!(one.entries().len(), 1);
    assert_eq!(
        one.message(),
        format!(
            "the input does not meet the OSCAL {} constraint manifest: 1 failure",
            crate::v1::OSCAL_RELEASE
        )
    );

    let two = parse_error(corpus_file(
        "invalid/constraints/oscal-control-prop-name.json",
    ));
    assert_eq!(two.entries().len(), 2);
    assert_eq!(
        two.message(),
        format!(
            "the input does not meet the OSCAL {} constraint manifest: 2 failures",
            crate::v1::OSCAL_RELEASE
        )
    );
}

/// A constraint failure gives every entry, with no entry limit or incomplete
/// marker.
///
/// spec: PRS-006, PRS-012
#[test]
fn many_constraint_failures_give_each_entry() {
    let controls = (0..150)
        .map(|number| {
            format!(
                r#"{{"id":"c{number}","title":"T","props":[{{"name":"zz-invalid","value":"x"}}],"parts":[{{"name":"statement"}}]}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let text = catalog(&format!(r#""controls":[{controls}]"#));
    let tree = read(text.as_bytes()).expect("the synthetic catalog is JSON");
    let manifest = constraint::vendored();
    let failures = manifest.check(&constraint::Input::Document(&tree));
    assert!(
        failures.len() > 100,
        "the fixture gives {} failures",
        failures.len()
    );

    let error = parse_error(text.as_bytes());
    assert_eq!(error.category(), Category::Parse);
    assert!(error.limit().is_none());
    assert!(!error.entries_incomplete());
    assert_eq!(error.entries().len(), failures.len());
    for (index, (entry, failure)) in error.entries().iter().zip(&failures).enumerate() {
        let manifest_entry = manifest.entry(failure.entry);
        assert_eq!(entry.id(), manifest_entry.id(), "entry {index}");
        assert_eq!(
            entry.location(),
            failure.location.to_string().as_str(),
            "entry {index}"
        );
        assert_eq!(
            entry.departure(),
            manifest_entry.departure(),
            "entry {index}"
        );
        assert!(entry.message().contains(manifest_entry.id().unwrap()));
    }
    assert!(!is_valid(text.as_bytes()));
}

/// A parse has no input-size limit.
///
/// spec: PRS-010.04
#[test]
fn parses_50_mib_without_size_limit() {
    let remarks = "a".repeat(52_428_800);
    let text = catalog_with_metadata(&metadata(&format!(r#""remarks":"{remarks}""#)), "");
    let document = parse_catalog(text.as_bytes()).expect("the 50 MiB input parses");
    let parsed = document
        .catalog
        .metadata
        .remarks
        .as_ref()
        .expect("the remarks are present");
    assert_eq!(parsed.len(), 52_428_800);
}

/// A parse failure of `parse_file` names the file.
#[test]
fn parse_file_parse_errors_carry_the_path() {
    let directory = temp_dir("file-errors");

    let invalid_json = directory.join("invalid.json");
    fs::write(&invalid_json, b"{").expect("the test file is written");
    let error = parse_file(&invalid_json).expect_err("the file is not JSON");
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.path(), Some(invalid_json.as_path()));
    assert!(error.entries().is_empty());
    assert!(error.version().is_none());

    let invalid_utf8 = directory.join("invalid-utf8.json");
    fs::write(&invalid_utf8, [0xff]).expect("the test file is written");
    let error = parse_file(&invalid_utf8).expect_err("the file is not UTF-8");
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.path(), Some(invalid_utf8.as_path()));
    assert!(error.message().starts_with("input is not valid UTF-8"));

    let version = directory.join("version.json");
    let text = catalog_with_metadata(&metadata_with("2.0.0", LAST_MODIFIED, ""), "");
    fs::write(&version, text.as_bytes()).expect("the test file is written");
    let error = parse_file(&version).expect_err("the major version is another one");
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.path(), Some(version.as_path()));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(error.entries()[0].departure(), Some("D-014"));
    assert_eq!(
        error.version().map(|version| version.declared()),
        Some("2.0.0")
    );
    assert_eq!(
        error.version().map(|version| version.active()),
        Some("1.2.3")
    );

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// A typed parser returns the parse error of an invalid document before it
/// compares the document type.
#[test]
fn typed_parsers_report_parse_errors_before_the_type() {
    let error =
        parse_catalog(corpus_file("invalid/not-json.json")).expect_err("the input is not JSON");
    assert_eq!(error.category(), Category::Parse);
    assert!(!error.is(Category::DocumentTypeMismatch));
    assert!(error.version().is_none());

    let text = catalog_with_metadata(&metadata_with("2.0.0", LAST_MODIFIED, ""), "");
    let error = parse_profile(text).expect_err("the declared major version is another one");
    assert_eq!(error.category(), Category::Parse);
    assert!(!error.is(Category::DocumentTypeMismatch));
    assert_eq!(error.entries().len(), 1);
    assert_eq!(error.entries()[0].departure(), Some("D-014"));
    assert_eq!(
        error.version().map(|version| version.declared()),
        Some("2.0.0")
    );
}

/// A type mismatch names the actual root key of each document type.
///
/// spec: PRS-003.02
#[test]
fn typed_mismatch_names_each_document_type() {
    for (key, file) in [
        ("assessment-plan", "assessment-plan.json"),
        ("assessment-results", "assessment-results.json"),
        ("component-definition", "component-definition.json"),
        ("mapping-collection", "mapping-collection.json"),
        (
            "plan-of-action-and-milestones",
            "plan-of-action-and-milestones.json",
        ),
        ("system-security-plan", "system-security-plan.json"),
    ] {
        let error = parse_catalog(corpus_file(format!("valid/{file}")))
            .expect_err("the document is not a catalog");
        assert_eq!(error.category(), Category::DocumentTypeMismatch, "{key}");
        assert_eq!(
            error.message(),
            format!("the document is not a catalog: it is a {key}"),
            "{key}"
        );
    }
}
