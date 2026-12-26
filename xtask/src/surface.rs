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

//! The check of the public surface against the operation entries of the record.
//!
//! `cargo public-api` prints one line for each public item. [`check`] reads that
//! listing and the `operations` member of the traceability record. Each entry
//! names a public item by its path from the crate root, and the entry of a type
//! covers its fields, variants, associated items and implementations. A public
//! item outside `oscal_bindings::v1::model` needs one entry. The modules
//! `oscal_bindings` and `oscal_bindings::v1` need no entry, and the generated
//! model types below `oscal_bindings::v1::model` need no entry.
//!
//! The reader removes each leading attribute of a listing line. It then finds
//! the crate path of the line. An implementation belongs to the type after the
//! first ` for ` at angle-bracket depth 0, or to the first crate path of the
//! line when that text holds no path. Each other line belongs to its first
//! crate path. A line with no crate path is a failure, so a change of the
//! format of `cargo public-api` cannot pass in silence.
//!
//! The failures keep the order of the listing, then the order of the entries.
//! [`check`] returns a report when no failure exists, and every failure
//! otherwise.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// One operation entry of the traceability record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// The path of the public item from the crate root.
    pub name: String,
    /// The contract identifiers that the entry cites.
    pub requirements: Vec<String>,
}

/// The counts of a successful surface check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    /// The number of listing lines that hold a public item.
    pub items: usize,
    /// The number of operation entries of the record.
    pub entries: usize,
}

/// The kind of public item that one listing line describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A `pub mod` line. A module needs no entry.
    Module,
    /// A struct, enum, function, constant, variant, field or associated item.
    Item,
    /// An inherent or trait implementation.
    Implementation,
}

/// One public item of the listing.
#[derive(Debug, Clone)]
struct Item {
    /// The path of the item, or of the type of an implementation.
    path: String,
    /// The kind of the item.
    kind: Kind,
    /// Whether the path is in `oscal_bindings::v1::model`.
    model: bool,
}

/// Reads the `operations` member of the traceability record.
///
/// The member must be an array of objects with a string `name`. The
/// `requirements` member is optional, because the surface check needs only the
/// name. The function returns one message when the record is not JSON, when it
/// has no `operations` array, or when an entry has no string `name`.
pub fn operations(record: &str) -> Result<Vec<Operation>, String> {
    let value: Value =
        serde_json::from_str(record).map_err(|e| format!("the record is not JSON: {e}"))?;
    let entries = value
        .get("operations")
        .and_then(Value::as_array)
        .ok_or_else(|| "the record has no operations array".to_string())?;
    let mut operations = Vec::new();
    for (position, entry) in entries.iter().enumerate() {
        let object = entry
            .as_object()
            .ok_or_else(|| format!("operation {position} is not an object"))?;
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("operation {position} has no string name"))?;
        let requirements = object
            .get("requirements")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        operations.push(Operation {
            name: name.to_string(),
            requirements,
        });
    }
    Ok(operations)
}

