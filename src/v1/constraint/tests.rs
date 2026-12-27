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

//! The scenario tests, the corpus tests and the benchmark of the constraint
//! check.
//!
//! The synthetic tests build a manifest with [`Manifest::load`] from a small
//! JSON text. The archive tests read the pinned archive and fail when
//! `OSCAL_SPECS_ARCHIVE` is missing, never skip. The corpus tests compare the
//! failures with the `expected-constraints` of each case.

use super::load::{
    BOUND, FORMAT, NO_ID, NOT_JSON, PATTERN, QUERY, RELEASE, SHAPE, UNKNOWN_KIND,
    UNREPORTABLE_INDEX,
};
use super::{Input, Kind, Manifest, ManifestError, vendored};
use crate::v1::json::{Value, read};

/// A valid `matches` entry for a synthetic manifest.
const VALID_ENTRY: &str = r#"{"id":"m","kind":"matches","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$[0]"],"pattern":"x"}"#;

/// Reads a synthetic manifest.
fn manifest(text: &str) -> Manifest {
    Manifest::load(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"))
}

/// Builds a manifest from the JSON texts of its entries.
fn synthetic(entries: &[&str]) -> Manifest {
    let text = format!(
        r#"{{"format":1,"oscal-release":"1.2.3","entries":[{}]}}"#,
        entries.join(",")
    );
    manifest(&text)
}

/// Reads one JSON value for a synthetic test.
fn document(text: &str) -> Value {
    read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"))
}

/// Returns the `(id, location)` of each failure, in check order.
fn failures(manifest: &Manifest, input: &Input<'_>) -> Vec<(String, String)> {
    manifest
        .check(input)
        .into_iter()
        .map(|failure| {
            let id = manifest.entry(failure.entry).id().unwrap_or("<none>");
            (id.to_string(), failure.location.to_string())
        })
        .collect()
}

/// Returns the position of the entry with `id`.
fn position(manifest: &Manifest, id: &str) -> usize {
    manifest
        .entries()
        .iter()
        .position(|entry| entry.id() == Some(id))
        .unwrap_or_else(|| panic!("the manifest has no entry {id}"))
}

/// Returns the error of a manifest with the valid entry and `entry` at
/// position 1.
fn entry_error(entry: &str) -> ManifestError {
    let text =
        format!(r#"{{"format":1,"oscal-release":"1.2.3","entries":[{VALID_ENTRY},{entry}]}}"#);
    Manifest::load(text.as_bytes()).unwrap_err()
}

/// The vendored manifest holds the entries of the seven kinds, and a failure
/// keeps the entry by position.
#[test]
fn vendored_manifest_loads() {
    let manifest = vendored();
    let entries = manifest.entries();
    assert_eq!(entries.len(), 320);
    let count = |kind: Kind| entries.iter().filter(|entry| entry.kind() == kind).count();
    assert_eq!(count(Kind::AllowedValues), 194);
    assert_eq!(count(Kind::IsUnique), 47);
    assert_eq!(count(Kind::Matches), 24);
    assert_eq!(count(Kind::IndexHasKey), 23);
    assert_eq!(count(Kind::Index), 20);
    assert_eq!(count(Kind::HasCardinality), 7);
    assert_eq!(count(Kind::Expect), 5);
    assert_eq!(
        entries.iter().filter(|entry| !entry.reportable()).count(),
        86
    );

    let index = manifest.entry(291);
    let index_has_key = manifest.entry(292);
    assert_eq!(index.kind(), Kind::Index);
    assert_eq!(index_has_key.kind(), Kind::IndexHasKey);
    assert_eq!(index.id(), index_has_key.id());
    assert_eq!(index.departure(), None);
    assert_eq!(index_has_key.departure(), Some("D-007"));
}

/// Each constraint kind has its name in the vendored manifest.
#[test]
fn kind_names_match_the_manifest() {
    assert_eq!(Kind::AllowedValues.name(), "allowed-values");
    assert_eq!(Kind::Matches.name(), "matches");
    assert_eq!(Kind::HasCardinality.name(), "has-cardinality");
    assert_eq!(Kind::IsUnique.name(), "is-unique");
    assert_eq!(Kind::Index.name(), "index");
    assert_eq!(Kind::IndexHasKey.name(), "index-has-key");
    assert_eq!(Kind::Expect.name(), "expect");
}

/// A root problem gives the reason and no entry position.
#[test]
fn manifest_root_errors() {
    let error = Manifest::load(b"not json").unwrap_err();
    assert_eq!(error.entry, None);
    assert_eq!(error.reason, NOT_JSON);

    for text in [
        r#"{"oscal-release":"1.2.3","entries":[]}"#,
        r#"{"format":2,"oscal-release":"1.2.3","entries":[]}"#,
        r#"{"format":"1","oscal-release":"1.2.3","entries":[]}"#,
    ] {
        let error = Manifest::load(text.as_bytes()).unwrap_err();
        assert_eq!(error.entry, None);
        assert_eq!(error.reason, FORMAT, "{text}");
    }

    let error =
        Manifest::load(br#"{"format":1,"oscal-release":"1.2.4","entries":[]}"#).unwrap_err();
    assert_eq!(error.entry, None);
    assert_eq!(error.reason, RELEASE);

    let error = Manifest::load(br#"{"format":1,"oscal-release":"1.2.3"}"#).unwrap_err();
    assert_eq!(error.entry, None);
    assert_eq!(error.reason, SHAPE);
}

/// An entry problem gives the reason and the position of the entry.
#[test]
fn manifest_entry_errors_name_the_entry() {
    let unknown = entry_error(
        r#"{"id":"m","kind":"bogus","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$[0]"]}"#,
    );
    assert_eq!(unknown.entry, Some(1));
    assert_eq!(unknown.reason, UNKNOWN_KIND);

    let query = entry_error(
        r#"{"id":"m","kind":"matches","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$.a"],"pattern":"x"}"#,
    );
    assert_eq!(query.entry, Some(1));
    assert_eq!(query.reason, QUERY);
    assert_eq!(
        query.to_string(),
        "constraint manifest: entry 1: a query does not parse: $.a: unsupported RFC 9535 syntax: the dot notation at byte 1"
    );

    let pattern = entry_error(
        r#"{"id":"m","kind":"matches","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$[0]"],"pattern":"["}"#,
    );
    assert_eq!(pattern.entry, Some(1));
    assert_eq!(pattern.reason, PATTERN);

    let bound = entry_error(
        r#"{"id":"c","kind":"has-cardinality","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$[0]"],"min-occurs":-1}"#,
    );
    assert_eq!(bound.entry, Some(1));
    assert_eq!(bound.reason, BOUND);

    let no_id = entry_error(
        r#"{"id":null,"kind":"matches","reportable":true,"context":{"document":["$"],"elements":{}},"target":["$[0]"],"pattern":"x"}"#,
    );
    assert_eq!(no_id.entry, Some(1));
    assert_eq!(no_id.reason, NO_ID);

    let index = entry_error(
        r#"{"id":"i","kind":"index","reportable":false,"context":{"document":["$"],"elements":{}},"target":["$[0]"],"index-name":"i","key-fields":[{"target":["$[0]['id']"]}],"partial":false}"#,
    );
    assert_eq!(index.entry, Some(1));
    assert_eq!(index.reason, UNREPORTABLE_INDEX);

    let shape = entry_error(
        r#"{"id":"m","kind":"matches","reportable":true,"context":{"document":["$"],"elements":{}},"pattern":"x"}"#,
    );
    assert_eq!(shape.entry, Some(1));
    assert_eq!(shape.reason, SHAPE);
}

/// Returns a `(id, location)` pair for an expected failure list.
fn pair(id: &str, location: &str) -> (String, String) {
    (id.to_string(), location.to_string())
}

/// Builds a reportable `matches` entry.
fn matches_entry(id: &str, context: &str, target: &str, pattern: &str) -> String {
    format!(
        r#"{{"id":"{id}","kind":"matches","reportable":true,"context":{{"document":["{context}"],"elements":{{}}}},"target":["{target}"],"pattern":"{pattern}"}}"#
    )
}

/// Builds an `allowed-values` entry.
fn allowed_entry(
    id: &str,
    reportable: bool,
    context: &str,
    target: &str,
    values: &[&str],
    allow_other: bool,
) -> String {
    let values = values
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{"id":"{id}","kind":"allowed-values","reportable":{reportable},"context":{{"document":["{context}"],"elements":{{}}}},"target":["{target}"],"values":[{values}],"allow-other":{allow_other}}}"#
    )
}

/// Builds an `is-unique` entry with one key field.
fn unique_entry(
    id: &str,
    reportable: bool,
    context: &str,
    target: &str,
    key_target: &str,
) -> String {
    format!(
        r#"{{"id":"{id}","kind":"is-unique","reportable":{reportable},"context":{{"document":["{context}"],"elements":{{}}}},"target":["{target}"],"key-fields":[{{"target":["{key_target}"]}}]}}"#
    )
}

/// Builds an `index` entry with one key field.
fn index_entry(
    id: &str,
    context: &str,
    target: &str,
    name: &str,
    key_target: &str,
    partial: bool,
) -> String {
    format!(
        r#"{{"id":"{id}","kind":"index","reportable":true,"context":{{"document":["{context}"],"elements":{{}}}},"target":["{target}"],"index-name":"{name}","key-fields":[{{"target":["{key_target}"]}}],"partial":{partial}}}"#
    )
}

/// Builds a reportable `index-has-key` entry with one key field.
fn reference_entry(
    id: &str,
    context: &str,
    target: &str,
    name: &str,
    key_target: &str,
    prefix: Option<&str>,
) -> String {
    let prefix = prefix.map_or_else(String::new, |prefix| format!(r#","prefix":"{prefix}""#));
    format!(
        r#"{{"id":"{id}","kind":"index-has-key","reportable":true,"context":{{"document":["{context}"],"elements":{{}}}},"target":["{target}"],"index-name":"{name}","key-fields":[{{"target":["{key_target}"]{prefix}}}],"partial":false}}"#
    )
}

/// Two target queries that select one node give one failure.
#[test]
fn cns_006_01_two_target_queries_select_one_node() {
    let entry = r#"{"id":"m","kind":"matches","reportable":true,"context":{"document":["$['a'][*]"],"elements":{}},"target":["$[0]['v']","$[*]['v']"],"pattern":"x"}"#;
    let manifest = synthetic(&[entry]);
    let value = document(r#"{"a":[{"v":"y"}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("m", "$['a'][0]['v']")]
    );
}

/// The element context queries of `hash` select the one element.
#[test]
fn cns_007_02_element_context_queries_of_hash() {
    let manifest = vendored();
    let value = document(
        r#"{"algorithm":"SHA-256","value":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde"}"#,
    );
    let input = Input::Element {
        type_name: "hash",
        value: &value,
        items: false,
    };
    for id in [
        "oscal-check-hash-length-SHA2-3-224",
        "oscal-check-hash-length-SHA2-3-256",
        "oscal-check-hash-length-SHA2-3-384",
        "oscal-check-hash-length-SHA2-3-512",
    ] {
        let nodes = manifest.context_nodes(position(manifest, id), &input);
        assert_eq!(nodes.len(), 1, "{id}");
        assert_eq!(nodes[0].location.to_string(), "$[0]", "{id}");
    }
    assert_eq!(
        failures(manifest, &input),
        vec![pair("oscal-check-hash-length-SHA2-3-256", "$[0]['value']")]
    );
}

/// An open entry of the applicable set lists the value.
#[test]
fn cns_008_01_another_entry_of_the_set_lists_the_value() {
    let closed = allowed_entry(
        "closed",
        true,
        "$['parts'][*]",
        "$[0]['name']",
        &["assessment"],
        false,
    );
    let open = allowed_entry(
        "open",
        false,
        "$['parts'][*]",
        "$[0]['name']",
        &["objective"],
        true,
    );
    let manifest = synthetic(&[&closed, &open]);
    let objective = document(r#"{"parts":[{"name":"objective"}]}"#);
    assert!(failures(&manifest, &Input::Document(&objective)).is_empty());
    let other = document(r#"{"parts":[{"name":"other"}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&other)),
        vec![pair("closed", "$['parts'][0]['name']")]
    );
}

/// Two closed entries of one applicable set give two failures.
#[test]
fn cns_008_02_two_closed_entries_give_two_failures() {
    let first = allowed_entry("c1", true, "$['parts'][*]", "$[0]['name']", &["a"], false);
    let second = allowed_entry("c2", true, "$['parts'][*]", "$[0]['name']", &["b"], false);
    let open = allowed_entry("open", true, "$['parts'][*]", "$[0]['name']", &["c"], true);
    let manifest = synthetic(&[&first, &second, &open]);
    let value = document(r#"{"parts":[{"name":"d"}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![
            pair("c1", "$['parts'][0]['name']"),
            pair("c2", "$['parts'][0]['name']"),
        ]
    );
}

/// A context node with no target node fails a minimum cardinality.
#[test]
fn cns_011_01_context_node_without_target_node() {
    let entry = r#"{"id":"card","kind":"has-cardinality","reportable":true,"context":{"document":["$['a'][*]"],"elements":{}},"target":["$[0]['b']"],"min-occurs":1}"#;
    let manifest = synthetic(&[entry]);
    let value = document(r#"{"a":[{"b":1},{}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("card", "$['a'][1]")]
    );
}

/// A key field that selects nothing gives no key and no failure.
#[test]
fn cns_012_01_key_field_that_selects_nothing() {
    let entry = index_entry(
        "index",
        "$",
        "$[0]['parts'][*]",
        "parts",
        "$[0]['id']",
        false,
    );
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"parts":[{"id":"p"},{},{}]}"#);
    assert!(failures(&manifest, &Input::Document(&value)).is_empty());
}

/// A key field with a prefix removes the prefix and rejects another text.
#[test]
fn cns_012_02_key_field_with_a_prefix() {
    let index = index_entry(
        "index",
        "$['things'][*]",
        "$[0]",
        "things",
        "$[0]['uuid']",
        false,
    );
    let reference = reference_entry(
        "reference",
        "$['links'][*]",
        "$[0]",
        "things",
        "$[0]['href']",
        Some("#"),
    );
    let manifest = synthetic(&[&index, &reference]);
    let value = document(
        r##"{"things":[{"uuid":"a1b2"}],"links":[{"href":"#a1b2"},{"href":"a1b2"},{"href":"#zz"}]}"##,
    );
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("reference", "$['links'][2]")]
    );
}

/// Three nodes with one key give two failures.
#[test]
fn cns_013_01_three_nodes_with_the_same_key() {
    let entry = unique_entry("unique", true, "$['a']", "$[0][*]", "$[0]['k']");
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"a":[{"k":"x"},{"k":"x"},{"k":"x"}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("unique", "$['a'][1]"), pair("unique", "$['a'][2]"),]
    );
}

