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

//! The runner of the conformance corpus of the pinned archive.
//!
//! The runner reads `corpus/<release>/cases.json` from the archive that
//! `OSCAL_SPECS_ARCHIVE` names, selects each case that this binding can run,
//! and reconciles the outcomes with `conformance/expected-failures.txt` and
//! the `corpus` member of `openspec/traceability.json`. It is test code: no
//! public operation uses it, and it adds no limit to `docs/limits.md`.
//!
//! A case that the binding cannot run is never a pass. The runner reports it
//! as `not run` with a cause, and the file of expected failures holds one line
//! for each such case (VER-007). A run of all cases writes
//! `target/corpus-results.json` for the binding checker.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use xtask::Archive;

use super::OSCAL_RELEASE;
use super::json::canonical::canonical_form;
use super::json::{Value, read};

mod assessment_period;
mod build_hash;
mod build_resource;
mod build_rlink;
mod element_types;
mod facade;
pub(crate) mod input;
mod parse;
mod parse_file;
mod parse_report;
mod parse_report_file;
mod parse_report_typed;
mod parse_typed;
mod resolve_import;
mod round_trip;
mod validate_element;

/// The path of the file of expected failures below the repository root.
const EXPECTED_FAILURES: &str = "conformance/expected-failures.txt";

/// The path of the results file below the repository root.
///
/// The path is fixed, also when `CARGO_TARGET_DIR` names another directory, so
/// that the checker command of `DEVELOPING.md` always names it.
const RESULTS: &str = "target/corpus-results.json";

/// The path of the traceability record below the repository root.
const RECORD: &str = "openspec/traceability.json";

/// The operation names of the operation list of the corpus README, in its
/// order.
pub(crate) const OPERATIONS: [&str; 26] = [
    "round-trip",
    "parse",
    "parse-typed",
    "parse-file",
    "assessment-period",
    "validate-element",
    "yaml-round-trip",
    "yaml-parse",
    "yaml-parse-file",
    "yaml-parse-typed",
    "element-types",
    "build-resource",
    "build-hash",
    "build-rlink",
    "facade",
    "resolve-import",
    "resolve-link",
    "resolve-document-link",
    "resolve-profile",
    "check-remote-constraints",
    "parse-report",
    "parse-report-file",
    "parse-report-typed",
    "yaml-parse-report",
    "yaml-parse-report-file",
    "yaml-parse-report-typed",
];

/// The values of the `input-form` member that the corpus README defines.
pub(crate) const INPUT_FORMS: [&str; 2] = ["bytes", "path"];

/// The member names that start with `expected` and that the corpus README
/// defines.
pub(crate) const EXPECTED_FIELDS: [&str; 15] = [
    "expected",
    "expected-category",
    "expected-valid",
    "expected-period",
    "expected-uuid",
    "expected-element",
    "expected-min-failures",
    "expected-max-failures",
    "expected-constraints",
    "expected-locations",
    "expected-absent-keys",
    "expected-base-uri",
    "expected-requests",
    "expected-version-property",
    "expected-departures",
];

/// One case of `cases.json`.
///
/// The slices borrow from the tree of `cases.json`. The `expected` vector holds
/// the member names that start with `expected` in document order, so the first
/// unsupported field is the first one in the document.
#[derive(Debug)]
pub(crate) struct Case<'a> {
    /// The unique identifier. It is not empty and holds no white space.
    id: &'a str,
    /// The operation name.
    operation: &'a str,
    /// The input form, when the case states one.
    input_form: Option<&'a str>,
    /// Whether only a binding with the given YAML support runs the case.
    yaml: Option<bool>,
    /// The member names that start with `expected`, in document order.
    expected: Vec<&'a str>,
    /// The case object, for the adapter of the operation.
    value: &'a Value,
}

impl<'a> Case<'a> {
    /// Reads one case from its JSON value.
    ///
    /// The function checks that the value is an object with a non-empty string
    /// `id`, a string `operation`, an optional string `input-form`, and an
    /// optional boolean `yaml`. It returns an error that names the case for
    /// each other shape. The error `a case is not an object` and the error
    /// `a case has no string id` have no identifier, because no identifier is
    /// known at those points.
    pub(crate) fn new(value: &'a Value) -> Result<Case<'a>, String> {
        let Value::Object(members) = value else {
            return Err("a case is not an object".to_string());
        };
        let id = match member(members, "id") {
            Some(Value::String(id)) if !id.is_empty() => id.as_str(),
            _ => return Err("a case has no string id".to_string()),
        };
        let operation = match member(members, "operation") {
            Some(Value::String(operation)) => operation.as_str(),
            _ => return Err(format!("{id}: operation is not a string")),
        };
        let input_form = match member(members, "input-form") {
            None => None,
            Some(Value::String(form)) => Some(form.as_str()),
            Some(_) => return Err(format!("{id}: input-form is not a string")),
        };
        let yaml = match member(members, "yaml") {
            None => None,
            Some(Value::Bool(yaml)) => Some(*yaml),
            Some(_) => return Err(format!("{id}: yaml is not a boolean")),
        };
        let expected = members
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| name.starts_with("expected"))
            .collect();
        Ok(Case {
            id,
            operation,
            input_form,
            yaml,
            expected,
            value,
        })
    }
}

