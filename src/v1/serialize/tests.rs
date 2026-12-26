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

//! Tests of the public serialize operations.
//!
//! The tests parse documents of the pinned corpus, serialize them, and compare
//! the canonical JSON form. They also check the byte and text paths and the
//! typed document wrappers.

use super::{serialize, serialize_bytes};
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::{Value, read};
use crate::v1::model::OscalDocument;
use crate::v1::parse::{
    parse, parse_assessment_plan, parse_assessment_results, parse_catalog,
    parse_component_definition, parse_mapping_collection, parse_plan_of_action_and_milestones,
    parse_profile, parse_system_security_plan,
};
use crate::v1::pattern::tests::pinned_archive;

/// The UUID of the synthetic documents.
const UUID: &str = "74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9";

/// The last-modified value of the synthetic documents.
const LAST_MODIFIED: &str = "2026-01-01T00:00:00Z";

/// Returns each `.json` file below the valid corpus documents.
fn valid_json_files() -> Vec<(String, Vec<u8>)> {
    let archive = pinned_archive();
    let prefix = "corpus/1.2.3/documents/valid/";
    let files: Vec<_> = archive
        .files()
        .filter(|(path, _)| path.starts_with(prefix) && path.ends_with(".json"))
        .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
        .collect();
    assert_eq!(files.len(), 39, "the corpus holds 39 valid JSON documents");
    files
}

