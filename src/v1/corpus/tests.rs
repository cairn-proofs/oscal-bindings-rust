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

//! The unit tests of the corpus runner and the archive-backed corpus run.
//!
//! The unit tests build a [`Value`] from a literal JSON text and need no
//! archive. `corpus_matches_the_record` reads the pinned archive through
//! [`xtask::pinned_archive`], which verifies it against `pin.sha256`. A missing
//! archive is a failure, never a skip.

use std::panic::{self, AssertUnwindSafe};
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard};

use super::input::ResolverReply;
use super::*;
use crate::v1::{Category, Error};

/// Reads one JSON value from a literal text.
fn parse_value(text: &str) -> Value {
    read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"))
}

/// Returns an adapter with the given input forms and `expected` fields.
///
/// The adapter passes each case.
fn adapter(input_forms: &'static [&'static str], expected: &'static [&'static str]) -> Adapter {
    fn run(_case: &Case<'_>, _archive: &Archive) -> Result<(), String> {
        Ok(())
    }
    Adapter {
        input_forms,
        expected,
        run,
    }
}

/// Returns one expected-failure line.
fn expected_failure(id: &str, reason: &str, line: usize) -> ExpectedFailure {
    ExpectedFailure {
        id: id.to_string(),
        reason: reason.to_string(),
        line,
    }
}

/// Returns the text of a panic payload.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    "non-string panic".to_string()
}

/// Returns an empty temporary directory that is unique to this test process
/// and name. The caller removes it.
fn temp_dir(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!(
        "oscal-bindings-corpus-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}

/// The lock of the process-wide corpus inputs directory.
///
/// `run_corpus` and the adapter tests use `input::inputs_dir`, which is one
/// directory per process. The lock keeps a test that writes an input away
/// from a test that removes the directory.
static INPUTS_LOCK: Mutex<()> = Mutex::new(());

/// Locks the shared corpus inputs directory.
fn lock_inputs() -> MutexGuard<'static, ()> {
    INPUTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Runs the corpus while the caller holds no other corpus inputs.
fn run_corpus_serial() {
    let _guard = lock_inputs();
    run_corpus();
}

/// Runs `f` with a case built from `text`.
fn with_case<T>(text: &str, f: impl FnOnce(&Case<'_>) -> T) -> T {
    let value = parse_value(text);
    let case = Case::new(&value).expect("the test case is valid");
    f(&case)
}

/// Runs the adapter of `operation` on a case built from `text`.
fn run_adapter(operation: &str, text: &str, archive: &Archive) -> Result<(), String> {
    let (_, adapter) = ADAPTERS
        .iter()
        .find(|(name, _)| *name == operation)
        .unwrap_or_else(|| panic!("the adapter of {operation} is present"));
    with_case(text, |case| (adapter.run)(case, archive))
}

/// Runs one synthetic builder case with literal `arguments` and the expected
/// members in `expected`.
fn run_builder_case(
    operation: &str,
    arguments: &str,
    expected: &str,
    archive: &Archive,
) -> Result<(), String> {
    let text = format!(
        r#"{{"id":"synthetic/{operation}","operation":"{operation}","arguments":{arguments},{expected}}}"#
    );
    run_adapter(operation, &text, archive)
}

/// Each corpus category name maps to its category, and an unknown name maps
/// to none.
#[test]
fn category_names_map_to_categories() {
    for (name, category) in input::CATEGORIES {
        assert_eq!(input::category(name), Some(category), "{name}");
    }
    assert_eq!(input::category("limit-exceeded"), None);
    assert_eq!(input::category("x"), None);
}

/// The input reader writes files and directories, and leaves a missing path
/// absent.
#[test]
fn inputs_become_files_and_directories() {
    let archive = crate::v1::pattern::tests::pinned_archive();
    let directory = temp_dir("inputs-test");

    let value = parse_value(
        r#"{"id":"round-trip/catalog","operation":"round-trip","input":"documents/valid/catalog.json"}"#,
    );
    let case = Case::new(&value).expect("the case is valid");
    let path = input::path(&case, &archive, &directory).expect("the input path is made");
    assert_eq!(path, directory.join("documents/valid/catalog.json"));
    assert_eq!(
        fs::read(&path).expect("the input file is read"),
        archive
            .file("corpus/1.2.3/documents/valid/catalog.json")
            .expect("the archive holds the catalog")
    );

    let value = parse_value(
        r#"{"id":"parse-file/directory","operation":"parse-file","input":"documents/valid"}"#,
    );
    let case = Case::new(&value).expect("the case is valid");
    let path = input::path(&case, &archive, &directory).expect("the input path is made");
    assert_eq!(path, directory.join("documents/valid"));
    assert!(path.is_dir());

    let value = parse_value(
        r#"{"id":"parse-file/missing-file","operation":"parse-file","input":"documents/does-not-exist.json"}"#,
    );
    let case = Case::new(&value).expect("the case is valid");
    let path = input::path(&case, &archive, &directory).expect("the missing input is made");
    assert_eq!(path, directory.join("documents/does-not-exist.json"));
    assert!(!path.exists());

    let _ = fs::remove_dir_all(&directory);
}

/// The adapters follow the operation order, and the parse adapter compares the
/// constraint failures.
#[test]
fn adapters_follow_the_operation_order() {
    let names = ADAPTERS.iter().map(|(name, _)| *name).collect::<Vec<_>>();
    assert_eq!(
        names,
        vec![
            "round-trip",
            "parse",
            "parse-typed",
            "parse-file",
            "assessment-period",
            "validate-element",
            "element-types",
            "build-resource",
            "build-hash",
            "build-rlink",
            "facade",
            "resolve-import",
            "parse-report",
            "parse-report-file",
            "parse-report-typed"
        ]
    );
    let (_, parse) = ADAPTERS
        .iter()
        .find(|(name, _)| *name == "parse")
        .expect("the parse adapter is present");
    assert!(parse.expected.contains(&"expected-constraints"));
    let (_, report) = ADAPTERS
        .iter()
        .find(|(name, _)| *name == "parse-report")
        .expect("the parse-report adapter is present");
    assert!(report.expected.contains(&"expected-constraints"));
}

/// The resolve-import adapter reports a target that the case does not
/// expect, a base URI difference, a request difference and a reference path
/// that names no import.
#[test]
fn resolve_import_adapter_reports_mismatches() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-import-target","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":{"input":"documents/valid/catalog.json"}},"expected-category":"not-found","expected-requests":[]}"#,
        &archive,
    )
    .expect_err("the resolution returns a target");
    assert!(
        message.contains("the resolution returns a target"),
        "{message}"
    );

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-import-base-uri","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":{"input":"documents/valid/catalog.json"}},"expected":"expected/catalog.json","expected-base-uri":"https://example.org/other","expected-requests":["https://example.org/c/catalog.json"]}"#,
        &archive,
    )
    .expect_err("the base URI differs");
    assert!(message.contains("base URI"), "{message}");

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-import-requests","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":{"input":"documents/valid/catalog.json"}},"expected":"expected/catalog.json","expected-base-uri":"https://example.org/c/catalog.json","expected-requests":[]}"#,
        &archive,
    )
    .expect_err("the requests differ");
    assert!(message.contains("requests"), "{message}");

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-import-reference","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]","resolver":{},"expected-category":"reference-error","expected-requests":[]}"#,
        &archive,
    )
    .expect_err("the reference names no import");
    assert!(message.contains("names no import reference"), "{message}");
}

