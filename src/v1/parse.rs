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

//! Public operations that parse OSCAL JSON into the typed model.
//!
//! [`parse`] and the eight typed parsers read UTF-8 JSON text or bytes, check
//! the document against the vendored schema and the vendored constraint
//! manifest, and decode the typed model. A parse failure is an [`Error`] with
//! category [`Category::Parse`], with an entry for each schema fault or
//! constraint failure when the input reaches the corresponding check. The
//! reader stops at a nesting depth of 128 and marks that error with the
//! `max-depth` limit. There is no limit on the size of the input.
//!
//! [`parse_file`] reads the bytes of a file first. A missing file gives
//! [`Category::NotFound`], and each other read failure gives
//! [`Category::Read`]. Both carry the file path. The typed parsers call the
//! same parse operation before they compare the document type, so an invalid
//! document gives the same parse error in each operation.

use std::path::Path;

use super::codec;
use super::constraint;
use super::json::{self, Value};
use super::model::{
    AssessmentPlanDocument, AssessmentResultsDocument, CatalogDocument,
    ComponentDefinitionDocument, MappingCollectionDocument, OscalDocument,
    PlanOfActionAndMilestonesDocument, ProfileDocument, SystemSecurityPlanDocument,
};
use super::schema;
use super::{Category, Entry, Error, OSCAL_RELEASE, Version};

mod report;

pub use report::{
    Report, parse_report, parse_report_assessment_plan, parse_report_assessment_results,
    parse_report_catalog, parse_report_component_definition, parse_report_file,
    parse_report_mapping_collection, parse_report_plan_of_action_and_milestones,
    parse_report_profile, parse_report_system_security_plan,
};

/// Parses an OSCAL document from JSON text or bytes.
///
/// `input` can be a `&str`, `String`, `&[u8]`, `Vec<u8>`, or another value that
/// implements `AsRef<[u8]>`. The function reads the bytes as UTF-8 JSON, checks
/// the OSCAL schema and then the OSCAL constraint manifest, and decodes one of
/// the eight document types.
///
/// Invalid UTF-8, invalid JSON, each schema fault, and each constraint failure
/// give an error with [`Category::Parse`]. A depth over 128 gives the
/// `max-depth` limit. When the declared `metadata.oscal-version` differs from
/// [`OSCAL_RELEASE`], a schema, constraint, or decode error carries the version
/// property (PRS-001, PRS-025 to PRS-027).
pub fn parse(input: impl AsRef<[u8]>) -> Result<OscalDocument, Error> {
    read_document(input.as_ref()).map(|(document, _)| document)
}

/// Parses an OSCAL document from the file at `path`.
///
/// A missing file gives [`Category::NotFound`] with the message
/// `the file does not exist: <path>`. Any other read failure, including a
/// directory, a permission error, a symbolic-link loop, and an I/O error,
/// gives [`Category::Read`] with the message
/// `the file cannot be read: <path>: <I/O error>`. Both carry `path`. A parse
/// failure also carries `path`, together with the entries of [`parse`]
/// (PRS-002 and ERR-012).
pub fn parse_file(path: impl AsRef<Path>) -> Result<OscalDocument, Error> {
    let path = path.as_ref();
    let bytes = read_file(path)?;
    read_document(&bytes)
        .map(|(document, _)| document)
        .map_err(|error| error.with_path(path))
}

/// Parses an assessment plan document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not an assessment plan, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a assessment-plan: it is a <actual type>` and the
/// version property when the parse gave one (PRS-003).
pub fn parse_assessment_plan(input: impl AsRef<[u8]>) -> Result<AssessmentPlanDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::AssessmentPlan(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("assessment-plan", &document, version)),
    }
}

/// Parses an assessment results document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not assessment results, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a assessment-results: it is a <actual type>` and the
/// version property when the parse gave one (PRS-003).
pub fn parse_assessment_results(
    input: impl AsRef<[u8]>,
) -> Result<AssessmentResultsDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::AssessmentResults(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("assessment-results", &document, version)),
    }
}

/// Parses a catalog document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a catalog, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a catalog: it is a <actual type>` and the version
/// property when the parse gave one (PRS-003).
pub fn parse_catalog(input: impl AsRef<[u8]>) -> Result<CatalogDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::Catalog(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("catalog", &document, version)),
    }
}

/// Parses a component definition document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a component definition, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a component-definition: it is a <actual type>` and
/// the version property when the parse gave one (PRS-003).
pub fn parse_component_definition(
    input: impl AsRef<[u8]>,
) -> Result<ComponentDefinitionDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::ComponentDefinition(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("component-definition", &document, version)),
    }
}

