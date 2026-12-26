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

//! The adapter of the corpus `round-trip` operation.
//!
//! The adapter parses the input through the generic parser and through the
//! typed parser of the case, serializes both results, and compares their
//! canonical forms with the expected file. It also checks that the
//! crate-private validity check accepts the input.

use xtask::Archive;

use super::input;
use super::{Adapter, Case};
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::read;
use crate::v1::parse::{parse, parse_file, valid};
use crate::v1::{OSCAL_RELEASE, serialize_bytes};

/// The adapter of `round-trip`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &["bytes", "path"],
    expected: &["expected"],
    run,
};

/// Runs one `round-trip` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let bytes = input::bytes(case, archive)?;
    if !valid(bytes) {
        return Err(format!("{}: the validity check rejects the input", case.id));
    }
    let text = input::text(case, archive)?;

    let document = match case.input_form {
        None => parse(text),
        Some("bytes") => parse(bytes),
        Some("path") => {
            let path = input::path(case, archive, &input::inputs_dir())?;
            parse_file(&path)
        }
        Some(form) => {
            return Err(format!(
                "{}: the adapter does not support input-form {form}",
                case.id
            ));
        }
    }
    .map_err(|error| format!("{}: the parse fails: {error}", case.id))?;

    let generic = canonical(&serialize_bytes(&document))?;
    let typed = input::typed(input::string(case, "document-type")?, text)?
        .map_err(|error| format!("{}: the typed parse fails: {error}", case.id))?;
    let typed = canonical(&typed)?;

    let expected_name = input::string(case, "expected")?;
    let expected_path = format!("corpus/{OSCAL_RELEASE}/{expected_name}");
    let expected_bytes = archive
        .file(&expected_path)
        .ok_or_else(|| format!("{}: the archive has no {expected_path}", case.id))?;
    let expected = canonical(expected_bytes)?;

    if generic != expected {
        return Err(format!(
            "{}: the serialized document differs from {expected_name}",
            case.id
        ));
    }
    if typed != expected {
        return Err(format!(
            "{}: the typed serialization differs from {expected_name}",
            case.id
        ));
    }
    Ok(())
}

/// Returns the canonical JSON form of `bytes`, or an adapter error.
fn canonical(bytes: &[u8]) -> Result<String, String> {
    let tree = read(bytes).map_err(|error| format!("the output is not JSON: {error}"))?;
    canonical_form(&tree).map_err(|error| format!("the output has no canonical form: {error}"))
}