/// The builder adapters report a result where the case expects an error, an
/// element or UUID difference, a malformed argument object, and a constraint
/// difference.
#[test]
fn builder_adapters_report_mismatches() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let h64 = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    let message = run_adapter(
        "build-hash",
        &format!(
            r#"{{"id":"synthetic/build-hash-succeeds","operation":"build-hash","arguments":{{"value":"{h64}"}},"expected-category":"builder-error"}}"#
        ),
        &archive,
    )
    .expect_err("the builder returns an element");
    assert!(
        message.contains("the builder returns an element"),
        "{message}"
    );

    let message = run_adapter(
        "build-rlink",
        r#"{"id":"synthetic/build-rlink-element","operation":"build-rlink","arguments":{"href":"https://example.org/a"},"expected-element":{"href":"https://example.org/b"}}"#,
        &archive,
    )
    .expect_err("the element differs");
    assert!(message.contains("differs from"), "{message}");

    let message = run_adapter(
        "build-resource",
        r#"{"id":"synthetic/build-resource-uuid","operation":"build-resource","arguments":{"identifier":"0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c"},"expected-uuid":"00000000-0000-4000-8000-000000000000"}"#,
        &archive,
    )
    .expect_err("the UUID differs");
    assert!(message.contains("uuid"), "{message}");

    let message = run_adapter(
        "build-hash",
        &format!(
            r#"{{"id":"synthetic/build-hash-argument","operation":"build-hash","arguments":{{"value":"{h64}","unknown":"x"}},"expected-element":{{}}}}"#
        ),
        &archive,
    )
    .expect_err("the argument is unknown");
    assert!(message.contains("unknown argument"), "{message}");

    let message = run_adapter(
        "build-rlink",
        r#"{"id":"synthetic/build-rlink-arguments","operation":"build-rlink","arguments":[],"expected-element":{}}"#,
        &archive,
    )
    .expect_err("the arguments member is not an object");
    assert!(message.contains("arguments is not an object"), "{message}");

    let h63 = &h64[..63];
    let message = run_adapter(
        "build-hash",
        &format!(
            r#"{{"id":"synthetic/build-hash-missing-constraint","operation":"build-hash","arguments":{{"value":"{h63}"}},"expected-category":"builder-error","expected-constraints":[{{"id":"another-constraint","location":"$[0]['value']"}}]}}"#
        ),
        &archive,
    )
    .expect_err("the expected constraint failure is absent");
    assert!(message.contains("missing constraint failure"), "{message}");

    let message = run_adapter(
        "build-hash",
        &format!(
            r#"{{"id":"synthetic/build-hash-extra-constraint","operation":"build-hash","arguments":{{"value":"{h63}"}},"expected-category":"builder-error","expected-constraints":[]}}"#
        ),
        &archive,
    )
    .expect_err("the error has an unexpected constraint failure");
    assert!(
        message.contains("unexpected constraint failure"),
        "{message}"
    );
}

/// The builder adapters reject missing, non-string and non-array arguments.
#[test]
fn builder_adapters_reject_malformed_arguments() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let cases = [
        ("build-hash", "{}", "argument value is missing"),
        (
            "build-hash",
            r#"{"value":1}"#,
            "argument value is not a string",
        ),
        (
            "build-hash",
            r#"{"value":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","algorithm":1}"#,
            "argument algorithm is not a string",
        ),
        ("build-rlink", "{}", "argument href is missing"),
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","media-type":1}"#,
            "argument media-type is not a string",
        ),
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":{}}"#,
            "argument hashes is not an array",
        ),
        (
            "build-resource",
            r#"{"key":1}"#,
            "argument key is not a string",
        ),
        (
            "build-resource",
            r#"{"rlinks":{}}"#,
            "argument rlinks is not an array",
        ),
        (
            "build-resource",
            r#"{"document-ids":{}}"#,
            "argument document-ids is not an array",
        ),
    ];
    for (operation, arguments, wanted) in cases {
        let message = run_builder_case(
            operation,
            arguments,
            r#""expected-category":"builder-error""#,
            &archive,
        )
        .expect_err(wanted);
        assert!(
            message.contains(wanted),
            "{operation} {arguments}: {message}"
        );
    }
}

/// The builder adapters reject an item that is not an object, has an unknown
/// member, or has a missing or wrongly typed scalar.
#[test]
fn builder_adapters_reject_malformed_items() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let cases = [
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":[1]}"#,
            "hashes has a non-object item",
        ),
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":[{"algorithm":"SHA-256"}]}"#,
            "hashes has an item without a string value",
        ),
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":[{"algorithm":"SHA-256","extra":true}]}"#,
            "hashes item has unknown member extra",
        ),
        (
            "build-resource",
            r#"{"rlinks":[1]}"#,
            "rlinks has a non-object item",
        ),
        (
            "build-resource",
            r#"{"rlinks":[{}]}"#,
            "rlinks has an item without a string href",
        ),
        (
            "build-resource",
            r#"{"rlinks":[{"href":"https://example.org/a","extra":true}]}"#,
            "rlinks item has unknown member extra",
        ),
        (
            "build-resource",
            r#"{"rlinks":[{"href":"https://example.org/a","hashes":{}}]}"#,
            "rlinks has an item whose hashes is not an array",
        ),
        (
            "build-resource",
            r#"{"document-ids":[1]}"#,
            "document-ids has a non-object item",
        ),
        (
            "build-resource",
            r#"{"document-ids":[{}]}"#,
            "document-ids has an item without a string identifier",
        ),
        (
            "build-resource",
            r#"{"document-ids":[{"identifier":1}]}"#,
            "document-ids has an item without a string identifier",
        ),
        (
            "build-resource",
            r#"{"document-ids":[{"identifier":"doc-1","scheme":1}]}"#,
            "document-ids has an item with a non-string scheme",
        ),
        (
            "build-resource",
            r#"{"document-ids":[{"identifier":"doc-1","extra":true}]}"#,
            "document-ids item has unknown member extra",
        ),
    ];
    for (operation, arguments, wanted) in cases {
        let message = run_builder_case(
            operation,
            arguments,
            r#""expected-category":"builder-error""#,
            &archive,
        )
        .expect_err(wanted);
        assert!(
            message.contains(wanted),
            "{operation} {arguments}: {message}"
        );
    }
}

/// An item constructor error stays in the builder category, so a corpus case
/// can expect that category for an invalid item.
#[test]
fn builder_adapters_check_item_constructor_errors() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let cases = [
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":[{"algorithm":"","value":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"}]}"#,
        ),
        (
            "build-rlink",
            r#"{"href":"https://example.org/a","hashes":[{"algorithm":"SHA-256","value":""}]}"#,
        ),
        ("build-resource", r#"{"rlinks":[{"href":"a b"}]}"#),
        (
            "build-resource",
            r#"{"rlinks":[{"href":"https://example.org/a","media-type":""}]}"#,
        ),
    ];
    for (operation, arguments) in cases {
        run_builder_case(
            operation,
            arguments,
            r#""expected-category":"builder-error""#,
            &archive,
        )
        .unwrap_or_else(|message| panic!("{operation} {arguments}: {message}"));
    }
}

/// A hash item with an algorithm outside the listed names keeps that
/// algorithm in the built rlink.
#[test]
fn builder_adapter_preserves_an_unlisted_hash_algorithm() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let h64 = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    let arguments = format!(
        r#"{{"href":"https://example.org/a","hashes":[{{"algorithm":"SHA-999","value":"{h64}"}}]}}"#
    );
    let expected = format!(
        r#""expected-element":{{"href":"https://example.org/a","hashes":[{{"algorithm":"SHA-999","value":"{h64}"}}]}}"#
    );
    run_builder_case("build-rlink", &arguments, &expected, &archive)
        .expect("the unlisted algorithm reaches the builder unchanged");
}

/// An expected category different from the builder error is a mismatch.
#[test]
fn builder_adapter_reports_category_mismatch() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let arguments = r#"{"value":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","algorithm":" SHA-256"}"#;
    let message = run_builder_case(
        "build-hash",
        arguments,
        r#""expected-category":"parse-error""#,
        &archive,
    )
    .expect_err("the builder category differs from parse");
    assert!(
        message.contains("the category is Builder, expected Parse"),
        "{message}"
    );
}

/// The expected constraints are a multiset: a repeated pair must have a
/// repeated actual pair. An actual entry without an id is unexpected.
#[test]
fn builder_adapter_compares_constraint_multisets() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();
    let h63 = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a0";
    let arguments = format!(r#"{{"value":"{h63}"}}"#);
    let pair = r#"{"id":"oscal-check-hash-length-SHA2-3-256","location":"$[0]['value']"}"#;
    let expected =
        format!(r#""expected-category":"builder-error","expected-constraints":[{pair},{pair}]"#);
    let message = run_builder_case("build-hash", &arguments, &expected, &archive)
        .expect_err("one actual pair does not satisfy a repeated expected pair");
    assert!(
        message.contains("missing constraint failure oscal-check-hash-length-SHA2-3-256"),
        "{message}"
    );

    let arguments = r#"{"value":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","algorithm":" SHA-256"}"#;
    let message = run_builder_case(
        "build-hash",
        arguments,
        r#""expected-category":"builder-error","expected-constraints":[]"#,
        &archive,
    )
    .expect_err("a schema entry has no constraint id");
    assert!(
        message.contains("unexpected constraint failure <none>"),
        "{message}"
    );
}

/// The element adapters report a result where the case expects an error, a
/// validity difference, a constraint difference, a location difference, and
/// an expected file that is not an array of strings.
#[test]
fn element_adapters_report_mismatches() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-succeeds","operation":"validate-element","input":"elements/property-valid.json","element-type":"property","expected-category":"unknown-element-type"}"#,
        &archive,
    )
    .expect_err("the validation returns a result");
    assert!(
        message.contains("the validation returns a result"),
        "{message}"
    );

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-valid","operation":"validate-element","input":"elements/property-valid.json","element-type":"property","expected-valid":false}"#,
        &archive,
    )
    .expect_err("the validity differs");
    assert!(message.contains("valid is"), "{message}");

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-constraints","operation":"validate-element","input":"elements/hash-wrong-length.json","element-type":"hash","expected-valid":false,"expected-constraints":[]}"#,
        &archive,
    )
    .expect_err("the constraints differ");
    assert!(message.contains("constraints"), "{message}");

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-locations","operation":"validate-element","input":"elements/observation-missing-collected.json","element-type":"observation","expected-valid":false,"expected-locations":["$[0]['nope']"]}"#,
        &archive,
    )
    .expect_err("the locations differ");
    assert!(message.contains("locations"), "{message}");

    let message = run_adapter(
        "element-types",
        r#"{"id":"synthetic/element-types-shape","operation":"element-types","expected":"elements/property-valid.json"}"#,
        &archive,
    )
    .expect_err("the expected file is not an array of strings");
    assert!(message.contains("is not an array of strings"), "{message}");
}

