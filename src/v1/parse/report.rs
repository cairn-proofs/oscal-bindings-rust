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

//! The report forms of the parse operations.
//!
//! Each report form applies each rule of its parse operation except PRS-015.
//! A document that conforms to the schema but fails the constraint manifest
//! gives the document and one [`Entry`] for each failure. A schema failure,
//! invalid JSON, a missing or unreadable file, another major version, and a
//! document-type mismatch give the error of the parse operation and no
//! document. No limit counts the entries of a report (PRS-031).

use std::path::Path;

use super::{
    AssessmentPlanDocument, AssessmentResultsDocument, CatalogDocument,
    ComponentDefinitionDocument, Entry, Error, MappingCollectionDocument, OscalDocument,
    PlanOfActionAndMilestonesDocument, ProfileDocument, SystemSecurityPlanDocument, read_file,
    read_report, type_mismatch,
};

/// The document and the constraint failures of one report operation.
///
/// A report form builds a `Report` when the document conforms to the schema.
/// `entries` holds one [`Entry`] for each constraint failure in the order of
/// the constraint check, and is empty for an accepted document. Only crate
/// code builds a report (PRS-031).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report<D> {
    /// The document that the parse operation returns for the same input.
    document: D,
    /// The constraint failures, in the order of the constraint check.
    entries: Vec<Entry>,
}

impl<D> Report<D> {
    /// Builds a report from `document` and `entries`.
    pub(crate) fn new(document: D, entries: Vec<Entry>) -> Report<D> {
        Report { document, entries }
    }

    /// Returns the document.
    pub fn document(&self) -> &D {
        &self.document
    }

    /// Returns one entry for each constraint failure.
    ///
    /// The order is the order of the constraint check. An accepted document
    /// gives an empty slice.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Splits the report into its owned document and its owned entries.
    pub fn into_parts(self) -> (D, Vec<Entry>) {
        (self.document, self.entries)
    }
}

/// Parses an OSCAL document from JSON text or bytes into a report.
///
/// The function applies each rule of [`parse`](super::parse) except PRS-015.
/// When only the constraint manifest rejects the input, the report holds the
/// document and one [`Entry`] for each constraint failure. An accepted
/// document gives an empty entry list.
///
/// Invalid UTF-8, invalid JSON, and each schema fault give an error with
/// [`Category::Parse`](crate::v1::Category::Parse) and no document. A depth
/// over 128 gives the `max-depth` limit. When the declared
/// `metadata.oscal-version` differs from
/// [`OSCAL_RELEASE`](crate::v1::OSCAL_RELEASE), a schema or decode error
/// carries the version property (PRS-031, PRS-001, PRS-025 to PRS-027).
pub fn parse_report(input: impl AsRef<[u8]>) -> Result<Report<OscalDocument>, Error> {
    let (document, _, entries) = read_report(input.as_ref())?;
    Ok(Report::new(document, entries))
}

/// Parses an OSCAL document from the file at `path` into a report.
///
/// The function applies each rule of [`parse_file`](super::parse_file) except
/// PRS-015. When only the constraint manifest rejects the input, the report
/// holds the document and one [`Entry`] for each constraint failure.
///
/// A missing file gives [`Category::NotFound`](crate::v1::Category::NotFound)
/// and each other read failure gives
/// [`Category::Read`](crate::v1::Category::Read). Both carry `path`, as does a
/// parse failure. A schema failure gives the error of
/// [`parse_report`] with the path (PRS-031, PRS-002, ERR-012).
pub fn parse_report_file(path: impl AsRef<Path>) -> Result<Report<OscalDocument>, Error> {
    let path = path.as_ref();
    let bytes = read_file(path)?;
    let (document, _, entries) = read_report(&bytes).map_err(|error| error.with_path(path))?;
    Ok(Report::new(document, entries))
}

/// Parses an assessment plan document into a report.
///
/// The input goes through the same checks as
/// [`parse_assessment_plan`](super::parse_assessment_plan) except PRS-015.
/// When only the constraint manifest rejects the input, the report holds the
/// assessment plan and one [`Entry`] for each constraint failure.
///
/// When the parsed document is not an assessment plan, the function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a assessment-plan: it is a <actual
/// type>` and the version property when the parse gave one. A schema failure
/// gives the parse error (PRS-031, PRS-003).
pub fn parse_report_assessment_plan(
    input: impl AsRef<[u8]>,
) -> Result<Report<AssessmentPlanDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::AssessmentPlan(document), _, entries) => Ok(Report::new(document, entries)),
        (document, version, _) => Err(type_mismatch("assessment-plan", &document, version)),
    }
}

/// Parses an assessment results document into a report.
///
/// The input goes through the same checks as
/// [`parse_assessment_results`](super::parse_assessment_results) except
/// PRS-015. When only the constraint manifest rejects the input, the report
/// holds the assessment results and one [`Entry`] for each constraint
/// failure.
///
/// When the parsed document is not assessment results, the function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a assessment-results: it is a
/// <actual type>` and the version property when the parse gave one. A schema
/// failure gives the parse error (PRS-031, PRS-003).
pub fn parse_report_assessment_results(
    input: impl AsRef<[u8]>,
) -> Result<Report<AssessmentResultsDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::AssessmentResults(document), _, entries) => {
            Ok(Report::new(document, entries))
        }
        (document, version, _) => Err(type_mismatch("assessment-results", &document, version)),
    }
}

