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

//! Validation of a standalone OSCAL element against a named element type.
//!
//! [`element_types`] lists the element-type names of the pinned naming
//! manifest. [`validate_element`] reads one JSON value, checks it against the
//! schema object that the manifest gives for the named type, and, when the
//! value conforms, applies the element context queries of the constraint
//! manifest. Each failure is an [`Entry`] with a location in the array that
//! holds only the element, so each location starts with `$[0]`.

use std::sync::LazyLock;

use super::constraint::{self, Input};
use super::json;
use super::schema::{self, ElementType};
use super::{Category, Entry, Error, OSCAL_RELEASE};

/// The element-type names of the pinned naming manifest, in code-point order.
static ELEMENT_TYPES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    schema::vendored()
        .elements()
        .iter()
        .map(ElementType::name)
        .collect()
});

/// Returns the element-type names of OSCAL 1.2.3.
///
/// The list holds the kebab-case form of each canonical name of the naming
/// manifest, sorted by code point. It has one entry for each type, including
/// the document types and the unions. A caller passes one of these names to
/// [`validate_element`] (ELV-002).
pub fn element_types() -> &'static [&'static str] {
    ELEMENT_TYPES.as_slice()
}

/// The result of a validation of one standalone element.
///
/// The result states whether the element is valid and holds one [`Entry`] for
/// each failure. A result with a schema failure holds no constraint failure.
/// Only crate code builds a result; a caller reads it with the accessors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementValidation {
    /// The failures in schema walk order or constraint check order.
    failures: Vec<Entry>,
    /// The limit that stopped the collection of failures, when one did.
    limit: Option<&'static str>,
}

impl ElementValidation {
    /// Builds a complete result with `failures`.
    pub(crate) fn new(failures: Vec<Entry>) -> ElementValidation {
        ElementValidation {
            failures,
            limit: None,
        }
    }

    /// Builds an incomplete result whose failure list stopped at `limit`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the element tests cover the failure limit")
    )]
    pub(crate) fn incomplete(failures: Vec<Entry>, limit: &'static str) -> ElementValidation {
        ElementValidation {
            failures,
            limit: Some(limit),
        }
    }

    /// Tells whether the element is valid.
    ///
    /// The result is true when there is no failure and the list is complete.
    pub fn is_valid(&self) -> bool {
        self.failures.is_empty() && self.limit.is_none()
    }

    /// Returns one entry for each failure.
    ///
    /// A result with a schema failure lists the schema failures in walk order.
    /// Otherwise it lists the constraint failures in the order of the
    /// constraint check. No failure carries a departure (ELV-001, ELV-005).
    pub fn failures(&self) -> &[Entry] {
        &self.failures
    }

    /// Tells whether the failure list is incomplete (ELV-004).
    pub fn failures_incomplete(&self) -> bool {
        self.limit.is_some()
    }

    /// Returns the limit that stopped the failure list, or `None` when the
    /// list is complete (ELV-004).
    pub fn limit(&self) -> Option<&'static str> {
        self.limit
    }
}

/// Validates one standalone element of the type `element_type`.
///
/// `input` can be a `&str`, `String`, `&[u8]`, `Vec<u8>`, or another value that
/// implements `AsRef<[u8]>`. It can hold any JSON value: an object, an array,
/// or a scalar. `element_type` must equal one name of [`element_types`] byte
/// for byte, including case.
///
/// The function reads the JSON, checks it against the schema object that the
/// naming manifest gives for the type, and, when the element conforms, applies
/// the element context queries of the constraint manifest. Each location is a
/// Normalized Path in an array that holds only the element, so it starts with
/// `$[0]`. A result with a schema failure lists no constraint failure
/// (ELV-001, ELV-005, ELV-006).
///
/// The schema object of the type decides the result. An `enum` type with
/// `closed` false has its enum branch as its site, so it accepts only its
/// listed values. The required flags of PRS-032 belong to a union node, so a
/// variant type applies no flag of its union.
///
/// Errors:
///
/// - An unknown element type gives [`Category::UnknownElementType`] with no
///   limit and no entry (ELV-003).
/// - Invalid UTF-8, invalid JSON, a duplicate key, or a lone surrogate gives
///   the [`Category::Parse`] error of the JSON reader (ERR-001 item 1).
/// - Nesting deeper than 128 gives [`Category::LimitExceeded`] with the
///   `max-depth` limit (ELV-004 item 2, ERR-011).
///
/// No limit applies to the size of the input or to the number of failures. A
/// result lists each failure and never states that its list is incomplete.
pub fn validate_element(
    input: impl AsRef<[u8]>,
    element_type: &str,
) -> Result<ElementValidation, Error> {
    let Some(element) = schema::vendored().element(element_type) else {
        return Err(Error::new(
            Category::UnknownElementType,
            format!(
                "the element type {element_type:?} is not an element type of OSCAL {OSCAL_RELEASE}"
            ),
        ));
    };
    let tree = match json::read(input.as_ref()) {
        Ok(tree) => tree,
        Err(error) => {
            return Err(match error.limit() {
                Some(limit) => {
                    Error::new(Category::LimitExceeded, error.message()).with_limit(limit)
                }
                None => error,
            });
        }
    };
    let failures = check(element, &tree);
    Ok(ElementValidation::new(failures))
}

/// Checks `tree` as an element of `element` and returns each failure.
///
/// The schema check runs first. When it finds no failure, the constraint
/// check applies the element context queries for the same type. The two
/// checks use the same tree, so a builder and [`validate_element`] get the
/// same entries for the same element. The caller supplies an element type of
/// the vendored manifest. The function returns an empty vector when the
/// element is valid.
pub(crate) fn check(element: &ElementType, tree: &json::Value) -> Vec<Entry> {
    let failures = schema::vendored().check_element(element, tree);
    if !failures.is_empty() {
        return failures;
    }
    let manifest = constraint::vendored();
    manifest
        .check(&Input::Element {
            type_name: element.name(),
            value: tree,
            items: element.items(),
        })
        .iter()
        .map(|failure| super::parse::failure_entry(manifest, failure))
        .collect()
}

#[cfg(test)]
mod tests;