/// Parses a mapping collection document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a mapping collection, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a mapping-collection: it is a <actual type>` and the
/// version property when the parse gave one (PRS-003).
pub fn parse_mapping_collection(
    input: impl AsRef<[u8]>,
) -> Result<MappingCollectionDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::MappingCollection(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("mapping-collection", &document, version)),
    }
}

/// Parses a plan of action and milestones document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a plan of action and milestones, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a plan-of-action-and-milestones: it is a <actual
/// type>` and the version property when the parse gave one (PRS-003).
pub fn parse_plan_of_action_and_milestones(
    input: impl AsRef<[u8]>,
) -> Result<PlanOfActionAndMilestonesDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::PlanOfActionAndMilestones(document), _) => Ok(document),
        (document, version) => Err(type_mismatch(
            "plan-of-action-and-milestones",
            &document,
            version,
        )),
    }
}

/// Parses a profile document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a profile, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a profile: it is a <actual type>` and the version
/// property when the parse gave one (PRS-003).
pub fn parse_profile(input: impl AsRef<[u8]>) -> Result<ProfileDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::Profile(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("profile", &document, version)),
    }
}

/// Parses a system security plan document.
///
/// The input goes through the same checks as [`parse`]. When the parsed
/// document is not a system security plan, the function returns
/// [`Category::DocumentTypeMismatch`] with the message
/// `the document is not a system-security-plan: it is a <actual type>` and
/// the version property when the parse gave one (PRS-003).
pub fn parse_system_security_plan(
    input: impl AsRef<[u8]>,
) -> Result<SystemSecurityPlanDocument, Error> {
    match read_document(input.as_ref())? {
        (OscalDocument::SystemSecurityPlan(document), _) => Ok(document),
        (document, version) => Err(type_mismatch("system-security-plan", &document, version)),
    }
}

/// Returns whether `input` parses as an OSCAL document.
///
/// The check runs the full parse pipeline, including the JSON reader, the
/// schema check, the constraint step and the decode. It returns true only
/// when [`parse`] gives a document, so it returns false for each input that
/// `parse` rejects: invalid JSON, a duplicate key, a lone surrogate, a
/// document of another major version, a constraint failure, and an input
/// over the `max-depth` limit of 128. The error is not returned and not
/// logged (ERR-002).
pub fn is_valid(input: impl AsRef<[u8]>) -> bool {
    read_document(input.as_ref()).is_ok()
}

/// Reads, checks, and decodes a document, and returns its version property.
///
/// The version property is `Some` only when the declared version differs from
/// the active release. It goes on each schema, constraint and decode error,
/// except an error that already has a limit property. Reader errors return
/// before the declared version is known and have no version.
fn read_document(input: &[u8]) -> Result<(OscalDocument, Option<Version>), Error> {
    let (tree, version) = checked_tree(input)?;
    check_constraints(&tree).map_err(|error| with_version_property(error, &version))?;
    let document = codec::decode(&tree).map_err(|error| with_version_property(error, &version))?;
    Ok((document, version))
}

/// Reads the JSON tree and checks it against the vendored schema.
///
/// The returned version property is `Some` only when the declared
/// `metadata.oscal-version` differs from [`OSCAL_RELEASE`]. It goes on a schema
/// error unless that error already has a limit property. A reader error
/// returns before the declared version is known and has no version.
fn checked_tree(input: &[u8]) -> Result<(Value, Option<Version>), Error> {
    let tree = json::read(input)?;
    let version = schema::declared_version(&tree)
        .filter(|declared| *declared != OSCAL_RELEASE)
        .map(Version::new);
    schema::check(&tree).map_err(|error| with_version_property(error, &version))?;
    Ok((tree, version))
}

/// Reads the file at `path` into bytes.
///
/// A missing file gives [`Category::NotFound`] with the message
/// `the file does not exist: <path>`. Any other read failure gives
/// [`Category::Read`] with the message
/// `the file cannot be read: <path>: <I/O error>`. Both carry `path`.
fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Error::new(
            Category::NotFound,
            format!("the file does not exist: {}", path.display()),
        )
        .with_path(path)),
        Err(error) => Err(Error::new(
            Category::Read,
            format!("the file cannot be read: {}: {error}", path.display()),
        )
        .with_path(path)),
    }
}

