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

//! The load of the constraint manifest.
//!
//! The loader reads the JSON tree, checks the root and each entry in manifest
//! order, and stops at the first defect. The manifest comes from the pinned
//! archive, so the caller treats each error as fatal. The loader keeps each
//! entry, also an entry that is not reportable, so an entry position is the
//! position in the manifest file.

use std::collections::{BTreeMap, HashSet};

use super::{Entry, KeyField, Manifest, ManifestError, Rule};
use crate::v1::OSCAL_RELEASE;
use crate::v1::json::{Value, read};
use crate::v1::pattern::{Dialect, Pattern};
use crate::v1::query::Query;

/// The reader rejects the manifest bytes.
pub(super) const NOT_JSON: &str = "the manifest is not JSON";
/// `format` is not the number 1.
pub(super) const FORMAT: &str = "the format is not 1";
/// `oscal-release` is not the release of the binding.
pub(super) const RELEASE: &str = "the release is not the OSCAL release of the binding";
/// A required member is missing or has the wrong type.
pub(super) const SHAPE: &str = "a required member is missing or has the wrong type";
/// `kind` is not one of the seven kinds.
pub(super) const UNKNOWN_KIND: &str = "the kind is not a kind of the manifest";
/// A query does not parse.
pub(super) const QUERY: &str = "a query does not parse";
/// A `matches` pattern does not compile.
pub(super) const PATTERN: &str = "the pattern does not compile";
/// A cardinality bound is not a non-negative integer.
pub(super) const BOUND: &str = "a bound is not a non-negative integer";
/// A reportable entry has no `id`.
pub(super) const NO_ID: &str = "a reportable entry has no id";
/// An `index` entry is not reportable.
pub(super) const UNREPORTABLE_INDEX: &str = "an index entry is not reportable";

/// Reads and checks the manifest.
///
/// The function reads the root first, then each entry in order. It returns the
/// first error, with the entry position when the error is in an entry.
pub(super) fn load(bytes: &[u8]) -> Result<Manifest, ManifestError> {
    let value = read(bytes).map_err(|error| ManifestError {
        entry: None,
        reason: NOT_JSON,
        detail: error.to_string(),
    })?;
    let Value::Object(root) = &value else {
        return Err(problem(None, SHAPE, ""));
    };
    match member(root, "format") {
        Some(Value::Number(text)) if text == "1" => {}
        _ => return Err(problem(None, FORMAT, "")),
    }
    match member(root, "oscal-release") {
        Some(Value::String(release)) if release == OSCAL_RELEASE => {}
        Some(Value::String(release)) => {
            return Err(problem(None, RELEASE, release));
        }
        _ => return Err(problem(None, RELEASE, "")),
    }
    let Some(Value::Array(entries)) = member(root, "entries") else {
        return Err(problem(None, SHAPE, "entries"));
    };
    let mut loaded = Vec::with_capacity(entries.len());
    for (position, entry) in entries.iter().enumerate() {
        loaded.push(load_entry(entry, position)?);
    }
    Ok(Manifest { entries: loaded })
}

/// Builds one error with the reason and the detail.
fn problem(entry: Option<usize>, reason: &'static str, detail: impl Into<String>) -> ManifestError {
    ManifestError {
        entry,
        reason,
        detail: detail.into(),
    }
}

/// Returns the value of the member `name` of an object.
fn member<'a>(members: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    members
        .iter()
        .find(|(member, _)| member == name)
        .map(|(_, value)| value)
}

/// Returns the required member `name` of an object, or `SHAPE`.
fn required<'a>(
    members: &'a [(String, Value)],
    name: &str,
    entry: Option<usize>,
) -> Result<&'a Value, ManifestError> {
    member(members, name).ok_or_else(|| problem(entry, SHAPE, name))
}

/// Reads one entry at `position`.
fn load_entry(value: &Value, position: usize) -> Result<Entry, ManifestError> {
    let entry = Some(position);
    let Value::Object(members) = value else {
        return Err(problem(entry, SHAPE, "entry"));
    };
    let kind = match member(members, "kind") {
        Some(Value::String(kind)) => kind.as_str(),
        _ => return Err(problem(entry, UNKNOWN_KIND, "")),
    };
    let id = match member(members, "id") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some(id.clone()),
        Some(_) => return Err(problem(entry, SHAPE, "id")),
    };
    let departure = match member(members, "departure") {
        None => None,
        Some(Value::String(departure)) => Some(departure.clone()),
        Some(_) => return Err(problem(entry, SHAPE, "departure")),
    };
    let reportable = match required(members, "reportable", entry)? {
        Value::Bool(reportable) => *reportable,
        _ => return Err(problem(entry, SHAPE, "reportable")),
    };
    let context = required(members, "context", entry)?;
    let Value::Object(context) = context else {
        return Err(problem(entry, SHAPE, "context"));
    };
    let document_context = query_array(
        required(context, "document", entry)?,
        position,
        "context.document",
    )?;
    let Value::Object(elements) = required(context, "elements", entry)? else {
        return Err(problem(entry, SHAPE, "context.elements"));
    };
    let mut element_context = BTreeMap::new();
    for (name, value) in elements {
        let queries = query_array(value, position, "context.elements")?;
        element_context.insert(name.clone(), queries);
    }
    let target = query_array(required(members, "target", entry)?, position, "target")?;
    let rule = load_rule(kind, members, position)?;
    if reportable && id.is_none() {
        return Err(problem(entry, NO_ID, ""));
    }
    if matches!(rule, Rule::Index { .. }) && !reportable {
        return Err(problem(entry, UNREPORTABLE_INDEX, ""));
    }
    Ok(Entry {
        id,
        departure,
        reportable,
        document_context,
        element_context,
        target,
        rule,
    })
}

