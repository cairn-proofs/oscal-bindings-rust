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

//! The adapter of the corpus `assessment-period` operation.
//!
//! The adapter parses the input with the generic parser and wraps the document
//! in a facade. It compares each bound with the expected period. The comparison
//! uses the canonical datetime form, so a zero offset and an equivalent
//! fraction have one representation.

use xtask::Archive;

use super::{Adapter, Case, input, object_member};
use crate::v1::json::Value;
use crate::v1::json::canonical::normalize_datetime;
use crate::v1::{DocumentFacade, parse};

/// The adapter of `assessment-period`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-category", "expected-period"],
    run,
};

/// Runs one `assessment-period` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let text = input::text(case, archive)?;
    let document = parse(text).map_err(|error| format!("{}: the parse fails: {error}", case.id))?;
    let facade = DocumentFacade::from(document);
    let wants_category = case.expected.contains(&"expected-category");

    if wants_category {
        return match facade.assessment_period() {
            Ok(_) => Err(format!("{}: the assessment period succeeds", case.id)),
            Err(error) => {
                input::check_category(&error, input::expected_category(case)?)?;
                Ok(())
            }
        };
    }

    let period = facade
        .assessment_period()
        .map_err(|error| format!("{}: the assessment period fails: {error}", case.id))?;
    let expected = input::value(case, "expected-period")
        .ok_or_else(|| format!("{}: expected-period is missing", case.id))?;

    for (name, bound) in [("start", period.start()), ("end", period.end())] {
        let expected_bound = object_member(expected, name)
            .ok_or_else(|| format!("{}: expected-period has no {name}", case.id))?;
        match (bound, expected_bound) {
            (None, Value::Null) => {}
            (Some(value), Value::String(expected_text)) => {
                let actual = normalize_datetime(value).unwrap_or_else(|| value.to_string());
                if actual != *expected_text {
                    return Err(format!(
                        "{}: the {name} is {actual}, expected {expected_text}",
                        case.id
                    ));
                }
            }
            (None, _) => {
                return Err(format!(
                    "{}: the {name} is empty, expected {expected_bound:?}",
                    case.id
                ));
            }
            (Some(_), _) => {
                return Err(format!(
                    "{}: the {name} has a value, expected {expected_bound:?}",
                    case.id
                ));
            }
        }
    }

    Ok(())
}