/// Checks `tree` against the vendored constraint manifest.
///
/// The schema check must succeed before this function runs (CNS-017). An
/// empty result gives `Ok(())`. Each failure gives one entry with the `id`
/// and the location of the failing node, and with the departure of its
/// manifest entry when it has one. The entries are complete and have no
/// limit (PRS-015, PRS-029, PRS-006, PRS-012).
///
/// Panics when a failure names an entry that has no `id`. The load of the
/// vendored manifest enforces that each reportable entry has one (`NO_ID`),
/// so the panic is a defect of the manifest, not a result for a caller.
fn check_constraints(tree: &Value) -> Result<(), Error> {
    let entries = constraint_entries(tree);
    if entries.is_empty() {
        return Ok(());
    }
    let count = entries.len();
    let message = format!(
        "the input does not meet the OSCAL {OSCAL_RELEASE} constraint manifest: {count} {}",
        if count == 1 { "failure" } else { "failures" }
    );
    Err(Error::new(Category::Parse, message).with_entries(entries))
}

/// Returns one structured entry for each failure of the constraint check.
///
/// The order is the order of the check. An accepted document gives an empty
/// vector. The entries are complete and have no limit (PRS-015, PRS-029,
/// PRS-006, PRS-012). A report form and a parse error share this function, so
/// their entries are equal for the same failure.
///
/// Panics when a failure names an entry that has no `id`, under the same
/// condition as [`check_constraints`].
fn constraint_entries(tree: &Value) -> Vec<Entry> {
    let manifest = constraint::vendored();
    let failures = manifest.check(&constraint::Input::Document(tree));
    failures
        .iter()
        .map(|failure| {
            let entry = failure_entry(manifest, failure);
            match manifest.entry(failure.entry).departure() {
                Some(departure) => entry.with_departure(departure),
                None => entry,
            }
        })
        .collect()
}

/// Builds the structured entry of one constraint `failure`.
///
/// The entry holds the location, the message with the manifest `id`, and the
/// `id`. It has no departure: the caller adds the departure when the operation
/// reports one. A parse error and an element result share this function, so
/// one failure has one message in both (ELV-005).
///
/// Panics when the failure names an entry that has no `id`, under the same
/// condition as [`check_constraints`].
pub(crate) fn failure_entry(
    manifest: &constraint::Manifest,
    failure: &constraint::Failure<'_>,
) -> Entry {
    let manifest_entry = manifest.entry(failure.entry);
    let id = manifest_entry
        .id()
        .expect("a reportable manifest entry has an id");
    Entry::new(
        failure.location.to_string(),
        format!(
            "the node does not meet the {} constraint {id}",
            manifest_entry.kind().name()
        ),
    )
    .with_id(id)
}

/// Reads, checks, and decodes a document for a report form.
///
/// The function runs the reader, the schema check and the constraint check in
/// the order of [`read_document`], but a constraint failure is not an error. It
/// returns the document, its version property and one entry for each
/// constraint failure. A schema or decode failure gives the error of the
/// parse operation with the version property under the conditions of
/// [`read_document`].
fn read_report(input: &[u8]) -> Result<(OscalDocument, Option<Version>, Vec<Entry>), Error> {
    let (tree, version) = checked_tree(input)?;
    let entries = constraint_entries(&tree);
    let document = codec::decode(&tree).map_err(|error| with_version_property(error, &version))?;
    Ok((document, version, entries))
}

/// Adds `version` to `error` when the conditions of PRS-027 hold.
///
/// A limit error keeps no version. The caller builds the version only for a
/// declaration that differs from [`OSCAL_RELEASE`], so the text comparison of
/// that condition is already done.
fn with_version_property(error: Error, version: &Option<Version>) -> Error {
    match version {
        Some(version) if error.limit().is_none() => error.with_version(version.clone()),
        _ => error,
    }
}

/// Builds the document-type mismatch of a typed parser.
///
/// The message names the requested root key and the actual document root key.
/// The mismatch is a parse error (ERR-009), so it carries the version property
/// that the parse produced.
fn type_mismatch(
    requested: &'static str,
    document: &OscalDocument,
    version: Option<Version>,
) -> Error {
    let error = Error::new(
        Category::DocumentTypeMismatch,
        format!(
            "the document is not a {requested}: it is a {}",
            root_key(document)
        ),
    );
    with_version_property(error, &version)
}

/// Returns the OSCAL root key of `document`.
pub(crate) fn root_key(document: &OscalDocument) -> &'static str {
    match document {
        OscalDocument::AssessmentPlan(_) => "assessment-plan",
        OscalDocument::AssessmentResults(_) => "assessment-results",
        OscalDocument::Catalog(_) => "catalog",
        OscalDocument::ComponentDefinition(_) => "component-definition",
        OscalDocument::MappingCollection(_) => "mapping-collection",
        OscalDocument::PlanOfActionAndMilestones(_) => "plan-of-action-and-milestones",
        OscalDocument::Profile(_) => "profile",
        OscalDocument::SystemSecurityPlan(_) => "system-security-plan",
    }
}

#[cfg(test)]
mod tests;
