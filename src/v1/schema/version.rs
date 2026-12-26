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

//! The declared OSCAL version of one document tree.
//!
//! The schema check uses these functions for the rule of PRS-025 and PRS-026.
//! The declared version is the `oscal-version` member of the `metadata` of a
//! root document body. A revision has its own `oscal-version`, and this module
//! never reads it.

use super::vendored;
use crate::v1::OSCAL_RELEASE;
use crate::v1::json::Value;

/// Returns the declared version of the one document body in `tree`.
///
/// The function returns `None` when the root is not an object, when its keys
/// name no document type or more than one document type, when the selected body
/// or its `metadata` is not an object, or when `metadata.oscal-version` is not a
/// string. It does not read the `oscal-version` of a revision (PRS-025.03).
pub(crate) fn declared_version(tree: &Value) -> Option<&str> {
    let Value::Object(members) = tree else {
        return None;
    };

    let mut selected = None;
    for (name, body) in members {
        if is_document_key(name) {
            if selected.is_some() {
                return None;
            }
            selected = Some(body);
        }
    }
    let Value::Object(body_members) = selected? else {
        return None;
    };
    let Value::Object(metadata) = member(body_members, "metadata")? else {
        return None;
    };
    match member(metadata, "oscal-version")? {
        Value::String(version) => Some(version),
        _ => None,
    }
}

/// Returns the leading major-number text of `value`.
///
/// The major number is the leading run of ASCII digits, with leading zeros
/// removed. An all-zero run gives `"0"`. The function returns `None` when the
/// value starts with a non-digit. It compares text, so a number larger than
/// `u64` needs no conversion (PRS-025.01 and PRS-025.02).
pub(crate) fn major(value: &str) -> Option<&str> {
    let end = value
        .as_bytes()
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if end == 0 {
        return None;
    }
    let digits = &value[..end];
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        Some("0")
    } else {
        Some(significant)
    }
}

/// Tells whether `value` has a major number other than the active release.
///
/// A value with no major number gives `false` (PRS-026.04).
pub(crate) fn other_major(value: &str) -> bool {
    match (major(value), major(OSCAL_RELEASE)) {
        (Some(declared), Some(active)) => declared != active,
        _ => false,
    }
}

/// Tells whether `name` is the root key of one document type of the schema.
fn is_document_key(name: &str) -> bool {
    vendored()
        .documents
        .iter()
        .any(|(document, _)| document.body_field() == name)
}

/// Returns the value of the first member named `name`.
fn member<'a>(members: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    members
        .iter()
        .find_map(|(member, value)| (member == name).then_some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::json::read;

    /// Reads one test tree.
    fn tree(text: &str) -> Value {
        read(text.as_bytes()).expect("the test input is JSON")
    }

    /// Returns the declared version of a test tree.
    fn version_of(text: &str) -> Option<String> {
        declared_version(&tree(text)).map(str::to_string)
    }

    /// The major number is the leading digits without leading zeros.
    ///
    /// spec: PRS-025.01
    #[test]
    fn major_numbers() {
        for (value, expected) in [
            ("1.0.0-rc2", "1"),
            ("1.2", "1"),
            ("2", "2"),
            ("2.0.0-rc1", "2"),
            ("10.0.0", "10"),
            ("0.9.0", "0"),
            ("01.0", "1"),
            ("000", "0"),
            ("1234567890123456789012345", "1234567890123456789012345"),
        ] {
            assert_eq!(major(value), Some(expected), "{value}");
        }
    }

    /// A value that starts with no ASCII digit has no major number.
    ///
    /// spec: PRS-025.02
    #[test]
    fn no_major_number() {
        for value in ["abc", "", "+1", " 1"] {
            assert_eq!(major(value), None, "{value:?}");
        }
    }

    /// Only the oscal-version of the document metadata is the declared
    /// version.
    ///
    /// spec: PRS-025.03
    #[test]
    fn declared_version_of_the_metadata() {
        let text = r#"{"catalog":{"metadata":{"oscal-version":"1.2.3","revisions":[{"version":"1","oscal-version":"2.0.0"}]}}}"#;
        assert_eq!(version_of(text).as_deref(), Some("1.2.3"));

        for text in [
            "[]",
            r#"{"unknown":{}}"#,
            r#"{"catalog":1}"#,
            r#"{"catalog":{}}"#,
            r#"{"catalog":{"metadata":{}}}"#,
            r#"{"catalog":{},"profile":{}}"#,
            r#"{"catalog":{"metadata":"1.2.3"}}"#,
            r#"{"catalog":{"metadata":{"oscal-version":1}}}"#,
        ] {
            assert_eq!(version_of(text), None, "{text}");
        }
    }
}
