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

//! The derivation of the requirement statuses of the traceability record.
//!
//! The derivation reads the requirement index of the pinned spec artifact, the
//! tests of the repository, and the list of requirements that the binding does
//! not offer. A test cites a requirement in its name, in the Rust form
//! `prs_001_03` of `PRS-001.03`, or in a `/// spec:` line of its doc comment.
//! The status of a requirement is `not-offered` when the list holds it,
//! `implemented` when at least one test cites it or one of its scenarios, and
//! `not-implemented` otherwise.
//!
//! The scanner reads each `.rs` file below `src/`, `tests/`, `xtask/src/` and
//! `xtask/tests/`. A test is a function with the attribute `#[test]` and no
//! attribute that starts with `#[ignore`. An ignored test runs in no CI job, so
//! it proves no requirement. The scanner collects each run of `///` and `#[`
//! lines that a function line ends. A `spec:` line must be in the run of a
//! test function, and each identifier on it must resolve in the pinned archive.
//! The name form counts only a token of two to five lowercase letters, whose
//! uppercase form is a prefix of the index, followed by three digits and then
//! an optional scenario of two digits.
//!
//! `conformance/not-offered.txt` holds one requirement identifier and a reason
//! on each line. An empty line and a line that starts with `#` are comments.
//! Each identifier must be a conditional requirement of the index, and no test
//! may cite it. The issue of a feature removes the lines of that feature.
//!
//! The derivation collects every failure before it writes anything. Each
//! failure names its file and line. [`write_record`] writes the member
//! `requirements` of the record in index order and keeps each other member in
//! its place, because `serde_json` has the feature `preserve_order` here. The
//! command does not refresh `badge` or `docs/conformance.md`; the binding
//! checker owns both.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::{Archive, RECORD, pinned_archive};

/// The path of the list of requirements that the binding does not offer.
pub const NOT_OFFERED: &str = "conformance/not-offered.txt";

/// The archive path of the requirement index below the top directory.
const INDEX: &str = "openspec/requirements.json";

/// The directories below the repository root that hold the test sources.
const SOURCE_DIRS: [&str; 4] = ["src", "tests", "xtask/src", "xtask/tests"];

/// The status of one requirement in the traceability record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// At least one test cites the requirement or one of its scenarios.
    Implemented,
    /// No test cites the requirement, and the binding offers it.
    NotImplemented,
    /// The binding does not offer the requirement.
    NotOffered,
}

impl Status {
    /// Returns the text of the status in the record.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Implemented => "implemented",
            Status::NotImplemented => "not-implemented",
            Status::NotOffered => "not-offered",
        }
    }
}

/// The requirements of the pinned index and the scenarios of its specs.
///
/// The requirements keep the order of the index. The scenario map is keyed by
/// the capability of the spec file that holds the scenario heading.
#[derive(Debug, Clone)]
pub struct Index {
    /// The requirements in index order.
    requirements: Vec<Requirement>,
    /// The position of each requirement identifier in `requirements`.
    by_id: BTreeMap<String, usize>,
    /// The uppercase prefixes of the identifiers of the index.
    prefixes: BTreeSet<String>,
    /// The scenario identifiers of each capability.
    scenarios: BTreeMap<String, BTreeSet<String>>,
}

/// One requirement of the index.
#[derive(Debug, Clone)]
pub struct Requirement {
    /// The identifier, such as `ERR-001`.
    pub id: String,
    /// The capability whose spec holds the requirement.
    pub capability: String,
    /// Whether the requirement is conditional on a feature.
    pub conditional: bool,
}