/// The synthetic archive for the list differences of `element-types`.
const MISMATCH_ARCHIVE: &[u8] =
    include_bytes!("../../../tests/fixtures/element-types-mismatch.tar.gz");
/// The sha256 of [`MISMATCH_ARCHIVE`].
const MISMATCH_SHA256: &str = "a7d8a5de43d673b0145ba7535d4e70d5fe9fa7b1940799fe0c779ee2f279c307";

/// The element adapters report a validation error, a category difference,
/// and an absent expected file.
#[test]
fn element_adapters_report_input_errors() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-fails","operation":"validate-element","input":"elements/property-valid.json","element-type":"no-such-element","expected-valid":true}"#,
        &archive,
    )
    .expect_err("the validation fails");
    assert!(message.contains("the validation fails"), "{message}");

    let message = run_adapter(
        "validate-element",
        r#"{"id":"synthetic/element-category","operation":"validate-element","input":"elements/property-valid.json","element-type":"no-such-element","expected-category":"parse-error"}"#,
        &archive,
    )
    .expect_err("the category differs");
    assert!(
        message.contains("the category is UnknownElementType, expected Parse"),
        "{message}"
    );

    let message = run_adapter(
        "element-types",
        r#"{"id":"synthetic/element-types-missing","operation":"element-types","expected":"expected/does-not-exist.json"}"#,
        &archive,
    )
    .expect_err("the expected file is absent");
    assert!(
        message.contains("the archive has no corpus/1.2.3/expected/does-not-exist.json"),
        "{message}"
    );
}

/// The `element-types` adapter reports a different list length and a
/// different item.
#[test]
fn element_type_adapter_reports_list_differences() {
    let _guard = lock_inputs();
    let archive =
        Archive::open(MISMATCH_ARCHIVE, MISMATCH_SHA256).expect("the synthetic archive opens");

    let message = run_adapter(
        "element-types",
        r#"{"id":"synthetic/element-types-length","operation":"element-types","expected":"expected/length.json"}"#,
        &archive,
    )
    .expect_err("the list length differs");
    assert!(
        message.contains("244 element types, expected 1"),
        "{message}"
    );

    let message = run_adapter(
        "element-types",
        r#"{"id":"synthetic/element-types-item","operation":"element-types","expected":"expected/item.json"}"#,
        &archive,
    )
    .expect_err("an item differs");
    assert!(
        message.contains("element type 0 is action, expected not-an-element-type"),
        "{message}"
    );
}

/// The report adapters report a success where the case expects a failure,
/// and they report a failure, a constraint difference, and a document
/// difference where the case expects success.
#[test]
fn report_adapters_report_mismatches() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "parse-report",
        r#"{"id":"synthetic/report-succeeds","operation":"parse-report","input":"documents/valid/catalog.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .expect_err("the report form succeeds");
    assert!(message.contains("the report form succeeds"), "{message}");

    let message = run_adapter(
        "parse-report-file",
        r#"{"id":"synthetic/report-file-succeeds","operation":"parse-report-file","input":"documents/valid/catalog.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .expect_err("the report form succeeds");
    assert!(message.contains("the report form succeeds"), "{message}");

    let message = run_adapter(
        "parse-report-typed",
        r#"{"id":"synthetic/report-typed-succeeds","operation":"parse-report-typed","input":"documents/valid/catalog.json","document-type":"catalog","expected-category":"parse-error"}"#,
        &archive,
    )
    .expect_err("the report form succeeds");
    assert!(message.contains("the report form succeeds"), "{message}");

    let message = run_adapter(
        "parse-report",
        r#"{"id":"synthetic/report-fails","operation":"parse-report","input":"documents/invalid/not-json.json","expected":"expected/catalog.json","expected-constraints":[]}"#,
        &archive,
    )
    .expect_err("the report form fails");
    assert!(message.contains("the report form fails"), "{message}");

    let message = run_adapter(
        "parse-report",
        r#"{"id":"synthetic/constraints","operation":"parse-report","input":"documents/invalid/catalog-controls-without-statement.json","expected":"expected/catalog-controls-without-statement.json","expected-constraints":[]}"#,
        &archive,
    )
    .expect_err("the constraints differ");
    assert!(
        message.contains("constraints ") && message.contains(" differ from "),
        "{message}"
    );

    let message = run_adapter(
        "parse-report",
        r#"{"id":"synthetic/document","operation":"parse-report","input":"documents/invalid/catalog-controls-without-statement.json","expected":"expected/catalog.json","expected-constraints":[{"id":"oscal-catalog-control-require-statement-when-appropriate","location":"$['catalog']['controls'][0]"},{"id":"oscal-catalog-control-require-statement-when-appropriate","location":"$['catalog']['controls'][1]"},{"id":"oscal-back-matter-resource-prop-published-datatype","location":"$['catalog']['back-matter']['resources'][0]['props'][0]['value']","departure":"D-012"}]}"#,
        &archive,
    )
    .expect_err("the document differs");
    assert!(
        message.contains("the serialized document differs from expected/catalog.json"),
        "{message}"
    );

    let _ = fs::remove_dir_all(input::inputs_dir());
}

/// The category check follows the category tree.
#[test]
fn check_category_follows_the_tree() {
    let mismatch = Error::new(Category::DocumentTypeMismatch, "mismatch");
    assert!(input::check_category(&mismatch, Category::DocumentTypeMismatch).is_ok());

    let parse = Error::new(Category::Parse, "parse");
    assert!(input::check_category(&parse, Category::Parse).is_ok());
    assert!(input::check_category(&parse, Category::DocumentTypeMismatch).is_err());

    let not_found = Error::new(Category::NotFound, "not found");
    assert!(input::check_category(&not_found, Category::Parse).is_err());
}

/// Runs the ignored child entry point with `OSCAL_CORPUS_CASES=filter`.
fn run_corpus_child(filter: &str) -> Output {
    let executable = env::current_exe().unwrap_or_else(|error| panic!("test binary: {error}"));
    Command::new(executable)
        .args([
            "v1::corpus::tests::corpus_filter_child",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env("OSCAL_CORPUS_CASES", filter)
        .output()
        .unwrap_or_else(|error| panic!("corpus child process: {error}"))
}

/// Returns the standard output of a finished process.
fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Returns the standard error of a finished process.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Each rule of the selection gives its cause.
#[test]
fn select_gives_each_cause() {
    let value = parse_value(r#"{"id":"yaml-parse/x","operation":"yaml-parse"}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "the binding offers no YAML"
    );

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":true}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "the binding offers no YAML"
    );

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":false}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, true, &[]).unwrap_err(),
        "the binding offers YAML"
    );

    for offers_yaml in [false, true] {
        let value = parse_value(r#"{"id":"x/y","operation":"unknown-op"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown operation unknown-op"
        );

        let value = parse_value(r#"{"id":"parse/x","operation":"parse","input-form":"file"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown input-form file"
        );

        let value = parse_value(
            r#"{"id":"parse/x","operation":"parse","expected-category":"parse-error","expected-bogus":1}"#,
        );
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown field expected-bogus"
        );

        let value = parse_value(r#"{"id":"parse/x","operation":"parse"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "no adapter for parse"
        );

        let adapters = [("parse", adapter(&["path"], &["expected-category"]))];
        let value = parse_value(
            r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-category":"parse-error"}"#,
        );
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &adapters).unwrap_err(),
            "the adapter of parse does not support input-form bytes"
        );

        let adapters = [("parse", adapter(&["bytes"], &[]))];
        assert_eq!(
            select(&case, offers_yaml, &adapters).unwrap_err(),
            "the adapter of parse does not support expected-category"
        );
    }

    let adapters = [("parse", adapter(&["bytes"], &["expected-category"]))];
    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-category":"parse-error"}"#,
    );
    let case = Case::new(&value).unwrap();
    let selected = select(&case, false, &adapters).unwrap();
    assert!(std::ptr::eq(selected, &adapters[0].1));
}

