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

//! Tests of the element-type list and the standalone element validation.
//!
//! The element inputs come from `corpus/1.2.3/elements/` of the pinned
//! archive. The tests also read the vendored naming manifest and the valid
//! catalog document of the corpus.

use super::*;
use crate::v1::json::{Value, read};
use crate::v1::pattern::tests::pinned_archive;
use crate::v1::schema::NO_DOCUMENT_TYPE;

/// Reads an element of `corpus/1.2.3/elements/` from the pinned archive.
fn element_bytes(name: &str) -> Vec<u8> {
    let path = format!("corpus/1.2.3/elements/{name}.json");
    pinned_archive()
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has {path}"))
        .to_vec()
}

/// Reads a valid document of `corpus/1.2.3/documents/valid/` from the archive.
fn document_bytes(name: &str) -> Vec<u8> {
    let path = format!("corpus/1.2.3/documents/valid/{name}.json");
    pinned_archive()
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has {path}"))
        .to_vec()
}

/// Validates the archived element `name` as `element_type`.
fn validation(name: &str, element_type: &str) -> ElementValidation {
    validate_element(element_bytes(name), element_type)
        .unwrap_or_else(|error| panic!("{name} as {element_type} reads: {error}"))
}

/// Returns the kebab-case form of a canonical name of `names.json`.
fn kebab_case(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                result.push('-');
            }
            result.push(character.to_ascii_lowercase());
        } else {
            result.push(character);
        }
    }
    result
}

/// Returns the value of member `name` of a JSON object.
fn member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(members) => members
            .iter()
            .find_map(|(member, value)| (member == name).then_some(value)),
        _ => None,
    }
}

/// Returns the canonical names of the vendored naming manifest.
fn canonical_names() -> Vec<String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/manifest/1.2.3/names.json"
    );
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{path} reads: {error}"));
    let names = read(&bytes).unwrap_or_else(|error| panic!("{path} is JSON: {error}"));
    let Some(Value::Array(types)) = member(&names, "types") else {
        panic!("names.json has types");
    };
    types
        .iter()
        .filter_map(|entry| match member(entry, "name") {
            Some(Value::String(name)) => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// Reads the element-type list of the corpus from the pinned archive.
fn expected_element_types() -> Vec<String> {
    let path = "corpus/1.2.3/expected/element-types.json";
    let archive = pinned_archive();
    let bytes = archive
        .file(path)
        .unwrap_or_else(|| panic!("the archive has {path}"));
    match read(bytes).unwrap_or_else(|error| panic!("{path} is JSON: {error}")) {
        Value::Array(items) => items
            .into_iter()
            .map(|item| match item {
                Value::String(name) => name,
                _ => panic!("{path} holds strings"),
            })
            .collect(),
        _ => panic!("{path} is an array"),
    }
}

/// spec: ELV-001.01
#[test]
fn valid_observation() {
    let result = validation("observation-valid", "observation");
    assert!(result.is_valid(), "{:?}", result.failures());
    assert!(result.failures().is_empty());
    assert_eq!(result.limit(), None);
}

/// spec: ELV-001.02, ELV-006.02
#[test]
fn invalid_observation() {
    let result = validation("observation-missing-collected", "observation");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]");
    assert!(!result.failures()[0].message().is_empty());
}

#[test]
fn text_and_bytes_give_one_result() {
    let bytes = element_bytes("observation-missing-collected");
    let expected = validate_element(bytes.as_slice(), "observation").expect("the element reads");
    let text = std::str::from_utf8(&bytes).expect("the element is UTF-8");
    assert_eq!(
        validate_element(text, "observation").expect("the text reads"),
        expected
    );
    assert_eq!(
        validate_element(bytes.clone(), "observation").expect("the bytes read"),
        expected
    );
}

/// spec: ELV-002.01
#[test]
fn lists_the_element_types() {
    let expected = expected_element_types();
    let actual = element_types()
        .iter()
        .map(|name| (*name).to_string())
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(actual.len(), 244);
    assert!(actual.windows(2).all(|pair| pair[0] < pair[1]));
}

/// spec: ELV-002.02
#[test]
fn element_types_are_kebab_case() {
    let types = element_types();
    for name in [
        "back-matter",
        "parameter",
        "hash-algorithm",
        "back-matter-resource-base64",
    ] {
        assert!(types.contains(&name), "{name}");
    }
    let names = canonical_names();
    assert_eq!(names.len(), 244);
    for name in names {
        let expected = kebab_case(&name);
        assert!(
            types.contains(&expected.as_str()),
            "{name} gives {expected}"
        );
    }
}

#[test]
fn each_element_type_gives_a_result() {
    for element_type in element_types() {
        for input in ["{}", "[]", "1"] {
            assert!(
                validate_element(input.as_bytes(), element_type).is_ok(),
                "{element_type} with {input}"
            );
        }
    }
}

/// spec: ELV-003.01
#[test]
fn unknown_element_type() {
    for element_type in ["no-such-element", "Observation", "observation ", ""] {
        for input in ["{}", "{"] {
            let error = validate_element(input.as_bytes(), element_type)
                .expect_err("the element type is unknown");
            assert_eq!(error.category(), Category::UnknownElementType);
            assert!(!error.is(Category::Parse));
            assert_eq!(error.limit(), None);
            assert!(error.entries().is_empty());
        }
    }
}

/// spec: ELV-004.01
#[test]
fn incomplete_failures_identify_a_limit() {
    let failures = (0..100)
        .map(|index| Entry::new(format!("$[0]['items'][{index}]"), "failure"))
        .collect::<Vec<_>>();
    let result = ElementValidation::incomplete(failures, "max-failures");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 100);
    assert!(result.failures_incomplete());
    assert_eq!(result.limit(), Some("max-failures"));
}

