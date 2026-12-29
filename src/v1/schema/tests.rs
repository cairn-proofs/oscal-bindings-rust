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

//! Tests of the schema check on in-memory trees and on the vendored data.
//!
//! The scenario tests use small documents read by [`read`]. The archive-backed
//! tests use files of the pinned archive through the shared test helper, and
//! the ignored benchmark measures the time and memory of a large check.

use super::*;
use crate::v1::json::{Value, read};
use crate::v1::{Category, Entry, Error};

/// The UUID of each synthetic document.
const UUID: &str = "74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9";

/// Reads a JSON value of a test, and stops the test when the reader rejects it.
fn parse(text: &str) -> Value {
    read(text.as_bytes()).expect("the test input is JSON")
}

/// Gives a leading comma to a non-empty member list.
fn extra(members: &str) -> String {
    if members.is_empty() {
        String::new()
    } else {
        format!(",{members}")
    }
}

/// The metadata of a minimal valid document, with `extra` as additional
/// members.
fn metadata(extra_members: &str) -> String {
    format!(
        r#"{{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"{}}}"#,
        extra(extra_members)
    )
}

/// A minimal valid catalog with `extra_members` beside `uuid` and `metadata`.
fn catalog(extra_members: &str) -> Value {
    catalog_with_metadata(&metadata(""), extra_members)
}

/// A catalog with the metadata object text `metadata_json` and additional
/// catalog members.
fn catalog_with_metadata(metadata_json: &str, extra_members: &str) -> Value {
    parse(&format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{metadata_json}{}}}}}"#,
        extra(extra_members)
    ))
}

/// A minimal valid profile with `extra_members` beside its required members.
fn profile(extra_members: &str) -> Value {
    let mut text = format!(
        r#"{{"profile":{{"uuid":"{UUID}","metadata":{},"imports":[{{"href":"https://example.com","include-all":{{}}}}]"#,
        metadata("")
    );
    text.push_str(&extra(extra_members));
    text.push_str("}}");
    parse(&text)
}

/// A minimal valid profile whose imports array is `imports_json`.
fn profile_with_imports(imports_json: &str, extra_members: &str) -> Value {
    let mut text = format!(
        r#"{{"profile":{{"uuid":"{UUID}","metadata":{},"imports":{imports_json}"#,
        metadata("")
    );
    text.push_str(&extra(extra_members));
    text.push_str("}}");
    parse(&text)
}

/// A minimal valid assessment plan with `extra_members`.
fn assessment_plan(extra_members: &str) -> Value {
    parse(&format!(
        r#"{{"assessment-plan":{{"uuid":"{UUID}","metadata":{},"import-ssp":{{"href":"https://example.com/ssp"}},"reviewed-controls":{{"control-selections":[{{"include-all":{{}}}}]}}{}}}}}"#,
        metadata(""),
        extra(extra_members)
    ))
}

/// Joins the root members of several one-document values.
fn merge_roots(values: Vec<Value>) -> Value {
    let mut members = Vec::new();
    for value in values {
        match value {
            Value::Object(mut value_members) => members.append(&mut value_members),
            _ => panic!("a root fixture is an object"),
        }
    }
    Value::Object(members)
}

/// Compiles a one-document schema whose body is `body`.
fn synthetic_schema(body: &str) -> Schema {
    let names = parse(
        r##"{"types":[{"kind":"document","name":"TestDocument","body-field":"doc","sites":["#/oneOf/0"]}]}"##,
    );
    let schema = parse(&format!(
        r##"{{"definitions":{{"body":{body}}},"oneOf":[{{"properties":{{"$schema":{{"type":"string"}},"doc":{{"$ref":"#/definitions/body"}}}},"required":["doc"],"additionalProperties":false}}]}}"##
    ));
    Schema::compile(&schema, &names, &[]).expect("the synthetic schema compiles")
}

/// Returns the entry at `index` of `error`.
fn entry_at(error: &Error, index: usize) -> &Entry {
    &error.entries()[index]
}

/// Checks a tree against the vendored schema and returns its one entry.
fn one_entry(tree: &Value) -> (Error, String) {
    let error = check(tree).expect_err("the tree has one fault");
    assert_eq!(error.entries().len(), 1, "{}", error.message());
    let entry = entry_at(&error, 0);
    let text = format!("{}|{}", entry.location(), entry.message());
    (error, text)
}

/// The root key selects the document type, and one fault gives one entry.
#[test]
fn root_key_selects_the_type_and_one_fault_gives_one_entry() {
    let tree = catalog(
        r#""back-matter":{"resources":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","rlinks":[{"href":"https://example.com","media_type":"x"}]}]}"#,
    );
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']['back-matter']['resources'][0]['rlinks'][0]|the object holds the member \"media_type\", which the schema does not define"
    );
}

