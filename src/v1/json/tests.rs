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

//! The tests that need the pinned archive, the canonical form tests, the
//! small-stack tests, the test of `docs/limits.md`, and the benchmark.
//!
//! Each archive test opens the pinned archive through
//! [`xtask::pinned_archive`], which verifies it against `pin.sha256`. A missing
//! archive is a failure, never a skip. The benchmark is an ignored test, so the
//! default test run does not read 50 MiB three times.

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use xtask::Archive;

use super::super::{Category, Error};
use super::canonical::{DATETIME_KEYS, canonical_form};
use super::read::{DUPLICATE_KEY, INVALID_UTF8, LONE_SURROGATE, UNEXPECTED_END};
use super::{MAX_DEPTH, MAX_DEPTH_LIMIT, Value, read};

/// The eight valid corpus documents that the tests read.
pub(crate) const DOCUMENTS: [&str; 8] = [
    "corpus/1.2.3/documents/valid/catalog.json",
    "corpus/1.2.3/documents/valid/profile.json",
    "corpus/1.2.3/documents/valid/component-definition.json",
    "corpus/1.2.3/documents/valid/system-security-plan.json",
    "corpus/1.2.3/documents/valid/assessment-plan.json",
    "corpus/1.2.3/documents/valid/assessment-results.json",
    "corpus/1.2.3/documents/valid/plan-of-action-and-milestones.json",
    "corpus/1.2.3/documents/valid/mapping-collection.json",
];

/// Opens the pinned archive, or stops the test with the message of the reader.
fn pinned_archive() -> Archive {
    xtask::pinned_archive(Path::new(env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|message| panic!("{message}"))
}

/// Returns the bytes of one corpus document of `directory`.
fn corpus_file<'a>(archive: &'a Archive, directory: &str, name: &str) -> &'a [u8] {
    let path = format!("corpus/1.2.3/documents/{directory}/{name}");
    archive
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has no {path}"))
}

/// Returns the UTF-8 text of one file of the archive.
fn archive_text<'a>(archive: &'a Archive, path: &str) -> &'a str {
    let bytes = archive
        .file(path)
        .unwrap_or_else(|| panic!("the archive has no {path}"));
    std::str::from_utf8(bytes).unwrap_or_else(|error| panic!("{path} is not UTF-8: {error}"))
}

/// Returns the text of one table cell that holds a backtick span.
fn backtick_cell(column: &str) -> &str {
    let cell = column.trim();
    let cell = cell
        .strip_prefix('`')
        .unwrap_or_else(|| panic!("example cell has no leading backtick: {cell}"));
    cell.strip_suffix('`')
        .unwrap_or_else(|| panic!("example cell has no trailing backtick: {cell}"))
}

/// Returns the error of `bytes`, and fails when the input reads.
fn parse_error_of(bytes: &[u8]) -> Error {
    match read(bytes) {
        Ok(value) => panic!("input reads as {value:?}"),
        Err(error) => error,
    }
}

/// Finds the first member `name` at any depth of `value`.
fn find_member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                if key == name {
                    return Some(member);
                }
                if let Some(found) = find_member(member, name) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|item| find_member(item, name)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

/// Counts the nodes that `visit` gives.
fn visit_count(value: &Value) -> usize {
    let mut count = 0;
    value.visit(&mut |location, _| {
        assert!(location.to_string().starts_with('$'));
        count += 1;
    });
    count
}

/// Each of the eight valid corpus documents reads.
#[test]
fn corpus_documents_read() {
    let archive = pinned_archive();
    for path in DOCUMENTS {
        let bytes = archive
            .file(path)
            .unwrap_or_else(|| panic!("the archive has no {path}"));
        if let Err(error) = read(bytes) {
            panic!("{path}: {error}");
        }
    }
}

/// Each example of `docs/canonical-json.md` normalizes as its table states.
#[test]
fn canonical_json_md_examples_normalize() {
    let archive = pinned_archive();
    let text = archive_text(&archive, "docs/canonical-json.md");
    let examples: Vec<(&str, &str)> = text
        .lines()
        .skip_while(|line| *line != "Examples:")
        .skip(1)
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| line.starts_with('|'))
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let columns: Vec<&str> = line.split('|').collect();
            assert_eq!(columns.len(), 4, "example row: {line}");
            (backtick_cell(columns[1]), backtick_cell(columns[2]))
        })
        .collect();
    assert_eq!(examples.len(), 4, "the document holds four examples");

    for (input, expected) in examples {
        let value = Value::Object(vec![("date".to_string(), Value::String(input.to_string()))]);
        assert_eq!(
            canonical_form(&value).expect("the example has a canonical form"),
            format!(r#"{{"date":"{expected}"}}"#),
            "input {input}"
        );
    }
}

