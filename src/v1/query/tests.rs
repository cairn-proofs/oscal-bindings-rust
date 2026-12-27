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

//! The behavior tests of the query engine.
//!
//! Each test reads its document with `v1::json::read`. The archive tests and
//! the ignored benchmark use the pinned archive and the generated inputs of
//! `v1::json::tests`. A missing archive is a failure, never a skip.

use super::{Node, Query, select_union, select_union_in};
use crate::v1::json::{Value, read};

/// Reads one JSON document.
fn document(text: &str) -> Value {
    read(text.as_bytes()).unwrap_or_else(|error| panic!("the document reads: {error}"))
}

/// Parses `query` and selects its nodes in `root`.
fn selected<'a>(query: &str, root: &'a Value) -> Vec<Node<'a>> {
    let query = Query::parse(query).unwrap_or_else(|error| panic!("{query}: {error}"));
    query.select(root)
}

/// Returns the Normalized Path of each node.
fn paths(nodes: &[Node<'_>]) -> Vec<String> {
    nodes.iter().map(|node| node.location.to_string()).collect()
}

/// Asserts the Normalized Paths that `query` selects in `root`.
fn assert_paths(query: &str, root: &Value, expected: &[&str]) {
    let nodes = selected(query, root);
    assert_eq!(paths(&nodes), expected, "query {query}");
}

/// Asserts that `query` selects one node with `path` and `value`.
fn assert_path_and_value(query: &str, root: &Value, path: &str, value: &Value) {
    let nodes = selected(query, root);
    assert_eq!(nodes.len(), 1, "query {query}");
    assert_eq!(nodes[0].location.to_string(), path, "query {query}");
    assert_eq!(nodes[0].value, value, "query {query}");
}

/// The name selector selects one member, and an unknown name selects nothing.
#[test]
fn name_selector_cases_of_rfc_9535() {
    let value = document(r#"{"o": {"j j": {"k.k": 3}}, "'": {"@": 2}}"#);
    assert_paths(r"$['o']['j j']", &value, &["$['o']['j j']"]);
    assert_path_and_value(
        r"$['o']['j j']['k.k']",
        &value,
        "$['o']['j j']['k.k']",
        &Value::Number("3".to_string()),
    );
    assert_path_and_value(
        r#"$["o"]["j j"]["k.k"]"#,
        &value,
        "$['o']['j j']['k.k']",
        &Value::Number("3".to_string()),
    );
    assert_path_and_value(
        r#"$["'"]["@"]"#,
        &value,
        r"$['\'']['@']",
        &Value::Number("2".to_string()),
    );
    assert_paths("$['x']", &value, &[]);
}

/// The wildcard selects each child in document order, with duplicates.
#[test]
fn wildcard_selector_cases_of_rfc_9535() {
    let value = document(r#"{"o": {"j": 1, "k": 2}, "a": [5, 3]}"#);
    assert_paths("$[*]", &value, &["$['o']", "$['a']"]);
    assert_paths("$['o'][*]", &value, &["$['o']['j']", "$['o']['k']"]);
    assert_paths(
        "$['o'][*, *]",
        &value,
        &["$['o']['j']", "$['o']['k']", "$['o']['j']", "$['o']['k']"],
    );
    assert_paths("$['a'][*]", &value, &["$['a'][0]", "$['a'][1]"]);
    assert_paths("$['a'][0][*]", &value, &[]);
}

/// The index selector counts from zero or from the end of an array.
#[test]
fn index_selector_cases_of_rfc_9535() {
    let value = document(r#"["a", "b"]"#);
    assert_path_and_value("$[1]", &value, "$[1]", &Value::String("b".to_string()));
    assert_path_and_value("$[-2]", &value, "$[0]", &Value::String("a".to_string()));
    assert_paths("$[2]", &value, &[]);
    assert_paths("$[-3]", &value, &[]);
    assert_paths("$['a']", &value, &[]);

    let object = document(r#"{"0": 1}"#);
    assert_paths("$[0]", &object, &[]);
}

/// The descendant segment visits the parent before its children.
#[test]
fn descendant_segment_cases_of_rfc_9535() {
    let value = document(r#"{"o": {"j": 1, "k": 2}, "a": [5, 3, [{"j": 4}, {"k": 6}]]}"#);
    assert_paths("$..['j']", &value, &["$['o']['j']", "$['a'][2][0]['j']"]);
    assert_paths("$..[0]", &value, &["$['a'][0]", "$['a'][2][0]"]);
    assert_paths(
        "$..[*]",
        &value,
        &[
            "$['o']",
            "$['a']",
            "$['o']['j']",
            "$['o']['k']",
            "$['a'][0]",
            "$['a'][1]",
            "$['a'][2]",
            "$['a'][2][0]",
            "$['a'][2][1]",
            "$['a'][2][0]['j']",
            "$['a'][2][1]['k']",
        ],
    );
    assert_paths("$..['o']", &value, &["$['o']"]);
    assert_paths(
        "$['o']..[*, *]",
        &value,
        &["$['o']['j']", "$['o']['k']", "$['o']['j']", "$['o']['k']"],
    );
    assert_paths(
        "$['a']..[0, 1]",
        &value,
        &["$['a'][0]", "$['a'][1]", "$['a'][2][0]", "$['a'][2][1]"],
    );
}

/// The filter selector tests each child, with `@` as that child.
#[test]
fn filter_selector_cases_of_rfc_9535() {
    let value = document(
        r#"{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1, "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}"#,
    );
    assert_paths("$['a'][?@['b'] == 'kilo']", &value, &["$['a'][9]"]);
    assert_paths("$['a'][?(@['b'] == 'kilo')]", &value, &["$['a'][9]"]);
    assert_paths(
        "$['a'][?@['b']]",
        &value,
        &["$['a'][6]", "$['a'][7]", "$['a'][8]", "$['a'][9]"],
    );
    assert_paths("$[?@[*]]", &value, &["$['a']", "$['o']"]);
    assert_paths("$[?@[?@['b']]]", &value, &["$['a']"]);
    assert_paths("$['o'][?@['u'] || @['x']]", &value, &["$['o']['t']"]);
    assert_paths(
        "$['o'][?@['u'], ?@['u']]",
        &value,
        &["$['o']['t']", "$['o']['t']"],
    );
    assert_paths("$[?@ == 'f']", &value, &["$['e']"]);
}

/// `||`, `&&`, `!`, parentheses and missing nodes follow the filter rules.
#[test]
fn filter_operators() {
    let value = document(
        r#"{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1, "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}"#,
    );
    assert_paths(
        "$['a'][?@['b'] == 'j' || @['b'] == 'k']",
        &value,
        &["$['a'][6]", "$['a'][7]"],
    );
    assert_paths("$['a'][?@['b'] == 'j' && @['b'] == 'k']", &value, &[]);
    assert_paths(
        "$['a'][?@['b'] == 'kilo' || @['b'] == 'j' && @['b'] == 'k']",
        &value,
        &["$['a'][9]"],
    );
    assert_paths(
        "$['a'][?(@['b'] == 'kilo' || @['b'] == 'j') && @['b'] == 'j']",
        &value,
        &["$['a'][6]"],
    );
    assert_paths(
        "$['a'][?!@['b']]",
        &value,
        &[
            "$['a'][0]",
            "$['a'][1]",
            "$['a'][2]",
            "$['a'][3]",
            "$['a'][4]",
            "$['a'][5]",
        ],
    );
    assert_paths(
        "$['a'][?!(@['b'] == 'j')]",
        &value,
        &[
            "$['a'][0]",
            "$['a'][1]",
            "$['a'][2]",
            "$['a'][3]",
            "$['a'][4]",
            "$['a'][5]",
            "$['a'][7]",
            "$['a'][8]",
            "$['a'][9]",
        ],
    );
    assert_paths("$['a'][?@['x'] == 'kilo']", &value, &[]);

    let all = selected("$['a'][?'x' == 'x']", &value);
    assert_eq!(all.len(), 10);
    assert_paths("$['a'][?'x' == 'y']", &value, &[]);
}

/// `match()` matches the full string with the I-Regexp dialect.
#[test]
fn match_function() {
    let value = document(
        r#"{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1, "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}"#,
    );
    assert_paths(
        r"$['a'][?match(@['b'], '[jk]')]",
        &value,
        &["$['a'][6]", "$['a'][7]"],
    );
    assert_paths(
        r"$['a'][?match(@['b'], 'k.*')]",
        &value,
        &["$['a'][7]", "$['a'][9]"],
    );
    assert_paths(
        r"$['a'][?!match(@['b'], '[jk]')]",
        &value,
        &[
            "$['a'][0]",
            "$['a'][1]",
            "$['a'][2]",
            "$['a'][3]",
            "$['a'][4]",
            "$['a'][5]",
            "$['a'][8]",
            "$['a'][9]",
        ],
    );

    let hrefs = document(r##"[{"href": "#a\nb"}, {"href": "a#"}, {"href": 1}]"##);
    assert_paths(r"$[?match(@['href'], '#(.|\n|\r)*')]", &hrefs, &["$[0]"]);
}

/// The evaluator looks up the decoded member name, not the source text.
#[test]
fn string_literal_escapes_select_the_member() {
    let value = Value::Object(vec![
        ("'".to_string(), Value::Number("0".to_string())),
        ("\"".to_string(), Value::Number("1".to_string())),
        ("\\".to_string(), Value::Number("2".to_string())),
        ("/".to_string(), Value::Number("3".to_string())),
        ("A".to_string(), Value::Number("4".to_string())),
        ("a".to_string(), Value::Number("5".to_string())),
        ("\u{1F600}".to_string(), Value::Number("6".to_string())),
        (
            "\u{0008}\u{000C}\n\r\t/\\'".to_string(),
            Value::Number("7".to_string()),
        ),
    ]);

    assert_paths(r"$['\b\f\n\r\t\/\\\'']", &value, &[r"$['\b\f\n\r\t/\\\'']"]);
    assert_paths(r#"$["\""]"#, &value, &[r#"$['"']"#]);
    assert_paths(r#"$['"']"#, &value, &[r#"$['"']"#]);
    assert_paths(r#"$["'"]"#, &value, &[r"$['\'']"]);
    assert_paths(r"$['\u0041']", &value, &["$['A']"]);
    assert_paths(r"$['\u0061']", &value, &["$['a']"]);
    assert_paths(r"$['\uD83D\uDE00']", &value, &["$['\u{1F600}']"]);
    assert_paths(r"$['\ud83d\ude00']", &value, &["$['\u{1F600}']"]);
}

/// Each selected location is the RFC 9535 Normalized Path of its node.
#[test]
fn locations_are_normalized_paths() {
    let value = document(r#"{"a": [{"b": 1}], "it's": {"b": 2}, "c": [7, 8, 9]}"#);
    assert_paths("$..['b']", &value, &["$['a'][0]['b']", "$['it\\'s']['b']"]);
    assert_paths("$['c'][-1]", &value, &["$['c'][2]"]);
}

/// A union gives each node once, even when one query selects it twice.
#[test]
fn union_gives_each_node_once() {
    let value = document(r#"{"a": [1, 2]}"#);
    let first = Query::parse("$['a'][0]").expect("query parses");
    let wildcard = Query::parse("$['a'][*]").expect("query parses");
    let nodes = select_union(&[first, wildcard], &value);
    assert_eq!(paths(&nodes), &["$['a'][0]", "$['a'][1]"]);

    let duplicate = Query::parse("$['a'][0, 0]").expect("query parses");
    assert_eq!(duplicate.select(&value).len(), 2);
    let nodes = select_union(&[duplicate], &value);
    assert_eq!(paths(&nodes), &["$['a'][0]"]);
}

/// A union is in location order, which compares an index as a number.
#[test]
fn union_is_in_location_order() {
    let value = document(r#"{"a": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "B": 0}"#);
    let queries = [
        Query::parse("$['a'][10]").expect("query parses"),
        Query::parse("$['a'][2]").expect("query parses"),
        Query::parse("$['a']").expect("query parses"),
        Query::parse("$['B']").expect("query parses"),
    ];
    let nodes = select_union(&queries, &value);
    assert_eq!(
        paths(&nodes),
        &["$['B']", "$['a']", "$['a'][2]", "$['a'][10]"]
    );
}

/// Returns the entries of the constraint manifest.
fn manifest_entries(manifest: &Value) -> &[Value] {
    use crate::v1::pattern::tests::member;

    match member(manifest, "entries") {
        Some(Value::Array(entries)) => entries,
        _ => panic!("the manifest has no array entries"),
    }
}

/// Collects the query texts of one manifest entry.
fn collect_queries(entry: &Value, queries: &mut Vec<String>) {
    use crate::v1::pattern::tests::member;

    fn push_strings(value: Option<&Value>, queries: &mut Vec<String>) {
        if let Some(Value::Array(items)) = value {
            for item in items {
                if let Value::String(text) = item {
                    queries.push(text.clone());
                }
            }
        }
    }

    if let Some(context) = member(entry, "context") {
        push_strings(member(context, "document"), queries);
        if let Some(Value::Object(elements)) = member(context, "elements") {
            for (_, value) in elements {
                push_strings(Some(value), queries);
            }
        }
    }
    push_strings(member(entry, "target"), queries);
    if let Some(Value::Array(fields)) = member(entry, "key-fields") {
        for field in fields {
            push_strings(member(field, "target"), queries);
        }
    }
    if let Some(remote) = member(entry, "remote") {
        push_strings(member(remote, "link"), queries);
        push_strings(member(remote, "target"), queries);
    }
    if let Some(Value::String(test)) = member(entry, "test") {
        queries.push(test.clone());
    }
}

/// Each distinct query of the pinned manifest parses.
#[test]
fn manifest_queries_parse() {
    use crate::v1::pattern::tests::{archive_value, pinned_archive};

    let archive = pinned_archive();
    let manifest = archive_value(&archive, "manifest/1.2.3/constraints.json");
    let entries = manifest_entries(&manifest);
    assert_eq!(entries.len(), 320, "the manifest holds 320 entries");

    let mut queries = Vec::new();
    for entry in entries {
        collect_queries(entry, &mut queries);
    }
    assert_eq!(queries.len(), 5709, "the manifest holds 5709 query texts");
    let distinct: std::collections::BTreeSet<&str> = queries.iter().map(String::as_str).collect();
    assert_eq!(
        distinct.len(),
        555,
        "the manifest holds 555 distinct queries"
    );

    let mut strings_with_dollar = 0;
    manifest.visit(&mut |_, value| {
        if let Value::String(text) = value {
            if text.starts_with('$') {
                strings_with_dollar += 1;
            }
        }
    });
    assert_eq!(
        strings_with_dollar, 5709,
        "each query starts with $, and no other string does"
    );

    for query in distinct {
        Query::parse(query).unwrap_or_else(|error| panic!("{query}: {error}"));
    }
}

/// The document context queries of each entry select a node of each corpus document.
#[test]
fn manifest_queries_select_in_the_corpus_documents() {
    use crate::v1::json::tests::DOCUMENTS;
    use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

    let archive = pinned_archive();
    let manifest = archive_value(&archive, "manifest/1.2.3/constraints.json");
    let mut queries = Vec::new();
    for entry in manifest_entries(&manifest) {
        if let Some(context) = member(entry, "context") {
            if let Some(Value::Array(items)) = member(context, "document") {
                for item in items {
                    if let Value::String(text) = item {
                        queries.push(
                            Query::parse(text).unwrap_or_else(|error| panic!("{text}: {error}")),
                        );
                    }
                }
            }
        }
    }

    for path in DOCUMENTS {
        let bytes = archive
            .file(path)
            .unwrap_or_else(|| panic!("the archive has no {path}"));
        let value = read(bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        let selected = select_union(&queries, &value);
        assert!(
            !selected.is_empty(),
            "{path}: the document context queries select nothing"
        );
    }
}

/// Measures the query engine on generated inputs of 10, 25 and 50 MiB.
///
/// The test parses the document context queries of each manifest entry once.
/// For each input it runs `select_union` for each entry three times and keeps
/// the shortest total time. It fails when the time for each byte at 50 MiB is
/// 2.0 times the time at 10 MiB or more.
#[test]
#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored select_time_grows_linearly --nocapture"]
fn select_time_grows_linearly() {
    use std::time::{Duration, Instant};

    use crate::v1::json::tests::{DOCUMENTS, build_documents};
    use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

    let archive = pinned_archive();
    let manifest = archive_value(&archive, "manifest/1.2.3/constraints.json");
    let mut entry_queries = Vec::new();
    for entry in manifest_entries(&manifest) {
        let mut queries = Vec::new();
        if let Some(context) = member(entry, "context") {
            if let Some(Value::Array(items)) = member(context, "document") {
                for item in items {
                    if let Value::String(text) = item {
                        queries.push(
                            Query::parse(text).unwrap_or_else(|error| panic!("{text}: {error}")),
                        );
                    }
                }
            }
        }
        entry_queries.push(queries);
    }
    let documents: Vec<&[u8]> = DOCUMENTS
        .iter()
        .map(|path| {
            archive
                .file(path)
                .unwrap_or_else(|| panic!("the archive has no {path}"))
        })
        .collect();

    let mut rates = Vec::new();
    for mib in [10usize, 25, 50] {
        let input = build_documents(&documents, mib * 1024 * 1024);
        let value = read(&input).expect("the benchmark input reads");

        let mut best: Option<Duration> = None;
        let mut selected_nodes = 0;
        for _ in 0..3 {
            let start = Instant::now();
            let mut count = 0;
            for queries in &entry_queries {
                let selected = select_union(queries, &value);
                count += selected.len();
                std::hint::black_box(selected);
            }
            let elapsed = start.elapsed();
            std::hint::black_box(count);
            selected_nodes = count;
            best = Some(best.map_or(elapsed, |shortest| shortest.min(elapsed)));
        }

        let elapsed = best.expect("three runs");
        println!(
            "{mib} MiB, {} bytes, {elapsed:?}, {:.1} MiB/s, {selected_nodes} selected nodes",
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
}

/// `$` selects the root with the location `$`.
#[test]
fn root_query_selects_the_root_node() {
    let value = document(r#"{"a": [1]}"#);
    let nodes = selected("$", &value);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].location.to_string(), "$");
    assert_eq!(nodes[0].value, &value);
}

/// The first index of a query on one node selects that node.
#[test]
fn select_in_maps_the_first_index_to_the_node() {
    let value = document(r#"{"a": [{"b": 1}, {"b": 2}]}"#);
    let nodes = selected("$['a'][1]", &value);
    let node = &nodes[0];

    let child = Query::parse("$[0]['b']").expect("the query parses");
    assert_eq!(paths(&child.select_in(node)), &["$['a'][1]['b']"]);
    for text in ["$[*]", "$[-1]"] {
        let query = Query::parse(text).expect("the query parses");
        assert_eq!(paths(&query.select_in(node)), &["$['a'][1]"], "{text}");
    }
    for text in ["$[1]", "$['a']", "$"] {
        let query = Query::parse(text).expect("the query parses");
        assert!(query.select_in(node).is_empty(), "{text}");
    }
}

/// A descendant query starts at the node, and not at the root of its tree.
#[test]
fn select_in_descendants_start_at_the_node() {
    let value = document(r#"{"a": {"b": {"b": 1}}, "b": 0}"#);
    let nodes = selected("$['a']", &value);
    let node = &nodes[0];

    let query = Query::parse("$..['b']").expect("the query parses");
    assert_eq!(
        paths(&query.select_in(node)),
        &["$['a']['b']", "$['a']['b']['b']"]
    );
}

/// A filter of the first segment tests the node, and the union removes a
/// repeated location.
#[test]
fn select_in_filters_test_the_node() {
    let value = document(r#"{"h": {"algorithm": "SHA-256", "value": "x"}}"#);
    let nodes = selected("$['h']", &value);
    let node = &nodes[0];

    let matching =
        Query::parse("$[?@['algorithm'] == 'SHA-256']['value']").expect("the query parses");
    assert_eq!(paths(&matching.select_in(node)), &["$['h']['value']"]);
    let other = Query::parse("$[?@['algorithm'] == 'SHA-512']['value']").expect("the query parses");
    assert!(other.select_in(node).is_empty());

    let first = Query::parse("$[0]['value']").expect("the query parses");
    let second = Query::parse("$[*]['value']").expect("the query parses");
    assert_eq!(
        paths(&select_union_in(&[first, second], node)),
        &["$['h']['value']"]
    );
}

/// A scalar has no child, and an empty container has no child.
#[test]
fn filters_and_descendants_on_scalars_select_nothing() {
    let value = document(r#"{"e": "f", "empty": [], "obj": {}}"#);
    assert_paths("$['e'][?@]", &value, &[]);
    assert_paths("$['e'][?@ == 'f']", &value, &[]);
    assert_paths("$['e']..['x']", &value, &[]);
    assert_paths("$['e'][0]", &value, &[]);
    assert_paths("$['e'][*]", &value, &[]);
    assert_paths("$['empty'][*]", &value, &[]);
    assert_paths("$['obj'][*]", &value, &[]);
}

/// A tree that the reader did not build can hold a duplicate name.
#[test]
fn duplicate_member_names_use_the_first_member() {
    let value = Value::Object(vec![
        ("a".to_string(), Value::Number("1".to_string())),
        ("a".to_string(), Value::Number("2".to_string())),
        ("b".to_string(), Value::Number("3".to_string())),
    ]);

    let nodes = selected("$['a']", &value);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].location.to_string(), "$['a']");
    assert_eq!(nodes[0].value, &Value::Number("1".to_string()));

    let nodes = selected("$..['a']", &value);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].value, &Value::Number("1".to_string()));

    let nodes = selected("$[*]", &value);
    assert_eq!(paths(&nodes), &["$['a']", "$['a']", "$['b']"]);
    let values: Vec<&Value> = nodes.iter().map(|node| node.value).collect();
    assert_eq!(
        values,
        &[
            &Value::Number("1".to_string()),
            &Value::Number("2".to_string()),
            &Value::Number("3".to_string()),
        ]
    );
}

/// A literal on the left of `==` compares with the string of the node.
#[test]
fn comparison_with_a_literal_on_the_left() {
    let value = document(
        r#"{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1, "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}"#,
    );
    assert_paths("$['a'][?'kilo' == @['b']]", &value, &["$['a'][9]"]);
    assert_paths("$['a'][?'j' == @['b']]", &value, &["$['a'][6]"]);
    assert_paths("$['a'][?'x' == @['missing']]", &value, &[]);
}

/// Only a JSON string equals a string literal.
#[test]
fn comparison_does_not_coerce_other_json_types() {
    let value = document(r#"[{"v": 1}, {"v": true}, {"v": null}, {"v": "1"}, {"v": "true"}]"#);
    assert_paths("$[?@['v'] == '1']", &value, &["$[3]"]);
    assert_paths("$[?@['v'] == 'true']", &value, &["$[4]"]);
}

/// An existence test can use a descendant segment after `@`.
#[test]
fn relative_descendant_existence_tests() {
    let value = document(
        r#"{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1, "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}"#,
    );
    assert_paths(
        "$['a'][?@..['b']]",
        &value,
        &["$['a'][6]", "$['a'][7]", "$['a'][8]", "$['a'][9]"],
    );
}

/// The order of a union does not depend on the order of its queries.
#[test]
fn union_is_independent_of_query_order() {
    let value = document(r#"{"a": [0, 1, 2], "b": 0}"#);
    let queries = vec![
        Query::parse("$['a'][2]").expect("query parses"),
        Query::parse("$['b']").expect("query parses"),
        Query::parse("$['a'][0]").expect("query parses"),
        Query::parse("$['a'][*]").expect("query parses"),
        Query::parse("$['a'][2]").expect("query parses"),
    ];
    let forward = select_union(&queries, &value);
    let mut reversed = queries.clone();
    reversed.reverse();
    let reverse = select_union(&reversed, &value);

    let expected = &["$['a'][0]", "$['a'][1]", "$['a'][2]", "$['b']"];
    assert_eq!(paths(&forward), expected);
    assert_eq!(paths(&reverse), expected);
    assert!(select_union(&[], &value).is_empty());
}