/// Parses a catalog document into a report.
///
/// The input goes through the same checks as
/// [`parse_catalog`](super::parse_catalog) except PRS-015. When only the
/// constraint manifest rejects the input, the report holds the catalog and
/// one [`Entry`] for each constraint failure.
///
/// When the parsed document is not a catalog, the function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a catalog: it is a <actual type>`
/// and the version property when the parse gave one. A schema failure gives
/// the parse error (PRS-031, PRS-003).
pub fn parse_report_catalog(input: impl AsRef<[u8]>) -> Result<Report<CatalogDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::Catalog(document), _, entries) => Ok(Report::new(document, entries)),
        (document, version, _) => Err(type_mismatch("catalog", &document, version)),
    }
}

/// Parses a component definition document into a report.
///
/// The input goes through the same checks as
/// [`parse_component_definition`](super::parse_component_definition) except
/// PRS-015. When only the constraint manifest rejects the input, the report
/// holds the component definition and one [`Entry`] for each constraint
/// failure.
///
/// When the parsed document is not a component definition, the function
/// returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a component-definition: it is a
/// <actual type>` and the version property when the parse gave one. A schema
/// failure gives the parse error (PRS-031, PRS-003).
pub fn parse_report_component_definition(
    input: impl AsRef<[u8]>,
) -> Result<Report<ComponentDefinitionDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::ComponentDefinition(document), _, entries) => {
            Ok(Report::new(document, entries))
        }
        (document, version, _) => Err(type_mismatch("component-definition", &document, version)),
    }
}

/// Parses a mapping collection document into a report.
///
/// The input goes through the same checks as
/// [`parse_mapping_collection`](super::parse_mapping_collection) except
/// PRS-015. When only the constraint manifest rejects the input, the report
/// holds the mapping collection and one [`Entry`] for each constraint
/// failure.
///
/// When the parsed document is not a mapping collection, the function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a mapping-collection: it is a <actual
/// type>` and the version property when the parse gave one. A schema failure
/// gives the parse error (PRS-031, PRS-003).
pub fn parse_report_mapping_collection(
    input: impl AsRef<[u8]>,
) -> Result<Report<MappingCollectionDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::MappingCollection(document), _, entries) => {
            Ok(Report::new(document, entries))
        }
        (document, version, _) => Err(type_mismatch("mapping-collection", &document, version)),
    }
}

/// Parses a plan of action and milestones document into a report.
///
/// The input goes through the same checks as
/// [`parse_plan_of_action_and_milestones`](super::parse_plan_of_action_and_milestones)
/// except PRS-015. When only the constraint manifest rejects the input, the
/// report holds the plan of action and milestones and one [`Entry`] for each
/// constraint failure.
///
/// When the parsed document is not a plan of action and milestones, the
/// function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a plan-of-action-and-milestones: it
/// is a <actual type>` and the version property when the parse gave one. A
/// schema failure gives the parse error (PRS-031, PRS-003).
pub fn parse_report_plan_of_action_and_milestones(
    input: impl AsRef<[u8]>,
) -> Result<Report<PlanOfActionAndMilestonesDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::PlanOfActionAndMilestones(document), _, entries) => {
            Ok(Report::new(document, entries))
        }
        (document, version, _) => Err(type_mismatch(
            "plan-of-action-and-milestones",
            &document,
            version,
        )),
    }
}

/// Parses a profile document into a report.
///
/// The input goes through the same checks as
/// [`parse_profile`](super::parse_profile) except PRS-015. When only the
/// constraint manifest rejects the input, the report holds the profile and
/// one [`Entry`] for each constraint failure.
///
/// When the parsed document is not a profile, the function returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a profile: it is a <actual type>`
/// and the version property when the parse gave one. A schema failure gives
/// the parse error (PRS-031, PRS-003).
pub fn parse_report_profile(input: impl AsRef<[u8]>) -> Result<Report<ProfileDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::Profile(document), _, entries) => Ok(Report::new(document, entries)),
        (document, version, _) => Err(type_mismatch("profile", &document, version)),
    }
}

/// Parses a system security plan document into a report.
///
/// The input goes through the same checks as
/// [`parse_system_security_plan`](super::parse_system_security_plan) except
/// PRS-015. When only the constraint manifest rejects the input, the report
/// holds the system security plan and one [`Entry`] for each constraint
/// failure.
///
/// When the parsed document is not a system security plan, the function
/// returns
/// [`Category::DocumentTypeMismatch`](crate::v1::Category::DocumentTypeMismatch)
/// with the message `the document is not a system-security-plan: it is a
/// <actual type>` and the version property when the parse gave one. A schema
/// failure gives the parse error (PRS-031, PRS-003).
pub fn parse_report_system_security_plan(
    input: impl AsRef<[u8]>,
) -> Result<Report<SystemSecurityPlanDocument>, Error> {
    match read_report(input.as_ref())? {
        (OscalDocument::SystemSecurityPlan(document), _, entries) => {
            Ok(Report::new(document, entries))
        }
        (document, version, _) => Err(type_mismatch("system-security-plan", &document, version)),
    }
}

#[cfg(test)]
mod tests;