/// The adapter of one operation.
///
/// An adapter must not panic: it returns `Err` for each failure, because a
/// panic stops the run of every later case.
#[derive(Debug)]
pub(crate) struct Adapter {
    /// The values of `input-form` that the operation supports.
    pub(crate) input_forms: &'static [&'static str],
    /// The `expected` fields that the operation supports.
    pub(crate) expected: &'static [&'static str],
    /// Runs one case. `Ok(())` means that the case passed.
    pub(crate) run: fn(&Case<'_>, &Archive) -> Result<(), String>,
}

/// The adapter of each operation that this binding supports, in the order of
/// [`OPERATIONS`].
///
/// The adapters run the round-trip, parse, typed parse, file parse,
/// assessment-period, validate-element, element-types, build-resource,
/// build-hash, build-rlink, facade, resolve-import, `parse-report`,
/// `parse-report-file`, and `parse-report-typed` cases. An operation issue
/// adds one module below `src/v1/corpus/` and one entry here.
pub(crate) const ADAPTERS: &[(&str, Adapter)] = &[
    ("round-trip", round_trip::ADAPTER),
    ("parse", parse::ADAPTER),
    ("parse-typed", parse_typed::ADAPTER),
    ("parse-file", parse_file::ADAPTER),
    ("assessment-period", assessment_period::ADAPTER),
    ("validate-element", validate_element::ADAPTER),
    ("element-types", element_types::ADAPTER),
    ("build-resource", build_resource::ADAPTER),
    ("build-hash", build_hash::ADAPTER),
    ("build-rlink", build_rlink::ADAPTER),
    ("facade", facade::ADAPTER),
    ("resolve-import", resolve_import::ADAPTER),
    ("parse-report", parse_report::ADAPTER),
    ("parse-report-file", parse_report_file::ADAPTER),
    ("parse-report-typed", parse_report_typed::ADAPTER),
];

/// The result of the selection and the run of one case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The adapter ran the case and the result matches the corpus.
    Passed,
    /// The adapter ran the case and the result differs from the corpus.
    Failed(String),
    /// The runner did not run the case. The string is the cause, which is the
    /// text after `not run: ` in the file of expected failures.
    NotRun(String),
}

/// One line of the file of expected failures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExpectedFailure {
    /// The case identifier.
    pub(crate) id: String,
    /// The reason, which is not empty.
    pub(crate) reason: String,
    /// The 1-based line number in the file, for an error message.
    pub(crate) line: usize,
}

/// The result of the comparison of a run with the file of expected failures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reconciliation {
    /// The identifiers of the cases that ran and failed with no line, in the
    /// order of `cases.json`.
    pub(crate) failed: Vec<String>,
    /// The identifiers of the expected failures, in the order of
    /// `cases.json`.
    pub(crate) expected: Vec<String>,
    /// The problems, one line of text for each.
    pub(crate) problems: Vec<String>,
    /// The lines to add to the file, in the order of `cases.json`.
    pub(crate) missing: Vec<String>,
}

impl Reconciliation {
    /// Builds the panic message of a run with problems.
    ///
    /// The message lists the problems, then the header of the missing lines
    /// and the missing lines. The header comes only when a line is missing.
    pub(crate) fn failure_message(&self) -> String {
        let mut message = self.problems.join("\n");
        if !self.missing.is_empty() {
            if !message.is_empty() {
                message.push('\n');
            }
            message.push_str("add these lines to conformance/expected-failures.txt:\n");
            message.push_str(&self.missing.join("\n"));
        }
        message
    }
}

/// Returns the value of `name` in the object `members`, or `None`.
fn member<'a>(members: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    members
        .iter()
        .find(|(member, _)| member == name)
        .map(|(_, value)| value)
}

/// Returns the value of `name` when `value` is an object, or `None`.
fn object_member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(members) => member(members, name),
        _ => None,
    }
}

