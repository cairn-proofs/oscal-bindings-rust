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

//! The adapter of the corpus `parse-report-typed` operation.
//!
//! The adapter runs the typed report form of the requested document type on
//! the input and compares the category, the constraint entries, and the
//! canonical document.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};

/// The adapter of `parse-report-typed`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-constraints", "expected", "expected-category"],
    run,
};

/// Runs one `parse-report-typed` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let key = input::string(case, "document-type")?;
    let text = input::text(case, archive)?;
    let result = input::typed_report(key, text)?;
    input::check_report(case, archive, result)
}