/// spec: ELV-004.02, ERR-011.01, ERR-011.02
#[test]
fn depth_over_the_limit() {
    let over = format!("{}0{}", "[".repeat(129), "]".repeat(129));
    let error =
        validate_element(over.as_bytes(), "property").expect_err("the depth is over the limit");
    assert_eq!(error.category(), Category::LimitExceeded);
    assert_eq!(error.limit(), Some("max-depth"));
    assert!(!error.is(Category::Parse));

    let at = format!("{}0{}", "[".repeat(128), "]".repeat(128));
    assert!(validate_element(at.as_bytes(), "property").is_ok());
}

/// spec: ELV-004.03
#[test]
fn lists_each_of_10000_failures() {
    let resources = (0..10_000)
        .map(|index| {
            format!(
                r#"{{"uuid":"00000000-0000-4000-8000-{index:012}","rlinks":[{{"href":"a b"}}]}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let input = format!(r#"{{"resources":[{resources}]}}"#);
    let result =
        validate_element(input.as_bytes(), "back-matter").expect("the large element reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 10_000);
    assert!(!result.failures_incomplete());
    assert_eq!(result.limit(), None);
}

/// spec: ELV-005.01, ELV-005.03, CNS-018.02
#[test]
fn hash_with_the_wrong_length() {
    let result = validation("hash-wrong-length", "hash");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    let failure = &result.failures()[0];
    assert_eq!(failure.id(), Some("oscal-check-hash-length-SHA2-3-256"));
    assert_eq!(failure.location(), "$[0]['value']");
    assert_eq!(failure.departure(), None);
}

/// spec: ELV-005.02, CNS-018.01
#[test]
fn reference_that_the_element_cannot_decide() {
    let result = validation("responsible-party-unknown-party", "responsible-party");
    assert!(result.is_valid(), "{:?}", result.failures());
}

/// spec: ELV-005.04
#[test]
fn failure_in_a_list_element() {
    let result = validation(
        "mapping-collection-mappings-list",
        "mapping-collection-mappings",
    );
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    let failure = &result.failures()[0];
    assert_eq!(failure.id(), Some("oscal-metadata-prop-name-values"));
    assert_eq!(failure.location(), "$[0][1]['props'][0]['name']");
}

/// spec: ELV-005
#[test]
fn schema_failure_lists_no_constraint_failure() {
    let text = String::from_utf8(element_bytes("hash-wrong-length")).expect("the element is UTF-8");
    let text = text.trim_end();
    let text = format!("{}, \"x\":1}}", text[..text.len() - 1].trim_end());
    let result = validate_element(text.as_bytes(), "hash").expect("the element reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1, "{:?}", result.failures());
    assert_eq!(result.failures()[0].location(), "$[0]");
    assert_eq!(result.failures()[0].id(), None);
}

/// spec: ELV-006.01
#[test]
fn value_that_the_schema_rejects() {
    let result = validation("parameter-selection-out-of-set", "parameter-selection");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]['how-many']");
}

/// spec: ELV-006.03
#[test]
fn array_with_too_few_items() {
    let result = validation("back-matter-empty-resources", "back-matter");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]['resources']");
}

/// spec: ELV-006.04
#[test]
fn failure_in_a_selected_union_branch() {
    let result = validation("parameter-select-out-of-set", "parameter");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1, "{:?}", result.failures());
    assert_eq!(
        result.failures()[0].location(),
        "$[0]['select']['how-many']"
    );
}

/// spec: CNS-018.03
#[test]
fn property_name_of_a_parent_entry() {
    let result = validation("property-name-of-parent-entry", "property");
    assert!(result.is_valid(), "{:?}", result.failures());
}

/// spec: CNS-018.04
#[test]
fn duplicate_component_uuid() {
    let result = validation(
        "system-implementation-duplicate-component-uuid",
        "system-implementation",
    );
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    let failure = &result.failures()[0];
    assert_eq!(
        failure.id(),
        Some("oscal-system-implementation-component-uuid-index")
    );
    assert_eq!(failure.location(), "$[0]['components'][1]");
}

/// spec: CNS-018.05
#[test]
fn dangling_depends_on_link() {
    let result = validation(
        "system-implementation-dangling-depends-on",
        "system-implementation",
    );
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    let failure = &result.failures()[0];
    assert_eq!(
        failure.id(),
        Some("oscal-system-implementation-component-depends-on-link-index")
    );
    assert_eq!(failure.location(), "$[0]['components'][0]['links'][0]");
    assert_eq!(failure.departure(), None);
}

#[test]
fn reader_errors_are_parse_errors() {
    let inputs: &[&[u8]] = &[b"{", br#"{"a":1,"a":2}"#, b"\xff", br#""\ud800""#];
    for input in inputs {
        let error = validate_element(*input, "property").expect_err("the reader rejects the input");
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.limit(), None);
    }
}

#[test]
fn document_elements() {
    let catalog = document_bytes("catalog");
    for element_type in ["oscal-document", "catalog-document"] {
        let result = validate_element(catalog.as_slice(), element_type)
            .unwrap_or_else(|error| panic!("{element_type} reads: {error}"));
        assert!(result.is_valid(), "{element_type}: {:?}", result.failures());
    }
    let result =
        validate_element(catalog.as_slice(), "catalog").expect("the catalog element reads");
    assert!(!result.is_valid());

    let result = validate_element(b"{}", "oscal-document").expect("the object reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]");
    assert_eq!(result.failures()[0].message(), NO_DOCUMENT_TYPE);
}

#[test]
fn non_object_document_element() {
    for input in ["1", "[]", "null"] {
        let result =
            validate_element(input.as_bytes(), "oscal-document").expect("the JSON value reads");
        assert!(!result.is_valid(), "{input}");
        assert_eq!(result.failures().len(), 1, "{input}");
        assert_eq!(result.failures()[0].location(), "$[0]", "{input}");
        assert_eq!(result.failures()[0].message(), NO_DOCUMENT_TYPE, "{input}");
    }
}

#[test]
fn document_with_two_root_keys() {
    let input = br#"{"catalog":{},"profile":{}}"#;
    let result = validate_element(input, "oscal-document").expect("the object reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]");
    assert!(
        result.failures()[0]
            .message()
            .starts_with("the object names more than one OSCAL document type: "),
        "{}",
        result.failures()[0].message()
    );
}

#[test]
fn declared_major_version_is_not_checked() {
    let text = String::from_utf8(document_bytes("catalog")).expect("the catalog is UTF-8");
    assert!(text.contains("1.2.2"));
    let text = text.replace("1.2.2", "2.0.0");
    let result =
        validate_element(text.as_bytes(), "oscal-document").expect("the document element reads");
    assert!(result.is_valid(), "{:?}", result.failures());
}

#[test]
fn schema_failure_carries_no_departure() {
    let result = validation("back-matter-rlink-href-space", "back-matter");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    let failure = &result.failures()[0];
    assert_eq!(
        failure.location(),
        "$[0]['resources'][0]['rlinks'][0]['href']"
    );
    assert_eq!(failure.departure(), None);
}

#[test]
fn open_enum_accepts_only_listed_values() {
    let result =
        validate_element(br#""SHA-256""#, "hash-algorithm").expect("the listed value reads");
    assert!(result.is_valid(), "{:?}", result.failures());

    let result = validate_element(br#""FOO""#, "hash-algorithm").expect("the unlisted value reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1);
    assert_eq!(result.failures()[0].location(), "$[0]");
}

#[test]
fn variant_type_applies_no_union_flag() {
    let input = br#"{"values":["x"]}"#;
    let result =
        validate_element(input, "parameter-with-values").expect("the variant element reads");
    assert!(result.is_valid(), "{:?}", result.failures());

    let result = validate_element(input, "parameter").expect("the union element reads");
    assert!(!result.is_valid());
    assert_eq!(result.failures().len(), 1, "{:?}", result.failures());
}