/// Returns the canonical form of a JSON byte sequence.
fn canonical(bytes: &[u8]) -> String {
    let tree = read(bytes).expect("the test input is JSON");
    canonical_form(&tree).expect("the test JSON has a canonical form")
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
fn catalog(extra: &str) -> String {
    catalog_with_metadata(&metadata(""), extra)
}

/// Builds the minimal catalog with no additional member.
fn minimal_catalog() -> String {
    catalog("")
}

/// Tells whether `value` holds a JSON null at any depth.
fn has_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().any(has_null),
        Value::Object(members) => members.iter().any(|(_, value)| has_null(value)),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

/// Serializes the wrapper returned by the typed parser of the document type.
fn typed_serialize(bytes: &[u8]) -> String {
    let document = parse(bytes).expect("the document parses");
    match document {
        OscalDocument::AssessmentPlan(_) => {
            serialize(&parse_assessment_plan(bytes).expect("the assessment plan parses"))
        }
        OscalDocument::AssessmentResults(_) => {
            serialize(&parse_assessment_results(bytes).expect("the assessment results parse"))
        }
        OscalDocument::Catalog(_) => serialize(&parse_catalog(bytes).expect("the catalog parses")),
        OscalDocument::ComponentDefinition(_) => {
            serialize(&parse_component_definition(bytes).expect("the component definition parses"))
        }
        OscalDocument::MappingCollection(_) => {
            serialize(&parse_mapping_collection(bytes).expect("the mapping collection parses"))
        }
        OscalDocument::PlanOfActionAndMilestones(_) => serialize(
            &parse_plan_of_action_and_milestones(bytes)
                .expect("the plan of action and milestones parses"),
        ),
        OscalDocument::Profile(_) => serialize(&parse_profile(bytes).expect("the profile parses")),
        OscalDocument::SystemSecurityPlan(_) => {
            serialize(&parse_system_security_plan(bytes).expect("the system security plan parses"))
        }
    }
}

/// Serializes the bytes of the wrapper returned by the typed parser of the
/// document type.
fn typed_serialize_bytes(bytes: &[u8]) -> Vec<u8> {
    macro_rules! bytes_of {
        ($parse:path) => {
            serialize_bytes(&$parse(bytes).expect("the typed parser accepts its type"))
        };
    }

    match parse(bytes).expect("the document parses") {
        OscalDocument::AssessmentPlan(_) => bytes_of!(parse_assessment_plan),
        OscalDocument::AssessmentResults(_) => bytes_of!(parse_assessment_results),
        OscalDocument::Catalog(_) => bytes_of!(parse_catalog),
        OscalDocument::ComponentDefinition(_) => bytes_of!(parse_component_definition),
        OscalDocument::MappingCollection(_) => bytes_of!(parse_mapping_collection),
        OscalDocument::PlanOfActionAndMilestones(_) => {
            bytes_of!(parse_plan_of_action_and_milestones)
        }
        OscalDocument::Profile(_) => bytes_of!(parse_profile),
        OscalDocument::SystemSecurityPlan(_) => bytes_of!(parse_system_security_plan),
    }
}

/// Each valid corpus document round-trips through the canonical form.
///
/// spec: SER-004.01
#[test]
fn round_trip_keeps_the_canonical_form() {
    for (path, bytes) in valid_json_files() {
        let document = parse(&bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        let encoded = serialize(&document);
        assert_eq!(canonical(encoded.as_bytes()), canonical(&bytes), "{path}");
    }
}

/// The key order and white space of the input do not affect the output.
///
/// spec: SER-004.02, SER-004.03
#[test]
fn key_order_and_white_space_do_not_matter() {
    let spaced = format!(
        r#"{{ "catalog" : {{ "uuid" : "{UUID}", "metadata" : {{ "oscal-version" : "1.2.3", "version" : "1", "last-modified" : "2026-01-01T00:00:00Z", "title" : "T" }} }} }}"#
    );
    let compact = minimal_catalog();
    let expected = serialize(&parse(compact).expect("the compact document parses"));
    let actual = serialize(&parse(spaced).expect("the spaced document parses"));
    assert_eq!(actual, expected);
}

/// The output uses OSCAL keys, omits absent fields, and writes no null.
///
/// spec: SER-001.01, SER-001.03, SER-001.04
#[test]
fn output_uses_oscal_keys_and_omits_absent_fields() {
    let minimal = serialize(&parse(minimal_catalog()).expect("the minimal catalog parses"));
    assert_eq!(
        minimal,
        format!(
            r#"{{"catalog":{{"uuid":"{UUID}","metadata":{{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}}}}}}"#
        )
    );

    let with_resource = catalog(
        r##""back-matter":{"resources":[{"uuid":"22222222-2222-4222-8222-222222222222","rlinks":[{"href":"#a","media-type":"text/plain"}]}]}"##,
    );
    let encoded = serialize(&parse(with_resource).expect("the resource document parses"));
    assert!(encoded.contains(r#""media-type":"text/plain""#));
    assert!(!encoded.contains("media_type"));

    for (path, bytes) in valid_json_files() {
        let document = parse(&bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        let encoded = serialize(&document);
        let tree = read(encoded.as_bytes()).expect("the output is JSON");
        assert!(!has_null(&tree), "{path} has a null value");
    }
}

/// The text, byte, and typed-wrapper paths agree.
///
/// spec: SER-001.02
#[test]
fn serialization_paths_agree() {
    for (path, bytes) in valid_json_files() {
        let document = parse(&bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        let text = serialize(&document);
        assert_eq!(serialize_bytes(&document), text.as_bytes(), "{path}");
        assert_eq!(typed_serialize(&bytes), text, "{path}");
    }
}

/// A datetime keeps its offset and its fraction digits.
///
/// spec: SER-005.01, SER-005.02, SER-005.03
#[test]
fn datetimes_keep_their_offset_and_digits() {
    for last_modified in ["2024-01-02T03:04:05-05:00", "2024-01-02T03:04:05.1234567Z"] {
        let text = catalog_with_metadata(&metadata_with("1.2.3", last_modified, ""), "");
        let encoded = serialize(&parse(text).expect("the datetime parses"));
        assert!(encoded.contains(last_modified), "{last_modified}");
    }

    let text = catalog_with_metadata(
        &metadata_with("1.2.3", "2024-01-02T03:04:05.120+00:00", ""),
        "",
    );
    let document = parse(&text).expect("the datetime parses");
    assert_eq!(
        canonical(serialize(&document).as_bytes()),
        canonical(text.as_bytes())
    );
}

/// The byte path of each typed wrapper agrees with its text path and with the
/// byte path of the generic document.
///
/// spec: SER-001.02
#[test]
fn typed_byte_serialization_paths_agree() {
    for (path, bytes) in valid_json_files() {
        let document = parse(&bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(
            typed_serialize_bytes(&bytes),
            serialize_bytes(&document),
            "{path}"
        );
    }
}
