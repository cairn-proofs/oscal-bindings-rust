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

//! The adapter of the corpus `parse` operation.
//!
//! The adapter requires the parse to fail and compares the category, the
//! entry count, the locations, the departures, and the version property with
//! the expected members of the case. It also checks that the crate-private
//! validity check rejects the same input.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};
use crate::v1::parse::{parse, valid};

/// The adapter of `parse`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &["bytes"],
    expected: &[
        "expected-category",
        "expected-min-failures",
        "expected-max-failures",
        "expected-locations",
        "expected-departures",
        "expected-version-property",
    ],
    run,
};

/// Runs one `parse` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let bytes = input::bytes(case, archive)?;
    let error = match parse(bytes) {
        Ok(_) => return Err(format!("{}: the parse succeeds", case.id)),
        Err(error) => error,
    };
    if valid(bytes) {
        return Err(format!("{}: the validity check accepts the input", case.id));
    }

    let category_name = input::string(case, "expected-category")?;
    let category = input::category(category_name)
        .ok_or_else(|| format!("{}: unknown category {category_name}", case.id))?;
    input::check_category(&error, category)?;

    if has(case, "expected-min-failures") {
        let minimum = input::integer(case, "expected-min-failures")?;
        if error.entries().len() < minimum {
            return Err(format!(
                "{}: {} entries are fewer than {minimum}",
                case.id,
                error.entries().len()
            ));
        }
    }
    if has(case, "expected-max-failures") {
        let maximum = input::integer(case, "expected-max-failures")?;
        if error.entries().len() > maximum {
            return Err(format!(
                "{}: {} entries are more than {maximum}",
                case.id,
                error.entries().len()
            ));
        }
    }

    if has(case, "expected-locations") {
        let mut actual = error
            .entries()
            .iter()
            .map(|entry| entry.location())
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

    let mut actual_departures = error
        .entries()
        .iter()
        .filter_map(|entry| {
            entry
                .departure()
                .map(|departure| (entry.location(), departure))
        })
        .collect::<Vec<_>>();
    let mut expected_departures = if has(case, "expected-departures") {
        input::departures(case, "expected-departures")?
    } else {
        Vec::new()
    };
    actual_departures.sort_unstable();
    expected_departures.sort_unstable();
    if actual_departures != expected_departures {
        return Err(format!(
            "{}: departures {actual_departures:?} differ from {expected_departures:?}",
            case.id
        ));
    }

    if has(case, "expected-version-property") {
        let expected = input::version_property(case, "expected-version-property")?;
        let actual = error
            .version()
            .map(|version| (version.declared(), version.active()));
        if actual != expected {
            return Err(format!(
                "{}: version property {actual:?} differs from {expected:?}",
                case.id
            ));
        }
    }
    Ok(())
}

/// Tells whether `field` is present in the case.
fn has(case: &Case<'_>, field: &str) -> bool {
    case.expected.contains(&field)
}