/// `Case::new` rejects each bad case shape.
#[test]
fn case_new_rejects_bad_cases() {
    let value = parse_value("[]");
    assert_eq!(Case::new(&value).unwrap_err(), "a case is not an object");

    for text in [
        r#"{"operation":"parse"}"#,
        r#"{"id":"","operation":"parse"}"#,
        r#"{"id":1,"operation":"parse"}"#,
    ] {
        let value = parse_value(text);
        assert_eq!(Case::new(&value).unwrap_err(), "a case has no string id");
    }

    let value = parse_value(r#"{"id":"parse/x","operation":1}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("operation"));

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","input-form":1}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("input-form"));

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":"yes"}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("yaml"));

    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","yaml":false,"expected":"expected/x","expected-category":"parse-error","notes":"text"}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(case.id, "parse/x");
    assert_eq!(case.operation, "parse");
    assert_eq!(case.input_form, Some("bytes"));
    assert_eq!(case.yaml, Some(false));
    assert_eq!(case.expected, vec!["expected", "expected-category"]);
}

/// The parser of the file of expected failures accepts comments and valid
/// lines, and rejects a line with no reason and a repeated identifier.
#[test]
fn expected_failures_parse() {
    let text = "\n# a comment\n   \nparse/x not run: no adapter for parse\n";
    let parsed = parse_expected_failures(text).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "parse/x");
    assert_eq!(parsed[0].reason, "not run: no adapter for parse");
    assert_eq!(parsed[0].line, 4);

    let problems = parse_expected_failures("parse/x\n").unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("line 1"));

    let problems = parse_expected_failures("parse/x one\nparse/x two\n").unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("line 2"));
    assert!(problems[0].contains("repeated identifier parse/x"));
    assert!(problems[0].contains("line 1"));
}

/// `reconcile` applies each rule, keeps the order of `cases.json`, and checks
/// rule 9 for a case outside the selection.
#[test]
fn reconcile_applies_each_rule() {
    let all_case_ids: BTreeSet<&str> = [
        "passed",
        "passed-listed",
        "failed-listed",
        "failed",
        "failed-not-run",
        "not-run",
        "not-run-missing",
        "not-run-wrong",
        "unselected",
    ]
    .into_iter()
    .collect();
    let outcomes = vec![
        ("passed", Outcome::Passed),
        ("passed-listed", Outcome::Passed),
        ("failed-listed", Outcome::Failed("defect".to_string())),
        ("failed", Outcome::Failed("defect".to_string())),
        ("failed-not-run", Outcome::Failed("defect".to_string())),
        (
            "not-run",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
        (
            "not-run-missing",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
        (
            "not-run-wrong",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
    ];
    let expected = vec![
        expected_failure("unselected", "not run: no adapter for parse", 1),
        expected_failure("not-run-wrong", "not run: the binding offers no YAML", 2),
        expected_failure("not-run", "not run: no adapter for parse", 3),
        expected_failure("failed-not-run", "not run: no adapter for parse", 4),
        expected_failure("failed-listed", "accepted defect", 5),
        expected_failure("passed-listed", "accepted defect", 6),
        expected_failure("ghost", "not run: no adapter for parse", 7),
    ];

    let reconciliation = reconcile(&outcomes, &expected, &all_case_ids);

    assert_eq!(reconciliation.failed, vec!["failed"]);
    assert_eq!(reconciliation.expected, vec!["failed-listed", "not-run"]);
    assert_eq!(
        reconciliation.missing,
        vec!["not-run-missing not run: no adapter for parse"]
    );
    assert!(
        reconciliation
            .problems
            .contains(&"passed-listed passes; remove its line".to_string())
    );
    assert!(
        reconciliation
            .problems
            .contains(&"failed fails: defect".to_string())
    );
    assert!(
        reconciliation.problems.contains(
            &"failed-not-run runs and fails: defect; give its line the reason of the failure"
                .to_string()
        )
    );
    assert!(
        reconciliation
            .problems
            .contains(&"not-run-missing: no line for the cause no adapter for parse".to_string())
    );
    assert!(reconciliation.problems.contains(
        &"not-run-wrong is not run: no adapter for parse; set its reason to \"not run: no adapter for parse\""
            .to_string()
    ));
    assert!(
        reconciliation
            .problems
            .contains(&"ghost is not a case of the pinned corpus".to_string())
    );
    assert!(
        !reconciliation
            .problems
            .iter()
            .any(|problem| problem.contains("unselected"))
    );
}

/// Runs the corpus and reconciles it with the file and the record.
///
/// A missing archive is a failure, never a skip. A full run writes the results
/// file and compares the `corpus` member of the record. A run selected by
/// `OSCAL_CORPUS_CASES` does neither.
/// spec: VER-007, SRF-018.01, SRF-019
#[test]
fn corpus_matches_the_record() {
    run_corpus_serial();
}

#[test]
fn select_accepts_absent_input_form_and_known_fields() {
    let adapters = [(
        "parse",
        adapter(&["bytes"], &["expected", "expected-category"]),
    )];
    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","expected":"expected/x","expected-category":"parse-error"}"#,
    );
    let case = Case::new(&value).unwrap();
    let selected = select(&case, false, &adapters).unwrap();
    assert!(std::ptr::eq(selected, &adapters[0].1));
}

#[test]
fn select_applies_the_first_matching_rule() {
    let value = parse_value(
        r#"{"id":"x/y","operation":"unknown-op","input-form":"file","yaml":true,"expected-bogus":1}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "the binding offers no YAML"
    );

    let value = parse_value(r#"{"id":"x/y","operation":"unknown-op","yaml":false}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, true, &[]).unwrap_err(),
        "the binding offers YAML"
    );

    let value = parse_value(
        r#"{"id":"x/y","operation":"unknown-op","input-form":"file","expected-bogus":1}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "unknown operation unknown-op"
    );

    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"file","expected-bogus":1}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "unknown input-form file"
    );

    let value =
        parse_value(r#"{"id":"parse/x","operation":"parse","expected-z":1,"expected-a":2}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "unknown field expected-z"
    );

    let adapters = [("parse", adapter(&["path"], &[]))];
    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-category":"parse-error"}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &adapters).unwrap_err(),
        "the adapter of parse does not support input-form bytes"
    );

    let adapters = [("parse", adapter(&["bytes"], &["expected-valid"]))];
    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-uuid":"u","expected-valid":true}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &adapters).unwrap_err(),
        "the adapter of parse does not support expected-uuid"
    );
}

#[test]
fn expected_failures_parse_trims_and_collects_problems() {
    let parsed = parse_expected_failures("# comment\r\nparse/x   accepted defect  \r\n").unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "parse/x");
    assert_eq!(parsed[0].reason, "accepted defect");
    assert_eq!(parsed[0].line, 2);

    let problems =
        parse_expected_failures("one\n two   \nthree  reason\nthree again\n").unwrap_err();
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems[0].contains("line 1"), "{}", problems[0]);
    assert!(problems[1].contains("line 2"), "{}", problems[1]);
    assert!(
        problems[2].contains("line 4") && problems[2].contains("first on line 3"),
        "{}",
        problems[2]
    );
}

#[test]
fn load_expected_failures_treats_a_missing_file_as_empty() {
    let root = temp_dir("expected-failures");
    let missing = root.join("missing.txt");
    assert!(load_expected_failures(&missing).is_empty());

    let present = root.join("expected-failures.txt");
    fs::write(&present, "parse/x accepted defect\n")
        .expect("the expected-failures file is written");
    let failures = load_expected_failures(&present);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].id, "parse/x");
    assert_eq!(failures[0].reason, "accepted defect");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failure_message_lists_problems_then_missing_lines() {
    let reconciliation = Reconciliation {
        problems: vec!["first problem".to_string(), "second problem".to_string()],
        missing: vec![
            "parse/a not run: no adapter for parse".to_string(),
            "parse/b not run: no adapter for parse".to_string(),
        ],
        ..Reconciliation::default()
    };
    assert_eq!(
        reconciliation.failure_message(),
        "first problem\nsecond problem\nadd these lines to conformance/expected-failures.txt:\nparse/a not run: no adapter for parse\nparse/b not run: no adapter for parse"
    );

    let reconciliation = Reconciliation {
        problems: vec!["first problem".to_string()],
        ..Reconciliation::default()
    };
    assert_eq!(reconciliation.failure_message(), "first problem");

    let reconciliation = Reconciliation {
        missing: vec!["parse/a not run: no adapter for parse".to_string()],
        ..Reconciliation::default()
    };
    assert_eq!(
        reconciliation.failure_message(),
        "add these lines to conformance/expected-failures.txt:\nparse/a not run: no adapter for parse"
    );
}

