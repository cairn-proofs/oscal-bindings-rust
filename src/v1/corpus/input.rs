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

//! Shared readers of corpus case inputs and expected values.
//!
//! The adapters use this module for the case object, the archive input, the
//! temporary input files, the category tree, the typed parsers, and the
//! canonical form. An error names the case and the member that has an
//! unexpected shape.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::Archive;

use super::Case;
use crate::v1::DocumentIdInput;
use crate::v1::json::Value;
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::read;
use crate::v1::model::{
    BackMatterResourceRlink, Hash, HashAlgorithm, StringDatatype, UriReferenceDatatype,
};
use crate::v1::parse::{
    parse_assessment_plan, parse_assessment_results, parse_catalog, parse_component_definition,
    parse_mapping_collection, parse_plan_of_action_and_milestones, parse_profile,
    parse_report_assessment_plan, parse_report_assessment_results, parse_report_catalog,
    parse_report_component_definition, parse_report_mapping_collection,
    parse_report_plan_of_action_and_milestones, parse_report_profile,
    parse_report_system_security_plan, parse_system_security_plan,
};
use crate::v1::{Category, Document, Entry, Error, OSCAL_RELEASE, Report, serialize_bytes};

/// The serialized document and entries of a successful report operation.
type ReportResult = Result<(Vec<u8>, Vec<Entry>), Error>;

/// One answer of a resolver table of a corpus case.
#[derive(Clone, Debug)]
pub(crate) enum ResolverReply {
    /// The bytes of an archive file and their retrieval URI.
    Bytes(Vec<u8>, String),
    /// An error category. Only not-found and read-error are valid.
    Category(Category),
}

/// The entries of a resolver table, with the error text of each malformed
/// entry.
pub(crate) type ResolverTable = Vec<(String, Result<ResolverReply, String>)>;

/// Reads the `resolver` object of a case.
///
/// Each member name is a URI. An entry with an `input` member gives the bytes
/// of that archive file and the optional `retrieval-uri`, or the URI. An entry
/// with a `category` member gives a resolver error of that category. The
/// function keeps a malformed entry as its error text, so the adapter reports
/// it after the call when the operation requests that URI.
pub(crate) fn resolver(case: &Case<'_>, archive: &Archive) -> Result<ResolverTable, String> {
    let Some(Value::Object(members)) = value(case, "resolver") else {
        return Err(format!("{}: resolver is not an object", case.id));
    };
    Ok(members
        .iter()
        .map(|(uri, value)| (uri.clone(), resolver_entry(case, archive, uri, value)))
        .collect())
}

/// Reads one entry of a resolver table.
fn resolver_entry(
    case: &Case<'_>,
    archive: &Archive,
    uri: &str,
    value: &Value,
) -> Result<ResolverReply, String> {
    let Value::Object(members) = value else {
        return Err(format!(
            "{}: the resolver entry {uri} is not an object",
            case.id
        ));
    };
    let member = |name: &str| {
        members
            .iter()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, value)| value)
    };
    if let Some(input) = member("input") {
        let Value::String(input) = input else {
            return Err(format!(
                "{}: the resolver entry {uri} has no string input",
                case.id
            ));
        };
        let path = format!("corpus/{OSCAL_RELEASE}/{input}");
        let bytes = archive
            .file(&path)
            .ok_or_else(|| format!("{}: the archive has no {path}", case.id))?
            .to_vec();
        let retrieval_uri = match member("retrieval-uri") {
            None => uri.to_string(),
            Some(Value::String(retrieval_uri)) => retrieval_uri.clone(),
            Some(_) => {
                return Err(format!(
                    "{}: the resolver entry {uri} has no string retrieval-uri",
                    case.id
                ));
            }
        };
        return Ok(ResolverReply::Bytes(bytes, retrieval_uri));
    }
    if let Some(category) = member("category") {
        let Value::String(category) = category else {
            return Err(format!(
                "{}: the resolver entry {uri} has no string category",
                case.id
            ));
        };
        return match category.as_str() {
            "not-found" => Ok(ResolverReply::Category(Category::NotFound)),
            "read-error" => Ok(ResolverReply::Category(Category::Read)),
            _ => Err(format!(
                "{}: the resolver entry {uri} has category {category}",
                case.id
            )),
        };
    }
    Err(format!(
        "{}: the resolver entry {uri} has neither input nor category",
        case.id
    ))
}