/// A reference to a missing party fails at the second party UUID.
#[test]
fn cns_015_01_reference_to_a_missing_party() {
    let manifest = vendored();
    let value = document(
        r#"{"catalog":{"metadata":{"parties":[{"uuid":"P1"}],"responsible-parties":[{"role-id":"r","party-uuids":["P1","P2"]}]}}}"#,
    );
    let entry = 222;
    assert_eq!(
        manifest.entry(entry).id(),
        Some("oscal-index-metadata-party-uuid")
    );
    let failures: Vec<_> = manifest
        .check(&Input::Document(&value))
        .into_iter()
        .filter(|failure| failure.entry == entry)
        .map(|failure| failure.location.to_string())
        .collect();
    assert_eq!(
        failures,
        vec!["$['catalog']['metadata']['responsible-parties'][0]['party-uuids'][1]"]
    );
}

/// A partial index gives no reference failure.
#[test]
fn cns_015_02_partial_index_gives_no_failure() {
    let reference = reference_entry("reference", "$['refs'][*]", "$[0]", "things", "$[0]", None);
    let partial = index_entry(
        "index",
        "$['things'][*]",
        "$[0]",
        "things",
        "$[0]['uuid']",
        true,
    );
    let manifest = synthetic(&[&partial, &reference]);
    let value = document(r#"{"things":[{"uuid":"a"}],"refs":["b"]}"#);
    assert!(failures(&manifest, &Input::Document(&value)).is_empty());

    let complete = index_entry(
        "index",
        "$['things'][*]",
        "$[0]",
        "things",
        "$[0]['uuid']",
        false,
    );
    let manifest = synthetic(&[&complete, &reference]);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("reference", "$['refs'][0]")]
    );
}

