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

//! Unit tests of the release checks.
//!
//! The manifests and result files are inline, so the tests do not read the
//! repository manifest, the corpus archive, or the results of a previous run.

use super::*;

/// A manifest whose package version is the release candidate.
const MANIFEST: &str = r#"[workspace]
members = ["xtask"]

[package]
name = "oscal-bindings"
version = "0.1.0-rc.1"
edition.workspace = true

[dependencies]
ryu-js = "1.0.4"
"#;

/// A tag with the package version continues to the checks (REL-001.01).
#[test]
fn check_tag_accepts_the_package_version() {
    assert_eq!(
        check_tag("v0.1.0-rc.1", MANIFEST).expect("the tag matches"),
        "0.1.0-rc.1"
    );
}

/// A tag without `v` fails before the manifest is read (REL-001.02).
#[test]
fn check_tag_rejects_a_tag_without_v() {
    let error = check_tag("0.1.0-rc.1", "").expect_err("the tag has no v");
    assert_eq!(error, "the tag 0.1.0-rc.1 does not start with v");
}

/// A manifest without a literal package version fails.
#[test]
fn check_tag_rejects_a_manifest_without_a_package_version() {
    for manifest in [
        "",
        "[package]\nversion.workspace = true\n",
        "[package]\n[dependencies]\nversion = \"1.2.3\"\n",
        "[package]\nversion = \"1.2.3\n",
    ] {
        let error = check_tag("v1.2.3", manifest).expect_err("the version is absent");
        assert_eq!(error, "Cargo.toml has no package version", "{manifest}");
    }
}

/// A tag with another version names both values (REL-001.02).
#[test]
fn check_tag_rejects_another_package_version() {
    let error = check_tag("v0.1.0", MANIFEST).expect_err("the tag differs");
    assert_eq!(
        error,
        "the tag v0.1.0 is not v0.1.0-rc.1, the version of Cargo.toml"
    );
}

/// A version in a table before `[package]` is not the package version
/// (REL-001.01).
#[test]
fn check_tag_ignores_a_version_before_the_package_table() {
    let manifest = r#"[workspace.package]
version = "9.9.9"

[package]
name = "oscal-bindings"
version = "0.1.0-rc.1"
"#;
    assert_eq!(
        check_tag("v0.1.0-rc.1", manifest).expect("the tag matches"),
        "0.1.0-rc.1"
    );
    let error = check_tag("v9.9.9", manifest).expect_err("the tag differs");
    assert_eq!(
        error,
        "the tag v9.9.9 is not v0.1.0-rc.1, the version of Cargo.toml"
    );
}

/// A missing results file means that the corpus run did not finish
/// (REL-002.02).
///
/// spec: SRF-022.05
#[test]
fn check_results_rejects_a_missing_file() {
    let error = check_results(None).expect_err("the results file is missing");
    assert_eq!(
        error,
        "target/corpus-results.json is missing; the corpus run did not cover the corpus"
    );
}

/// Invalid JSON identifies the results file and gives the parser detail.
#[test]
fn check_results_rejects_invalid_json() {
    let error = check_results(Some("{not json")).expect_err("the result is invalid");
    assert!(
        error.starts_with("target/corpus-results.json is not a corpus result: "),
        "{error}"
    );
    assert!(error.contains("line 1 column"), "{error}");
}

/// A top-level JSON value that is not an object names the problem
/// (REL-002.02).
#[test]
fn check_results_rejects_a_non_object_result() {
    for text in ["[]", "null", "1", "\"result\""] {
        let error = check_results(Some(text)).expect_err("the result is not an object");
        assert_eq!(
            error,
            "target/corpus-results.json is not a corpus result: the top level is not an object",
            "{text}"
        );
    }
}

/// A missing or wrongly shaped member names the member (REL-002.02).
#[test]
fn check_results_rejects_a_member_that_is_not_an_array_of_strings() {
    for (text, member) in [
        ("{}", "expected"),
        (r#"{"failed":[]}"#, "expected"),
        (r#"{"expected":[]}"#, "failed"),
        (r#"{"expected":{},"failed":[]}"#, "expected"),
        (r#"{"expected":[],"failed":{}}"#, "failed"),
        (r#"{"expected":[1],"failed":[]}"#, "expected"),
        (r#"{"expected":[],"failed":[1]}"#, "failed"),
    ] {
        let error = check_results(Some(text)).expect_err("the member is invalid");
        assert_eq!(
            error,
            format!(
                "target/corpus-results.json is not a corpus result: {member} is not an array of strings"
            ),
            "{text}"
        );
    }
}

/// A failed case names each failed case and blocks publication (REL-002.01).
///
/// spec: SRF-022.02
#[test]
fn check_results_rejects_failed_cases() {
    let error = check_results(Some(
        r#"{"expected":["parse/a"],"failed":["round-trip/b","parse-file/c"]}"#,
    ))
    .expect_err("the run has failed cases");
    assert_eq!(
        error,
        "the corpus run failed 2 cases: round-trip/b, parse-file/c"
    );
}

/// A complete run with only expected failures continues to publication
/// (REL-002.03).
#[test]
fn check_results_accepts_expected_failures_and_no_failed_case() {
    let summary = check_results(Some(r#"{"expected":["parse/a","facade/b"],"failed":[]}"#))
        .expect("the run has no failed case");
    assert_eq!(summary, "corpus: 2 expected failures, no failed case");
}

/// A complete run with no case in either array is also a pass (REL-002.03).
#[test]
fn check_results_accepts_an_empty_corpus_result() {
    let summary =
        check_results(Some(r#"{"expected":[],"failed":[]}"#)).expect("the run has no failed case");
    assert_eq!(summary, "corpus: 0 expected failures, no failed case");
}