impl Index {
    /// Parses the JSON of `openspec/requirements.json`.
    ///
    /// The index holds a `requirements` array. Each entry must have a string
    /// `id` and a string `capability`, and an identifier must occur once. The
    /// boolean `conditional` is optional and is `false` when absent.
    pub fn from_json(text: &str) -> Result<Index, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| format!("the index is not JSON: {e}"))?;
        let entries = value
            .get("requirements")
            .and_then(Value::as_array)
            .ok_or_else(|| "the index has no requirements array".to_string())?;
        let mut index = Index {
            requirements: Vec::new(),
            by_id: BTreeMap::new(),
            prefixes: BTreeSet::new(),
            scenarios: BTreeMap::new(),
        };
        for (position, entry) in entries.iter().enumerate() {
            let id = entry
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("requirement {position} has no string id"))?;
            let capability = entry
                .get("capability")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("requirement {position} has no string capability"))?;
            if !is_requirement_id(id) {
                return Err(format!("{id} is not a requirement identifier"));
            }
            if index.by_id.contains_key(id) {
                return Err(format!("{id} occurs twice in the index"));
            }
            let conditional = entry
                .get("conditional")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let prefix = id
                .split('-')
                .next()
                .expect("a requirement identifier has a prefix");
            index.prefixes.insert(prefix.to_string());
            index.by_id.insert(id.to_string(), index.requirements.len());
            index.requirements.push(Requirement {
                id: id.to_string(),
                capability: capability.to_string(),
                conditional,
            });
        }
        Ok(index)
    }

    /// Adds the scenario headings of one capability spec.
    ///
    /// A scenario heading has the form `#### Scenario: <id> <title>`. The
    /// identifier is stored for `capability`, so a citation resolves only in
    /// the spec of the requirement that it names.
    pub fn add_spec(&mut self, capability: &str, text: &str) {
        let scenarios = self.scenarios.entry(capability.to_string()).or_default();
        for line in text.lines() {
            let Some(heading) = line.trim_start().strip_prefix("#### Scenario: ") else {
                continue;
            };
            if let Some(id) = heading.split_whitespace().next() {
                scenarios.insert(id.to_string());
            }
        }
    }

    /// Returns the requirements in index order.
    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }

    /// Returns the requirement with `id`, or `None` when the index has none.
    pub fn requirement(&self, id: &str) -> Option<&Requirement> {
        self.by_id
            .get(id)
            .map(|&position| &self.requirements[position])
    }

    /// Returns the uppercase prefixes of the requirement identifiers.
    pub fn prefixes(&self) -> &BTreeSet<String> {
        &self.prefixes
    }

    /// Reports whether `id` is a requirement of the index, or a scenario of the
    /// spec of its requirement.
    pub fn resolves(&self, id: &str) -> bool {
        if is_scenario_id(id) {
            let requirement = id
                .split('.')
                .next()
                .expect("a scenario identifier has a requirement");
            let Some(requirement) = self.requirement(requirement) else {
                return false;
            };
            return self
                .scenarios
                .get(&requirement.capability)
                .is_some_and(|scenarios| scenarios.contains(id));
        }
        self.by_id.contains_key(id)
    }
}

/// One citation of a test, with the source position of the citation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    /// The cited requirement or scenario identifier.
    pub id: String,
    /// The repository-relative path of the test file.
    pub path: String,
    /// The line of the citation in the test file.
    pub line: usize,
}

/// One test that a scan finds.
#[derive(Debug, Clone)]
pub struct Test {
    /// The function name.
    pub name: String,
    /// The repository-relative path of the test file.
    pub path: String,
    /// The line of the function.
    pub line: usize,
    /// The citations of the test, in the order in which the scanner finds them.
    pub citations: Vec<Citation>,
}

/// The result of a complete derivation over the repository.
#[derive(Debug)]
pub struct Evidence {
    /// The index of the pinned archive.
    pub index: Index,
    /// The tests that the scanner finds, in sorted file order.
    pub tests: Vec<Test>,
    /// The requirements that the binding does not offer.
    pub not_offered: BTreeSet<String>,
    /// One status for each requirement of the index, in index order.
    pub statuses: Vec<(String, Status)>,
}

/// Reads the tests and their citations in one source file.
///
/// `path` is the repository-relative path that each message names. The scanner
/// collects a run of `///` and `#[` lines. A function line ends the run and owns
/// it, and any other line ends the run without an owner. Each `spec:` line of a
/// run without an owning test is a failure. The function returns the tests that
/// have `#[test]` and no `#[ignore` attribute.
pub fn scan(path: &str, text: &str, index: &Index, failures: &mut Vec<String>) -> Vec<Test> {
    let mut tests = Vec::new();
    let mut run: Vec<(usize, String)> = Vec::new();
    for (offset, raw) in text.lines().enumerate() {
        let line_number = offset + 1;
        let line = raw.trim_start();
        if line.starts_with("///") || line.starts_with("#[") {
            run.push((line_number, line.to_string()));
            continue;
        }
        let function = function_name(line).map(|name| (name.to_string(), line_number));
        finish_run(
            path,
            &mut run,
            function.as_ref(),
            index,
            failures,
            &mut tests,
        );
    }
    finish_run(path, &mut run, None, index, failures, &mut tests);
    tests
}

