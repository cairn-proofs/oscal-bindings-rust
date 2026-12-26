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

//! Unit tests of the status derivation.
//!
//! The tests use inline source text and a small index, so they need no archive.
//! The archive-backed tests are in this file below the unit tests.

use super::*;

use std::fs;
use std::path::Path;

use serde_json::Value;
/// Builds an index from `(id, capability, conditional)` entries and the
/// scenario headings of `(capability, spec text)` pairs.
fn index(entries: &[(&str, &str, bool)], specs: &[(&str, &str)]) -> Index {
    let requirements: Vec<String> = entries
        .iter()
        .map(|(id, capability, conditional)| {
            format!(r#"{{"id":"{id}","capability":"{capability}","conditional":{conditional}}}"#)
        })
        .collect();
    let json = format!(
        r#"{{"format":1,"requirements":[{}]}}"#,
        requirements.join(",")
    );
    let mut index = Index::from_json(&json).expect("the test index is valid");
    for (capability, text) in specs {
        index.add_spec(capability, text);
    }
    index
}

/// Scans `text` and returns the tests and the failures.
fn scan_text(text: &str, index: &Index) -> (Vec<Test>, Vec<String>) {
    let mut failures = Vec::new();
    let tests = scan("src/test.rs", text, index, &mut failures);
    (tests, failures)
}

/// Returns the cited identifiers of each test, in test order.
fn cited(tests: &[Test]) -> Vec<Vec<&str>> {
    tests
        .iter()
        .map(|test| {
            test.citations
                .iter()
                .map(|citation| citation.id.as_str())
                .collect()
        })
        .collect()
}

/// The name form cites a requirement, a scenario, and nothing for a token that
/// is not an index prefix.
#[test]
fn name_form_cites_requirements_and_scenarios() {
    let index = index(
        &[
            ("ERR-009", "error-model", false),
            ("ERR-017", "error-model", false),
        ],
        &[("error-model", "#### Scenario: ERR-009.01 Subcategory\n")],
    );
    let source = "#[test]\nfn err_009_01_subcategory_is_in_its_parent() {}\n\n#[test]\nfn err_017_entry_departure() {}\n\n#[test]\nfn fips_180_samples() {}\n";
    let (tests, failures) = scan_text(source, &index);
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(
        cited(&tests),
        vec![vec!["ERR-009.01"], vec!["ERR-017"], vec![]]
    );
}

/// A `spec:` line holds requirements and scenarios, separated by commas and
/// spaces, and one line can hold several identifiers.
#[test]
fn spec_lines_cite_each_identifier() {
    let index = index(
        &[
            ("VER-002", "schema-versioning", false),
            ("VER-009", "schema-versioning", false),
        ],
        &[(
            "schema-versioning",
            "#### Scenario: VER-009.01 Version\n#### Scenario: VER-009.03 Pin\n",
        )],
    );
    let source = "/// spec: VER-009.01, VER-009.03\n/// spec: VER-002\n#[test]\nfn cites_several_identifiers() {}\n";
    let (tests, failures) = scan_text(source, &index);
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(
        cited(&tests),
        vec![vec!["VER-009.01", "VER-009.03", "VER-002"]]
    );
}

/// A `spec:` line outside a test, in an ignored test, with no identifier, or
/// with a malformed token is a failure.
#[test]
fn misplaced_and_malformed_spec_lines_fail() {
    let index = index(&[("ERR-001", "error-model", false)], &[]);
    let cases: &[(&str, &str, &str)] = &[
        (
            "/// spec: ERR-001\nfn helper() {}\n",
            "is not in the doc comment of a test",
            "helper",
        ),
        (
            "/// spec: ERR-001\n#[test]\n#[ignore]\nfn ignored_case() {}\n",
            "ignored_case",
            "ignored",
        ),
        (
            "/// spec: ERR-001\npub struct Thing;\n",
            "is not in the doc comment of a test",
            "Thing",
        ),
        (
            "/// spec:\n#[test]\nfn no_identifier() {}\n",
            "holds no identifier",
            "no_identifier",
        ),
        (
            "/// spec: ERR-01\n#[test]\nfn bad_token() {}\n",
            "ERR-01",
            "bad_token",
        ),
    ];
    for (source, expected, name) in cases {
        let (tests, failures) = scan_text(source, &index);
        assert!(
            tests.iter().all(|test| test.citations.is_empty()),
            "{name} must cite nothing: {tests:?}"
        );
        assert_eq!(failures.len(), 1, "{source}: {failures:?}");
        assert!(failures[0].contains(expected), "{source}: {failures:?}");
    }
}

/// A citation must resolve in the index, in the spec of its capability, and in
/// the name form.
#[test]
fn unresolved_identifiers_fail() {
    let index = index(
        &[("ERR-001", "error-model", false)],
        &[("error-model", "#### Scenario: ERR-001.01 Known\n")],
    );
    let source = "/// spec: NOPE-001\n#[test]\nfn unknown_requirement() {}\n\n/// spec: ERR-001.99\n#[test]\nfn unknown_scenario() {}\n\n#[test]\nfn err_999_unknown_name_form() {}\n";
    let (_, failures) = scan_text(source, &index);
    assert_eq!(failures.len(), 3, "{failures:?}");
    assert!(
        failures.iter().any(|failure| failure.contains("NOPE-001")),
        "{failures:?}"
    );
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("ERR-001.99")),
        "{failures:?}"
    );
    assert!(
        failures.iter().any(|failure| failure.contains("ERR-999")),
        "{failures:?}"
    );
}

