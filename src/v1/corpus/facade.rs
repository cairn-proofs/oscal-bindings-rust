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

//! The adapter of the corpus `facade` operation.
//!
//! The adapter builds a facade from the input form of the case. It compares the
//! wrapper, body, metadata, OSCAL version, and body identifier with the
//! expected document. For an expected failure, it checks the error category
//! and the path of a file input.

use xtask::Archive;

use super::{Adapter, Case, input, object_member};
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::{Value, read};
use crate::v1::{DocumentBody, DocumentFacade, OSCAL_RELEASE, codec, parse, serialize_bytes};

/// The adapter of `facade`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &["bytes", "path"],
    expected: &["expected", "expected-category"],
    run,
};

/// Runs one `facade` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let wants_category = case.expected.contains(&"expected-category");
    let (result, input_path) = match case.input_form {
        None => (
            parse(input::text(case, archive)?).map(DocumentFacade::from),
            None,
        ),
        Some("bytes") => (DocumentFacade::parse(input::bytes(case, archive)?), None),
        Some("path") => {
            let path = input::path(case, archive, &input::inputs_dir())?;
            let result = DocumentFacade::parse_file(&path);
            (result, Some(path))
        }
        Some(form) => {
            return Err(format!(
                "{}: the adapter does not support input-form {form}",
                case.id
            ));
        }
    };

    let facade = match result {
        Ok(facade) => facade,
        Err(error) => {
            if !wants_category {
                return Err(format!(
                    "{}: the facade construction fails: {error}",
                    case.id
                ));
            }
            if let Some(path) = &input_path {
                if error.path() != Some(path.as_path()) {
                    return Err(format!(
                        "{}: the error path is {:?}, expected {}",
                        case.id,
                        error.path(),
                        path.display()
                    ));
                }
            }
            input::check_category(&error, input::expected_category(case)?)?;
            return Ok(());
        }
    };

    if wants_category {
        return Err(format!("{}: the facade construction succeeds", case.id));
    }

    let expected_name = input::string(case, "expected")?;
    let expected_path = format!("corpus/{OSCAL_RELEASE}/{expected_name}");
    let expected_bytes = archive
        .file(&expected_path)
        .ok_or_else(|| format!("{}: the archive has no {expected_path}", case.id))?;
    let expected_tree = read(expected_bytes)
        .map_err(|error| format!("{}: the expected file is not JSON: {error}", case.id))?;

    let actual_wrapper = input::canonical(&serialize_bytes(facade.wrapper()))?;
    let expected_wrapper = input::canonical(expected_bytes)?;
    if actual_wrapper != expected_wrapper {
        return Err(format!(
            "{}: the wrapper differs from {expected_name}",
            case.id
        ));
    }

    let document_type = input::string(case, "document-type")?;
    let expected_body = object_member(&expected_tree, document_type).ok_or_else(|| {
        format!(
            "{}: the expected document has no {document_type} body",
            case.id
        )
    })?;
    let actual_body = input::canonical(&body_bytes(facade.body()))?;
    let expected_body_canonical = canonical_form(expected_body).map_err(|error| {
        format!(
            "{}: the expected body has no canonical form: {error}",
            case.id
        )
    })?;
    if actual_body != expected_body_canonical {
        return Err(format!(
            "{}: the body differs from {expected_name}",
            case.id
        ));
    }

    let expected_metadata = object_member(expected_body, "metadata")
        .ok_or_else(|| format!("{}: the expected body has no metadata", case.id))?;
    let actual_metadata = input::canonical(&codec::encode_bytes(facade.metadata()))?;
    let expected_metadata_canonical = canonical_form(expected_metadata).map_err(|error| {
        format!(
            "{}: the expected metadata has no canonical form: {error}",
            case.id
        )
    })?;
    if actual_metadata != expected_metadata_canonical {
        return Err(format!(
            "{}: the metadata differs from {expected_name}",
            case.id
        ));
    }

    let expected_version = string_member(case, expected_metadata, "oscal-version", "metadata")?;
    if facade.oscal_version() != expected_version {
        return Err(format!(
            "{}: the OSCAL version is {}, expected {expected_version}",
            case.id,
            facade.oscal_version()
        ));
    }

    let expected_uuid = string_member(case, expected_body, "uuid", "body")?;
    if facade.uuid() != expected_uuid {
        return Err(format!(
            "{}: the body UUID is {}, expected {expected_uuid}",
            case.id,
            facade.uuid()
        ));
    }

    Ok(())
}

/// Encodes the borrowed body in the one JSON form of the codec.
fn body_bytes(body: DocumentBody<'_>) -> Vec<u8> {
    match body {
        DocumentBody::AssessmentPlan(body) => codec::encode_bytes(body),
        DocumentBody::AssessmentResults(body) => codec::encode_bytes(body),
        DocumentBody::Catalog(body) => codec::encode_bytes(body),
        DocumentBody::ComponentDefinition(body) => codec::encode_bytes(body),
        DocumentBody::MappingCollection(body) => codec::encode_bytes(body),
        DocumentBody::PlanOfActionAndMilestones(body) => codec::encode_bytes(body),
        DocumentBody::Profile(body) => codec::encode_bytes(body),
        DocumentBody::SystemSecurityPlan(body) => codec::encode_bytes(body),
    }
}

/// Returns a string member of an expected value.
fn string_member<'a>(
    case: &Case<'_>,
    value: &'a Value,
    name: &str,
    container: &str,
) -> Result<&'a str, String> {
    match object_member(value, name) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(format!(
            "{}: the expected {container} has no string {name}",
            case.id
        )),
    }
}