/// Selects the adapter of `case`, or gives the cause that the case is not run.
///
/// The first applicable rule gives the cause, in this order: the YAML support,
/// the operation, the input form, an `expected` field, the adapter table, and
/// the support of the adapter. `offers_yaml` states what the record says the
/// binding offers.
pub(crate) fn select<'a>(
    case: &Case<'_>,
    offers_yaml: bool,
    adapters: &'a [(&str, Adapter)],
) -> Result<&'a Adapter, String> {
    if !offers_yaml && (case.operation.starts_with("yaml-") || case.yaml == Some(true)) {
        return Err("the binding offers no YAML".to_string());
    }
    if offers_yaml && case.yaml == Some(false) {
        return Err("the binding offers YAML".to_string());
    }
    if !OPERATIONS.contains(&case.operation) {
        return Err(format!("unknown operation {}", case.operation));
    }
    if let Some(form) = case.input_form.filter(|form| !INPUT_FORMS.contains(form)) {
        return Err(format!("unknown input-form {form}"));
    }
    for field in &case.expected {
        if !EXPECTED_FIELDS.contains(field) {
            return Err(format!("unknown field {field}"));
        }
    }
    let Some((_, adapter)) = adapters
        .iter()
        .find(|(operation, _)| *operation == case.operation)
    else {
        return Err(format!("no adapter for {}", case.operation));
    };
    if let Some(form) = case
        .input_form
        .filter(|form| !adapter.input_forms.contains(form))
    {
        return Err(format!(
            "the adapter of {} does not support input-form {form}",
            case.operation
        ));
    }
    for field in &case.expected {
        if !adapter.expected.contains(field) {
            return Err(format!(
                "the adapter of {} does not support {field}",
                case.operation
            ));
        }
    }
    Ok(adapter)
}

/// Parses the text of the file of expected failures.
///
/// An empty line, or a line that starts with `#` after trimming, is a comment.
/// Each other line is `<case id> <reason>`: the identifier, one space, and a
/// reason that is not empty after trimming. The function splits at the first
/// space. It returns an error that names each bad line with its line number,
/// together with the line number of the first line of a repeated identifier.
pub(crate) fn parse_expected_failures(text: &str) -> Result<Vec<ExpectedFailure>, Vec<String>> {
    let mut failures = Vec::new();
    let mut problems = Vec::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, raw) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((id, reason)) = line
            .split_once(' ')
            .filter(|(_, reason)| !reason.trim().is_empty())
        else {
            problems.push(format!("line {line_number}: no reason: {raw}"));
            continue;
        };
        let reason = reason.trim();
        if let Some(first) = seen.insert(id, line_number) {
            problems.push(format!(
                "line {line_number}: repeated identifier {id}, first on line {first}"
            ));
            continue;
        }
        failures.push(ExpectedFailure {
            id: id.to_string(),
            reason: reason.to_string(),
            line: line_number,
        });
    }
    if problems.is_empty() {
        Ok(failures)
    } else {
        Err(problems)
    }
}

/// Reads and parses the file of expected failures at `path`.
///
/// A missing file reads as an empty file, so the first run lists every missing
/// line. Any other read error is fatal. A file with a bad line is fatal and
/// names each bad line.
fn load_expected_failures(path: &Path) -> Vec<ExpectedFailure> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => panic!("{} cannot be read: {error}", path.display()),
    };
    match parse_expected_failures(&text) {
        Ok(failures) => failures,
        Err(problems) => panic!("{}:\n{}", path.display(), problems.join("\n")),
    }
}