/// An input without a root key names no document type.
#[test]
fn input_without_a_root_key_names_no_document_type() {
    for text in [r#"{"not-an-oscal-document": {}}"#, "{}", "[]", r#""x""#] {
        let error = check(&parse(text)).expect_err("the input names no document type");
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.message(), NO_DOCUMENT_TYPE);
        assert!(error.entries().is_empty(), "{text}");
    }
}

/// The distinguishing property selects the parameter branch.
#[test]
fn distinguishing_property_selects_the_parameter_branch() {
    let tree = catalog(r#""params":[{"id":"p1","select":{"how-many":"seven","choice":["a"]}}]"#);
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']['params'][0]['select']['how-many']|the value is not one of \"one\", \"one-or-more\""
    );
}

/// A group with no distinguishing property still conforms.
#[test]
fn group_without_a_distinguishing_property_conforms() {
    let tree = catalog(r#""groups":[{"title":"G"}]"#);
    let document = check(&tree).expect("the group conforms");
    assert_eq!(document.body_field(), "catalog");
}

/// A rejected value fails at the value.
#[test]
fn rejected_value_fails_at_the_value() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "2026-01-01T00:00:00z");
    let tree = catalog_with_metadata(&metadata, "");
    let (_error, entry) = one_entry(&tree);
    assert!(
        entry.starts_with("$['catalog']['metadata']['last-modified']|"),
        "{entry}"
    );
}

/// An unknown member fails at the object that holds it.
#[test]
fn undefined_member_fails_at_its_object() {
    let tree = catalog(r#""undefined-member":1"#);
    let (error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']|the object holds the member \"undefined-member\", which the schema does not define"
    );
    assert_eq!(entry_at(&error, 0).departure(), None);
}

/// An absent required member fails at the object that lacks it.
#[test]
fn absent_required_member_fails_at_its_object() {
    let metadata =
        r#"{"last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}"#;
    let tree = catalog_with_metadata(metadata, "");
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']['metadata']|the object has no member \"title\""
    );
}

/// A value that fails two keywords gives one fault.
#[test]
fn value_that_fails_two_keywords_is_one_fault() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "2024-01-02T03:04:05");
    let tree = catalog_with_metadata(&metadata, "");
    let (_error, entry) = one_entry(&tree);
    assert!(
        entry.starts_with("$['catalog']['metadata']['last-modified']|"),
        "{entry}"
    );
}

/// Two faults of one object give two entries.
#[test]
fn two_faults_of_one_object_give_two_entries() {
    let metadata = r#"{"last-modified":"2026-01-01T00:00:00Z","oscal-version":"1.2.3"}"#;
    let tree = catalog_with_metadata(metadata, "");
    let error = check(&tree).expect_err("two required members are absent");
    assert_eq!(error.entries().len(), 2);
    assert_eq!(entry_at(&error, 0).location(), "$['catalog']['metadata']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"title\""
    );
    assert_eq!(entry_at(&error, 1).location(), "$['catalog']['metadata']");
    assert_eq!(
        entry_at(&error, 1).message(),
        "the object has no member \"version\""
    );
}

/// Two root keys give one fault at the root.
#[test]
fn two_root_keys_give_one_fault_at_the_root() {
    let tree = merge_roots(vec![catalog(""), profile("")]);
    let error = check(&tree).expect_err("two root keys select no type");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object names more than one OSCAL document type: \"catalog\", \"profile\""
    );
}

/// Two distinguishing properties fail at the object.
#[test]
fn two_distinguishing_properties_fail_at_the_object() {
    let tree = catalog(r#""params":[{"id":"p1","select":{"choice":["a"]},"values":["v"]}]"#);
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']['params'][0]|the object matches no branch of the union Parameter"
    );
}

/// A union with no selection reports the faults of its members.
#[test]
fn union_without_a_selection_reports_member_faults() {
    let tree = catalog_with_metadata(&metadata(r#""parties":[{"uuid":"x","type":"person"}]"#), "");
    let (_error, entry) = one_entry(&tree);
    assert!(
        entry.starts_with("$['catalog']['metadata']['parties'][0]['uuid']|"),
        "{entry}"
    );
}

/// The contract correction accepts this leap day.
#[test]
fn corrected_leap_day_conforms() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "1904-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, "");
    assert_eq!(
        check(&tree)
            .expect("the corrected leap day conforms")
            .body_field(),
        "catalog"
    );
}

/// A wrong JSON type gives one fault at the node.
#[test]
fn wrong_type_is_one_fault_at_the_node() {
    let tree = parse(&format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":"x"}}}}"#
    ));
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['catalog']['metadata']|the value is not of type object"
    );
}

