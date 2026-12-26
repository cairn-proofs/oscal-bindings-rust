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

//! The adapter of the corpus `parse-typed` operation.
//!
//! The adapter requires the typed parser of the requested document type to
//! fail, and compares its error category with the expected category.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};

/// The adapter of `parse-typed`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-category"],
    run,
};

/// Runs one `parse-typed` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let key = input::string(case, "document-type")?;
    let text = input::text(case, archive)?;
    let error = match input::typed(key, text)? {
        Ok(_) => {
            return Err(format!(
                "{}: the typed parser accepts the document",
                case.id
            ));
        }
        Err(error) => error,
    };
    let category_name = input::string(case, "expected-category")?;
    let category = input::category(category_name)
        .ok_or_else(|| format!("{}: unknown category {category_name}", case.id))?;
    input::check_category(&error, category)
}
