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

//! The adapter of the corpus `validate-element` operation.
//!
//! The adapter validates the input file as the element type of the case. It
//! compares the validity, the pairs of constraint `id` and location, or the
//! locations of the failures. A case with `expected-category` compares the
//! category of the error.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::validate_element;

/// The adapter of `validate-element`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &[
        "expected-valid",
        "expected-category",
        "expected-constraints",
        "expected-locations",
    ],
    run,
};

/// Runs one `validate-element` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let element_type = input::string(case, "element-type")?;
    let bytes = input::bytes(case, archive)?;
    let result = validate_element(bytes, element_type);

    if case.expected.contains(&"expected-category") {
        return match result {
            Ok(_) => Err(format!("{}: the validation returns a result", case.id)),
            Err(error) => input::check_category(&error, input::expected_category(case)?),
        };
    }

    let validation =
        result.map_err(|error| format!("{}: the validation fails: {error}", case.id))?;
    let expected_valid = input::boolean(case, "expected-valid")?;
    if validation.is_valid() != expected_valid {
        return Err(format!(
            "{}: valid is {}, expected {expected_valid}",
            case.id,
            validation.is_valid()
        ));
    }

    // An incomplete list identifies a limit, so the corpus compares only the
    // validity of the result. No public operation gives such a result.
    if validation.limit().is_some() {
        return Ok(());
    }

    if case.expected.contains(&"expected-constraints") {
        let mut actual = validation
            .failures()
            .iter()
            .filter_map(|failure| failure.id().map(|id| (id, failure.location())))
            .collect::<Vec<_>>();
        let mut expected = input::constraints(case, "expected-constraints")?
            .into_iter()
            .map(|(id, location, _)| (id, location))
            .collect::<Vec<_>>();
        actual.sort_unstable();
        expected.sort_unstable();
        if actual != expected {
            return Err(format!(
                "{}: constraints {actual:?} differ from {expected:?}",
                case.id
            ));
        }
    }

    if case.expected.contains(&"expected-locations") {
        let mut actual = validation
            .failures()
            .iter()
            .map(|failure| failure.location())
            .collect::<Vec<_>>();
        let mut expected = input::strings(case, "expected-locations")?;
        actual.sort_unstable();
        expected.sort_unstable();
        if actual != expected {
            return Err(format!(
                "{}: locations {actual:?} differ from {expected:?}",
                case.id
            ));
        }
    }

    Ok(())
}