/// A `single-or-many` element gives the context nodes of each item.
#[test]
fn cns_023_01_list_of_items() {
    let entry = r#"{"id":"e","kind":"matches","reportable":true,"context":{"document":[],"elements":{"mapping-collection-mappings":["$[0]['props'][*]"]}},"target":["$[0]['name']"],"pattern":"x"}"#;
    let manifest = synthetic(&[entry]);
    let value = document(r#"[{"props":[{"name":"a"}]},{"props":[{"name":"b"}]}]"#);
    let items = Input::Element {
        type_name: "mapping-collection-mappings",
        value: &value,
        items: true,
    };
    let locations: Vec<String> = manifest
        .context_nodes(0, &items)
        .iter()
        .map(|node| node.location.to_string())
        .collect();
    assert_eq!(
        locations,
        vec!["$[0][0]['props'][0]", "$[0][1]['props'][0]"]
    );
    let element = Input::Element {
        type_name: "mapping-collection-mappings",
        value: &value,
        items: false,
    };
    assert!(manifest.context_nodes(0, &element).is_empty());
}

/// A value that differs only in case fails the character-for-character
/// comparison.
#[test]
fn cns_025_01_value_that_differs_only_in_case() {
    let entry = allowed_entry("case", true, "$['a'][*]", "$[0]['v']", &["TEST"], false);
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"a":[{"v":"test"}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("case", "$['a'][0]['v']")]
    );
}

