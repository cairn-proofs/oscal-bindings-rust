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

//! The checks that gate a release before the workflow builds or uploads a crate.
//!
//! [`check_tag`] compares a pushed tag with the literal package version of the
//! root manifest. [`check_results`] reads the result of a full corpus run and
//! rejects a missing or partial run and each failed case. Both functions are
//! pure: `main` reads the files and supplies their text, so the checks have the
//! same behavior in a unit test and in the release workflow.

use serde_json::Value;

/// The path of the corpus results file, for error messages.
const RESULTS_PATH: &str = "target/corpus-results.json";

/// Checks that `tag` is `v` followed by the package version of `manifest`.
///
/// `manifest` is the text of the root `Cargo.toml`. The version is the first
/// `version = "<text>"` line after `[package]` and before the next table. The
/// function does not parse SemVer: equality with the manifest is the rule, and
/// cargo rejects an invalid version before a release can use it.
///
/// Returns the version on success. A tag without a leading `v`, a manifest
/// without a literal package version, and a tag that differs from the version
/// are errors. The caller exits with code 1 for each error.
pub fn check_tag(tag: &str, manifest: &str) -> Result<String, String> {
    if !tag.starts_with('v') {
        return Err(format!("the tag {tag} does not start with v"));
    }
    let version =
        package_version(manifest).ok_or_else(|| "Cargo.toml has no package version".to_string())?;
    if tag != format!("v{version}") {
        return Err(format!(
            "the tag {tag} is not v{version}, the version of Cargo.toml"
        ));
    }
    Ok(version.to_string())
}

/// Returns the literal version of the `[package]` table of `manifest`.
///
/// Only a line that starts with `version = "` counts, and only between the
/// `[package]` line and the next line that starts with `[`. A line such as
/// `version.workspace = true` therefore gives no version. The scan ends at the
/// first line that does not close the quoted value.
fn package_version(manifest: &str) -> Option<&str> {
    let mut in_package = false;
    for line in manifest.lines() {
        if line == "[package]" {
            in_package = true;
            continue;
        }
        if line.starts_with('[') {
            if in_package {
                break;
            }
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some(rest) = line.strip_prefix("version = \"") {
            let (version, _) = rest.split_once('"')?;
            return Some(version);
        }
    }
    None
}

/// Checks the text of `target/corpus-results.json` for a complete corpus run.
///
/// `text` is `None` when the file does not exist, which means that the run did
/// not cover the corpus. A present file must be a JSON object whose `expected`
/// and `failed` members are arrays of strings. The `expected` array holds the
/// accepted failures and the `failed` array holds unexpected failures.
///
/// Returns the release summary on success. A missing file, invalid JSON, a
/// missing or wrongly typed member, and each failed case are errors. The caller
/// exits with code 1 for each error.
pub fn check_results(text: Option<&str>) -> Result<String, String> {
    let text = text.ok_or_else(|| {
        format!("{RESULTS_PATH} is missing; the corpus run did not cover the corpus")
    })?;
    let value: Value = serde_json::from_str(text)
        .map_err(|e| format!("{RESULTS_PATH} is not a corpus result: {e}"))?;
    if !value.is_object() {
        return Err(format!(
            "{RESULTS_PATH} is not a corpus result: the top level is not an object"
        ));
    }
    let expected = string_member(&value, "expected")?;
    let failed = string_member(&value, "failed")?;
    if !failed.is_empty() {
        return Err(format!(
            "the corpus run failed {} cases: {}",
            failed.len(),
            failed.join(", ")
        ));
    }
    Ok(format!(
        "corpus: {} expected failures, no failed case",
        expected.len()
    ))
}

/// Returns one array member of the corpus result as strings.
///
/// `member` is the member name. The error names it when the member is absent,
/// is not an array, or holds a value that is not a string.
fn string_member<'a>(value: &'a Value, member: &str) -> Result<Vec<&'a str>, String> {
    let values = value.get(member).and_then(Value::as_array).ok_or_else(|| {
        format!("{RESULTS_PATH} is not a corpus result: {member} is not an array of strings")
    })?;
    values
        .iter()
        .map(|value| {
            value.as_str().ok_or_else(|| {
                format!(
                    "{RESULTS_PATH} is not a corpus result: {member} is not an array of strings"
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