/// The datetime names of `docs/canonical-json.md` equal `DATETIME_KEYS` in
/// order.
#[test]
fn canonical_json_md_lists_the_datetime_keys() {
    let archive = pinned_archive();
    let text = archive_text(&archive, "docs/canonical-json.md");
    let after = text
        .split("one of these names:")
        .nth(1)
        .expect("the document names the datetime keys");
    let end = after
        .find(". ")
        .expect("the list of datetime names ends with a period");
    let names: Vec<&str> = after[..end].split('`').skip(1).step_by(2).collect();
    assert_eq!(names, DATETIME_KEYS.to_vec());
}

/// The canonical form of each valid corpus document reads back to the same
/// canonical form.
#[test]
fn corpus_documents_canonicalize() {
    let archive = pinned_archive();
    for path in DOCUMENTS {
        let bytes = archive
            .file(path)
            .unwrap_or_else(|| panic!("the archive has no {path}"));
        let value = read(bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        let first = canonical_form(&value).unwrap_or_else(|error| panic!("{path}: {error}"));
        let reparsed = read(first.as_bytes()).unwrap_or_else(|error| panic!("{path}: {error}"));
        let second = canonical_form(&reparsed).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(second, first, "{path}");
    }
}

/// A tree of the maximum depth canonicalizes on a thread with a 256 KiB stack.
#[test]
fn deepest_tree_canonicalizes_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let arrays = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
            let value = read(arrays.as_bytes()).expect("128 nested arrays read");
            assert_eq!(
                canonical_form(&value).expect("128 nested arrays canonicalize"),
                arrays
            );
            drop(value);

            let mut alternating = String::new();
            for _ in 0..MAX_DEPTH / 2 {
                alternating.push_str("{\"a\":[");
            }
            alternating.push('0');
            for _ in 0..MAX_DEPTH / 2 {
                alternating.push_str("]}");
            }
            let value = read(alternating.as_bytes()).expect("128 alternating levels read");
            assert_eq!(
                canonical_form(&value).expect("128 alternating levels canonicalize"),
                alternating
            );
        })
        .expect("spawn the small-stack thread")
        .join()
        .expect("the small-stack thread finishes");
}

/// Each invalid corpus document fails with the problem of its rule.
#[test]
fn corpus_invalid_documents_fail() {
    let archive = pinned_archive();

    for name in ["duplicate-key.json", "duplicate-key-escaped.json"] {
        let error = parse_error_of(corpus_file(&archive, "invalid", name));
        assert!(
            error.message().starts_with(DUPLICATE_KEY),
            "{name}: {error}"
        );
    }
    for name in ["lone-high-surrogate.json", "lone-low-surrogate.json"] {
        let error = parse_error_of(corpus_file(&archive, "invalid", name));
        assert!(
            error.message().starts_with(LONE_SURROGATE),
            "{name}: {error}"
        );
    }
    let error = parse_error_of(corpus_file(&archive, "invalid", "not-json.json"));
    assert!(
        error.message().starts_with(UNEXPECTED_END),
        "not-json.json: {error}"
    );
    let error = parse_error_of(corpus_file(&archive, "invalid", "invalid-utf8.json"));
    assert!(
        error.message().starts_with(INVALID_UTF8),
        "invalid-utf8.json: {error}"
    );
}

/// The `title` of the valid surrogate-pair document is the one character
/// U+1F600.
#[test]
fn corpus_surrogate_pair_reads() {
    let archive = pinned_archive();
    let value = read(corpus_file(&archive, "valid", "surrogate-pair.json"))
        .expect("surrogate-pair.json reads");
    let title = find_member(&value, "title").expect("the document has a title");
    match title {
        Value::String(text) => {
            assert_eq!(text, "\u{1F600}");
            assert_eq!(text.chars().count(), 1);
        }
        other => panic!("expected a string, got {other:?}"),
    }
}

/// An input of 100 000 `[` gives the depth error on a thread with a 256 KiB
/// stack. The reader uses the heap, so the small stack does not overflow.
#[test]
fn deep_input_fails_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let input = "[".repeat(100_000);
            let error = parse_error_of(input.as_bytes());
            assert_eq!(error.category(), Category::Parse);
            assert_eq!(error.limit(), Some(MAX_DEPTH_LIMIT));
        })
        .expect("spawn the small-stack thread")
        .join()
        .expect("the small-stack thread finishes");
}

/// A tree of the maximum depth reads, visits and drops on a thread with a
/// 256 KiB stack.
#[test]
fn deepest_tree_visits_and_drops_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let arrays = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
            let value = read(arrays.as_bytes()).expect("128 nested arrays read");
            assert_eq!(visit_count(&value), MAX_DEPTH);
            drop(value);

            let mut alternating = String::new();
            for _ in 0..MAX_DEPTH / 2 {
                alternating.push_str("{\"a\":[");
            }
            alternating.push('0');
            for _ in 0..MAX_DEPTH / 2 {
                alternating.push_str("]}");
            }
            let value = read(alternating.as_bytes()).expect("128 alternating levels read");
            assert_eq!(visit_count(&value), MAX_DEPTH + 1);
        })
        .expect("spawn the small-stack thread")
        .join()
        .expect("the small-stack thread finishes");
}