/// Closes one run of doc-comment and attribute lines.
///
/// `function` is the name and line of the function that ends the run, when a
/// function line ends it. The function clears `run`.
fn finish_run(
    path: &str,
    run: &mut Vec<(usize, String)>,
    function: Option<&(String, usize)>,
    index: &Index,
    failures: &mut Vec<String>,
    tests: &mut Vec<Test>,
) {
    let is_test = run.iter().any(|(_, line)| line == "#[test]");
    let is_ignored = run.iter().any(|(_, line)| line.starts_with("#[ignore"));
    let spec_lines: Vec<(usize, &str)> = run
        .iter()
        .filter_map(|(line_number, line)| {
            let doc = line.strip_prefix("///")?;
            let rest = doc.trim_start().strip_prefix("spec:")?;
            Some((*line_number, rest))
        })
        .collect();

    let Some((name, function_line)) = function.filter(|_| is_test) else {
        for (line_number, _) in &spec_lines {
            failures.push(format!(
                "{path}:{line_number}: the spec: line is not in the doc comment of a test"
            ));
        }
        run.clear();
        return;
    };

    if is_ignored {
        for (line_number, _) in &spec_lines {
            failures.push(format!(
                "{path}:{line_number}: the spec: line is in the doc comment of the ignored test {name}"
            ));
        }
        let cited = name_citations(name, index);
        if !cited.is_empty() {
            failures.push(format!(
                "{path}:{function_line}: the ignored test {name} cites {}",
                cited.join(", ")
            ));
        }
        run.clear();
        return;
    }

    let mut citations = Vec::new();
    for id in name_citations(name, index) {
        add_citation(&mut citations, id, path, *function_line, index, failures);
    }
    for (line_number, rest) in spec_lines {
        let tokens: Vec<&str> = rest
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|token| !token.is_empty())
            .collect();
        if tokens.is_empty() {
            failures.push(format!(
                "{path}:{line_number}: the spec: line holds no identifier"
            ));
            continue;
        }
        for token in tokens {
            if !is_identifier(token) {
                failures.push(format!(
                    "{path}:{line_number}: {token} is not an identifier of the form PREFIX-NNN or PREFIX-NNN.NN"
                ));
                continue;
            }
            add_citation(
                &mut citations,
                token.to_string(),
                path,
                line_number,
                index,
                failures,
            );
        }
    }
    tests.push(Test {
        name: name.clone(),
        path: path.to_string(),
        line: *function_line,
        citations,
    });
    run.clear();
}

/// Adds one citation when it resolves, or records its failure.
fn add_citation(
    citations: &mut Vec<Citation>,
    id: String,
    path: &str,
    line: usize,
    index: &Index,
    failures: &mut Vec<String>,
) {
    if !index.resolves(&id) {
        failures.push(format!("{path}:{line}: {id} is not in the pinned archive"));
        return;
    }
    if citations.iter().any(|citation| citation.id == id) {
        return;
    }
    citations.push(Citation {
        id,
        path: path.to_string(),
        line,
    });
}

/// Returns the function name of a line that starts a function.
///
/// Only the forms `fn`, `pub fn`, `pub(crate) fn` and `async fn` count, as the
/// scanner rule states. A line of another form ends the run without an owner.
fn function_name(line: &str) -> Option<&str> {
    for prefix in ["pub(crate) fn ", "pub fn ", "async fn ", "fn "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            return Some(&rest[..end]).filter(|name| !name.is_empty());
        }
    }
    None
}

/// Returns the requirement and scenario identifiers that a test name cites.
///
/// A token of two to five lowercase letters whose uppercase form is a prefix
/// of the index must be followed by three digits. Two further digits make the
/// citation a scenario. A token that is not a prefix of the index cites
/// nothing, so `fips_180_samples` gives no citation.
fn name_citations(name: &str, index: &Index) -> Vec<String> {
    let tokens: Vec<&str> = name.split('_').collect();
    let mut citations = Vec::new();
    let mut position = 0;
    while position + 1 < tokens.len() {
        let word = tokens[position];
        let is_prefix_word =
            (2..=5).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_lowercase());
        if is_prefix_word {
            let prefix = word.to_ascii_uppercase();
            let number = tokens[position + 1];
            if index.prefixes().contains(&prefix)
                && number.len() == 3
                && number.bytes().all(|byte| byte.is_ascii_digit())
            {
                let mut id = format!("{prefix}-{number}");
                let mut consumed = 2;
                if position + 2 < tokens.len() {
                    let scenario = tokens[position + 2];
                    if scenario.len() == 2 && scenario.bytes().all(|byte| byte.is_ascii_digit()) {
                        id.push('.');
                        id.push_str(scenario);
                        consumed = 3;
                    }
                }
                citations.push(id);
                position += consumed;
                continue;
            }
        }
        position += 1;
    }
    citations
}

