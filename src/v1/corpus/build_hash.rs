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

//! The adapter of the corpus `build-hash` operation.
//!
//! The adapter builds a hash from the case arguments. It compares the
//! category of an error and, when the case states them, the constraint
//! failures. A successful result must have the canonical form of
//! `expected-element`.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::json::read;
use crate::v1::model::Hash;
use crate::v1::{Error, HashBuilder, codec};

/// The adapter of `build-hash`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &[
        "expected-element",
        "expected-category",
        "expected-constraints",
    ],
    run,
};

/// Runs one `build-hash` case.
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

    let hash = result.map_err(|error| format!("{}: the builder fails: {error}", case.id))?;
    if case.expected.contains(&"expected-element") {
        let expected = input::value(case, "expected-element")
            .ok_or_else(|| format!("{}: expected-element is missing", case.id))?;
        let bytes = codec::encode_bytes(&hash);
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

/// Builds the hash, or returns the malformed-case error.
///
/// A model constructor error stays in the inner result, so the caller checks
/// its category in the same way as a builder error.
fn build(case: &Case<'_>) -> Result<Result<Hash, Error>, String> {
    input::arguments(case, &["value", "algorithm"])?;
    let value = input::argument_string(case, "value")?
        .ok_or_else(|| format!("{}: argument value is missing", case.id))?;
    let mut builder = HashBuilder::new(value);
    if let Some(algorithm) = input::argument_string(case, "algorithm")? {
        builder = builder.algorithm(algorithm);
    }
    Ok(builder.build())
}