/// Returns `expected-base-uri` as a string, or `None` for null or a missing
/// member.
pub(crate) fn expected_base_uri<'a>(case: &Case<'a>) -> Result<Option<&'a str>, String> {
    match value(case, "expected-base-uri") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(format!(
            "{}: expected-base-uri is neither null nor a string",
            case.id
        )),
    }
}

/// The category names of the corpus and their error categories.
///
/// `limit-exceeded` is not a category of the corpus list, so it has no entry.
pub(crate) const CATEGORIES: [(&str, Category); 10] = [
    ("parse-error", Category::Parse),
    ("document-type-mismatch", Category::DocumentTypeMismatch),
    ("not-found", Category::NotFound),
    ("access-error", Category::Access),
    ("unknown-element-type", Category::UnknownElementType),
    ("read-error", Category::Read),
    ("builder-error", Category::Builder),
    ("reference-error", Category::Reference),
    ("integrity-error", Category::Integrity),
    ("resolution-error", Category::Resolution),
];

/// Returns the value of `name` in the case object, or `None` when the member
/// is absent.
pub(crate) fn value<'a>(case: &Case<'a>, name: &str) -> Option<&'a Value> {
    match case.value {
        Value::Object(members) => member_value(members, name),
        _ => None,
    }
}

/// Returns the value of `name` in an object, or `None` when it is absent.
fn member_value<'a>(members: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    members
        .iter()
        .find(|(member, _)| member == name)
        .map(|(_, value)| value)
}

/// Returns the string `member_name` of one item of the array member `name`.
fn required_item_string<'a>(
    members: &'a [(String, Value)],
    case_id: &str,
    name: &str,
    member_name: &str,
) -> Result<&'a str, String> {
    match member_value(members, member_name) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(format!(
            "{case_id}: {name} has an item without a string {member_name}"
        )),
    }
}

/// Returns the string member `name` of the case.
///
/// A missing or non-string member is an error that names the member.
pub(crate) fn string<'a>(case: &Case<'a>, name: &str) -> Result<&'a str, String> {
    match value(case, name) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(format!("{}: {name} is not a string", case.id)),
    }
}

/// Checks the `arguments` object of a builder case.
///
/// `names` lists the argument names that the operation defines. A missing or
/// non-object `arguments` member, or a member outside `names`, is an error
/// that names the case and the argument.
pub(crate) fn arguments(case: &Case<'_>, names: &[&str]) -> Result<(), String> {
    let Some(Value::Object(members)) = value(case, "arguments") else {
        return Err(format!("{}: arguments is not an object", case.id));
    };
    for (name, _) in members {
        if !names.contains(&name.as_str()) {
            return Err(format!("{}: unknown argument {name}", case.id));
        }
    }
    Ok(())
}

/// Returns the raw value of argument `name`, or `None` when it is absent.
pub(crate) fn argument_value<'a>(case: &Case<'a>, name: &str) -> Option<&'a Value> {
    match value(case, "arguments") {
        Some(Value::Object(members)) => member_value(members, name),
        _ => None,
    }
}

/// Returns the string argument `name`, or `None` when it is absent.
///
/// A non-string argument is an error that names the case and the argument.
pub(crate) fn argument_string<'a>(case: &Case<'a>, name: &str) -> Result<Option<&'a str>, String> {
    match argument_value(case, name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(format!("{}: argument {name} is not a string", case.id)),
    }
}

