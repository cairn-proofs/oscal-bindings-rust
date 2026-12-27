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

//! The adapter of the corpus `parse-report` operation.
//!
//! The adapter runs [`parse_report`] on the text or bytes of the case and
//! compares the error category, the constraint entries, and the canonical
//! form of the serialized document with the expected members.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};
use crate::v1::{parse_report, serialize_bytes};

/// The adapter of `parse-report`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &["bytes"],
    expected: &["expected-constraints", "expected", "expected-category"],
    run,
};

/// Runs one `parse-report` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let result = match case.input_form {
        None => parse_report(input::text(case, archive)?),
        Some("bytes") => parse_report(input::bytes(case, archive)?),
        Some(form) => {
            return Err(format!(
                "{}: the adapter does not support input-form {form}",
                case.id
            ));
        }
    };
    let result = result.map(|report| {
        let (document, entries) = report.into_parts();
        (serialize_bytes(&document), entries)
    });
    input::check_report(case, archive, result)
}