/// The location order compares two names by code point.
#[test]
fn cns_026_02_two_names() {
    let entry = unique_entry("unique", true, "$['o']", "$[0][*]", "$[0]['k']");
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"o":{"a":{"k":"x"},"B":{"k":"x"}}}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("unique", "$['o']['a']")]
    );
}

/// The location order compares names outside the BMP by code point.
#[test]
fn cns_026_03_two_names_outside_the_bmp() {
    let entry = unique_entry("unique", true, "$['o']", "$[0][*]", "$[0]['k']");
    let manifest = synthetic(&[&entry]);
    let text = format!(
        r#"{{"o":{{"{}":{{"k":"x"}},"{}":{{"k":"x"}}}}}}"#,
        '\u{1F600}', '\u{FF5E}'
    );
    let value = document(&text);
    let expected = format!("$['o']['{}']", '\u{1F600}');
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("unique", &expected)]
    );
}

/// A location that is a prefix of another location comes first.
#[test]
fn cns_026_04_a_location_that_is_a_prefix() {
    let entry = unique_entry("unique", true, "$", "$[0]..[?@['k'] == 'x']", "$[0]['k']");
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"a":{"k":"x","b":{"k":"x"}}}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("unique", "$['a']['b']")]
    );
}

/// A non-reportable entry gives no failure.
#[test]
fn non_reportable_entries_give_no_failure() {
    let matches = r#"{"id":"matches","kind":"matches","reportable":false,"context":{"document":["$['m']"],"elements":{}},"target":["$[0]"],"pattern":"[0-9]"}"#;
    let unique = unique_entry("unique", false, "$['a']", "$[0][*]", "$[0]['k']");
    let allowed = allowed_entry("allowed", false, "$['v']", "$[0]", &["a"], false);
    let manifest = synthetic(&[matches, &unique, &allowed]);
    let value = document(r#"{"m":"x","a":[{"k":"x"},{"k":"x"}],"v":"b"}"#);
    assert!(failures(&manifest, &Input::Document(&value)).is_empty());
}

/// An `index-has-key` entry gives one failure for each missing key of a node.
#[test]
fn index_has_key_gives_one_failure_for_each_missing_key() {
    let index = index_entry(
        "index",
        "$['things'][*]",
        "$[0]",
        "things",
        "$[0]['uuid']",
        false,
    );
    let reference = reference_entry(
        "reference",
        "$['refs'][*]",
        "$[0]",
        "things",
        "$[0][*]",
        None,
    );
    let manifest = synthetic(&[&index, &reference]);
    let value = document(r#"{"refs":[["x","y","x"]]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![
            pair("reference", "$['refs'][0]"),
            pair("reference", "$['refs'][0]"),
        ]
    );
}

/// A `matches` entry fails for a target that is not a string.
#[test]
fn matches_fails_for_a_target_that_is_not_a_string() {
    let entry = matches_entry("matches", "$['a'][*]", "$[0]", "[0-9]+");
    let manifest = synthetic(&[&entry]);
    let value = document(r#"{"a":["12a",12,"12"]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("matches", "$['a'][0]"), pair("matches", "$['a'][1]"),]
    );
}