/// `visit` gives the location of each node in document order, with the parent
/// before its children.
#[test]
fn visit_gives_each_location_in_document_order() {
    let value = read(br#"{"a":[1,{"b":null}]}"#).expect("the input reads");
    let mut locations = Vec::new();
    value.visit(&mut |location, _| locations.push(location.to_string()));
    assert_eq!(
        locations,
        ["$", "$['a']", "$['a'][0]", "$['a'][1]", "$['a'][1]['b']",]
    );
}

/// `docs/limits.md` lists the depth limit with the value and the name of the
/// code.
#[test]
fn limits_md_lists_each_limit() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/limits.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let row = format!("| `{MAX_DEPTH_LIMIT}` | {MAX_DEPTH} |");
    assert!(
        text.lines().any(|line| line.starts_with(&row)),
        "{} has no line that starts with {row:?}",
        path.display()
    );
}

/// Builds one JSON array of corpus documents with at least `target` bytes.
pub(crate) fn build_documents(documents: &[&[u8]], target: usize) -> Vec<u8> {
    let mut input = Vec::with_capacity(target + 1024);
    input.push(b'[');
    let mut index = 0;
    while input.len() < target {
        if index > 0 {
            input.push(b',');
        }
        input.extend_from_slice(documents[index % documents.len()]);
        index += 1;
    }
    input.push(b']');
    input
}

/// Builds one JSON object with the members `"k0":0`, `"k1":0`, and so on, with
/// at least `target` bytes.
fn build_object(target: usize) -> Vec<u8> {
    let mut input = Vec::with_capacity(target + 64);
    input.push(b'{');
    let mut member = String::with_capacity(32);
    let mut index = 0u64;
    while input.len() < target {
        if index > 0 {
            input.push(b',');
        }
        member.clear();
        write!(member, "\"k{index}\":0").expect("write a member to a string");
        input.extend_from_slice(member.as_bytes());
        index += 1;
    }
    input.push(b'}');
    input
}

/// Reads `input` three times and returns the shortest time.
fn best_read_time(input: &[u8]) -> Duration {
    let mut best: Option<Duration> = None;
    for _ in 0..3 {
        let start = Instant::now();
        let value = read(input).expect("the benchmark input reads");
        let elapsed = start.elapsed();
        std::hint::black_box(&value);
        best = Some(best.map_or(elapsed, |shortest| shortest.min(elapsed)));
    }
    best.expect("three runs")
}

/// Reads 10, 25 and 50 MiB inputs and checks that the time for each byte does
/// not grow.
///
/// The first input is one array of corpus documents. The second input is one
/// object with many members, which uses the hash-set path of the duplicate
/// check and finds a quadratic check. The test fails when the time for each
/// byte at 50 MiB is 2.0 times the time at 10 MiB or more.
#[test]
#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored read_time_grows_linearly --nocapture"]
fn read_time_grows_linearly() {
    let archive = pinned_archive();
    let documents: Vec<&[u8]> = DOCUMENTS
        .iter()
        .map(|path| {
            archive
                .file(path)
                .unwrap_or_else(|| panic!("the archive has no {path}"))
        })
        .collect();

    let mut rates: Vec<(f64, f64)> = Vec::new();
    for mib in [10usize, 25, 50] {
        let target = mib * 1024 * 1024;
        let documents_input = build_documents(&documents, target);
        let object_input = build_object(target);

        let documents_time = best_read_time(&documents_input);
        let object_time = best_read_time(&object_input);

        println!(
            "documents: {mib} MiB, {} bytes, {documents_time:?}, {:.1} MiB/s",
            documents_input.len(),
            mib as f64 / documents_time.as_secs_f64()
        );
        println!(
            "one object: {mib} MiB, {} bytes, {object_time:?}, {:.1} MiB/s",
            object_input.len(),
            mib as f64 / object_time.as_secs_f64()
        );

        rates.push((
            documents_time.as_secs_f64() / documents_input.len() as f64,
            object_time.as_secs_f64() / object_input.len() as f64,
        ));
    }

    let (documents_10, object_10) = rates[0];
    let (documents_50, object_50) = rates[2];
    assert!(
        documents_50 < documents_10 * 2.0,
        "documents: the time for each byte at 50 MiB is {:.2} times the time at 10 MiB",
        documents_50 / documents_10
    );
    assert!(
        object_50 < object_10 * 2.0,
        "one object: the time for each byte at 50 MiB is {:.2} times the time at 10 MiB",
        object_50 / object_10
    );
}
