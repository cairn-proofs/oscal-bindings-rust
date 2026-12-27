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

//! The adapter of the corpus `parse-report-file` operation.
//!
//! The adapter creates the input path of the case, runs
//! [`parse_report_file`], checks that an error names that path, and compares
//! the category, the constraint entries, and the canonical document.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};
use crate::v1::{parse_report_file, serialize_bytes};

/// The adapter of `parse-report-file`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-constraints", "expected", "expected-category"],
    run,
};

/// Runs one `parse-report-file` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let path = input::path(case, archive, &input::inputs_dir())?;
    let result = parse_report_file(&path);
    if let Err(error) = &result {
        if error.path() != Some(path.as_path()) {
            return Err(format!(
                "{}: the error path is {:?}, expected {}",
                case.id,
                error.path(),
                path.display()
            ));
        }
    }
    let result = result.map(|report| {
        let (document, entries) = report.into_parts();
        (serialize_bytes(&document), entries)
    });
    input::check_report(case, archive, result)
}