/// Parses each query of an array member.
fn query_array(
    value: &Value,
    position: usize,
    member_name: &str,
) -> Result<Vec<Query>, ManifestError> {
    let Value::Array(items) = value else {
        return Err(problem(Some(position), SHAPE, member_name));
    };
    items
        .iter()
        .map(|item| {
            let Value::String(text) = item else {
                return Err(problem(Some(position), SHAPE, member_name));
            };
            Query::parse(text).map_err(|error| ManifestError {
                entry: Some(position),
                reason: QUERY,
                detail: format!("{text}: {error}"),
            })
        })
        .collect()
}

/// Reads a required string member.
fn string<'a>(
    members: &'a [(String, Value)],
    name: &str,
    position: usize,
) -> Result<&'a str, ManifestError> {
    match required(members, name, Some(position))? {
        Value::String(text) => Ok(text),
        _ => Err(problem(Some(position), SHAPE, name)),
    }
}

/// Reads a required boolean member.
fn boolean(
    members: &[(String, Value)],
    name: &str,
    position: usize,
) -> Result<bool, ManifestError> {
    match required(members, name, Some(position))? {
        Value::Bool(value) => Ok(*value),
        _ => Err(problem(Some(position), SHAPE, name)),
    }
}

/// Reads the key fields of an entry.
fn key_fields(value: &Value, position: usize) -> Result<Vec<KeyField>, ManifestError> {
    let Value::Array(fields) = value else {
        return Err(problem(Some(position), SHAPE, "key-fields"));
    };
    fields
        .iter()
        .map(|field| {
            let Value::Object(field) = field else {
                return Err(problem(Some(position), SHAPE, "key-fields"));
            };
            let target = query_array(
                required(field, "target", Some(position))?,
                position,
                "key-fields.target",
            )?;
            let prefix = match member(field, "prefix") {
                None => None,
                Some(Value::String(prefix)) => Some(prefix.clone()),
                Some(_) => return Err(problem(Some(position), SHAPE, "prefix")),
            };
            Ok(KeyField { target, prefix })
        })
        .collect()
}

/// Reads a non-negative integer bound.
fn bound(
    members: &[(String, Value)],
    name: &str,
    position: usize,
) -> Result<Option<u64>, ManifestError> {
    match member(members, name) {
        None => Ok(None),
        Some(Value::Number(text))
            if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            text.parse::<u64>()
                .map(Some)
                .map_err(|_| problem(Some(position), BOUND, name))
        }
        Some(_) => Err(problem(Some(position), BOUND, name)),
    }
}

/// Reads the members of the kind `kind`.
fn load_rule(
    kind: &str,
    members: &[(String, Value)],
    position: usize,
) -> Result<Rule, ManifestError> {
    match kind {
        "allowed-values" => {
            let Value::Array(values) = required(members, "values", Some(position))? else {
                return Err(problem(Some(position), SHAPE, "values"));
            };
            let mut set = HashSet::with_capacity(values.len());
            for value in values {
                match value {
                    Value::String(text) => {
                        set.insert(text.clone());
                    }
                    _ => return Err(problem(Some(position), SHAPE, "values")),
                }
            }
            let allow_other = boolean(members, "allow-other", position)?;
            Ok(Rule::AllowedValues {
                values: set,
                allow_other,
            })
        }
        "matches" => {
            let source = string(members, "pattern", position)?;
            let pattern = Pattern::new(Dialect::IRegexp, source)
                .map_err(|error| problem(Some(position), PATTERN, format!("{source}: {error}")))?;
            Ok(Rule::Matches { pattern })
        }
        "has-cardinality" => Ok(Rule::HasCardinality {
            min: bound(members, "min-occurs", position)?,
            max: bound(members, "max-occurs", position)?,
        }),
        "is-unique" => Ok(Rule::IsUnique {
            key_fields: key_fields(required(members, "key-fields", Some(position))?, position)?,
        }),
        "index" => Ok(Rule::Index {
            name: string(members, "index-name", position)?.to_string(),
            key_fields: key_fields(required(members, "key-fields", Some(position))?, position)?,
            partial: boolean(members, "partial", position)?,
        }),
        "index-has-key" => {
            if let Some(partial) = member(members, "partial") {
                if !matches!(partial, Value::Bool(_)) {
                    return Err(problem(Some(position), SHAPE, "partial"));
                }
            }
            Ok(Rule::IndexHasKey {
                name: string(members, "index-name", position)?.to_string(),
                key_fields: key_fields(required(members, "key-fields", Some(position))?, position)?,
            })
        }
        "expect" => {
            let text = string(members, "test", position)?;
            let test = Query::parse(text).map_err(|error| ManifestError {
                entry: Some(position),
                reason: QUERY,
                detail: format!("{text}: {error}"),
            })?;
            Ok(Rule::Expect { test })
        }
        _ => Err(problem(Some(position), UNKNOWN_KIND, kind)),
    }
}