#[test]
fn offers_yaml_reads_the_record_status() {
    let record_path = Path::new("/repo/openspec/traceability.json");
    for (status, expected) in [("not-offered", false), ("implemented", true)] {
        let record = parse_value(&format!(r#"{{"requirements":{{"YML-002":"{status}"}}}}"#));
        assert_eq!(offers_yaml(&record, record_path), expected);
    }

    for text in [
        r#"{}"#,
        r#"{"requirements":{}}"#,
        r#"{"requirements":{"YML-002":1}}"#,
    ] {
        let record = parse_value(text);
        let payload = panic::catch_unwind(AssertUnwindSafe(|| offers_yaml(&record, record_path)))
            .unwrap_err();
        let message = panic_message(payload);
        assert!(
            message.contains("openspec/traceability.json") && message.contains("YML-002"),
            "{message}"
        );
    }
}

#[test]
fn read_cases_validates_the_index_and_unique_ids() {
    let path = format!("corpus/{OSCAL_RELEASE}/cases.json");
    let index = parse_value(&format!(
        r#"{{"oscal-release":"{OSCAL_RELEASE}","cases":[{{"id":"parse/a","operation":"parse"}},{{"id":"parse/b","operation":"parse"}}]}}"#
    ));
    let cases = read_cases(&index, &path);
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0].id, "parse/a");
    assert_eq!(cases[1].id, "parse/b");

    let bad_indexes = [
        ("[]".to_string(), "is not an object".to_string()),
        ("{}".to_string(), "has no string oscal-release".to_string()),
        (
            r#"{"oscal-release":"0.0.0","cases":[]}"#.to_string(),
            format!("has oscal-release 0.0.0, expected {OSCAL_RELEASE}"),
        ),
        (
            format!(r#"{{"oscal-release":"{OSCAL_RELEASE}"}}"#),
            "has no array cases".to_string(),
        ),
        (
            format!(r#"{{"oscal-release":"{OSCAL_RELEASE}","cases":[1]}}"#),
            "a case is not an object".to_string(),
        ),
        (
            format!(
                r#"{{"oscal-release":"{OSCAL_RELEASE}","cases":[{{"id":"parse/x","operation":"parse"}},{{"id":"parse/x","operation":"parse"}}]}}"#
            ),
            "two cases have the id parse/x".to_string(),
        ),
    ];
    for (text, wanted) in bad_indexes {
        let index = parse_value(&text);
        let payload =
            panic::catch_unwind(AssertUnwindSafe(|| read_cases(&index, &path))).unwrap_err();
        let message = panic_message(payload);
        assert!(message.starts_with(&path), "{message}");
        assert!(message.contains(&wanted), "{message}");
    }
}

#[test]
fn read_record_accepts_json_and_names_a_bad_record() {
    let root = temp_dir("read-record");
    let directory = root.join("openspec");
    fs::create_dir_all(&directory).expect("the record directory is created");
    let record_path = directory.join("traceability.json");

    fs::write(&record_path, r#"{"pin":{}}"#).expect("the record is written");
    let (actual_path, value) = read_record(&root);
    assert_eq!(actual_path, record_path);
    assert!(matches!(value, Value::Object(_)));

    fs::write(&record_path, "{").expect("the bad record is written");
    let payload = panic::catch_unwind(AssertUnwindSafe(|| read_record(&root))).unwrap_err();
    let message = panic_message(payload);
    assert!(
        message.starts_with(&format!("{}: ", record_path.display())),
        "{message}"
    );

    fs::remove_file(&record_path).expect("the record is removed");
    let payload = panic::catch_unwind(AssertUnwindSafe(|| read_record(&root))).unwrap_err();
    let message = panic_message(payload);
    assert!(
        message.starts_with(&format!("{} cannot be read: ", record_path.display())),
        "{message}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn write_results_writes_canonical_json_in_case_order() {
    let root = temp_dir("write-results");
    let reconciliation = Reconciliation {
        expected: vec!["parse/b".to_string(), "parse/a".to_string()],
        failed: vec!["build/x".to_string()],
        ..Reconciliation::default()
    };
    write_results(&root, &reconciliation);
    let text = fs::read_to_string(root.join(RESULTS)).expect("the results file is read");
    assert_eq!(
        text,
        "{\"expected\":[\"parse/b\",\"parse/a\"],\"failed\":[\"build/x\"]}\n"
    );

    let blocked = temp_dir("write-results-blocked");
    fs::write(blocked.join("target"), b"not a directory").expect("the blocking file is written");
    let payload = panic::catch_unwind(AssertUnwindSafe(|| {
        write_results(&blocked, &reconciliation)
    }))
    .unwrap_err();
    let message = panic_message(payload);
    assert!(
        message.contains(&blocked.join("target").display().to_string())
            && message.contains("cannot be created"),
        "{message}"
    );

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&blocked);
}

#[test]
fn compare_record_accepts_member_order_and_reports_drift() {
    let root = temp_dir("compare-record");
    let reconciliation = Reconciliation {
        expected: vec!["parse/a".to_string(), "parse/b".to_string()],
        ..Reconciliation::default()
    };
    let record =
        parse_value(r#"{"corpus":{"failed":[],"expected":["parse/a","parse/b"],"cases":2}}"#);
    compare_record(&root, &record, 2, &reconciliation);

    let reordered =
        parse_value(r#"{"corpus":{"cases":2,"expected":["parse/b","parse/a"],"failed":[]}}"#);
    let payload = panic::catch_unwind(AssertUnwindSafe(|| {
        compare_record(&root, &reordered, 2, &reconciliation)
    }))
    .unwrap_err();
    let message = panic_message(payload);
    assert!(message.contains("is out of date"), "{message}");
    assert!(
        message.contains(r#"record: {"cases":2,"expected":["parse/b","parse/a"],"failed":[]}"#),
        "{message}"
    );
    assert!(
        message.contains(r#"run: {"cases":2,"expected":["parse/a","parse/b"],"failed":[]}"#),
        "{message}"
    );

    let wrong_count =
        parse_value(r#"{"corpus":{"cases":3,"expected":["parse/a","parse/b"],"failed":[]}}"#);
    let payload = panic::catch_unwind(AssertUnwindSafe(|| {
        compare_record(&root, &wrong_count, 2, &reconciliation)
    }))
    .unwrap_err();
    let message = panic_message(payload);
    assert!(message.contains("is out of date"), "{message}");
    assert!(message.contains(r#"record: {"cases":3,"#), "{message}");

    let missing = parse_value("{}");
    let payload = panic::catch_unwind(AssertUnwindSafe(|| {
        compare_record(&root, &missing, 2, &reconciliation)
    }))
    .unwrap_err();
    let message = panic_message(payload);
    assert!(message.contains("\nrecord: missing\nrun: "), "{message}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn corpus_filtered_run_skips_the_record() {
    let output = run_corpus_child("parse-file/");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let stdout = stdout(&output);
    assert!(
        stdout.contains(
            "corpus: 2 cases, 2 passed, 0 failed, 0 expected failures, 0 not run (filter parse-file/)"
        ),
        "{stdout}"
    );
}

#[test]
fn corpus_filter_without_a_match_fails() {
    let output = run_corpus_child("no-such-case");
    assert_eq!(
        output.status.code(),
        Some(101),
        "stdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let stderr = stderr(&output);
    assert!(
        stderr.contains("no case id starts with no-such-case"),
        "{stderr}"
    );
}

/// The entry point of a corpus run in a child process.
///
/// The parent tests set `OSCAL_CORPUS_CASES` only in the child, so the filter
/// cannot race another test that reads the environment of this process.
#[test]
#[ignore = "run as a child process by the filter tests"]
fn corpus_filter_child() {
    run_corpus_serial();
}

/// The case-member readers reject missing and wrongly shaped members.
#[test]
fn input_readers_reject_malformed_members() {
    with_case(r#"{"id":"x/y","operation":"parse"}"#, |case| {
        assert_eq!(
            input::string(case, "input").unwrap_err(),
            "x/y: input is not a string"
        );
        assert_eq!(
            input::strings(case, "expected-locations").unwrap_err(),
            "x/y: expected-locations is not an array of strings"
        );
        assert_eq!(
            input::integer(case, "expected-min-failures").unwrap_err(),
            "x/y: expected-min-failures is not a non-negative integer"
        );
        assert_eq!(
            input::boolean(case, "expected-valid").unwrap_err(),
            "x/y: expected-valid is not a boolean"
        );
        assert!(
            input::departures(case, "expected-departures")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            input::version_property(case, "expected-version-property").unwrap(),
            None
        );
        assert_eq!(
            input::expected_category(case).unwrap_err(),
            "x/y: expected-category is not a string"
        );
    });

    with_case(
        r#"{"id":"x/y","operation":"parse","input":1,"expected-locations":["a",1],"expected-min-failures":-1,"expected-departures":{},"expected-version-property":1,"expected-valid":1}"#,
        |case| {
            assert_eq!(
                input::string(case, "input").unwrap_err(),
                "x/y: input is not a string"
            );
            assert_eq!(
                input::boolean(case, "expected-valid").unwrap_err(),
                "x/y: expected-valid is not a boolean"
            );
            assert_eq!(
                input::strings(case, "expected-locations").unwrap_err(),
                "x/y: expected-locations is not an array of strings"
            );
            assert_eq!(
                input::integer(case, "expected-min-failures").unwrap_err(),
                "x/y: expected-min-failures is not a non-negative integer"
            );
            assert_eq!(
                input::departures(case, "expected-departures").unwrap_err(),
                "x/y: expected-departures is not an array"
            );
            assert_eq!(
                input::version_property(case, "expected-version-property").unwrap_err(),
                "x/y: expected-version-property is neither null nor an object"
            );
        },
    );

    for (text, wanted) in [
        (
            r#"{"id":"x/y","operation":"parse","expected-departures":[1]}"#,
            "x/y: expected-departures has a non-object item",
        ),
        (
            r#"{"id":"x/y","operation":"parse","expected-departures":[{}]}"#,
            "x/y: expected-departures has an item without a string location",
        ),
        (
            r#"{"id":"x/y","operation":"parse","expected-departures":[{"location":"x"}]}"#,
            "x/y: expected-departures has an item without a string departure",
        ),
    ] {
        with_case(text, |case| {
            assert_eq!(
                input::departures(case, "expected-departures").unwrap_err(),
                wanted
            );
        });
    }

    with_case(
        r#"{"id":"x/y","operation":"parse","expected-version-property":{"declared":"1"}}"#,
        |case| {
            assert_eq!(
                input::version_property(case, "expected-version-property").unwrap_err(),
                "x/y: expected-version-property has no string release"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"parse","expected-category":"limit-exceeded"}"#,
        |case| {
            assert_eq!(
                input::expected_category(case).unwrap_err(),
                "x/y: unknown category limit-exceeded"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"parse","input":"in","expected-locations":["a","b"],"expected-min-failures":2,"expected-departures":[{"location":"a","departure":"D-001"}],"expected-version-property":{"declared":"1.2.2","release":"1.2.3"},"expected-category":"parse-error","expected-valid":true}"#,
        |case| {
            assert_eq!(input::string(case, "input").unwrap(), "in");
            assert!(input::boolean(case, "expected-valid").unwrap());
            assert_eq!(
                input::strings(case, "expected-locations").unwrap(),
                vec!["a", "b"]
            );
            assert_eq!(input::integer(case, "expected-min-failures").unwrap(), 2);
            assert_eq!(
                input::departures(case, "expected-departures").unwrap(),
                vec![("a", "D-001")]
            );
            assert_eq!(
                input::version_property(case, "expected-version-property").unwrap(),
                Some(("1.2.2", "1.2.3"))
            );
            assert_eq!(input::expected_category(case).unwrap(), Category::Parse);
        },
    );
}

/// The constraint reader rejects missing and wrongly shaped members.
#[test]
fn constraint_reader_rejects_malformed_members() {
    with_case(r#"{"id":"x/y","operation":"parse"}"#, |case| {
        assert!(
            input::constraints(case, "expected-constraints")
                .unwrap()
                .is_empty()
        );
    });

    let malformed = [
        ("{}", "is not an array"),
        ("[1]", "has a non-object item"),
        ("[{}]", "has an item without a string id"),
        (r#"[{"id":"x"}]"#, "has an item without a string location"),
        (
            r#"[{"id":"x","location":"$","departure":1}]"#,
            "has an item with a non-string departure",
        ),
    ];
    for (value, reason) in malformed {
        let text = format!(r#"{{"id":"x/y","operation":"parse","expected-constraints":{value}}}"#);
        with_case(&text, |case| {
            assert_eq!(
                input::constraints(case, "expected-constraints").unwrap_err(),
                format!("x/y: expected-constraints {reason}")
            );
        });
    }

    with_case(
        r#"{"id":"x/y","operation":"parse","expected-constraints":[{"id":"x","location":"$"},{"id":"y","location":"$[0]","departure":"D-007"}]}"#,
        |case| {
            assert_eq!(
                input::constraints(case, "expected-constraints").unwrap(),
                vec![("x", "$", None), ("y", "$[0]", Some("D-007"))]
            );
        },
    );
}

/// The input readers report a missing archive file, a non-UTF-8 input and an
/// unknown typed document key.
#[test]
fn input_readers_report_missing_and_non_text_inputs() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    with_case(
        r#"{"id":"x/y","operation":"parse","input":"documents/does-not-exist.json"}"#,
        |case| {
            assert_eq!(
                input::bytes(case, &archive).unwrap_err(),
                "x/y: the archive has no corpus/1.2.3/documents/does-not-exist.json"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"parse","input":"documents/invalid/invalid-utf8.json"}"#,
        |case| {
            assert_eq!(
                input::text(case, &archive).unwrap_err(),
                "x/y: the input is not UTF-8 text"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"parse","input":"documents/valid/catalog.json"}"#,
        |case| {
            assert!(!input::bytes(case, &archive).unwrap().is_empty());
            assert!(input::text(case, &archive).unwrap().contains("\"catalog\""));
        },
    );

    assert_eq!(
        input::typed("unknown", "{}").unwrap_err(),
        "unknown document type unknown"
    );
    assert!(
        input::typed("catalog", "{}")
            .expect("the key is known")
            .is_err()
    );
}

/// The parse adapter reports the first difference of a case.
#[test]
fn parse_adapter_reports_mismatches() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/success","operation":"parse","input":"documents/valid/catalog.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the parse succeeds"), "{error}");

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/min","operation":"parse","input":"documents/invalid/two-failures.json","expected-category":"parse-error","expected-min-failures":3}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("2 entries are fewer than 3"), "{error}");

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/max","operation":"parse","input":"documents/invalid/two-failures.json","expected-category":"parse-error","expected-max-failures":1}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("2 entries are more than 1"), "{error}");

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/locations","operation":"parse","input":"documents/invalid/two-failures.json","expected-category":"parse-error","expected-locations":["$['catalog']"]}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("locations") && error.contains("differ from"),
        "{error}"
    );

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/departures","operation":"parse","input":"documents/invalid/datetime-two-digit-year.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("departures") && error.contains("D-012"),
        "{error}"
    );

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/version","operation":"parse","input":"documents/invalid/oscal-version-earlier-unknown-field.json","expected-category":"parse-error","expected-version-property":null}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("version property") && error.contains("differs from"),
        "{error}"
    );

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/category","operation":"parse","input":"documents/invalid/two-failures.json","expected-category":"limit-exceeded"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("unknown category limit-exceeded"), "{error}");

    for case in [
        r#"{"id":"parse/constraints","operation":"parse","input":"documents/invalid/constraints/oscal-control-prop-name.json","expected-category":"parse-error","expected-constraints":[{"id":"oscal-control-prop-name","location":"$['catalog']['controls'][0]['props'][0]['name']"}]}"#,
        r#"{"id":"parse/constraint-departure","operation":"parse","input":"documents/invalid/constraints/oscal-system-implementation-component-depends-on-link-index.json","expected-category":"parse-error","expected-constraints":[{"id":"oscal-system-implementation-component-depends-on-link-index","location":"$['system-security-plan']['system-implementation']['components'][0]['links'][0]"}]}"#,
    ] {
        let error = run_adapter("parse", case, &archive).unwrap_err();
        assert!(
            error.contains("constraints") && error.contains("differ from"),
            "{error}"
        );
    }
}

/// Without expected constraints, the parse adapter accepts entries with no
/// departure and rejects an entry that carries one.
#[test]
fn parse_adapter_checks_constraint_entries_without_an_expected_list() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let result = run_adapter(
        "parse",
        r#"{"id":"parse/no-departures","operation":"parse","input":"documents/invalid/constraints/oscal-control-prop-name.json","expected-category":"parse-error"}"#,
        &archive,
    );
    assert_eq!(result, Ok(()));

    let error = run_adapter(
        "parse",
        r#"{"id":"parse/unexpected-departure","operation":"parse","input":"documents/invalid/constraints/oscal-system-implementation-component-depends-on-link-index.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the constraint entry at") && error.contains("has a departure"),
        "{error}"
    );
}

/// The round-trip adapter reports the first failure of a case.
#[test]
fn round_trip_adapter_reports_failures() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/invalid","operation":"round-trip","input":"documents/invalid/not-json.json","document-type":"catalog","expected":"expected/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the validity check rejects the input"),
        "{error}"
    );

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/form","operation":"round-trip","input":"documents/valid/catalog.json","input-form":"text","document-type":"catalog","expected":"expected/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("does not support input-form text"),
        "{error}"
    );

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/typed","operation":"round-trip","input":"documents/valid/catalog.json","document-type":"profile","expected":"expected/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the typed parse fails"), "{error}");

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/missing-expected","operation":"round-trip","input":"documents/valid/catalog.json","document-type":"catalog"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("expected is not a string"), "{error}");

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/no-file","operation":"round-trip","input":"documents/valid/catalog.json","document-type":"catalog","expected":"expected/does-not-exist.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the archive has no corpus/1.2.3/expected/does-not-exist.json"),
        "{error}"
    );

    let error = run_adapter(
        "round-trip",
        r#"{"id":"round-trip/different","operation":"round-trip","input":"documents/valid/catalog.json","document-type":"catalog","expected":"documents/valid/profile.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the serialized document differs from documents/valid/profile.json"),
        "{error}"
    );
}

/// The typed parse adapter reports the first failure of a case.
#[test]
fn parse_typed_adapter_reports_failures() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "parse-typed",
        r#"{"id":"parse-typed/accepts","operation":"parse-typed","input":"documents/valid/catalog.json","document-type":"catalog","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the typed parser accepts the document"),
        "{error}"
    );

    let error = run_adapter(
        "parse-typed",
        r#"{"id":"parse-typed/key","operation":"parse-typed","input":"documents/valid/catalog.json","document-type":"x","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("unknown document type x"), "{error}");

    let error = run_adapter(
        "parse-typed",
        r#"{"id":"parse-typed/utf8","operation":"parse-typed","input":"documents/invalid/invalid-utf8.json","document-type":"catalog","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the input is not UTF-8 text"), "{error}");

    let error = run_adapter(
        "parse-typed",
        r#"{"id":"parse-typed/category","operation":"parse-typed","input":"documents/valid/profile.json","document-type":"catalog","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the category is DocumentTypeMismatch, expected Parse"),
        "{error}"
    );
}

/// The file parse adapter reports the first failure of a case.
#[test]
fn parse_file_adapter_reports_failures() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "parse-file",
        r#"{"id":"parse-file/success","operation":"parse-file","input":"documents/valid/catalog.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the file parse succeeds"), "{error}");

    let error = run_adapter(
        "parse-file",
        r#"{"id":"parse-file/category","operation":"parse-file","input":"documents/does-not-exist.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the category is NotFound, expected Parse"),
        "{error}"
    );

    let _ = fs::remove_dir_all(input::inputs_dir());
}

/// The facade adapter reports the first failure of a case.
#[test]
fn facade_adapter_reports_failures() {
    let _guard = lock_inputs();
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/form","operation":"facade","input-form":"text"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("does not support input-form text"),
        "{error}"
    );

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/invalid","operation":"facade","input":"documents/invalid/not-json.json","expected":"expected/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the facade construction fails"), "{error}");

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/category","operation":"facade","input":"documents/invalid/not-json.json","expected-category":"not-found"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the category is Parse, expected NotFound"),
        "{error}"
    );

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/accepts","operation":"facade","input":"documents/valid/catalog.json","expected-category":"access-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the facade construction succeeds"),
        "{error}"
    );

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/path-category","operation":"facade","input":"documents/does-not-exist.json","input-form":"path","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the category is NotFound, expected Parse"),
        "{error}"
    );

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/expected","operation":"facade","input":"documents/valid/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("expected is not a string"), "{error}");

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/no-file","operation":"facade","input":"documents/valid/catalog.json","expected":"expected/does-not-exist.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the archive has no corpus/1.2.3/expected/does-not-exist.json"),
        "{error}"
    );

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/not-json","operation":"facade","input":"documents/valid/catalog.json","expected":"documents/README.md"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the expected file is not JSON"), "{error}");

    for (id, document_type) in [("facade/no-type", None), ("facade/bad-type", Some("1"))] {
        let document_type = document_type
            .map(|value| format!(r#","document-type":{value}"#))
            .unwrap_or_default();
        let text = format!(
            r#"{{"id":"{id}","operation":"facade","input":"documents/valid/catalog.json","expected":"expected/catalog.json"{document_type}}}"#
        );
        let error = run_adapter("facade", &text, &archive).unwrap_err();
        assert!(error.contains("document-type is not a string"), "{error}");
    }

    let error = run_adapter(
        "facade",
        r#"{"id":"facade/no-body","operation":"facade","input":"documents/valid/catalog.json","document-type":"profile","expected":"expected/catalog.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the expected document has no profile body"),
        "{error}"
    );

    let _ = fs::remove_dir_all(input::inputs_dir());
}

/// The assessment-period adapter reports the first failure of a case.
#[test]
fn assessment_period_adapter_reports_failures() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/parse","operation":"assessment-period","input":"documents/invalid/not-json.json","expected-period":{"start":null,"end":null}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the parse fails"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/accepts","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-category":"access-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the assessment period succeeds"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/category","operation":"assessment-period","input":"documents/valid/catalog.json","expected-category":"parse-error"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the category is Access, expected Parse"),
        "{error}"
    );

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/missing","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json"}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("expected-period is missing"), "{error}");

    for (id, expected_period) in [
        ("assessment-period/shape", "1"),
        ("assessment-period/empty", "{}"),
    ] {
        let text = format!(
            r#"{{"id":"{id}","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{expected_period}}}"#
        );
        let error = run_adapter("assessment-period", &text, &archive).unwrap_err();
        assert!(error.contains("expected-period has no start"), "{error}");
    }

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/start-empty","operation":"assessment-period","input":"documents/valid/assessment-plan-at-frequency.json","expected-period":{"start":"2026-01-01T00:00:00Z","end":null}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the start is empty"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/start-null","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":null,"end":null}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the start has a value, expected Null"),
        "{error}"
    );

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/start-type","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":1,"end":"2026-03-31T23:59:59Z"}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the start has a value"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/start-text","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":"2026-01-15T08:00:01Z","end":"2026-03-31T23:59:59Z"}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the start is 2026-01-15T08:00:00Z, expected 2026-01-15T08:00:01Z"),
        "{error}"
    );

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/no-end","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":"2026-01-15T08:00:00Z"}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("expected-period has no end"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/end-empty","operation":"assessment-period","input":"documents/valid/assessment-plan-at-frequency.json","expected-period":{"start":null,"end":"2026-01-01T00:00:00Z"}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(error.contains("the end is empty"), "{error}");

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/end-null","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":"2026-01-15T08:00:00Z","end":null}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the end has a value, expected Null"),
        "{error}"
    );

    let error = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/end-text","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":"2026-01-15T08:00:00Z","end":"2026-03-31T23:59:58Z"}}"#,
        &archive,
    )
    .unwrap_err();
    assert!(
        error.contains("the end is 2026-03-31T23:59:59Z, expected 2026-03-31T23:59:58Z"),
        "{error}"
    );

    let result = run_adapter(
        "assessment-period",
        r#"{"id":"assessment-period/ok","operation":"assessment-period","input":"documents/valid/assessment-plan-timing-kinds.json","expected-period":{"start":"2026-01-15T08:00:00Z","end":"2026-03-31T23:59:59Z"}}"#,
        &archive,
    );
    assert!(result.is_ok(), "{result:?}");
}

