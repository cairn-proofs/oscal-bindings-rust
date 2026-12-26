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

//! The adapter of the corpus `parse-file` operation.
//!
//! The adapter creates the input path of the case, requires the file parse to
//! fail, checks the expected category, and verifies that the error names the
//! same path.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};
use crate::v1::parse_file;

/// The adapter of `parse-file`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-category"],
    run,
};

/// Runs one `parse-file` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let path = input::path(case, archive, &input::inputs_dir())?;
    let error = match parse_file(&path) {
        Ok(_) => {
            return Err(format!(
                "{}: the file parse succeeds for {}",
                case.id,
                path.display()
            ));
        }
        Err(error) => error,
    };
    if error.path() != Some(path.as_path()) {
        return Err(format!(
            "{}: the error path is {:?}, expected {}",
            case.id,
            error.path(),
            path.display()
        ));
    }
    let category_name = input::string(case, "expected-category")?;
    let category = input::category(category_name)
        .ok_or_else(|| format!("{}: unknown category {category_name}", case.id))?;
    input::check_category(&error, category)
}