/// Checks a `cargo public-api` listing against the operation entries.
///
/// The function returns a report with the number of public items and entries
/// when each item is covered and each entry names an item. Otherwise it
/// returns every failure. A record that cannot be read has one failure.
pub fn check(listing: &str, record: &str) -> Result<Report, Vec<String>> {
    let operations = operations(record).map_err(|message| vec![message])?;
    let mut failures = Vec::new();
    let mut item_paths: BTreeSet<String> = BTreeSet::new();
    let mut items = 0;
    for line in listing.lines() {
        match read_line(line) {
            Ok(None) => {}
            Ok(Some(item)) => {
                items += 1;
                if item.kind == Kind::Item {
                    item_paths.insert(item.path.clone());
                }
                if item.kind == Kind::Module || item.model {
                    continue;
                }
                let covered = operations
                    .iter()
                    .any(|operation| covers(&operation.name, &item.path));
                if !covered {
                    failures.push(format!("no entry covers {}", item.path));
                }
            }
            Err(failure) => failures.push(failure),
        }
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for operation in &operations {
        *counts.entry(operation.name.as_str()).or_default() += 1;
    }
    let mut duplicate_reported: BTreeSet<&str> = BTreeSet::new();
    for operation in &operations {
        let name = operation.name.as_str();
        if counts[name] > 1 && duplicate_reported.insert(name) {
            failures.push(format!("entry name occurs {} times: {name}", counts[name]));
        }
        if !item_paths.contains(name) {
            failures.push(format!("entry name is not a public item: {name}"));
        }
    }
    if failures.is_empty() {
        Ok(Report {
            items,
            entries: operations.len(),
        })
    } else {
        Err(failures)
    }
}

/// Reads one listing line.
///
/// The function returns `Ok(None)` for an empty line. It removes each leading
/// attribute, then finds the crate path. A module must be `oscal_bindings` or
/// below `oscal_bindings::v1`, and each other item must be below
/// `oscal_bindings::v1`. An item below `oscal_bindings::v1::model` needs no
/// entry.
fn read_line(line: &str) -> Result<Option<Item>, String> {
    let text = strip_attributes(line.trim_start());
    if text.trim().is_empty() {
        return Ok(None);
    }
    let is_module = text.starts_with("pub mod ");
    let is_impl = text.starts_with("impl") || text.starts_with("unsafe impl");
    let path = if is_impl {
        impl_owner(text)
    } else {
        first_crate_path(text)
    };
    let Some(path) = path else {
        return Err(format!("line has no crate path: {text}"));
    };
    let kind = if is_module {
        Kind::Module
    } else if is_impl {
        Kind::Implementation
    } else {
        Kind::Item
    };
    if is_module {
        if path == "oscal_bindings"
            || path == "oscal_bindings::v1"
            || path.starts_with("oscal_bindings::v1::")
        {
            return Ok(Some(Item {
                path: path.to_string(),
                kind,
                model: false,
            }));
        }
        return Err(format!("module is outside oscal_bindings::v1: {path}"));
    }
    if !path.starts_with("oscal_bindings::v1::") {
        return Err(format!("public item is outside oscal_bindings::v1: {path}"));
    }
    let model =
        path == "oscal_bindings::v1::model" || path.starts_with("oscal_bindings::v1::model::");
    Ok(Some(Item {
        path: path.to_string(),
        kind,
        model,
    }))
}

/// Reports whether the entry name `entry` covers `path`.
///
/// An entry covers the item that it names and each item below it, such as a
/// field, a variant, an associated item or an implementation of a type.
fn covers(entry: &str, path: &str) -> bool {
    path == entry
        || path
            .strip_prefix(entry)
            .is_some_and(|rest| rest.starts_with("::"))
}

/// Removes each leading `#[...]` attribute from a line.
///
/// The scan counts brackets and skips the text of string literals, so
/// `#[doc = "a]b"]` is one attribute. A line with an unterminated attribute
/// keeps the attribute, and the missing crate path then fails the line.
fn strip_attributes(line: &str) -> &str {
    let mut rest = line.trim_start();
    while rest.starts_with("#[") {
        let Some(end) = attribute_end(rest.as_bytes()) else {
            return rest;
        };
        rest = rest[end..].trim_start();
    }
    rest
}

/// Returns the index after the closing bracket of the attribute at `bytes[0]`.
///
/// Brackets inside a string literal do not change the nesting depth. A reverse
/// solidus in a string literal escapes the next byte.
fn attribute_end(bytes: &[u8]) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut position = 0;
    while position < bytes.len() {
        let byte = bytes[position];
        if in_string {
            if byte == b'\\' {
                position += 2;
                continue;
            }
            if byte == b'"' {
                in_string = false;
            }
            position += 1;
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' => depth += 1,
            b']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(position + 1);
                }
            }
            _ => {}
        }
        position += 1;
    }
    None
}

/// Returns the first crate path of `text`, or `None` when it holds none.
///
/// A crate path is `oscal_bindings` followed by zero or more `::` and an
/// identifier. The character before it must not be a letter, a digit, `_` or
/// `:`, and the literal must not be the prefix of a longer identifier.
fn first_crate_path(text: &str) -> Option<&str> {
    const CRATE: &str = "oscal_bindings";
    let bytes = text.as_bytes();
    let mut start = 0;
    while let Some(found) = text[start..].find(CRATE) {
        let begin = start + found;
        let literal_end = begin + CRATE.len();
        let before_ok =
            begin == 0 || (!is_identifier_continue(bytes[begin - 1]) && bytes[begin - 1] != b':');
        if !before_ok || (literal_end < bytes.len() && is_identifier_continue(bytes[literal_end])) {
            start = begin + 1;
            continue;
        }
        let mut end = literal_end;
        while text[end..].starts_with("::") {
            let identifier_start = end + 2;
            if identifier_start >= bytes.len() || !is_identifier_start(bytes[identifier_start]) {
                break;
            }
            let mut identifier_end = identifier_start + 1;
            while identifier_end < bytes.len() && is_identifier_continue(bytes[identifier_end]) {
                identifier_end += 1;
            }
            end = identifier_end;
        }
        return Some(&text[begin..end]);
    }
    None
}

/// Returns the crate path that owns an implementation line.
///
/// The owner is the first crate path after the first ` for ` at angle-bracket
/// depth 0. When that text has no crate path, the owner is the first crate path
/// of the line.
fn impl_owner(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut position = 0;
    while position < bytes.len() {
        match bytes[position] {
            b'<' => depth += 1,
            b'>' => depth -= 1,
            b' ' if depth == 0 && text[position..].starts_with(" for ") => {
                return first_crate_path(&text[position + 5..]).or_else(|| first_crate_path(text));
            }
            _ => {}
        }
        position += 1;
    }
    first_crate_path(text)
}

/// Reports whether `byte` starts a Rust identifier.
fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Reports whether `byte` continues a Rust identifier.
fn is_identifier_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[cfg(test)]
mod tests;