/// The shared canonical reader returns canonical JSON and names bad input.
#[test]
fn canonical_reader_reports_bad_json_and_numbers() {
    assert_eq!(
        input::canonical(br#"{"b":1,"a":2}"#).expect("the JSON is canonicalizable"),
        r#"{"a":2,"b":1}"#
    );

    let error = input::canonical(b"not json").unwrap_err();
    assert!(error.starts_with("the output is not JSON:"), "{error}");

    let error = input::canonical(b"[1e400]").unwrap_err();
    assert!(
        error.starts_with("the output has no canonical form:"),
        "{error}"
    );
    assert!(error.contains("1e400"), "{error}");
}

/// The typed report adapter dispatches each document-type key to its typed
/// report form.
///
/// spec: PRS-031.10
#[test]
fn typed_report_adapter_dispatches_each_document_type() {
    let archive = crate::v1::pattern::tests::pinned_archive();
    for key in [
        "assessment-plan",
        "assessment-results",
        "catalog",
        "component-definition",
        "mapping-collection",
        "plan-of-action-and-milestones",
        "profile",
        "system-security-plan",
    ] {
        let path = format!(
            "corpus/{}/documents/valid/{key}.json",
            crate::v1::OSCAL_RELEASE
        );
        let bytes = archive
            .file(&path)
            .unwrap_or_else(|| panic!("the archive has no {path}"));
        let text = std::str::from_utf8(bytes).expect("the corpus document is UTF-8");
        let expected = input::typed(key, text)
            .expect("the key is known")
            .expect("the typed parser accepts its document type");
        let (actual, entries) = input::typed_report(key, text)
            .expect("the key is known")
            .expect("the typed report accepts its document type");
        assert_eq!(
            input::canonical(&actual).expect("the report document is JSON"),
            input::canonical(&expected).expect("the parsed document is JSON"),
            "{key}"
        );
        assert!(entries.is_empty(), "{key}");
    }

    let error = input::typed_report("unknown", "{}").expect_err("the key is unknown");
    assert_eq!(error, "unknown document type unknown");
}

/// The report adapter rejects an input form that it does not support.
#[test]
fn report_adapter_rejects_unsupported_input_form() {
    let archive = crate::v1::pattern::tests::pinned_archive();
    let error = run_adapter(
        "parse-report",
        r#"{"id":"synthetic/report-form","operation":"parse-report","input":"documents/valid/catalog.json","input-form":"text","expected":"expected/catalog.json","expected-constraints":[]}"#,
        &archive,
    )
    .expect_err("the adapter does not support text input form");
    assert!(
        error.contains("the adapter does not support input-form text"),
        "{error}"
    );
}

/// The report adapter rejects an entry that has no identifier.
#[test]
fn report_adapter_rejects_an_entry_without_an_id() {
    let archive = crate::v1::pattern::tests::pinned_archive();
    let text = r#"{"id":"synthetic/no-entry-id","operation":"parse-report","input":"documents/valid/catalog.json","expected":"expected/catalog.json","expected-constraints":[]}"#;
    with_case(text, |case| {
        let result = Ok((
            Vec::new(),
            vec![crate::v1::Entry::new("$", "an entry without an id")],
        ));
        let error = input::check_report(case, &archive, result).expect_err("the entry has no id");
        assert_eq!(error, "synthetic/no-entry-id: the entry at $ has no id");
    });
}

/// The resolver reader accepts each answer form and reports malformed members.
#[test]
fn resolver_reader_handles_valid_and_malformed_entries() {
    let archive = crate::v1::pattern::tests::pinned_archive();
    let catalog = archive
        .file("corpus/1.2.3/documents/valid/catalog.json")
        .expect("the archive has the catalog");

    with_case(
        r#"{"id":"x/y","operation":"resolve-import","resolver":{"https://example.org/a":{"input":"documents/valid/catalog.json"},"https://example.org/b":{"input":"documents/valid/catalog.json","retrieval-uri":"https://example.org/v2/catalog.json"},"https://example.org/c":{"category":"not-found"},"https://example.org/d":{"category":"read-error"},"https://example.org/e":{"input":"documents/valid/catalog.json","category":"read-error"}}}"#,
        |case| {
            let table = input::resolver(case, &archive).expect("the resolver object is read");
            assert_eq!(table.len(), 5);
            match &table[0].1 {
                Ok(ResolverReply::Bytes(bytes, retrieval_uri)) => {
                    assert_eq!(bytes, catalog);
                    assert_eq!(retrieval_uri, "https://example.org/a");
                }
                other => panic!("unexpected entry: {other:?}"),
            }
            match &table[1].1 {
                Ok(ResolverReply::Bytes(_, retrieval_uri)) => {
                    assert_eq!(retrieval_uri, "https://example.org/v2/catalog.json");
                }
                other => panic!("unexpected entry: {other:?}"),
            }
            assert!(matches!(table[2].1, Ok(ResolverReply::NotFound)));
            assert!(matches!(table[3].1, Ok(ResolverReply::Read)));
            assert!(
                matches!(table[4].1, Ok(ResolverReply::Bytes(_, _))),
                "an input member takes precedence over a category member"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"resolve-import","resolver":[]}"#,
        |case| {
            assert_eq!(
                input::resolver(case, &archive).unwrap_err(),
                "x/y: resolver is not an object"
            );
        },
    );

    with_case(
        r#"{"id":"x/y","operation":"resolve-import","resolver":{"https://example.org/non-object":1,"https://example.org/input-number":{"input":1},"https://example.org/missing":{"input":"documents/does-not-exist.json"},"https://example.org/retrieval":{"input":"documents/valid/catalog.json","retrieval-uri":1},"https://example.org/category-number":{"category":1},"https://example.org/category-unknown":{"category":"other"},"https://example.org/neither":{}}}"#,
        |case| {
            let table = input::resolver(case, &archive).expect("entry errors stay in the table");
            assert_eq!(table.len(), 7);
            for (uri, wanted) in [
                ("https://example.org/non-object", "is not an object"),
                ("https://example.org/input-number", "has no string input"),
                (
                    "https://example.org/missing",
                    "the archive has no corpus/1.2.3/documents/does-not-exist.json",
                ),
                (
                    "https://example.org/retrieval",
                    "has no string retrieval-uri",
                ),
                (
                    "https://example.org/category-number",
                    "has no string category",
                ),
                ("https://example.org/category-unknown", "has category other"),
                (
                    "https://example.org/neither",
                    "has neither input nor category",
                ),
            ] {
                let (_, result) = table
                    .iter()
                    .find(|(candidate, _)| candidate == uri)
                    .expect("the entry exists");
                let error = result.as_ref().unwrap_err();
                assert!(error.contains(wanted), "{error}");
            }
        },
    );
}

/// The adapter reports a malformed resolver entry after the operation requests it.
#[test]
fn resolve_import_adapter_reports_malformed_resolver_entries() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-malformed-entry","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":1},"expected-category":"not-found","expected-requests":["https://example.org/c/catalog.json"]}"#,
        &archive,
    )
    .expect_err("the requested malformed entry is reported");
    assert!(
        message.contains("the resolver entry https://example.org/c/catalog.json is not an object"),
        "{message}"
    );

    run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-unused-malformed-entry","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":{"input":"documents/valid/catalog.json"},"https://example.org/unused":1},"expected":"expected/catalog.json","expected-base-uri":"https://example.org/c/catalog.json","expected-requests":["https://example.org/c/catalog.json"]}"#,
        &archive,
    )
    .expect("an unused malformed entry does not fail the case");
}