/// Returns the array argument `name`, or `None` when it is absent.
///
/// A non-array argument is an error that names the case and the argument.
pub(crate) fn argument_array<'a>(
    case: &Case<'a>,
    name: &str,
) -> Result<Option<&'a [Value]>, String> {
    match argument_value(case, name) {
        None => Ok(None),
        Some(Value::Array(items)) => Ok(Some(items)),
        Some(_) => Err(format!("{}: argument {name} is not an array", case.id)),
    }
}

/// Reads one hash item of a builder argument.
///
/// The outer result reports a malformed case. The inner result reports the
/// constructor error of a scalar that the model cannot hold. The reader does
/// not validate the hash, so the builder checks the item in its list position.
pub(crate) fn hash_item<'a>(
    case: &Case<'a>,
    item: &'a Value,
) -> Result<Result<Hash, Error>, String> {
    let members = item_members(case, item, "hashes")?;
    check_item_members(case, members, "hashes", &["algorithm", "value"])?;
    let algorithm_text = required_item_string(members, case.id, "hashes", "algorithm")?;
    let value_text = required_item_string(members, case.id, "hashes", "value")?;

    let listed = [
        HashAlgorithm::Sha224,
        HashAlgorithm::Sha256,
        HashAlgorithm::Sha384,
        HashAlgorithm::Sha512,
        HashAlgorithm::Sha3_224,
        HashAlgorithm::Sha3_256,
        HashAlgorithm::Sha3_384,
        HashAlgorithm::Sha3_512,
    ];
    let algorithm = match listed
        .into_iter()
        .find(|candidate| candidate.as_str() == algorithm_text)
    {
        Some(algorithm) => algorithm,
        None => match StringDatatype::new(algorithm_text) {
            Ok(value) => HashAlgorithm::Unlisted(value),
            Err(error) => return Ok(Err(error)),
        },
    };
    let value = match StringDatatype::new(value_text) {
        Ok(value) => value,
        Err(error) => return Ok(Err(error)),
    };
    Ok(Ok(Hash::new(algorithm, value)))
}

/// Reads one rlink item of a builder argument.
///
/// The outer result reports a malformed case. The inner result reports a
/// constructor error of the rlink or of one of its hashes. The reader does
/// not validate the rlink, so the builder checks the item in its list
/// position.
pub(crate) fn rlink_item<'a>(
    case: &Case<'a>,
    item: &'a Value,
) -> Result<Result<BackMatterResourceRlink, Error>, String> {
    let members = item_members(case, item, "rlinks")?;
    check_item_members(case, members, "rlinks", &["href", "media-type", "hashes"])?;
    let href_text = required_item_string(members, case.id, "rlinks", "href")?;
    let href = match UriReferenceDatatype::new(href_text) {
        Ok(value) => value,
        Err(error) => return Ok(Err(error)),
    };
    let mut rlink = BackMatterResourceRlink::new(href);
    if let Some(media_type) = optional_item_string(members, case.id, "rlinks", "media-type")? {
        rlink.media_type = match StringDatatype::new(media_type) {
            Ok(value) => Some(value),
            Err(error) => return Ok(Err(error)),
        };
    }
    if let Some(value) = member_value(members, "hashes") {
        let Value::Array(items) = value else {
            return Err(format!(
                "{}: rlinks has an item whose hashes is not an array",
                case.id
            ));
        };
        let mut hashes = Vec::with_capacity(items.len());
        for item in items {
            match hash_item(case, item)? {
                Ok(hash) => hashes.push(hash),
                Err(error) => return Ok(Err(error)),
            }
        }
        rlink.hashes = hashes;
    }
    Ok(Ok(rlink))
}

/// Reads one document identifier item of a builder argument.
///
/// The item stays as raw text, so an invalid identifier reaches the builder
/// and produces a validation error at its list position.
pub(crate) fn document_id_item<'a>(
    case: &Case<'a>,
    item: &'a Value,
) -> Result<DocumentIdInput, String> {
    let members = item_members(case, item, "document-ids")?;
    check_item_members(case, members, "document-ids", &["identifier", "scheme"])?;
    let identifier = required_item_string(members, case.id, "document-ids", "identifier")?;
    let mut document_id = DocumentIdInput::new(identifier);
    if let Some(scheme) = optional_item_string(members, case.id, "document-ids", "scheme")? {
        document_id = document_id.scheme(scheme);
    }
    Ok(document_id)
}