/// Compares each outcome with the file of expected failures.
///
/// `outcomes` holds the selected cases in the order of `cases.json`, each with
/// its identifier. `expected` holds every line of the file. `all_case_ids`
/// holds every identifier of the pinned corpus, so a line for a case outside
/// the selection is not an unknown case. A line for a case that the run did
/// not select gets no outcome check.
pub(crate) fn reconcile(
    outcomes: &[(&str, Outcome)],
    expected: &[ExpectedFailure],
    all_case_ids: &BTreeSet<&str>,
) -> Reconciliation {
    let by_id: BTreeMap<&str, &ExpectedFailure> = expected
        .iter()
        .map(|failure| (failure.id.as_str(), failure))
        .collect();

    let mut reconciliation = Reconciliation::default();
    for (id, outcome) in outcomes {
        let line = by_id.get(id);
        match outcome {
            Outcome::Passed => {
                if line.is_some() {
                    reconciliation
                        .problems
                        .push(format!("{id} passes; remove its line"));
                }
            }
            Outcome::Failed(message) => match line {
                Some(failure) if failure.reason.starts_with("not run:") => {
                    reconciliation.problems.push(format!(
                        "{id} runs and fails: {message}; give its line the reason of the failure"
                    ));
                }
                Some(_) => reconciliation.expected.push((*id).to_string()),
                None => {
                    reconciliation.failed.push((*id).to_string());
                    reconciliation
                        .problems
                        .push(format!("{id} fails: {message}"));
                }
            },
            Outcome::NotRun(cause) => {
                let wanted = format!("not run: {cause}");
                match line {
                    Some(failure) if failure.reason == wanted => {
                        reconciliation.expected.push((*id).to_string());
                    }
                    Some(_) => {
                        reconciliation.problems.push(format!(
                            "{id} is not run: {cause}; set its reason to \"{wanted}\""
                        ));
                    }
                    None => {
                        reconciliation
                            .problems
                            .push(format!("{id}: no line for the cause {cause}"));
                        reconciliation.missing.push(format!("{id} {wanted}"));
                    }
                }
            }
        }
    }
    for failure in expected {
        if !all_case_ids.contains(failure.id.as_str()) {
            reconciliation
                .problems
                .push(format!("{} is not a case of the pinned corpus", failure.id));
        }
    }
    reconciliation
}