/// The list rejects a line with no reason, a duplicate, an identifier outside
/// the index, a non-conditional requirement, and a requirement that a test
/// cites.
#[test]
fn not_offered_list_rejects_bad_lines() {
    let index = index(
        &[
            ("ERR-001", "error-model", false),
            ("CLI-001", "command-line-validator", true),
            ("CLI-002", "command-line-validator", true),
            ("REF-012", "reference-resolution", true),
        ],
        &[],
    );
    let source = "/// spec: CLI-002\n#[test]\nfn cli_002_is_offered() {}\n";
    let (tests, scan_failures) = scan_text(source, &index);
    assert!(scan_failures.is_empty(), "{scan_failures:?}");
    let list = "# comment\nCLI-001 first reason\nCLI-001 duplicate\nERR-001 not conditional\nREF-012\nXXX-999 unknown\nCLI-002 offered\n";
    let (_, failures) = parse_not_offered(list, &index, &tests);
    assert_eq!(failures.len(), 5, "{failures:?}");
    for (line, id) in [
        (3, "CLI-001"),
        (4, "ERR-001"),
        (5, "REF-012"),
        (6, "XXX-999"),
        (7, "CLI-002"),
    ] {
        assert!(
            failures
                .iter()
                .any(|failure| failure.contains(&format!("line {line}")) && failure.contains(id)),
            "{failures:?}"
        );
    }
}

/// The derivation gives each status in index order.
#[test]
fn derive_gives_each_status_in_index_order() {
    let index = index(
        &[
            ("ERR-001", "error-model", false),
            ("ERR-009", "error-model", false),
            ("CLI-001", "command-line-validator", true),
        ],
        &[("error-model", "#### Scenario: ERR-009.01 Subcategory\n")],
    );
    let source = "#[test]\nfn err_009_01_subcategory_is_in_its_parent() {}\n";
    let (tests, failures) = scan_text(source, &index);
    assert!(failures.is_empty(), "{failures:?}");
    let not_offered = BTreeSet::from(["CLI-001".to_string()]);
    assert_eq!(
        derive(&index, &tests, &not_offered),
        vec![
            ("ERR-001".to_string(), Status::NotImplemented),
            ("ERR-009".to_string(), Status::Implemented),
            ("CLI-001".to_string(), Status::NotOffered),
        ]
    );
}

/// The record writer replaces only `requirements` and keeps each other member
/// in its place, as `JSON.stringify(record, null, 2)` formats the record.
#[test]
fn write_requirements_keeps_the_other_members() {
    let record = r#"{
  "format": 2,
  "pin": {
    "archive": "https://example.invalid/specs.tar.gz",
    "sha256": "abc"
  },
  "operations": [],
  "requirements": {
    "ERR-001": "not-implemented"
  },
  "badge": "badge"
}
"#;
    let statuses = vec![
        ("ERR-001".to_string(), Status::Implemented),
        ("CLI-001".to_string(), Status::NotOffered),
    ];
    let expected = r#"{
  "format": 2,
  "pin": {
    "archive": "https://example.invalid/specs.tar.gz",
    "sha256": "abc"
  },
  "operations": [],
  "requirements": {
    "ERR-001": "implemented",
    "CLI-001": "not-offered"
  },
  "badge": "badge"
}
"#;
    let text = write_requirements(record, &statuses).expect("the record is an object");
    assert_eq!(text, expected);
    let again = write_requirements(&text, &statuses).expect("the second write succeeds");
    assert_eq!(again, text, "a second write must change no byte");
}

/// The repository root, which holds `openspec/`.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
}

/// Runs the derivation over the repository, and stops on a failure.
fn evidence() -> Evidence {
    collect(repo_root()).unwrap_or_else(|failures| panic!("{}", failures.join("\n")))
}