/// Returns the members of one object item of a builder argument.
fn item_members<'a>(
    case: &Case<'_>,
    item: &'a Value,
    name: &str,
) -> Result<&'a [(String, Value)], String> {
    match item {
        Value::Object(members) => Ok(members),
        _ => Err(format!("{}: {name} has a non-object item", case.id)),
    }
}

/// Rejects a member that the corpus README does not define for an item.
fn check_item_members(
    case: &Case<'_>,
    members: &[(String, Value)],
    name: &str,
    allowed: &[&str],
) -> Result<(), String> {
    for (member, _) in members {
        if !allowed.contains(&member.as_str()) {
            return Err(format!(
                "{}: {name} item has unknown member {member}",
                case.id
            ));
        }
    }
    Ok(())
}

/// Returns the optional string member `member_name` of one item.
fn optional_item_string<'a>(
    members: &'a [(String, Value)],
    case_id: &str,
    name: &str,
    member_name: &str,
) -> Result<Option<&'a str>, String> {
    match member_value(members, member_name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(format!(
            "{case_id}: {name} has an item with a non-string {member_name}"
        )),
    }
}

/// Returns the canonical form of an element without the member `drop`.
///
/// `drop` is `Some` only for a generated resource identifier. The function
/// removes that member from an object before it computes the canonical form.
pub(crate) fn element_canonical(value: &Value, drop: Option<&str>) -> Result<String, String> {
    let Some(drop) = drop else {
        return canonical_form(value)
            .map_err(|error| format!("the element has no canonical form: {error}"));
    };
    let Value::Object(members) = value else {
        return Err("the expected element is not an object".to_string());
    };
    let members = members
        .iter()
        .filter(|(name, _)| name != drop)
        .cloned()
        .collect();
    canonical_form(&Value::Object(members))
        .map_err(|error| format!("the element has no canonical form: {error}"))
}

/// Compares the entries of a builder error with `expected-constraints`.
///
/// The comparison uses multisets of `(id, location)` pairs. A missing pair
/// names the expected failure, and an extra entry names the actual failure.
/// An entry without an `id` is an unexpected entry.
pub(crate) fn check_constraints(case: &Case<'_>, error: &Error) -> Result<(), String> {
    if !case.expected.contains(&"expected-constraints") {
        return Ok(());
    }
    let mut actual = error
        .entries()
        .iter()
        .map(|entry| (entry.id(), entry.location()))
        .collect::<Vec<_>>();
    for (id, location, _) in constraints(case, "expected-constraints")? {
        let Some(index) = actual.iter().position(|(actual_id, actual_location)| {
            *actual_id == Some(id) && *actual_location == location
        }) else {
            return Err(format!(
                "{}: missing constraint failure {id} at {location}",
                case.id
            ));
        };
        actual.remove(index);
    }
    if let Some((id, location)) = actual.first() {
        let id = id.unwrap_or("<none>");
        return Err(format!(
            "{}: unexpected constraint failure {id} at {location}",
            case.id
        ));
    }
    Ok(())
}

/// Returns the boolean member `name` of the case.
///
/// A missing or non-boolean member is an error that names the member.
pub(crate) fn boolean(case: &Case<'_>, name: &str) -> Result<bool, String> {
    match value(case, name) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(format!("{}: {name} is not a boolean", case.id)),
    }
}

/// Returns the string array member `name` of the case.
///
/// A missing member, a non-array member, or a non-string item is an error that
/// names the member.
pub(crate) fn strings<'a>(case: &Case<'a>, name: &str) -> Result<Vec<&'a str>, String> {
    let Some(Value::Array(items)) = value(case, name) else {
        return Err(format!("{}: {name} is not an array of strings", case.id));
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => Ok(text.as_str()),
            _ => Err(format!("{}: {name} is not an array of strings", case.id)),
        })
        .collect()
}