/// An `expect` entry fails when its test selects no node.
#[test]
fn cns_016_01_parameter_with_depends_on() {
    let manifest = vendored();
    let entry = position(manifest, "oscal-parameter-depends-on-deprecated");
    assert_eq!(entry, 140);
    let with_depends_on = document(r#"{"id":"p1","depends-on":"x"}"#);
    let input = Input::Element {
        type_name: "parameter",
        value: &with_depends_on,
        items: false,
    };
    let entry_failures: Vec<String> = manifest
        .check(&input)
        .into_iter()
        .filter(|failure| failure.entry == 140)
        .map(|failure| failure.location.to_string())
        .collect();
    assert_eq!(entry_failures, vec!["$[0]"]);

    let without = document(r#"{"id":"p1"}"#);
    let input = Input::Element {
        type_name: "parameter",
        value: &without,
        items: false,
    };
    assert!(
        manifest
            .check(&input)
            .into_iter()
            .all(|failure| failure.entry != 140)
    );

    let expect = r#"{"id":"expect","kind":"expect","reportable":true,"context":{"document":[],"elements":{"parameter":["$[0]"]}},"target":["$[0]"],"test":"$[?@['title']]"}"#;
    let manifest = synthetic(&[expect]);
    let titled = document(r#"{"title":"t"}"#);
    let input = Input::Element {
        type_name: "parameter",
        value: &titled,
        items: false,
    };
    assert!(failures(&manifest, &input).is_empty());
    let untitled = document("{}");
    let input = Input::Element {
        type_name: "parameter",
        value: &untitled,
        items: false,
    };
    assert_eq!(failures(&manifest, &input), vec![pair("expect", "$[0]")]);
}

/// `has-cardinality` applies each bound.
#[test]
fn has_cardinality_applies_each_bound() {
    let max = r#"{"id":"max","kind":"has-cardinality","reportable":true,"context":{"document":["$['a'][*]"],"elements":{}},"target":["$[0]['b'][*]"],"max-occurs":1}"#;
    let manifest = synthetic(&[max]);
    let two = document(r#"{"a":[{"b":[1,2]}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&two)),
        vec![pair("max", "$['a'][0]")]
    );
    let one = document(r#"{"a":[{"b":[1]}]}"#);
    assert!(failures(&manifest, &Input::Document(&one)).is_empty());

    let range = r#"{"id":"range","kind":"has-cardinality","reportable":true,"context":{"document":["$['a'][*]"],"elements":{}},"target":["$[0]['b'][*]"],"min-occurs":1,"max-occurs":2}"#;
    let manifest = synthetic(&[range]);
    assert!(failures(&manifest, &Input::Document(&one)).is_empty());
    assert!(failures(&manifest, &Input::Document(&two)).is_empty());
    let none = document(r#"{"a":[{"b":[]}]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&none)),
        vec![pair("range", "$['a'][0]")]
    );
}

/// Failures are in entry order and then in location order.
#[test]
fn failures_are_in_entry_and_location_order() {
    let first = matches_entry("m1", "$['a'][*]", "$[0]", "[0-9]");
    let second = matches_entry("m2", "$['a'][*]", "$[0]", "[0-9]");
    let manifest = synthetic(&[&first, &second]);
    let value = document(r#"{"a":["0","1","x","3","4","5","6","7","8","9","x"]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![
            pair("m1", "$['a'][2]"),
            pair("m1", "$['a'][10]"),
            pair("m2", "$['a'][2]"),
            pair("m2", "$['a'][10]"),
        ]
    );
}

/// Nested context nodes give each failure once.
#[test]
fn nested_context_nodes_give_each_failure_once() {
    let entry = matches_entry(
        "nested",
        "$..['controls'][*]",
        "$[0]..['parts'][*]['name']",
        "[0-9]",
    );
    let manifest = synthetic(&[&entry]);
    let mut object = String::from(r#""parts":["#);
    for index in 0..20000 {
        if index > 0 {
            object.push(',');
        }
        object.push_str(r#"{"name":"x"}"#);
    }
    object.push(']');
    for depth in (0..55).rev() {
        object = format!(r#""controls":[{{"id":"c{depth}",{object}}}]"#);
    }
    let value = document(&format!("{{{object}}}"));
    let failures = manifest.check(&Input::Document(&value));
    assert_eq!(failures.len(), 20000);
    let unique: std::collections::HashSet<String> = failures
        .iter()
        .map(|failure| failure.location.to_string())
        .collect();
    assert_eq!(unique.len(), 20000);
}

/// One actual failure of a corpus case: the entry position, the `id`, the
/// location and the departure.
type ActualFailure = (usize, String, String, Option<String>);
/// One expected failure of a corpus case: the `id`, the location and the
/// departure.
type ExpectedFailure = (String, String, Option<String>);

/// Reads the case `id` of the archive, checks its input with the vendored
/// manifest, and returns the actual and the expected failures.
fn run_case(id: &str) -> (Vec<ActualFailure>, Vec<ExpectedFailure>) {
    use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

    let archive = pinned_archive();
    let index = archive_value(&archive, "corpus/1.2.3/cases.json");
    let cases = match member(&index, "cases") {
        Some(Value::Array(cases)) => cases,
        _ => panic!("cases.json has no array cases"),
    };
    let case = cases
        .iter()
        .find(|case| matches!(member(case, "id"), Some(Value::String(text)) if text == id))
        .unwrap_or_else(|| panic!("cases.json has no case {id}"));
    let path = match member(case, "input") {
        Some(Value::String(path)) => path,
        _ => panic!("{id}: input is not a string"),
    };
    let archive_path = format!("corpus/1.2.3/{path}");
    let bytes = archive
        .file(&archive_path)
        .unwrap_or_else(|| panic!("the archive has no {archive_path}"));
    let value = read(bytes).unwrap_or_else(|error| panic!("{archive_path}: {error}"));
    let actual = check_value(vendored(), &Input::Document(&value));
    (actual, expected_failures(case))
}

/// Checks `input` and returns the actual failures.
fn check_value(manifest: &Manifest, input: &Input<'_>) -> Vec<ActualFailure> {
    manifest
        .check(input)
        .into_iter()
        .map(|failure| {
            let entry = manifest.entry(failure.entry);
            (
                failure.entry,
                entry.id().unwrap_or("<none>").to_string(),
                failure.location.to_string(),
                entry.departure().map(str::to_string),
            )
        })
        .collect()
}

/// Reads `expected-constraints` of a case.
fn expected_failures(case: &Value) -> Vec<ExpectedFailure> {
    use crate::v1::pattern::tests::member;

    let Some(Value::Array(items)) = member(case, "expected-constraints") else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let id = match member(item, "id") {
                Some(Value::String(id)) => id.clone(),
                _ => panic!("an expected constraint has no string id"),
            };
            let location = match member(item, "location") {
                Some(Value::String(location)) => location.clone(),
                _ => panic!("an expected constraint has no string location"),
            };
            let departure = match member(item, "departure") {
                None => None,
                Some(Value::String(departure)) => Some(departure.clone()),
                _ => panic!("an expected constraint has a non-string departure"),
            };
            (id, location, departure)
        })
        .collect()
}

/// Asserts that the case gives its listed failures.
fn assert_case(id: &str) {
    let (mut actual, mut expected) = run_case(id);
    let mut actual_values: Vec<(String, String, Option<String>)> = actual
        .drain(..)
        .map(|(_, id, location, departure)| (id, location, departure))
        .collect();
    actual_values.sort();
    expected.sort();
    assert_eq!(actual_values, expected, "case {id}");
}

/// CNS-010.01: the hash value of the case has the wrong length.
#[test]
fn cns_010_01_hash_value_with_the_wrong_length() {
    assert_case("parse/constraint/oscal-check-hash-length-SHA2-3-256");
}

/// CNS-014.01: two parties have the same identifier.
#[test]
fn cns_014_01_two_parties_with_the_same_identifier() {
    assert_case("parse/constraint/oscal-index-metadata-party-uuid-metadata");
}

/// CNS-014.03: two nodes are in different members of one catalog.
#[test]
fn cns_014_03_two_nodes_in_different_members() {
    assert_case("parse/index-parts-in-two-members");
}

/// CNS-014.04: a node is inside an earlier node.
#[test]
fn cns_014_04_node_inside_an_earlier_node() {
    assert_case("parse/index-nested-control-id");
}

/// CNS-017.03: a target node of two context nodes gives one failure.
///
/// spec: CNS-024.01
#[test]
fn cns_017_03_target_node_of_two_context_nodes() {
    assert_case("parse/nested-control-part-name");
}

/// CNS-017.01: a document with one failure does not meet the manifest.
#[test]
fn cns_017_01_document_with_one_failure() {
    let (actual, expected) = run_case("parse/allowed-value-case");
    assert_eq!(actual.len(), 1);
    assert_eq!(expected.len(), 1);
}

/// CNS-017.02: a valid document gives no failure.
#[test]
fn cns_017_02_document_with_no_failure() {
    let (actual, expected) = run_case("round-trip/catalog");
    assert!(actual.is_empty());
    assert!(expected.is_empty());
}

/// CNS-023.02: the second item of a list of items gives the failure.
#[test]
fn cns_023_02_failure_in_the_second_item() {
    use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

    let archive = pinned_archive();
    let index = archive_value(&archive, "corpus/1.2.3/cases.json");
    let cases = match member(&index, "cases") {
        Some(Value::Array(cases)) => cases,
        _ => panic!("cases.json has no array cases"),
    };
    let id = "element/mapping-collection-mappings-list";
    let case = cases
        .iter()
        .find(|case| matches!(member(case, "id"), Some(Value::String(text)) if text == id))
        .unwrap_or_else(|| panic!("cases.json has no case {id}"));
    let path = match member(case, "input") {
        Some(Value::String(path)) => path,
        _ => panic!("{id}: input is not a string"),
    };
    let archive_path = format!("corpus/1.2.3/{path}");
    let bytes = archive
        .file(&archive_path)
        .unwrap_or_else(|| panic!("the archive has no {archive_path}"));
    let value = read(bytes).unwrap_or_else(|error| panic!("{archive_path}: {error}"));
    let input = Input::Element {
        type_name: "mapping-collection-mappings",
        value: &value,
        items: true,
    };
    let actual: Vec<(String, String, Option<String>)> = check_value(vendored(), &input)
        .into_iter()
        .map(|(_, id, location, departure)| (id, location, departure))
        .collect();
    assert_eq!(
        actual,
        vec![(
            "oscal-metadata-prop-name-values".to_string(),
            "$[0][1]['props'][0]['name']".to_string(),
            None
        )]
    );
}

/// CNS-026.01: the index 2 comes before the index 10.
#[test]
fn cns_026_01_two_index_segments() {
    assert_case("parse/index-control-ids-2-and-10");
}

/// Two entries with one `id` keep their positions and departures.
#[test]
fn shared_id_entries_keep_their_position() {
    let index_case = "parse/constraint/oscal-index-system-implementation-component-uuid-service-system-implementation-index";
    let (actual, _) = run_case(index_case);
    let shared: Vec<&ActualFailure> = actual
        .iter()
        .filter(|failure| failure.1 == "oscal-index-system-implementation-component-uuid-service")
        .collect();
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].0, 291);
    assert_eq!(shared[0].3, None);
    let other = actual
        .iter()
        .find(|failure| failure.1 == "oscal-system-implementation-component-uuid-index")
        .expect("the case has the failure of the other entry");
    assert_eq!(other.0, 287);
    assert_case(index_case);

    let reference_case = "parse/constraint/oscal-index-system-implementation-component-uuid-service-system-implementation-index-has-key";
    let (actual, _) = run_case(reference_case);
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].0, 292);
    assert_eq!(actual[0].3.as_deref(), Some("D-007"));
    assert_case(reference_case);
}