/// The adapter rejects malformed base URI members.
#[test]
fn resolve_import_adapter_checks_malformed_base_uri_members() {
    let archive = crate::v1::pattern::tests::pinned_archive();

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-base-uri-type","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","base-uri":1,"resolver":{},"expected-category":"reference-error","expected-requests":[]}"#,
        &archive,
    )
    .expect_err("base-uri must be a string");
    assert!(message.contains("base-uri is not a string"), "{message}");

    let message = run_adapter(
        "resolve-import",
        r#"{"id":"synthetic/resolve-expected-base-type","operation":"resolve-import","input":"documents/resolution/profile-hrefs.json","reference":"$['profile']['imports'][0]['href']","resolver":{"https://example.org/c/catalog.json":{"input":"documents/valid/catalog.json"}},"expected":"expected/catalog.json","expected-base-uri":1,"expected-requests":["https://example.org/c/catalog.json"]}"#,
        &archive,
    )
    .expect_err("expected-base-uri must be null or a string");
    assert!(
        message.contains("expected-base-uri is neither null nor a string"),
        "{message}"
    );

    with_case(r#"{"id":"x/y","operation":"resolve-import"}"#, |case| {
        assert_eq!(input::expected_base_uri(case).unwrap(), None)
    });
    with_case(
        r#"{"id":"x/y","operation":"resolve-import","expected-base-uri":null}"#,
        |case| assert_eq!(input::expected_base_uri(case).unwrap(), None),
    );
    with_case(
        r#"{"id":"x/y","operation":"resolve-import","expected-base-uri":"https://example.org/"}"#,
        |case| {
            assert_eq!(
                input::expected_base_uri(case).unwrap(),
                Some("https://example.org/")
            );
        },
    );
    with_case(
        r#"{"id":"x/y","operation":"resolve-import","expected-base-uri":1}"#,
        |case| {
            assert_eq!(
                input::expected_base_uri(case).unwrap_err(),
                "x/y: expected-base-uri is neither null nor a string"
            );
        },
    );
}
