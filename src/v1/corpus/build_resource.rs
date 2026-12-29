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

//! The adapter of the corpus `build-resource` operation.
//!
//! The adapter builds a resource from the case arguments. It compares the
//! category of an error and, when the case states them, the constraint
//! failures. A successful result compares its expected UUID or its canonical
//! element. A generated UUID is checked before it is removed from the
//! element comparison.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::json::read;
use crate::v1::model::{BackMatterResource, UuidDatatype};
use crate::v1::{Error, ResourceBuilder, codec};

/// The adapter of `build-resource`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &[
        "expected-uuid",
        "expected-element",
        "expected-category",
        "expected-constraints",
    ],
    run,
};

/// Runs one `build-resource` case.
fn run(case: &Case<'_>, _archive: &Archive) -> Result<(), String> {
    let result = build(case)?;
    if case.expected.contains(&"expected-category") {
        return match result {
            Ok(_) => Err(format!("{}: the builder returns an element", case.id)),
            Err(error) => {
                input::check_category(&error, input::expected_category(case)?)?;
                input::check_constraints(case, &error)
            }
        };
    }

    let resource = result.map_err(|error| format!("{}: the builder fails: {error}", case.id))?;
    if case.expected.contains(&"expected-uuid") {
        let expected = input::string(case, "expected-uuid")?;
        if &*resource.uuid != expected {
            return Err(format!(
                "{}: uuid {}, expected {expected}",
                case.id, &*resource.uuid
            ));
        }
    }

    if case.expected.contains(&"expected-element") {
        let expected = input::value(case, "expected-element")
            .ok_or_else(|| format!("{}: expected-element is missing", case.id))?;
        let generated = input::argument_value(case, "key").is_none()
            && input::argument_value(case, "identifier").is_none();
        if generated {
            if let Err(error) = UuidDatatype::new(&*resource.uuid) {
                return Err(format!(
                    "{}: uuid {} is not valid: {error}",
                    case.id, &*resource.uuid
                ));
            }
        }
        let bytes = codec::encode_bytes(&resource);
        let tree = read(&bytes)
            .map_err(|error| format!("{}: the built element is not JSON: {error}", case.id))?;
        let drop = generated.then_some("uuid");
        let actual = input::element_canonical(&tree, drop)?;
        let expected = input::element_canonical(expected, drop)?;
        if actual != expected {
            return Err(format!(
                "{}: element {actual} differs from {expected}",
                case.id
            ));
        }
    }
    Ok(())
}

/// Builds the resource, or returns the malformed-case error.
///
/// A model constructor error stays in the inner result, so the caller checks
/// its category in the same way as a builder error.
fn build(case: &Case<'_>) -> Result<Result<BackMatterResource, Error>, String> {
    input::arguments(
        case,
        &["key", "title", "identifier", "rlinks", "document-ids"],
    )?;
    let mut builder = ResourceBuilder::new();
    if let Some(key) = input::argument_string(case, "key")? {
        builder = builder.key(key);
    }
    if let Some(title) = input::argument_string(case, "title")? {
        builder = builder.title(title);
    }
    if let Some(identifier) = input::argument_string(case, "identifier")? {
        builder = builder.identifier(identifier);
    }
    if let Some(items) = input::argument_array(case, "rlinks")? {
        let mut rlinks = Vec::with_capacity(items.len());
        for item in items {
            match input::rlink_item(case, item)? {
                Ok(rlink) => rlinks.push(rlink),
                Err(error) => return Ok(Err(error)),
            }
        }
        builder = builder.rlinks(rlinks);
    }
    if let Some(items) = input::argument_array(case, "document-ids")? {
        let mut document_ids = Vec::with_capacity(items.len());
        for item in items {
            document_ids.push(input::document_id_item(case, item)?);
        }
        builder = builder.document_ids(document_ids);
    }
    Ok(builder.build())
}