/// Reads the text of the traceability record.
fn record_text() -> String {
    fs::read_to_string(repo_root().join(crate::RECORD)).expect("the record is read")
}

/// Creates a temporary repository with the source directories and a copy of
/// the record. The caller adds the files of its case.
fn temp_repo(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "oscal-bindings-requirements-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    for directory in [
        "src",
        "tests",
        "xtask/src",
        "xtask/tests",
        "openspec",
        "conformance",
    ] {
        fs::create_dir_all(root.join(directory)).expect("the temporary directory is created");
    }
    fs::write(root.join(crate::RECORD), record_text()).expect("the record is written");
    root
}

/// Reads the list of requirements that the binding does not offer.
fn not_offered_text() -> String {
    fs::read_to_string(repo_root().join(NOT_OFFERED)).expect("the list is read")
}

/// Parses the traceability record.
fn record() -> Value {
    serde_json::from_str(&record_text()).expect("the record is JSON")
}

/// The derived statuses equal `requirements` of the record. A difference names
/// each identifier with both statuses and the commands that refresh them.
/// spec: SRF-016.01, SRF-016.02
#[test]
fn requirements_match_the_record() {
    let derived = evidence();
    let recorded: BTreeMap<String, String> = record()
        .get("requirements")
        .and_then(Value::as_object)
        .expect("the record has a requirements object")
        .iter()
        .map(|(id, status)| {
            (
                id.clone(),
                status
                    .as_str()
                    .expect("each requirement status is a string")
                    .to_string(),
            )
        })
        .collect();
    let actual: BTreeMap<String, String> = derived
        .statuses
        .iter()
        .map(|(id, status)| (id.clone(), status.as_str().to_string()))
        .collect();
    let mut differences = Vec::new();
    for (id, status) in &actual {
        match recorded.get(id) {
            Some(recorded_status) if recorded_status == status => {}
            Some(recorded_status) => {
                differences.push(format!("{id}: record {recorded_status}, derived {status}"))
            }
            None => differences.push(format!("{id}: record has no status, derived {status}")),
        }
    }
    for (id, status) in &recorded {
        if !actual.contains_key(id) {
            differences.push(format!(
                "{id}: record {status}, the index has no requirement"
            ));
        }
    }
    assert!(
        differences.is_empty(),
        "{}\nrun `cargo xtask requirements` and `mise run check-binding --write`",
        differences.join("\n")
    );
}

/// The list holds exactly the conditional requirements of the index.
/// spec: SRF-016.04, SRF-016.05
#[test]
fn not_offered_list_matches_the_conditional_entries() {
    let derived = evidence();
    let conditional: BTreeSet<&str> = derived
        .index
        .requirements()
        .iter()
        .filter(|requirement| requirement.conditional)
        .map(|requirement| requirement.id.as_str())
        .collect();
    let listed: BTreeSet<&str> = derived.not_offered.iter().map(String::as_str).collect();
    assert_eq!(
        listed, conditional,
        "the list and the conditional entries differ"
    );
}

/// Each requirement that an operation entry cites is `implemented`.
/// spec: SRF-016.03
#[test]
fn cited_requirements_are_implemented() {
    let derived = evidence();
    let statuses: BTreeMap<&str, Status> = derived
        .statuses
        .iter()
        .map(|(id, status)| (id.as_str(), *status))
        .collect();
    let operations = crate::surface::operations(&record_text()).expect("the operations are read");
    for operation in &operations {
        for id in &operation.requirements {
            let status = statuses
                .get(id.as_str())
                .unwrap_or_else(|| panic!("{id} of {} is not in the index", operation.name));
            assert_eq!(
                *status,
                Status::Implemented,
                "{} cites {id}",
                operation.name
            );
        }
    }
}

/// The binding exposes no YAML operation, so no operation entry cites a YML
/// requirement, and the list holds each conditional YML requirement. The name
/// form cites YML-001.01, which makes YML-001 `implemented`.
#[test]
fn yml_001_01_binding_without_yaml_offers_no_yaml_requirement() {
    let derived = evidence();
    let operations = crate::surface::operations(&record_text()).expect("the operations are read");
    let cited: Vec<&str> = operations
        .iter()
        .flat_map(|operation| operation.requirements.iter().map(String::as_str))
        .filter(|id| id.starts_with("YML-"))
        .collect();
    assert!(cited.is_empty(), "operation entries cite {cited:?}");
    for requirement in derived
        .index
        .requirements()
        .iter()
        .filter(|requirement| requirement.conditional && requirement.id.starts_with("YML-"))
    {
        assert!(
            derived.not_offered.contains(&requirement.id),
            "{} is conditional and not listed",
            requirement.id
        );
    }
    let status = derived
        .statuses
        .iter()
        .find(|(id, _)| id == "YML-001")
        .map(|(_, status)| *status);
    assert_eq!(
        status,
        Some(Status::Implemented),
        "YML-001 is not implemented"
    );
}

