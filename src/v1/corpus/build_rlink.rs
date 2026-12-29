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

//! The adapter of the corpus `build-rlink` operation.
//!
//! The adapter builds an rlink from the case arguments. It compares the
//! category of an error and, when the case states them, the constraint
//! failures. A successful result must have the canonical form of
//! `expected-element`.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::json::read;
use crate::v1::model::BackMatterResourceRlink;
use crate::v1::{Error, RlinkBuilder, codec};

/// The adapter of `build-rlink`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &[
        "expected-element",
        "expected-category",
        "expected-constraints",
    ],
    run,
};

/// Runs one `build-rlink` case.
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

    let rlink = result.map_err(|error| format!("{}: the builder fails: {error}", case.id))?;
    if case.expected.contains(&"expected-element") {
        let expected = input::value(case, "expected-element")
            .ok_or_else(|| format!("{}: expected-element is missing", case.id))?;
        let bytes = codec::encode_bytes(&rlink);
        let tree = read(&bytes)
            .map_err(|error| format!("{}: the built element is not JSON: {error}", case.id))?;
        let actual = input::element_canonical(&tree, None)?;
        let expected = input::element_canonical(expected, None)?;
        if actual != expected {
            return Err(format!(
                "{}: element {actual} differs from {expected}",
                case.id
            ));
        }
    }
    Ok(())
}

/// Builds the rlink, or returns the malformed-case error.
///
/// A model constructor error stays in the inner result, so the caller checks
/// its category in the same way as a builder error.
fn build(case: &Case<'_>) -> Result<Result<BackMatterResourceRlink, Error>, String> {
    input::arguments(case, &["href", "media-type", "hashes"])?;
    let href = input::argument_string(case, "href")?
        .ok_or_else(|| format!("{}: argument href is missing", case.id))?;
    let mut builder = RlinkBuilder::new(href);
    if let Some(media_type) = input::argument_string(case, "media-type")? {
        builder = builder.media_type(media_type);
    }
    if let Some(items) = input::argument_array(case, "hashes")? {
        let mut hashes = Vec::with_capacity(items.len());
        for item in items {
            match input::hash_item(case, item)? {
                Ok(hash) => hashes.push(hash),
                Err(error) => return Ok(Err(error)),
            }
        }
        builder = builder.hashes(hashes);
    }
    Ok(builder.build())
}