/// Returns the non-negative integer member `name` of the case.
///
/// A missing member, a non-number member, or a value that is not a
/// non-negative integer is an error that names the member.
pub(crate) fn integer(case: &Case<'_>, name: &str) -> Result<usize, String> {
    match value(case, name) {
        Some(Value::Number(text)) => text
            .parse::<usize>()
            .map_err(|_| format!("{}: {name} is not a non-negative integer", case.id)),
        _ => Err(format!("{}: {name} is not a non-negative integer", case.id)),
    }
}

/// Returns the `(location, departure)` pairs of the array member `name`.
///
/// An absent member gives an empty vector. A malformed member is an error
/// that names the member.
pub(crate) fn departures<'a>(
    case: &Case<'a>,
    name: &str,
) -> Result<Vec<(&'a str, &'a str)>, String> {
    let Some(value) = value(case, name) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(format!("{}: {name} is not an array", case.id));
    };
    items
        .iter()
        .map(|item| {
            let Value::Object(members) = item else {
                return Err(format!("{}: {name} has a non-object item", case.id));
            };
            let location = required_item_string(members, case.id, name, "location")?;
            let departure = required_item_string(members, case.id, name, "departure")?;
            Ok((location, departure))
        })
        .collect()
}

/// The `id`, location and optional departure of one expected constraint
/// failure.
pub(crate) type ConstraintExpectation<'a> = (&'a str, &'a str, Option<&'a str>);

/// Returns the `(id, location, departure)` triples of the array member `name`.
///
/// An absent member gives an empty vector. A malformed member is an error
/// that names the member. The `departure` of an item is optional, but when
/// the item has one, it must be a string.
pub(crate) fn constraints<'a>(
    case: &Case<'a>,
    name: &str,
) -> Result<Vec<ConstraintExpectation<'a>>, String> {
    let Some(value) = value(case, name) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(format!("{}: {name} is not an array", case.id));
    };
    items
        .iter()
        .map(|item| {
            let Value::Object(members) = item else {
                return Err(format!("{}: {name} has a non-object item", case.id));
            };
            let id = required_item_string(members, case.id, name, "id")?;
            let location = required_item_string(members, case.id, name, "location")?;
            let departure = match member_value(members, "departure") {
                None => None,
                Some(Value::String(text)) => Some(text.as_str()),
                Some(_) => {
                    return Err(format!(
                        "{}: {name} has an item with a non-string departure",
                        case.id
                    ));
                }
            };
            Ok((id, location, departure))
        })
        .collect()
}

/// Returns the expected version property of the case.
///
/// `null` gives `None`. An object gives its `declared` and `release` strings.
/// A missing or malformed member is an error that names the member.
pub(crate) fn version_property<'a>(
    case: &Case<'a>,
    name: &str,
) -> Result<Option<(&'a str, &'a str)>, String> {
    match value(case, name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(members)) => {
            let member = |member_name: &str| -> Result<&'a str, String> {
                match member_value(members, member_name) {
                    Some(Value::String(text)) => Ok(text),
                    _ => Err(format!("{}: {name} has no string {member_name}", case.id)),
                }
            };
            Ok(Some((member("declared")?, member("release")?)))
        }
        Some(_) => Err(format!("{}: {name} is neither null nor an object", case.id)),
    }
}

/// Returns the bytes of the input file of the case in the archive.
pub(crate) fn bytes<'a>(case: &Case<'a>, archive: &'a Archive) -> Result<&'a [u8], String> {
    let input = string(case, "input")?;
    let path = format!("corpus/{OSCAL_RELEASE}/{input}");
    archive
        .file(&path)
        .ok_or_else(|| format!("{}: the archive has no {path}", case.id))
}