/// Reads the cases of the archive and calls `f` for each case.
fn for_each_case(mut f: impl FnMut(&xtask::Archive, &Value)) {
    use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

    let archive = pinned_archive();
    let index = archive_value(&archive, "corpus/1.2.3/cases.json");
    let cases = match member(&index, "cases") {
        Some(Value::Array(cases)) => cases,
        _ => panic!("cases.json has no array cases"),
    };
    for case in cases {
        f(&archive, case);
    }
}

/// Returns the string member `name` of a case.
fn case_string<'a>(case: &'a Value, name: &str) -> &'a str {
    use crate::v1::pattern::tests::member;

    match member(case, name) {
        Some(Value::String(text)) => text,
        _ => panic!("a case has no string {name}"),
    }
}

/// Reads the input of a case.
fn case_input(archive: &xtask::Archive, case: &Value) -> Value {
    let id = case_string(case, "id");
    let path = case_string(case, "input");
    let archive_path = format!("corpus/1.2.3/{path}");
    let bytes = archive
        .file(&archive_path)
        .unwrap_or_else(|| panic!("{id}: the archive has no {archive_path}"));
    read(bytes).unwrap_or_else(|error| panic!("{id}: {archive_path}: {error}"))
}

/// Each parse case with `expected-constraints` gives its listed failures.
#[test]
fn corpus_constraint_cases_give_their_failures() {
    use crate::v1::pattern::tests::member;

    let manifest = vendored();
    let mut count = 0;
    let mut problems = Vec::new();
    for_each_case(|archive, case| {
        if case_string(case, "operation") != "parse" {
            return;
        }
        if member(case, "expected-constraints").is_none() {
            return;
        }
        count += 1;
        let id = case_string(case, "id");
        let value = case_input(archive, case);
        let mut actual: Vec<(String, String, Option<String>)> =
            check_value(manifest, &Input::Document(&value))
                .into_iter()
                .map(|(_, id, location, departure)| (id, location, departure))
                .collect();
        let mut expected = expected_failures(case);
        actual.sort();
        expected.sort();
        if actual != expected {
            problems.push(format!(
                "{id}:\n  actual:   {actual:?}\n  expected: {expected:?}"
            ));
        }
    });
    assert_eq!(
        count, 240,
        "the number of parse cases with expected-constraints"
    );
    assert!(
        problems.is_empty(),
        "{} cases differ:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// Each distinct input of the round-trip cases gives no failure.
#[test]
fn corpus_valid_documents_give_no_failure() {
    use std::collections::BTreeSet;

    let manifest = vendored();
    let mut paths = BTreeSet::new();
    for_each_case(|_, case| {
        if case_string(case, "operation") == "round-trip" {
            paths.insert(case_string(case, "input").to_string());
        }
    });
    assert_eq!(paths.len(), 31, "the number of distinct round-trip inputs");
    let archive = crate::v1::pattern::tests::pinned_archive();
    for path in paths {
        let archive_path = format!("corpus/1.2.3/{path}");
        let bytes = archive
            .file(&archive_path)
            .unwrap_or_else(|| panic!("the archive has no {archive_path}"));
        let value = read(bytes).unwrap_or_else(|error| panic!("{archive_path}: {error}"));
        let failures = manifest.check(&Input::Document(&value));
        assert!(
            failures.is_empty(),
            "{path}: {} failures, the first is {:?}",
            failures.len(),
            failures.first()
        );
    }
}

/// Builds a document of 40 nested controls with a `parts` array in the
/// innermost control, with at least `target` bytes.
fn nested_controls(target: usize) -> Vec<u8> {
    let mut parts = String::with_capacity(target + 1024);
    let mut count = 0usize;
    while parts.len() < target {
        if count > 0 {
            parts.push(',');
        }
        parts.push_str(r#"{"name":"x"}"#);
        count += 1;
    }
    let mut object = format!(r#""parts":[{parts}]"#);
    for depth in (0..40).rev() {
        object = format!(r#""controls":[{{"id":"c{depth}",{object}}}]"#);
    }
    format!("{{{object}}}").into_bytes()
}

/// Measures the constraint check on generated inputs of 10, 25 and 50 MiB.
///
/// The first series is the generated input of the JSON reader benchmark. The
/// second series is a document of 40 nested controls with the parts in the
/// innermost control, which exercises the merge of the target nodes of nested
/// context nodes. The test fails when the time for each byte at 50 MiB is 2.0
/// times the time at 10 MiB or more.
#[test]
#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored check_time_grows_linearly --nocapture"]
fn check_time_grows_linearly() {
    use std::time::{Duration, Instant};

    use crate::v1::json::tests::{DOCUMENTS, build_documents};
    use crate::v1::pattern::tests::pinned_archive;

    let archive = pinned_archive();
    let documents: Vec<&[u8]> = DOCUMENTS
        .iter()
        .map(|path| {
            archive
                .file(path)
                .unwrap_or_else(|| panic!("the archive has no {path}"))
        })
        .collect();
    let manifest = vendored();

    let mut rates = Vec::new();
    for mib in [10usize, 25, 50] {
        let input = build_documents(&documents, mib * 1024 * 1024);
        let value = read(&input).expect("the benchmark input reads");

        let mut best: Option<Duration> = None;
        let mut count = 0;
        for _ in 0..3 {
            let start = Instant::now();
            let failures = manifest.check(&Input::Document(&value));
            let elapsed = start.elapsed();
            count = failures.len();
            std::hint::black_box(failures);
            best = Some(best.map_or(elapsed, |shortest| shortest.min(elapsed)));
        }
        let elapsed = best.expect("three runs");
        println!(
            "{mib} MiB, {} bytes, {elapsed:?}, {:.1} MiB/s, {count} failures",
            input.len(),
            mib as f64 / elapsed.as_secs_f64()
        );
        rates.push(elapsed.as_secs_f64() / input.len() as f64);
    }
    let ratio = rates[2] / rates[0];
    assert!(
        rates[2] < rates[0] * 2.0,
        "the time for each byte at 50 MiB is {ratio:.2} times the time at 10 MiB"
    );

    let entry = matches_entry(
        "nested",
        "$..['controls'][*]",
        "$[0]..['parts'][*]['name']",
        "[0-9]",
    );
    let nested_manifest = synthetic(&[&entry]);
    let mut nested_rates = Vec::new();
    for mib in [10usize, 50] {
        let input = nested_controls(mib * 1024 * 1024);
        let value = read(&input).expect("the nested benchmark input reads");

        let mut best: Option<Duration> = None;
        let mut count = 0;
        for _ in 0..3 {
            let start = Instant::now();
            let failures = nested_manifest.check(&Input::Document(&value));
            let elapsed = start.elapsed();
            count = failures.len();
            std::hint::black_box(failures);
            best = Some(best.map_or(elapsed, |shortest| shortest.min(elapsed)));
        }
        let elapsed = best.expect("three runs");
        println!(
            "nested {mib} MiB, {} bytes, {elapsed:?}, {:.1} MiB/s, {count} failures",
            input.len(),
            mib as f64 / elapsed.as_secs_f64()
        );
        nested_rates.push(elapsed.as_secs_f64() / input.len() as f64);
    }
    let nested_ratio = nested_rates[1] / nested_rates[0];
    assert!(
        nested_rates[1] < nested_rates[0] * 2.0,
        "the time for each byte of the nested input at 50 MiB is {nested_ratio:.2} times the time at 10 MiB"
    );
}

/// CNS-015: an index-has-key entry with no index entry has an empty index.
#[test]
fn index_has_key_with_no_index_entry_gives_a_failure_for_each_missing_key() {
    let reference = reference_entry(
        "reference",
        "$['refs'][*]",
        "$[0]",
        "absent",
        "$[0][*]",
        None,
    );
    let manifest = synthetic(&[&reference]);
    let value = document(r#"{"refs":[["x","y","x"]]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![
            pair("reference", "$['refs'][0]"),
            pair("reference", "$['refs'][0]"),
        ]
    );
}

/// Decision 3: a non-reportable index-has-key entry gives no failure.
#[test]
fn non_reportable_index_has_key_gives_no_failure() {
    let reference = r#"{"id":"reference","kind":"index-has-key","reportable":false,"context":{"document":["$['refs'][*]"],"elements":{}},"target":["$[0]"],"index-name":"absent","key-fields":[{"target":["$[0]"]}],"partial":false}"#;
    let manifest = synthetic(&[reference]);
    let value = document(r#"{"refs":["x"]}"#);
    assert!(failures(&manifest, &Input::Document(&value)).is_empty());
}

/// CNS-014: two index entries with one name build one index.
#[test]
fn index_entries_with_one_name_build_one_index() {
    let first = index_entry(
        "first",
        "$['a'][*]",
        "$[0]",
        "shared",
        "$[0]['uuid']",
        false,
    );
    let second = index_entry(
        "second",
        "$['b'][*]",
        "$[0]",
        "shared",
        "$[0]['uuid']",
        false,
    );
    let reference = reference_entry("reference", "$['refs'][*]", "$[0]", "shared", "$[0]", None);
    let manifest = synthetic(&[&first, &second, &reference]);
    let value = document(r#"{"a":[{"uuid":"x"}],"b":[{"uuid":"x"}],"refs":["x","y"]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![
            pair("second", "$['b'][0]"),
            pair("reference", "$['refs'][1]"),
        ]
    );
}

/// CNS-014: the earliest index entry owns a node that two entries select.
#[test]
fn the_earliest_index_entry_owns_a_node_that_two_entries_select() {
    let first = index_entry("first", "$['a'][*]", "$[0]", "shared", "$[0]['k1']", false);
    let second = index_entry("second", "$", "$[0]['a'][*]", "shared", "$[0]['k2']", false);
    let reference = reference_entry("reference", "$['refs'][*]", "$[0]", "shared", "$[0]", None);
    let manifest = synthetic(&[&first, &second, &reference]);
    let value = document(r#"{"a":[{"k1":"x","k2":"y"}],"refs":["y"]}"#);
    assert_eq!(
        failures(&manifest, &Input::Document(&value)),
        vec![pair("reference", "$['refs'][0]")]
    );
}

/// CNS-023: a single-or-many element with one item uses the element path.
#[test]
fn single_or_many_element_with_one_item_uses_the_element() {
    let entry = r#"{"id":"e","kind":"matches","reportable":true,"context":{"document":[],"elements":{"mapping-collection-mappings":["$[0]['props'][*]"]}},"target":["$[0]['name']"],"pattern":"x"}"#;
    let manifest = synthetic(&[entry]);
    let value = document(r#"{"props":[{"name":"a"}]}"#);
    let input = Input::Element {
        type_name: "mapping-collection-mappings",
        value: &value,
        items: true,
    };
    let locations: Vec<String> = manifest
        .context_nodes(0, &input)
        .iter()
        .map(|node| node.location.to_string())
        .collect();
    assert_eq!(locations, vec!["$[0]['props'][0]"]);
    assert_eq!(
        failures(&manifest, &input),
        vec![pair("e", "$[0]['props'][0]['name']")]
    );
}