/// An ignored test whose name cites an identifier fails: CI does not run it,
/// so it proves nothing.
#[test]
fn ignored_test_name_citation_fails() {
    let index = index(&[("ERR-001", "error-model", false)], &[]);
    let source = "#[test]\n#[ignore]\nfn err_001_ignored_case() {}\n";
    let (tests, failures) = scan_text(source, &index);
    assert!(tests.is_empty(), "{tests:?}");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("err_001_ignored_case"), "{failures:?}");
    assert!(failures[0].contains("ERR-001"), "{failures:?}");
}

/// The index parser rejects a missing array, a missing member, a malformed
/// identifier and a duplicate identifier.
#[test]
fn index_rejects_malformed_entries() {
    let cases: &[(&str, &str)] = &[
        ("{", "is not JSON"),
        ("{}", "has no requirements array"),
        (r#"{"requirements":{}}"#, "has no requirements array"),
        (r#"{"requirements":[{}]}"#, "has no string id"),
        (
            r#"{"requirements":[{"id":"ERR-001"}]}"#,
            "has no string capability",
        ),
        (
            r#"{"requirements":[{"id":"err-001","capability":"error-model"}]}"#,
            "is not a requirement identifier",
        ),
        (
            r#"{"requirements":[{"id":"ERR-001","capability":"error-model"},{"id":"ERR-001","capability":"error-model"}]}"#,
            "occurs twice",
        ),
    ];
    for (json, expected) in cases {
        let error = Index::from_json(json).expect_err("the index is invalid");
        assert!(error.contains(expected), "{json}: {error}");
    }
}

/// A scenario resolves only in the spec of the capability of its requirement.
#[test]
fn scenario_in_another_capability_fails() {
    let index = index(
        &[
            ("ERR-001", "error-model", false),
            ("VER-001", "schema-versioning", false),
        ],
        &[(
            "schema-versioning",
            "#### Scenario: ERR-001.01 Wrong home\n",
        )],
    );
    let source = "/// spec: ERR-001.01\n#[test]\nfn scenario_from_another_capability() {}\n";
    let (_, failures) = scan_text(source, &index);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("ERR-001.01"), "{failures:?}");
    assert!(
        failures[0].contains("is not in the pinned archive"),
        "{failures:?}"
    );
}

/// A record that is not JSON or not an object gives no text.
#[test]
fn write_requirements_rejects_bad_records() {
    let error = write_requirements("{not json", &[]).expect_err("the record is not JSON");
    assert!(error.contains("not JSON"), "{error}");
    let error = write_requirements("[]", &[]).expect_err("the record is not an object");
    assert!(error.contains("not an object"), "{error}");
}

/// A `.rs` file that is not UTF-8 is a failure that names the file.
#[test]
fn non_utf8_source_file_fails_the_scan() {
    let root = temp_repo("non-utf8");
    fs::write(root.join("src/bad.rs"), [0xff, 0xfe]).expect("the source is written");
    fs::write(root.join(NOT_OFFERED), not_offered_text()).expect("the list is written");
    let failures = collect(&root).expect_err("the source is not UTF-8");
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("src/bad.rs"), "{failures:?}");
    assert!(failures[0].contains("cannot be read"), "{failures:?}");
    let _ = fs::remove_dir_all(&root);
}

/// A missing list is a failure, and the command writes no record.
#[test]
fn missing_not_offered_list_fails_and_writes_nothing() {
    let root = temp_repo("missing-list");
    let before = fs::read(root.join(crate::RECORD)).expect("the record is read");
    let error = write_record(&root).expect_err("the list is missing");
    assert!(error.contains(NOT_OFFERED), "{error}");
    assert!(error.contains("cannot be read"), "{error}");
    let after = fs::read(root.join(crate::RECORD)).expect("the record is read");
    assert_eq!(before, after, "a failed derivation must write no record");
    let _ = fs::remove_dir_all(&root);
}

/// A line whose reason is only white space fails.
#[test]
fn not_offered_list_rejects_an_empty_reason() {
    let index = index(&[("CLI-001", "command-line-validator", true)], &[]);
    let (listed, failures) = parse_not_offered("CLI-001   \n", &index, &[]);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("CLI-001"), "{failures:?}");
    assert!(failures[0].contains("has no reason"), "{failures:?}");
    assert!(listed.contains("CLI-001"), "{listed:?}");
}
