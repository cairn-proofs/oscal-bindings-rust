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

//! The adapter of the corpus `resolve-import` operation.
//!
//! The adapter parses the input document, maps the Normalized Path of the
//! case to an [`ImportReference`], builds a recording resolver from the
//! resolver table, and compares the target, the base URI and the requests
//! with the expected values.

use xtask::Archive;

use super::{Adapter, Case, input};
use crate::v1::json::Value;
use crate::v1::{
    Category, ImportReference, ResolverError, Retrieved, parse, resolve_import, serialize_bytes,
};

/// The adapter of `resolve-import`.
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &[
        "expected",
        "expected-category",
        "expected-base-uri",
        "expected-requests",
    ],
    run,
};

/// Runs one `resolve-import` case.
fn run(case: &Case<'_>, archive: &Archive) -> Result<(), String> {
    let document = parse(input::text(case, archive)?)
        .map_err(|error| format!("{}: the input does not parse: {error}", case.id))?;
    let path = input::string(case, "reference")?;
    let reference = import_reference(case, path)?;
    let base_uri = match input::value(case, "base-uri") {
        None => None,
        Some(Value::String(base_uri)) => Some(base_uri.as_str()),
        Some(_) => return Err(format!("{}: base-uri is not a string", case.id)),
    };
    let table = input::resolver(case, archive)?;
    let wants_category = case.expected.contains(&"expected-category");

    let mut requests = Vec::new();
    let mut malformed = None;
    let result = {
        let mut resolver = |uri: &str| {
            requests.push(uri.to_string());
            match table.iter().find(|(candidate, _)| candidate == uri) {
                Some((_, Ok(input::ResolverReply::Bytes(bytes, retrieval_uri)))) => {
                    Ok(Retrieved::new(bytes.clone(), retrieval_uri.clone()))
                }
                Some((_, Ok(input::ResolverReply::Category(Category::NotFound)))) => {
                    Err(ResolverError::not_found("not found"))
                }
                Some((_, Ok(input::ResolverReply::Category(Category::Read)))) => {
                    Err(ResolverError::read("read error"))
                }
                Some((_, Ok(input::ResolverReply::Category(category)))) => Err(
                    ResolverError::read(format!("unexpected category {category:?}")),
                ),
                Some((_, Err(error))) => {
                    if malformed.is_none() {
                        malformed = Some(error.clone());
                    }
                    Err(ResolverError::not_found("malformed resolver entry"))
                }
                None => Err(ResolverError::not_found("no entry")),
            }
        };
        resolve_import(&document, reference, base_uri, &mut resolver)
    };

    if let Some(error) = malformed {
        return Err(error);
    }

    match result {
        Err(error) => {
            if !wants_category {
                return Err(format!("{}: the resolution fails: {error}", case.id));
            }
            input::check_category(&error, input::expected_category(case)?)?;
        }
        Ok(resolved) => {
            if wants_category {
                return Err(format!("{}: the resolution returns a target", case.id));
            }
            let expected_name = input::string(case, "expected")?;
            let expected_path = format!("corpus/{}/{expected_name}", crate::v1::OSCAL_RELEASE);
            let expected_bytes = archive
                .file(&expected_path)
                .ok_or_else(|| format!("{}: the archive has no {expected_path}", case.id))?;
            let actual = input::canonical(&serialize_bytes(resolved.document()))?;
            let expected = input::canonical(expected_bytes)?;
            if actual != expected {
                return Err(format!(
                    "{}: the target differs from {expected_name}",
                    case.id
                ));
            }
            let expected_base_uri = input::expected_base_uri(case)?;
            if resolved.base_uri() != expected_base_uri {
                return Err(format!(
                    "{}: base URI {:?}, expected {:?}",
                    case.id,
                    resolved.base_uri(),
                    expected_base_uri
                ));
            }
        }
    }

    let expected_requests = input::strings(case, "expected-requests")?
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    if requests != expected_requests {
        return Err(format!(
            "{}: requests {requests:?}, expected {expected_requests:?}",
            case.id
        ));
    }
    Ok(())
}

/// Maps the six Normalized Path forms of a resolve-import case to an import
/// reference.
fn import_reference(case: &Case<'_>, path: &str) -> Result<ImportReference, String> {
    let invalid = || format!("{}: reference {path} names no import reference", case.id);
    if path == "$['system-security-plan']['import-profile']['href']" {
        return Ok(ImportReference::SystemSecurityPlan);
    }
    if path == "$['assessment-plan']['import-ssp']['href']" {
        return Ok(ImportReference::AssessmentPlan);
    }
    if path == "$['assessment-results']['import-ap']['href']" {
        return Ok(ImportReference::AssessmentResults);
    }
    if path == "$['plan-of-action-and-milestones']['import-ssp']['href']" {
        return Ok(ImportReference::PlanOfActionAndMilestones);
    }
    if let Some(index) = index_between(path, "$['profile']['imports'][", "]['href']") {
        return Ok(ImportReference::Profile(index));
    }
    if let Some(index) = index_between(
        path,
        "$['component-definition']['import-component-definitions'][",
        "]['href']",
    ) {
        return Ok(ImportReference::ComponentDefinition(index));
    }
    Err(invalid())
}

/// Parses the index between `prefix` and `suffix` in `path`.
fn index_between(path: &str, prefix: &str, suffix: &str) -> Option<usize> {
    path.strip_prefix(prefix)?
        .strip_suffix(suffix)?
        .parse::<usize>()
        .ok()
}