/// Reads the traceability record at `root`.
///
/// A read failure and a JSON failure are fatal, and each names the record
/// path.
fn read_record(root: &Path) -> (PathBuf, Value) {
    let path = root.join(RECORD);
    let bytes = fs::read(&path)
        .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
    let value = read(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    (path, value)
}

/// Returns whether the record offers the YAML operations.
///
/// The record offers YAML when the status of YML-002 is not `not-offered`.
/// YML-002 is the first requirement of the YAML operations, and the record is
/// the one place that states what the binding offers. A record without a
/// string status for YML-002 is a fatal error.
fn offers_yaml(record: &Value, record_path: &Path) -> bool {
    let status = object_member(record, "requirements")
        .and_then(|requirements| object_member(requirements, "YML-002"))
        .and_then(|status| match status {
            Value::String(status) => Some(status.as_str()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{} has no string status for YML-002", record_path.display()));
    status != "not-offered"
}

/// Reads the case index and builds the cases.
///
/// The index must be an object with a string `oscal-release` equal to
/// [`OSCAL_RELEASE`] and an array `cases`. Each case must pass [`Case::new`],
/// and each identifier must be unique. Each failure is fatal and names the
/// path and the member or the case.
fn read_cases<'a>(index: &'a Value, path: &str) -> Vec<Case<'a>> {
    let Value::Object(members) = index else {
        panic!("{path} is not an object");
    };
    match member(members, "oscal-release") {
        Some(Value::String(release)) if release == OSCAL_RELEASE => {}
        Some(Value::String(release)) => {
            panic!("{path} has oscal-release {release}, expected {OSCAL_RELEASE}")
        }
        _ => panic!("{path} has no string oscal-release"),
    }
    let Some(Value::Array(items)) = member(members, "cases") else {
        panic!("{path} has no array cases");
    };
    let mut cases = Vec::with_capacity(items.len());
    let mut ids = BTreeSet::new();
    for item in items {
        let case = Case::new(item).unwrap_or_else(|error| panic!("{path}: {error}"));
        if !ids.insert(case.id) {
            panic!("{path}: two cases have the id {}", case.id);
        }
        cases.push(case);
    }
    cases
}

/// Returns a JSON array of the strings of `values`, in their order.
fn string_array(values: &[String]) -> Value {
    Value::Array(
        values
            .iter()
            .map(|value| Value::String(value.clone()))
            .collect(),
    )
}

/// Writes the results file of a full run.
///
/// The text is the canonical form of `{"expected": [...], "failed": [...]}`
/// and one line end. The arrays keep the order of `cases.json`. A create
/// failure and a write failure are fatal and name the path.
fn write_results(root: &Path, reconciliation: &Reconciliation) {
    let path = root.join(RESULTS);
    let value = Value::Object(vec![
        (
            "expected".to_string(),
            string_array(&reconciliation.expected),
        ),
        ("failed".to_string(), string_array(&reconciliation.failed)),
    ]);
    let text = canonical_form(&value).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let directory = path
        .parent()
        .unwrap_or_else(|| panic!("{} has no parent directory", path.display()));
    fs::create_dir_all(directory)
        .unwrap_or_else(|error| panic!("{} cannot be created: {error}", directory.display()));
    fs::write(&path, format!("{text}\n"))
        .unwrap_or_else(|error| panic!("{} cannot be written: {error}", path.display()));
}

/// Compares the `corpus` member of the record with the run.
///
/// The comparison uses the canonical form, so the order of the members does
/// not matter, and the order of the identifiers does matter. A missing or
/// different member is fatal, and the message gives both canonical forms.
fn compare_record(root: &Path, record: &Value, case_count: usize, reconciliation: &Reconciliation) {
    let expected = Value::Object(vec![
        ("cases".to_string(), Value::Number(case_count.to_string())),
        (
            "expected".to_string(),
            string_array(&reconciliation.expected),
        ),
        ("failed".to_string(), string_array(&reconciliation.failed)),
    ]);
    let expected_text = canonical_form(&expected)
        .unwrap_or_else(|error| panic!("the corpus result cannot be written: {error}"));
    let actual = object_member(record, "corpus");
    let actual_text = match actual {
        Some(value) => canonical_form(value).unwrap_or_else(|error| {
            panic!(
                "the corpus member of {} cannot be written: {error}",
                root.join(RECORD).display()
            )
        }),
        None => "missing".to_string(),
    };
    if actual_text != expected_text {
        panic!(
            "the corpus member of {RECORD} is out of date; run mise run check-binding --write --results {RESULTS}\nrecord: {actual_text}\nrun: {expected_text}"
        );
    }
}

/// Runs the corpus and reconciles it with the file and the record.
///
/// When `OSCAL_CORPUS_CASES` is set and not empty, the run selects only the
/// cases whose identifier starts with its value. Such a run writes no results
/// file and does not compare the record. A filter that selects no case is
/// fatal.
///
/// A full run writes `target/corpus-results.json` and compares the `corpus`
/// member of the record after the reconciliation has no problem. Each fatal
/// error and each problem panics.
pub(crate) fn run_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let archive = xtask::pinned_archive(root).unwrap_or_else(|message| panic!("{message}"));
    let cases_path = format!("corpus/{OSCAL_RELEASE}/cases.json");
    let index_bytes = archive
        .file(&cases_path)
        .unwrap_or_else(|| panic!("the archive has no {cases_path}"));
    let index = read(index_bytes).unwrap_or_else(|error| panic!("{cases_path}: {error}"));
    let cases = read_cases(&index, &cases_path);
    let (record_path, record) = read_record(root);
    let offers_yaml = offers_yaml(&record, &record_path);

    let filter = env::var("OSCAL_CORPUS_CASES")
        .ok()
        .filter(|value| !value.is_empty());
    let selected: Vec<&Case<'_>> = match &filter {
        Some(prefix) => {
            let selected: Vec<&Case<'_>> = cases
                .iter()
                .filter(|case| case.id.starts_with(prefix.as_str()))
                .collect();
            if selected.is_empty() {
                panic!("no case id starts with {prefix}");
            }
            selected
        }
        None => cases.iter().collect(),
    };

    let expected = load_expected_failures(&root.join(EXPECTED_FAILURES));
    let all_case_ids: BTreeSet<&str> = cases.iter().map(|case| case.id).collect();
    let mut outcomes: Vec<(&str, Outcome)> = Vec::with_capacity(selected.len());
    for case in &selected {
        let outcome = match select(case, offers_yaml, ADAPTERS) {
            Ok(adapter) => match (adapter.run)(case, &archive) {
                Ok(()) => Outcome::Passed,
                Err(message) => Outcome::Failed(message),
            },
            Err(cause) => Outcome::NotRun(cause),
        };
        outcomes.push((case.id, outcome));
    }
    // Each adapter has finished with the temporary inputs. A removal error is
    // ignored because the directory is in the system temporary directory and
    // the next run uses a new process id.
    let _ = fs::remove_dir_all(input::inputs_dir());

    let reconciliation = reconcile(&outcomes, &expected, &all_case_ids);

    let passed = outcomes
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Outcome::Passed))
        .count();
    let not_run = outcomes
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Outcome::NotRun(_)))
        .count();
    let mut summary = format!(
        "corpus: {} cases, {passed} passed, {} failed, {} expected failures, {not_run} not run",
        outcomes.len(),
        reconciliation.failed.len(),
        reconciliation.expected.len()
    );
    if let Some(prefix) = &filter {
        summary = format!("{summary} (filter {prefix})");
    }
    println!("{summary}");

    if !reconciliation.problems.is_empty() {
        panic!("{}", reconciliation.failure_message());
    }
    if filter.is_some() {
        return;
    }
    write_results(root, &reconciliation);
    compare_record(root, &record, cases.len(), &reconciliation);
}

#[cfg(test)]
mod tests;