/// Returns the input file of the case as UTF-8 text.
pub(crate) fn text<'a>(case: &Case<'a>, archive: &'a Archive) -> Result<&'a str, String> {
    std::str::from_utf8(bytes(case, archive)?)
        .map_err(|_| format!("{}: the input is not UTF-8 text", case.id))
}

/// Returns the temporary path of the case input, and creates its content.
///
/// `dir` is the inputs directory of the caller. When the archive has a file at
/// the input path, the function writes it below `dir`. When the archive has
/// files below the input path, the function creates a directory. Otherwise it
/// creates nothing, so a case for a missing path gets a path that does not
/// exist.
pub(crate) fn path(case: &Case<'_>, archive: &Archive, dir: &Path) -> Result<PathBuf, String> {
    let input = string(case, "input")?;
    let archive_path = format!("corpus/{OSCAL_RELEASE}/{input}");
    let target = dir.join(input);

    if let Some(bytes) = archive.file(&archive_path) {
        let parent = target
            .parent()
            .ok_or_else(|| format!("{}: the input path has no parent", case.id))?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {}: {error}", case.id, parent.display()))?;
        fs::write(&target, bytes)
            .map_err(|error| format!("{}: {}: {error}", case.id, target.display()))?;
    } else {
        let prefix = format!("{archive_path}/");
        if archive
            .files()
            .any(|(path, _)| path.starts_with(prefix.as_str()))
        {
            fs::create_dir_all(&target)
                .map_err(|error| format!("{}: {}: {error}", case.id, target.display()))?;
        }
    }
    Ok(target)
}

/// Returns the temporary inputs directory of this process.
///
/// The directory name holds the process id, so two corpus runs in different
/// processes do not share files. `run_corpus` removes it after the run.
pub(crate) fn inputs_dir() -> PathBuf {
    std::env::temp_dir().join(format!(
        "oscal-bindings-corpus-inputs-{}",
        std::process::id()
    ))
}

/// Maps a corpus category name to its error category.
pub(crate) fn category(name: &str) -> Option<Category> {
    CATEGORIES
        .iter()
        .find_map(|(candidate, category)| (*candidate == name).then_some(*category))
}

/// Returns the expected error category of the case.
pub(crate) fn expected_category(case: &Case<'_>) -> Result<Category, String> {
    let name = string(case, "expected-category")?;
    category(name).ok_or_else(|| format!("{}: unknown category {name}", case.id))
}

/// Checks the category of `error` against `expected`.
///
/// The category must be equal to `expected`. Then `error.is(category)` must be
/// true for the expected category, for `Parse` when the expected category is
/// `DocumentTypeMismatch`, and false for each other corpus category.
pub(crate) fn check_category(error: &Error, expected: Category) -> Result<(), String> {
    if error.category() != expected {
        return Err(format!(
            "the category is {:?}, expected {expected:?}",
            error.category()
        ));
    }
    for (name, candidate) in CATEGORIES {
        let wanted = candidate == expected
            || (candidate == Category::Parse && expected == Category::DocumentTypeMismatch);
        let actual = error.is(candidate);
        if actual != wanted {
            return Err(format!(
                "the category membership of {name} is {actual}, expected {wanted}"
            ));
        }
    }
    Ok(())
}

/// Runs the typed parser of `key` on `text` and serializes its result.
///
/// An unknown key is an adapter error. A parse failure stays in the inner
/// result, so the caller can inspect its category.
pub(crate) fn typed(key: &str, text: &str) -> Result<Result<Vec<u8>, Error>, String> {
    let result = match key {
        "assessment-plan" => parse_assessment_plan(text).map(|document| serialize_bytes(&document)),
        "assessment-results" => {
            parse_assessment_results(text).map(|document| serialize_bytes(&document))
        }
        "catalog" => parse_catalog(text).map(|document| serialize_bytes(&document)),
        "component-definition" => {
            parse_component_definition(text).map(|document| serialize_bytes(&document))
        }
        "mapping-collection" => {
            parse_mapping_collection(text).map(|document| serialize_bytes(&document))
        }
        "plan-of-action-and-milestones" => {
            parse_plan_of_action_and_milestones(text).map(|document| serialize_bytes(&document))
        }
        "profile" => parse_profile(text).map(|document| serialize_bytes(&document)),
        "system-security-plan" => {
            parse_system_security_plan(text).map(|document| serialize_bytes(&document))
        }
        _ => return Err(format!("unknown document type {key}")),
    };
    Ok(result)
}

