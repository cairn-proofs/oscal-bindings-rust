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

//! The adapter of the corpus `element-types` operation.
//!
//! The adapter compares the list of [`element_types`] with the JSON array of
//! strings at the `expected` path of the case, item by item.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::json::{Value, read};
use crate::v1::{OSCAL_RELEASE, element_types};

/// The adapter of `element-types`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected"],
    run,
};

/// Runs one `element-types` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let expected_name = input::string(case, "expected")?;
    let expected_path = format!("corpus/{OSCAL_RELEASE}/{expected_name}");
    let expected_bytes = archive
        .file(&expected_path)
        .ok_or_else(|| format!("{}: the archive has no {expected_path}", case.id))?;
    let expected = match read(expected_bytes) {
        Ok(Value::Array(items)) => items
            .into_iter()
            .map(|item| match item {
                Value::String(name) => Ok(name),
                _ => Err(format!(
                    "{}: {expected_path} is not an array of strings",
                    case.id
                )),
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(format!(
                "{}: {expected_path} is not an array of strings",
                case.id
            ));
        }
    };

    let actual = element_types();
    if actual.len() != expected.len() {
        return Err(format!(
            "{}: {} element types, expected {}",
            case.id,
            actual.len(),
            expected.len()
        ));
    }
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        if *actual != expected.as_str() {
            return Err(format!(
                "{}: element type {index} is {actual}, expected {expected}",
                case.id
            ));
        }
    }
    Ok(())
}