/// Reads the list of requirements that the binding does not offer.
///
/// The function returns the listed identifiers and each failure. A failure
/// names the line and the identifier. The list must hold only conditional
/// requirements of the index that no test cites.
pub fn parse_not_offered(
    text: &str,
    index: &Index,
    tests: &[Test],
) -> (BTreeSet<String>, Vec<String>) {
    let mut listed = BTreeSet::new();
    let mut failures = Vec::new();
    for (offset, raw) in text.lines().enumerate() {
        let line_number = offset + 1;
        if raw.trim().is_empty() || raw.starts_with('#') {
            continue;
        }
        let Some((id, reason)) = raw.split_once(' ') else {
            failures.push(format!("line {line_number}: {raw} has no reason"));
            continue;
        };
        if reason.trim().is_empty() {
            failures.push(format!("line {line_number}: {id} has no reason"));
        }
        let Some(requirement) = index.requirement(id) else {
            failures.push(format!(
                "line {line_number}: {id} is not in the pinned index"
            ));
            continue;
        };
        if !listed.insert(id.to_string()) {
            failures.push(format!("line {line_number}: {id} occurs twice"));
            continue;
        }
        if !requirement.conditional {
            failures.push(format!(
                "line {line_number}: {id} is not conditional in the pinned index"
            ));
        }
        let citing: Vec<String> = tests
            .iter()
            .filter(|test| {
                test.citations
                    .iter()
                    .any(|citation| requirement_of(&citation.id) == id)
            })
            .map(|test| format!("{}:{} {}", test.path, test.line, test.name))
            .collect();
        if !citing.is_empty() {
            failures.push(format!(
                "line {line_number}: {id} is cited by {}",
                citing.join(", ")
            ));
        }
    }
    (listed, failures)
}

/// Derives one status for each requirement of the index, in index order.
///
/// A listed requirement is `not-offered`. Any other requirement that a test
/// cites, directly or through one of its scenarios, is `implemented`. Each
/// other requirement is `not-implemented`.
pub fn derive(
    index: &Index,
    tests: &[Test],
    not_offered: &BTreeSet<String>,
) -> Vec<(String, Status)> {
    let mut cited: BTreeSet<&str> = BTreeSet::new();
    for test in tests {
        for citation in &test.citations {
            cited.insert(requirement_of(&citation.id));
        }
    }
    index
        .requirements()
        .iter()
        .map(|requirement| {
            let status = if not_offered.contains(&requirement.id) {
                Status::NotOffered
            } else if cited.contains(requirement.id.as_str()) {
                Status::Implemented
            } else {
                Status::NotImplemented
            };
            (requirement.id.clone(), status)
        })
        .collect()
}

/// Writes the derived statuses into the `requirements` member of a record.
///
/// `record` is the text of the record. The function keeps the order of each
/// other member and returns the JSON text with a line end. A record that is not
/// JSON or not an object is an error, and the function returns no text.
pub fn write_requirements(record: &str, statuses: &[(String, Status)]) -> Result<String, String> {
    let mut record: Value =
        serde_json::from_str(record).map_err(|e| format!("the record is not JSON: {e}"))?;
    let object = record
        .as_object_mut()
        .ok_or_else(|| "the record is not an object".to_string())?;
    let mut requirements = Map::new();
    for (id, status) in statuses {
        requirements.insert(id.clone(), Value::String(status.as_str().to_string()));
    }
    object.insert("requirements".to_string(), Value::Object(requirements));
    let mut text = serde_json::to_string_pretty(&record)
        .map_err(|e| format!("the record cannot be serialized: {e}"))?;
    text.push('\n');
    Ok(text)
}

/// Runs the derivation over the repository and writes the record.
///
/// The function returns the summary line of the command. On any failure it
/// returns every failure and writes no file. A missing archive or a missing
/// list file is a failure, never a skip.
pub fn write_record(root: &Path) -> Result<String, String> {
    let evidence = collect(root).map_err(|failures| failures.join("\n"))?;
    let record_path = root.join(RECORD);
    let record = fs::read_to_string(&record_path)
        .map_err(|e| format!("{} cannot be read: {e}", record_path.display()))?;
    let text = write_requirements(&record, &evidence.statuses)
        .map_err(|e| format!("{}: {e}", record_path.display()))?;
    fs::write(&record_path, &text)
        .map_err(|e| format!("{} cannot be written: {e}", record_path.display()))?;
    let mut implemented = 0;
    let mut not_implemented = 0;
    let mut not_offered = 0;
    for (_, status) in &evidence.statuses {
        match status {
            Status::Implemented => implemented += 1,
            Status::NotImplemented => not_implemented += 1,
            Status::NotOffered => not_offered += 1,
        }
    }
    Ok(format!(
        "wrote {RECORD}: {implemented} implemented, {not_implemented} not-implemented, {not_offered} not-offered"
    ))
}