/// Runs the typed report form of `key` on `text` and serializes its document.
///
/// An unknown key is an adapter error. A report failure stays in the inner
/// result, so the caller can inspect its category. A report that holds a
/// document gives the serialized bytes and the constraint entries.
pub(crate) fn typed_report(key: &str, text: &str) -> Result<ReportResult, String> {
    let result = match key {
        "assessment-plan" => parse_report_assessment_plan(text).map(report_parts),
        "assessment-results" => parse_report_assessment_results(text).map(report_parts),
        "catalog" => parse_report_catalog(text).map(report_parts),
        "component-definition" => parse_report_component_definition(text).map(report_parts),
        "mapping-collection" => parse_report_mapping_collection(text).map(report_parts),
        "plan-of-action-and-milestones" => {
            parse_report_plan_of_action_and_milestones(text).map(report_parts)
        }
        "profile" => parse_report_profile(text).map(report_parts),
        "system-security-plan" => parse_report_system_security_plan(text).map(report_parts),
        _ => return Err(format!("unknown document type {key}")),
    };
    Ok(result)
}

/// Splits a report into the serialized document and the entries.
pub(crate) fn report_parts<D: Document>(report: Report<D>) -> (Vec<u8>, Vec<Entry>) {
    let (document, entries) = report.into_parts();
    (serialize_bytes(&document), entries)
}

/// Checks the result of a report form against the case.
///
/// A case with `expected-category` passes when the result is an error of that
/// category. Any other case passes when the result holds the expected
/// constraint entries and the document whose canonical form is the expected
/// file. The function returns an error message for each mismatch and never
/// panics.
pub(crate) fn check_report(
    case: &Case<'_>,
    archive: &Archive,
    result: ReportResult,
) -> Result<(), String> {
    if case.expected.contains(&"expected-category") {
        return match result {
            Ok(_) => Err(format!("{}: the report form succeeds", case.id)),
            Err(error) => check_category(&error, expected_category(case)?),
        };
    }

    let (bytes, entries) =
        result.map_err(|error| format!("{}: the report form fails: {error}", case.id))?;

    let mut actual = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Some(id) = entry.id() else {
            return Err(format!(
                "{}: the entry at {} has no id",
                case.id,
                entry.location()
            ));
        };
        actual.push((id, entry.location(), entry.departure()));
    }
    let mut expected = constraints(case, "expected-constraints")?;
    actual.sort_unstable();
    expected.sort_unstable();
    if actual != expected {
        return Err(format!(
            "{}: constraints {actual:?} differ from {expected:?}",
            case.id
        ));
    }

    let expected_name = string(case, "expected")?;
    let expected_path = format!("corpus/{OSCAL_RELEASE}/{expected_name}");
    let expected_bytes = archive
        .file(&expected_path)
        .ok_or_else(|| format!("{}: the archive has no {expected_path}", case.id))?;
    if canonical(&bytes)? != canonical(expected_bytes)? {
        return Err(format!(
            "{}: the serialized document differs from {expected_name}",
            case.id
        ));
    }
    Ok(())
}

/// Returns the canonical JSON form of `bytes`, or an adapter error.
pub(crate) fn canonical(bytes: &[u8]) -> Result<String, String> {
    let tree = read(bytes).map_err(|error| format!("the output is not JSON: {error}"))?;
    canonical_form(&tree).map_err(|error| format!("the output has no canonical form: {error}"))
}