/// The integer and minimum keywords compare the number text exactly.
#[test]
fn numbers_follow_the_integer_and_minimum_keywords() {
    let body = r#"{"allOf":[{"type":"integer"},{"type":"number","minimum":1}]}"#;
    let names = parse(
        r##"{"types":[{"kind":"document","name":"TestDocument","body-field":"doc","sites":["#/oneOf/0"]}]}"##,
    );
    let schema_value = parse(&format!(
        r##"{{"definitions":{{"body":{body}}},"oneOf":[{{"properties":{{"$schema":{{"type":"string"}},"doc":{{"$ref":"#/definitions/body"}}}},"required":["doc"],"additionalProperties":false}}]}}"##
    ));
    let schema = Schema::compile(&schema_value, &names, &[]).expect("the small schema compiles");
    for text in ["1", "1.0", "1e0"] {
        let tree = parse(&format!(r#"{{"doc":{text}}}"#));
        assert!(
            schema.check(&tree, Departures::vendored()).is_ok(),
            "{text}"
        );
    }
    let tree = parse(r#"{"doc":0}"#);
    let error = schema
        .check(&tree, Departures::vendored())
        .expect_err("the minimum fails");
    assert_eq!(entry_at(&error, 0).message(), "the value is less than 1");
    for text in ["1.5", r#""1""#, "true"] {
        let tree = parse(&format!(r#"{{"doc":{text}}}"#));
        let error = schema
            .check(&tree, Departures::vendored())
            .expect_err("the value is not an integer");
        assert_eq!(error.entries().len(), 1, "{text}");
    }
}

/// The error message counts the faults and never marks the list incomplete.
#[test]
fn error_message_counts_the_faults() {
    let one = check(&catalog(r#""undefined-member":1"#)).expect_err("one fault");
    assert_eq!(
        one.message(),
        "the input does not conform to the OSCAL 1.2.3 schema: 1 fault"
    );
    assert_eq!(one.limit(), None);
    assert!(!one.entries_incomplete());

    let metadata = r#"{"last-modified":"2026-01-01T00:00:00Z","oscal-version":"1.2.3"}"#;
    let two = check(&catalog_with_metadata(metadata, "")).expect_err("two faults");
    assert_eq!(
        two.message(),
        "the input does not conform to the OSCAL 1.2.3 schema: 2 faults"
    );
    assert_eq!(two.limit(), None);
    assert!(!two.entries_incomplete());
}

/// The compiled schema has the document types of `names.json`.
#[test]
fn vendored_schema_has_the_document_types_of_names_json() {
    let names = parse(std::str::from_utf8(NAMES_JSON).expect("names.json is UTF-8"));
    let Value::Object(names) = &names else {
        panic!("names.json is an object");
    };
    let Some(Value::Array(types)) = names
        .iter()
        .find_map(|(name, value)| (name == "types").then_some(value))
    else {
        panic!("names.json has types");
    };
    let mut expected = Vec::new();
    for entry in types {
        let Value::Object(entry) = entry else {
            continue;
        };
        let kind = entry
            .iter()
            .find_map(|(name, value)| (name == "kind").then_some(value));
        if kind != Some(&Value::String("document".to_string())) {
            continue;
        }
        let name = entry
            .iter()
            .find_map(|(name, value)| (name == "name").then_some(value));
        let body = entry
            .iter()
            .find_map(|(name, value)| (name == "body-field").then_some(value));
        if let (Some(Value::String(name)), Some(Value::String(body))) = (name, body) {
            expected.push((name.clone(), body.clone()));
        }
    }
    let mut actual = vendored()
        .documents
        .iter()
        .map(|(document, _)| {
            (
                document.name().to_string(),
                document.body_field().to_string(),
            )
        })
        .collect::<Vec<_>>();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
    assert_eq!(actual.len(), 8);
}

/// The vendored index gives the first departure of each rule set.
#[test]
fn vendored_index_gives_the_departures() {
    let departures = Departures::vendored();
    assert_eq!(departures.first(&["PRS-019", "PRS-028"]), Some("D-012"));
    assert_eq!(departures.first(&["PRS-032"]), Some("D-030"));
    assert_eq!(departures.first(&["PRS-008"]), None);
}
/// Builds a synthetic departure index from JSON.
fn synthetic_departures(text: &str) -> Departures {
    Departures::from_index(&parse(text)).expect("the synthetic index reads")
}

/// A two-digit year carries the first departure of the rules that reject it.
#[test]
fn two_digit_year_carries_the_first_departure() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "19-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, "");
    let error = check(&tree).expect_err("the two-digit year fails");
    assert_eq!(entry_at(&error, 0).departure(), Some("D-012"));
}

/// A reference with a space carries the departure of the URI rule.
#[test]
fn reference_with_a_space_carries_its_departure() {
    let tree = catalog(
        r#""back-matter":{"resources":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","rlinks":[{"href":"a b"}]}]}"#,
    );
    let error = check(&tree).expect_err("the URI grammar fails");
    assert_eq!(entry_at(&error, 0).departure(), Some("D-008"));
}

/// A requirement with no departures gives no departure. The vendored index
/// gives the first departure of the same rule.
#[test]
fn requirement_without_departures_gives_no_departure() {
    let tree = catalog_with_metadata(
        &metadata(
            r#""parties":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","type":"person","email-addresses":["a@b\u0001.org"]}]"#,
        ),
        "",
    );
    let custom = synthetic_departures(r#"{"format":1,"requirements":[{"id":"PRS-018"}]}"#);
    let error = vendored()
        .check(&tree, &custom)
        .expect_err("the email control character fails");
    assert_eq!(entry_at(&error, 0).departure(), None);
    let error = check(&tree).expect_err("the email control character fails");
    assert_eq!(entry_at(&error, 0).departure(), Some("D-013"));
}

/// A value that the vendored schema rejects has no departure.
#[test]
fn value_that_the_vendored_schema_rejects_has_no_departure() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "1997-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, "");
    let error = check(&tree).expect_err("the leap day fails");
    assert_eq!(entry_at(&error, 0).departure(), None);
}

/// Three faults of one catalog keep their locations and departures.
#[test]
fn three_faults_of_one_catalog() {
    let metadata = metadata(r#""links":[{"href":"a b"}]"#)
        .replace("2026-01-01T00:00:00Z", "19-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, r#""undefined-member":1"#);
    let error = check(&tree).expect_err("the catalog has three faults");
    assert_eq!(error.entries().len(), 3);
    assert_eq!(entry_at(&error, 0).location(), "$['catalog']");
    assert_eq!(entry_at(&error, 0).departure(), None);
    assert_eq!(
        entry_at(&error, 1).location(),
        "$['catalog']['metadata']['last-modified']"
    );
    assert_eq!(entry_at(&error, 1).departure(), Some("D-012"));
    assert_eq!(
        entry_at(&error, 2).location(),
        "$['catalog']['metadata']['links'][0]['href']"
    );
    assert_eq!(entry_at(&error, 2).departure(), Some("D-008"));
}

/// Two requirements give the first departure in identifier order.
#[test]
fn first_departure_of_two_requirements() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "19-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, "");
    let departures = synthetic_departures(
        r#"{"format":1,"requirements":[{"id":"PRS-019","departures":["D-902"]},{"id":"PRS-028","departures":["D-901"]}]}"#,
    );
    let error = vendored()
        .check(&tree, &departures)
        .expect_err("the date and its grammar fail");
    assert_eq!(entry_at(&error, 0).departure(), Some("D-901"));
}

/// A requirement with two departures gives its first identifier.
#[test]
fn first_departure_of_a_requirement_with_two() {
    let metadata = metadata("").replace("2026-01-01T00:00:00Z", "19-02-29T00:00:00Z");
    let tree = catalog_with_metadata(&metadata, "");
    let departures = synthetic_departures(
        r#"{"format":1,"requirements":[{"id":"PRS-019","departures":["D-903","D-904"]},{"id":"PRS-028","departures":["D-905"]}]}"#,
    );
    let error = vendored()
        .check(&tree, &departures)
        .expect_err("the date and its grammar fail");
    assert_eq!(entry_at(&error, 0).departure(), Some("D-903"));
}

/// A carriage return in a string has no departure.
#[test]
fn carriage_return_has_no_departure() {
    let metadata = metadata("").replace(r#""version":"1""#, r#""version":"a\rb""#);
    let tree = catalog_with_metadata(&metadata, "");
    let error = check(&tree).expect_err("the string pattern rejects the carriage return");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['version']"
    );
    assert_eq!(entry_at(&error, 0).departure(), None);
}

/// A party without `uuid` gets one entry with the flag departure.
#[test]
fn party_without_uuid() {
    let tree = catalog_with_metadata(&metadata(r#""parties":[{"type":"person"}]"#), "");
    let error = check(&tree).expect_err("the party has no uuid");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['parties'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"uuid\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// A party without `type` gets one entry with the flag departure.
#[test]
fn party_without_type() {
    let tree = catalog_with_metadata(
        &metadata(r#""parties":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9"}]"#),
        "",
    );
    let error = check(&tree).expect_err("the party has no type");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['parties'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"type\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// A parameter without `id` gets one entry with the flag departure.
#[test]
fn parameter_without_id() {
    let tree = catalog(r#""controls":[{"id":"c","title":"C","params":[{"label":"L"}]}]"#);
    let error = check(&tree).expect_err("the parameter has no id");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['controls'][0]['params'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"id\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// An import without `href` gets one entry with the flag departure.
#[test]
fn import_without_href() {
    let tree = profile_with_imports(r#"[{"include-all":{}}]"#, "");
    let error = check(&tree).expect_err("the import has no href");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['profile']['imports'][0]");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"href\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// A set-parameter without `param-id` gets one entry with the flag departure.
#[test]
fn set_parameter_without_param_id() {
    let tree = profile(r#""modify":{"set-parameters":[{"values":["x"]}]}"#);
    let error = check(&tree).expect_err("the set-parameter has no param-id");
    assert_eq!(error.entries().len(), 1, "{:?}", error.entries());
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['profile']['modify']['set-parameters'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"param-id\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// An assessment subject without `type` gets one entry with the flag
/// departure.
#[test]
fn assessment_subject_without_type() {
    let tree = assessment_plan(r#""assessment-subjects":[{"include-all":{}}]"#);
    let error = check(&tree).expect_err("the assessment subject has no type");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['assessment-plan']['assessment-subjects'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"type\""
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-030"));
}

/// A flag of an object that the vendored schema rejects has no departure.
#[test]
fn flag_of_an_object_that_the_vendored_schema_rejects_has_no_departure() {
    let tree = catalog_with_metadata(
        &metadata(r#""parties":[{"type":"person","undefined-member":1}]"#),
        "",
    );
    let error = check(&tree).expect_err("the flag and the unknown member fail");
    assert_eq!(error.entries().len(), 2);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['parties'][0]"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"uuid\""
    );
    assert_eq!(entry_at(&error, 0).departure(), None);
    assert_eq!(entry_at(&error, 1).departure(), None);
}

/// A non-string at a datatype gives one fault at the value.
#[test]
fn non_string_at_a_datatype_is_one_fault() {
    for email in ["[{}]", "[[]]"] {
        let tree = catalog_with_metadata(
            &metadata(&format!(
                r#""parties":[{{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","type":"person","email-addresses":{email}}}]"#
            )),
            "",
        );
        let error = check(&tree).expect_err("the datatype value is not a string");
        assert_eq!(error.entries().len(), 1, "{email}");
        assert_eq!(
            entry_at(&error, 0).location(),
            "$['catalog']['metadata']['parties'][0]['email-addresses'][0]"
        );
        assert_eq!(
            entry_at(&error, 0).message(),
            "the value is not of type string"
        );
    }

    let tree = catalog(
        r#""back-matter":{"resources":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","base64":{"value":{}}}]}"#,
    );
    let error = check(&tree).expect_err("the base64 value is not a string");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['back-matter']['resources'][0]['base64']['value']"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the value is not of type string"
    );
}

/// The union fault counts for a merge with a shared member.
#[test]
fn union_fault_counts_for_merge() {
    for merge in [r#"{"combine":{}}"#, "{}"] {
        let tree = profile(&format!(r#""merge":{merge}"#));
        let error = check(&tree).expect_err("the merge lacks a variant");
        assert_eq!(error.entries().len(), 3, "{merge}: {:?}", error.entries());
        let expected = [
            "the object has no member \"flat\"",
            "the object has no member \"as-is\"",
            "the object has no member \"custom\"",
        ];
        for (index, message) in expected.iter().enumerate() {
            assert_eq!(entry_at(&error, index).location(), "$['profile']['merge']");
            assert_eq!(entry_at(&error, index).message(), *message);
        }
    }
}

/// An absent name required by two branches gives one fault.
#[test]
fn absent_name_required_by_two_branches_is_one_fault() {
    let tree = catalog(r#""groups":[{}]"#);
    let error = check(&tree).expect_err("the group has no title");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['catalog']['groups'][0]");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"title\""
    );
}

/// Two variant properties give a name fault and a union fault.
#[test]
fn two_variant_properties_give_a_name_fault_and_a_union_fault() {
    let tree = assessment_plan(
        r#""tasks":[{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","type":"action","title":"T","timing":{"on-date":{"date":"2026-01-01T00:00:00Z"},"at-frequency":{"period":1,"unit":"days"}}}]"#,
    );
    let error = check(&tree).expect_err("the timing has two variant properties");
    assert_eq!(error.entries().len(), 2);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['assessment-plan']['tasks'][0]['timing']"
    );
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"within-date-range\""
    );
    assert_eq!(
        entry_at(&error, 1).message(),
        "the object matches no branch of the union TaskTiming"
    );
}
/// The valid corpus documents of the eight document types conform.
#[test]
fn valid_corpus_documents_conform() {
    let archive = xtask::pinned_archive(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|message| panic!("{message}"));
    let documents = [
        ("catalog", "catalog"),
        ("mapping-collection", "mapping-collection"),
        ("profile", "profile"),
        ("component-definition", "component-definition"),
        ("system-security-plan", "system-security-plan"),
        ("assessment-plan", "assessment-plan"),
        ("assessment-results", "assessment-results"),
        (
            "plan-of-action-and-milestones",
            "plan-of-action-and-milestones",
        ),
        ("group-without-distinguishing-property", "catalog"),
    ];
    for (file, body_field) in documents {
        let path = format!("corpus/1.2.3/documents/valid/{file}.json");
        let bytes = archive
            .file(&path)
            .unwrap_or_else(|| panic!("{path} is in the pinned archive"));
        let tree = read(bytes).unwrap_or_else(|error| panic!("{path} reads: {error}"));
        let document = check(&tree).unwrap_or_else(|error| panic!("{path} conforms: {error}"));
        assert_eq!(document.body_field(), body_field, "{path}");
    }
}

/// A catalog at the reader's depth limit checks on a small stack.
#[test]
fn deepest_catalog_checks_on_a_small_stack() {
    let schema = vendored();
    let departures = Departures::vendored();
    let mut part = String::from(r#"{"name":"p"}"#);
    for _ in 1..62 {
        part = format!(r#"{{"name":"p","parts":[{part}]}}"#);
    }
    let tree = format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{},"controls":[{{"id":"c","title":"C","parts":[{part}]}}]}}}}"#,
        metadata("")
    );
    let result = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let tree = read(tree.as_bytes()).expect("the deep tree reads");
            schema
                .check(&tree, departures)
                .expect("the deep catalog conforms");
        })
        .expect("the small-stack thread starts")
        .join();
    assert!(result.is_ok(), "the small-stack thread did not overflow");
}
/// Installs the counting allocator of the ignored benchmark.
#[global_allocator]
static ALLOCATOR: xtask::alloc::Counting = xtask::alloc::Counting;

/// Builds one valid control of the benchmark catalog.
fn benchmark_control(index: usize) -> String {
    format!(
        r#"{{"id":"c{index}","title":"Control {index}","props":[{{"name":"label","value":"{index}"}}],"parts":[{{"id":"c{index}_smt","name":"statement","prose":"Statement {index}."}}]}}"#
    )
}

/// Builds a catalog of at least `target` bytes with one unknown member in its
/// last control.
///
/// The function returns the JSON text and the index of that last control.
fn benchmark_catalog(target: usize) -> (String, usize) {
    let mut text = format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{},"controls":["#,
        metadata("")
    );
    let mut count = 0;
    loop {
        let normal = benchmark_control(count);
        let invalid = format!(
            "{},\"undefined-member\":true}}",
            &normal[..normal.len() - 1]
        );
        if text.len() + invalid.len() + 2 >= target {
            text.push_str(&invalid);
            count += 1;
            break;
        }
        text.push_str(&normal);
        text.push(',');
        count += 1;
    }
    text.push_str("]}}");
    (text, count - 1)
}

/// The time and peak memory of a check grow linearly with the input.
#[test]
#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored check_time_and_memory_grow_linearly --nocapture --test-threads=1"]
fn check_time_and_memory_grow_linearly() {
    use std::time::{Duration, Instant};

    let mut results = Vec::new();
    for mib in [10, 25, 50] {
        let target = mib * 1024 * 1024;
        let (text, last) = benchmark_catalog(target);
        let size = text.len();
        let tree = read(text.as_bytes()).expect("the benchmark catalog reads");
        let mut best = Duration::MAX;
        let mut peak_bytes = 0;
        for _ in 0..3 {
            xtask::alloc::reset_peak();
            let live = xtask::alloc::live();
            let start = Instant::now();
            let error = check(&tree).expect_err("the last control has an unknown member");
            let elapsed = start.elapsed();
            assert_eq!(error.entries().len(), 1);
            assert_eq!(
                entry_at(&error, 0).location(),
                format!("$['catalog']['controls'][{last}]")
            );
            best = best.min(elapsed);
            peak_bytes = xtask::alloc::peak().saturating_sub(live);
        }
        println!(
            "{mib} MiB ({size} bytes): best time {:.6} s, peak {peak_bytes} bytes",
            best.as_secs_f64()
        );
        results.push((mib, size, best, peak_bytes));
    }

    let time_10 = results[0].2.as_secs_f64() / results[0].1 as f64;
    let time_50 = results[2].2.as_secs_f64() / results[2].1 as f64;
    assert!(
        time_50 < 2.0 * time_10,
        "time per byte grew: 10 MiB {time_10}, 50 MiB {time_50}"
    );
    assert!(results[0].3 > 0, "the 10 MiB check allocated bytes");
    let memory_10 = results[0].3 as f64 / results[0].1 as f64;
    let memory_50 = results[2].3 as f64 / results[2].1 as f64;
    assert!(
        memory_50 < 2.0 * memory_10,
        "peak bytes per byte grew: 10 MiB {memory_10}, 50 MiB {memory_50}"
    );
}

/// The root accepts `$schema` and rejects a member outside its document
/// branch.
#[test]
fn root_schema_member_is_accepted_and_unknown_root_member_fails() {
    let valid = parse(&format!(
        r##"{{"$schema":"https://example.com/oscal-schema","catalog":{{"uuid":"{UUID}","metadata":{}}}}}"##,
        metadata("")
    ));
    assert_eq!(
        check(&valid)
            .expect("the root schema member is accepted")
            .body_field(),
        "catalog"
    );

    let tree = parse(&format!(
        r##"{{"unknown":1,"catalog":{{"uuid":"{UUID}","metadata":{}}}}}"##,
        metadata("")
    ));
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$|the object holds the member \"unknown\", which the schema does not define"
    );
}

/// An array below its minItems bound fails at the array.
#[test]
fn array_minimum_is_checked() {
    assert!(
        check(&profile("")).is_ok(),
        "the profile with one import conforms"
    );

    let tree = profile_with_imports("[]", "");
    let (_error, entry) = one_entry(&tree);
    assert_eq!(
        entry,
        "$['profile']['imports']|the array has 0 items, and the schema requires at least 1"
    );
}

/// A non-union anyOf dispatches an object and an array, and gives one fault
/// for a scalar.
#[test]
fn non_union_any_of_dispatches_structures_and_values() {
    let schema = synthetic_schema(
        r#"{"anyOf":[{"type":"object","properties":{"x":{"type":"string"}},"required":["x"],"additionalProperties":false},{"type":"array","items":{"type":"integer"},"minItems":1}]}"#,
    );
    let departures = Departures::vendored();

    for text in [r#"{"doc":{"x":"ok"}}"#, r#"{"doc":[1,2]}"#] {
        let tree = parse(text);
        assert!(schema.check(&tree, departures).is_ok(), "{text} conforms");
    }

    let tree = parse(r#"{"doc":{}}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("the object branch lacks x");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the object has no member \"x\""
    );

    let tree = parse(r#"{"doc":[]}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("the array branch has no item");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the array has 0 items, and the schema requires at least 1"
    );

    let tree = parse(r#"{"doc":[1,"x"]}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("the array item is not an integer");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc'][1]");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the value is not of type integer"
    );

    let tree = parse(r#"{"doc":1}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("no alternative accepts a number");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the value matches no alternative: the value is not of type object or the value is not of type array"
    );
}

/// A pattern failure names the definition that holds the pattern.
#[test]
fn pattern_failure_names_its_definition() {
    let schema = synthetic_schema(r#"{"type":"string","pattern":"^a+$"}"#);
    let departures = Departures::vendored();

    let tree = parse(r#"{"doc":"aaa"}"#);
    assert!(schema.check(&tree, departures).is_ok());

    let tree = parse(r#"{"doc":"bbb"}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("the pattern rejects the value");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the value does not match the pattern of body"
    );
}

/// A type failure lists each declared type name.
#[test]
fn type_error_lists_declared_types() {
    let schema = synthetic_schema(r#"{"type":["string","null"]}"#);
    let departures = Departures::vendored();

    for text in [r#"{"doc":"x"}"#, r#"{"doc":null}"#] {
        let tree = parse(text);
        assert!(schema.check(&tree, departures).is_ok(), "{text} conforms");
    }

    let tree = parse(r#"{"doc":true}"#);
    let error = schema
        .check(&tree, departures)
        .expect_err("a boolean is neither a string nor null");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(entry_at(&error, 0).location(), "$['doc']");
    assert_eq!(
        entry_at(&error, 0).message(),
        "the value is not of type string or null"
    );
}

/// The fault of a declared version with another major number carries D-014,
/// and a revision version is not the declared version.
#[test]
fn version_fault_has_its_departure() {
    let text = format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"2.0.0"}}}}}}"#
    );
    let error = check(&parse(&text)).expect_err("the major number differs");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['oscal-version']"
    );
    assert_eq!(entry_at(&error, 0).departure(), Some("D-014"));

    let text = format!(
        r#"{{"catalog":{{"uuid":"{UUID}","metadata":{{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3","revisions":[{{"version":"1","oscal-version":"2.0.0"}}]}}}}}}"#
    );
    assert!(
        check(&parse(&text)).is_ok(),
        "the revision is not the declaration"
    );
}

/// A declared version that the schema rejects gives one fault and no
/// departure.
#[test]
fn version_fault_is_one_fault_of_its_value() {
    let tree = catalog_with_metadata(
        r#"{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"2.0 "}"#,
        "",
    );
    let error = check(&tree).expect_err("the schema rejects the trailing blank");
    assert_eq!(error.entries().len(), 1);
    assert_eq!(
        entry_at(&error, 0).location(),
        "$['catalog']['metadata']['oscal-version']"
    );
    assert_eq!(entry_at(&error, 0).departure(), None);
}

/// Returns the value of the member `name` of a JSON object.
fn manifest_member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(members) => members
            .iter()
            .find_map(|(member, value)| (member == name).then_some(value)),
        _ => None,
    }
}

/// Resolves one RFC 6901 pointer of `names.json` against `schema`.
fn resolve_site<'a>(schema: &'a Value, pointer: &str) -> &'a Value {
    let rest = pointer.strip_prefix('#').expect("a site starts with '#'");
    if rest.is_empty() {
        return schema;
    }
    let path = rest
        .strip_prefix('/')
        .expect("a non-root site starts with '#/'");
    let mut value = schema;
    for token in path.split('/') {
        let token = token.replace("~1", "/").replace("~0", "~");
        value = match value {
            Value::Object(members) => members
                .iter()
                .find_map(|(name, value)| (*name == token).then_some(value))
                .unwrap_or_else(|| panic!("the site {pointer} resolves")),
            Value::Array(items) => {
                let index = token.parse::<usize>().expect("an array index");
                &items[index]
            }
            _ => panic!("the site {pointer} resolves"),
        };
    }
    value
}

/// The kebab-case form of a canonical name of `names.json`.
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

/// Returns the type entries of the vendored `names.json`.
fn vendored_type_entries() -> Vec<(String, Vec<String>)> {
    let names = parse(std::str::from_utf8(NAMES_JSON).expect("names.json is UTF-8"));
    let Some(Value::Array(types)) = manifest_member(&names, "types") else {
        panic!("names.json has types");
    };
    types
        .iter()
        .filter_map(|entry| {
            let name = match manifest_member(entry, "name") {
                Some(Value::String(name)) => name.clone(),
                _ => return None,
            };
            let sites = match manifest_member(entry, "sites") {
                Some(Value::Array(sites)) => sites
                    .iter()
                    .map(|site| match site {
                        Value::String(site) => site.clone(),
                        _ => panic!("a site is a string"),
                    })
                    .collect(),
                _ => return None,
            };
            Some((name, sites))
        })
        .collect()
}

/// The schema objects at the sites of each type of `names.json` are equal.
#[test]
fn sites_of_one_type_are_equal() {
    let schema = parse(std::str::from_utf8(SCHEMA_JSON).expect("the schema is UTF-8"));
    let entries = vendored_type_entries();
    assert_eq!(entries.len(), 244);
    for (name, sites) in entries {
        let Some((first, rest)) = sites.split_first() else {
            panic!("the type {name:?} has a site");
        };
        let expected = resolve_site(&schema, first);
        for site in rest {
            assert_eq!(
                resolve_site(&schema, site),
                expected,
                "the sites of the type {name:?} are equal"
            );
        }
    }
}

/// The compiled element types are the sorted kebab-case names of
/// `names.json`, and each holds the node of its first site.
#[test]
fn vendored_element_types() {
    let mut expected = vendored_type_entries()
        .into_iter()
        .map(|(name, sites)| {
            let site = sites
                .into_iter()
                .next()
                .expect("each type of names.json has a site");
            (kebab_case(&name), site)
        })
        .collect::<Vec<_>>();
    expected.sort();
    let schema = vendored();
    let actual = schema
        .elements()
        .iter()
        .map(|element| {
            let pointer = schema.nodes[element.node().0 as usize].pointer.clone();
            (element.name().to_string(), pointer)
        })
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), 244);
    assert!(
        actual.windows(2).all(|pair| pair[0].0 < pair[1].0),
        "the element types are in ascending order"
    );
    assert_eq!(actual, expected);
}