/// Collects the index, the tests, the list and the derived statuses.
///
/// The function reads the archive that `OSCAL_SPECS_ARCHIVE` names and verifies
/// it against `pin.sha256`. It returns every failure of the sources and the
/// list, and it writes nothing.
fn collect(root: &Path) -> Result<Evidence, Vec<String>> {
    let archive = pinned_archive(root).map_err(|message| vec![message])?;
    let index = load_index(&archive).map_err(|message| vec![message])?;
    let mut failures = Vec::new();
    let mut tests = Vec::new();
    for path in source_files(root, &mut failures) {
        let relative = relative_path(root, &path);
        match fs::read_to_string(&path) {
            Ok(text) => tests.extend(scan(&relative, &text, &index, &mut failures)),
            Err(e) => failures.push(format!("{relative} cannot be read: {e}")),
        }
    }
    let list_path = root.join(NOT_OFFERED);
    let not_offered = match fs::read_to_string(&list_path) {
        Ok(text) => {
            let (listed, mut list_failures) = parse_not_offered(&text, &index, &tests);
            failures.append(&mut list_failures);
            listed
        }
        Err(e) => {
            failures.push(format!("{} cannot be read: {e}", list_path.display()));
            BTreeSet::new()
        }
    };
    if !failures.is_empty() {
        return Err(failures);
    }
    let statuses = derive(&index, &tests, &not_offered);
    Ok(Evidence {
        index,
        tests,
        not_offered,
        statuses,
    })
}

/// Reads the index and the scenario headings from the verified archive.
fn load_index(archive: &Archive) -> Result<Index, String> {
    let bytes = archive
        .file(INDEX)
        .ok_or_else(|| format!("{INDEX} is not in the pinned archive"))?;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("{INDEX} is not UTF-8: {e}"))?;
    let mut index = Index::from_json(text).map_err(|e| format!("{INDEX} is not valid: {e}"))?;
    for (path, bytes) in archive.files() {
        let Some(capability) = path
            .strip_prefix("openspec/specs/")
            .and_then(|path| path.strip_suffix("/spec.md"))
        else {
            continue;
        };
        if capability.contains('/') {
            continue;
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            continue;
        };
        index.add_spec(capability, text);
    }
    Ok(index)
}

/// Returns each `.rs` file below the source directories, in sorted path order.
fn source_files(root: &Path, failures: &mut Vec<String>) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for directory in SOURCE_DIRS {
        collect_rust_files(&root.join(directory), &mut files, failures);
    }
    files.sort();
    files
}

/// Collects the `.rs` files below `directory` recursively.
fn collect_rust_files(directory: &Path, files: &mut Vec<PathBuf>, failures: &mut Vec<String>) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(e) => {
            failures.push(format!("{} cannot be read: {e}", directory.display()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                failures.push(format!("{} cannot be read: {e}", directory.display()));
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) => {
                failures.push(format!("{} cannot be read: {e}", path.display()));
                continue;
            }
        };
        if file_type.is_dir() {
            collect_rust_files(&path, files, failures);
        } else if file_type.is_file() && path.extension().is_some_and(|extension| extension == "rs")
        {
            files.push(path);
        }
    }
}

/// Returns `path` relative to `root` with `/` separators.
fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Returns the requirement identifier of a requirement or scenario identifier.
fn requirement_of(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

/// Reports whether `token` has the form `PREFIX-NNN`.
fn is_requirement_id(token: &str) -> bool {
    let Some((prefix, number)) = token.split_once('-') else {
        return false;
    };
    (2..=5).contains(&prefix.len())
        && prefix.bytes().all(|byte| byte.is_ascii_uppercase())
        && number.len() == 3
        && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// Reports whether `token` has the form `PREFIX-NNN.NN`.
fn is_scenario_id(token: &str) -> bool {
    let Some((requirement, scenario)) = token.split_once('.') else {
        return false;
    };
    is_requirement_id(requirement)
        && scenario.len() == 2
        && scenario.bytes().all(|byte| byte.is_ascii_digit())
}

/// Reports whether `token` has one of the two citation forms.
fn is_identifier(token: &str) -> bool {
    is_requirement_id(token) || is_scenario_id(token)
}

#[cfg(test)]
mod tests;
