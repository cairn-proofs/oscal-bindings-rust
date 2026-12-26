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

//! One view of the common fields of each OSCAL document type.
//!
//! [`DocumentFacade`] owns one parsed [`OscalDocument`]. Its accessors give the
//! wrapper, the body, the metadata, the OSCAL version, and the body identifier
//! without a match for the caller. [`DocumentBody`] borrows the body of one of
//! the eight document types.
//!
//! [`DocumentFacade::assessment_period`] reads the task timing of an
//! assessment plan or the result dates of assessment results. Each bound is a
//! datetime value of the document. The comparison uses the instant and all
//! fraction digits.

use std::cmp::Ordering;
use std::path::Path;

use super::datatype::{self, DateTime};
use super::model::{
    AssessmentPlan, AssessmentPlanDocument, AssessmentResults, AssessmentResultsDocument, Catalog,
    CatalogDocument, ComponentDefinition, ComponentDefinitionDocument,
    DateTimeWithTimezoneDatatype, MappingCollection, MappingCollectionDocument, Metadata,
    OscalDocument, PlanOfActionAndMilestones, PlanOfActionAndMilestonesDocument, Profile,
    ProfileDocument, SystemSecurityPlan, SystemSecurityPlanDocument, Task, TaskTiming,
};
use super::parse::{parse, parse_file, root_key};
use super::{Category, Error};

/// An owned OSCAL document with accessors for the common document fields.
///
/// A facade comes from [`DocumentFacade::parse`],
/// [`DocumentFacade::parse_file`], or a `From` implementation for an
/// [`OscalDocument`] or a document wrapper. The constructors move the document
/// and do not copy it. Each common accessor borrows from the facade and cannot
/// fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentFacade {
    /// The owned document of the facade.
    document: OscalDocument,
}

impl DocumentFacade {
    /// Parses an OSCAL document from JSON text or bytes.
    ///
    /// The input has the same accepted forms and the same errors as [`parse`].
    /// The returned facade owns the parsed document.
    pub fn parse(input: impl AsRef<[u8]>) -> Result<Self, Error> {
        parse(input).map(Self::from)
    }

    /// Parses an OSCAL document from the file at `path`.
    ///
    /// The path handling and the errors are the same as [`parse_file`]. The
    /// returned facade owns the parsed document.
    pub fn parse_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        parse_file(path).map(Self::from)
    }

    /// Returns the document wrapper.
    ///
    /// The returned value implements [`Document`](super::Document), so a caller
    /// can serialize the wrapped document.
    pub fn wrapper(&self) -> &OscalDocument {
        &self.document
    }

    /// Returns the borrowed body of the document.
    ///
    /// The enum variant names the document type. The body is the value below
    /// the root key.
    pub fn body(&self) -> DocumentBody<'_> {
        match &self.document {
            OscalDocument::AssessmentPlan(wrapper) => {
                DocumentBody::AssessmentPlan(&wrapper.assessment_plan)
            }
            OscalDocument::AssessmentResults(wrapper) => {
                DocumentBody::AssessmentResults(&wrapper.assessment_results)
            }
            OscalDocument::Catalog(wrapper) => DocumentBody::Catalog(&wrapper.catalog),
            OscalDocument::ComponentDefinition(wrapper) => {
                DocumentBody::ComponentDefinition(&wrapper.component_definition)
            }
            OscalDocument::MappingCollection(wrapper) => {
                DocumentBody::MappingCollection(&wrapper.mapping_collection)
            }
            OscalDocument::PlanOfActionAndMilestones(wrapper) => {
                DocumentBody::PlanOfActionAndMilestones(&wrapper.plan_of_action_and_milestones)
            }
            OscalDocument::Profile(wrapper) => DocumentBody::Profile(&wrapper.profile),
            OscalDocument::SystemSecurityPlan(wrapper) => {
                DocumentBody::SystemSecurityPlan(&wrapper.system_security_plan)
            }
        }
    }

    /// Returns the metadata of the document body.
    pub fn metadata(&self) -> &Metadata {
        self.body().common().0
    }

    /// Returns the OSCAL version text of the document metadata.
    pub fn oscal_version(&self) -> &str {
        self.body().common().1
    }

    /// Returns the `uuid` text of the document body.
    pub fn uuid(&self) -> &str {
        self.body().common().2
    }

    /// Returns the assessment period of an assessment plan or assessment
    /// results.
    ///
    /// The plan rule uses each task and nested task. An on-date supplies a start
    /// and an end. A within-date-range supplies both. An at-frequency timing
    /// supplies neither. The results rule uses each result start. Its end is
    /// present only when each result has an end.
    ///
    /// The start is the earliest offered start. The end is the latest offered
    /// end. An equal instant keeps the first value in document order. A bound
    /// with no value is `None`.
    ///
    /// Each other document type gives [`Category::Access`]. The error message
    /// names the root key of the document. The method does not panic for a
    /// value of the model.
    pub fn assessment_period(&self) -> Result<AssessmentPeriod<'_>, Error> {
        let (start, end) = match &self.document {
            OscalDocument::AssessmentPlan(wrapper) => plan_period(&wrapper.assessment_plan),
            OscalDocument::AssessmentResults(wrapper) => {
                results_period(&wrapper.assessment_results)
            }
            document => {
                return Err(Error::new(
                    Category::Access,
                    format!(
                        "the assessment period needs an assessment plan or assessment results: \
                         the document is a {}",
                        root_key(document)
                    ),
                ));
            }
        };
        Ok(AssessmentPeriod {
            start: start.map(|bound| bound.value),
            end: end.map(|bound| bound.value),
        })
    }
}

impl From<OscalDocument> for DocumentFacade {
    fn from(document: OscalDocument) -> Self {
        Self { document }
    }
}

/// Implements `From` for one document wrapper.
macro_rules! from_wrapper {
    ($wrapper:ty, $variant:ident) => {
        impl From<$wrapper> for DocumentFacade {
            fn from(wrapper: $wrapper) -> Self {
                Self {
                    document: OscalDocument::$variant(wrapper),
                }
            }
        }
    };
}

from_wrapper!(AssessmentPlanDocument, AssessmentPlan);
from_wrapper!(AssessmentResultsDocument, AssessmentResults);
from_wrapper!(CatalogDocument, Catalog);
from_wrapper!(ComponentDefinitionDocument, ComponentDefinition);
from_wrapper!(MappingCollectionDocument, MappingCollection);
from_wrapper!(PlanOfActionAndMilestonesDocument, PlanOfActionAndMilestones);
from_wrapper!(ProfileDocument, Profile);
from_wrapper!(SystemSecurityPlanDocument, SystemSecurityPlan);

/// The borrowed body of one of the eight OSCAL document types.
///
/// The variants have the names and the order of [`OscalDocument`]. The body is
/// the value below the root key of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentBody<'a> {
    /// The body of an assessment plan.
    AssessmentPlan(&'a AssessmentPlan),
    /// The body of assessment results.
    AssessmentResults(&'a AssessmentResults),
    /// The body of a catalog.
    Catalog(&'a Catalog),
    /// The body of a component definition.
    ComponentDefinition(&'a ComponentDefinition),
    /// The body of a mapping collection.
    MappingCollection(&'a MappingCollection),
    /// The body of a plan of action and milestones.
    PlanOfActionAndMilestones(&'a PlanOfActionAndMilestones),
    /// The body of a profile.
    Profile(&'a Profile),
    /// The body of a system security plan.
    SystemSecurityPlan(&'a SystemSecurityPlan),
}

impl<'a> DocumentBody<'a> {
    /// Returns the metadata, the OSCAL version, and the body identifier.
    ///
    /// The match names each variant without a wildcard. A new document type
    /// therefore needs an arm before the crate compiles.
    fn common(&self) -> (&'a Metadata, &'a str, &'a str) {
        match self {
            DocumentBody::AssessmentPlan(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::AssessmentResults(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::Catalog(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::ComponentDefinition(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::MappingCollection(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::PlanOfActionAndMilestones(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::Profile(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
            DocumentBody::SystemSecurityPlan(body) => {
                (&body.metadata, &body.metadata.oscal_version, &body.uuid)
            }
        }
    }
}

/// The start and end of an assessment period.
///
/// Each bound is a reference to a datetime value of the document. `None` means
/// that the document supplied no value for that bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentPeriod<'a> {
    /// The earliest start, or `None` when there is no start.
    start: Option<&'a DateTimeWithTimezoneDatatype>,
    /// The latest end, or `None` when there is no complete end.
    end: Option<&'a DateTimeWithTimezoneDatatype>,
}

impl<'a> AssessmentPeriod<'a> {
    /// Returns the earliest start, or `None` when there is no start.
    pub fn start(&self) -> Option<&'a DateTimeWithTimezoneDatatype> {
        self.start
    }

    /// Returns the latest end, or `None` when there is no complete end.
    pub fn end(&self) -> Option<&'a DateTimeWithTimezoneDatatype> {
        self.end
    }
}

/// One selected bound and its parsed instant.
struct Bound<'a> {
    /// The datetime value of the document.
    value: &'a DateTimeWithTimezoneDatatype,
    /// The parsed instant that keeps the comparison free of repeated parsing.
    instant: DateTime,
}

/// Offers `value` to `slot` when the instant is earlier or later.
///
/// `wanted` is `Less` for a start and `Greater` for an end. An equal instant
/// does not replace the current value, so document order selects the bound.
fn offer<'a>(
    slot: &mut Option<Bound<'a>>,
    value: &'a DateTimeWithTimezoneDatatype,
    wanted: Ordering,
) {
    let instant = datatype::parse_date_time(value)
        .expect("a DateTimeWithTimezoneDatatype value is a valid RFC 3339 datetime");
    let replace = match slot {
        None => true,
        Some(bound) => instant.instant_cmp(&bound.instant) == wanted,
    };
    if replace {
        *slot = Some(Bound { value, instant });
    }
}

/// Returns the bounds of all tasks in document order.
///
/// The heap stack visits each task before its nested tasks. It also avoids the
/// call stack for a caller-built model that is deeper than the reader limit.
fn plan_period(plan: &AssessmentPlan) -> (Option<Bound<'_>>, Option<Bound<'_>>) {
    let mut start = None;
    let mut end = None;
    let mut stack: Vec<&Task> = plan.tasks.iter().rev().collect();

    while let Some(task) = stack.pop() {
        match &task.timing {
            Some(TaskTiming::OnDate(timing)) => {
                offer(&mut start, &timing.on_date.date, Ordering::Less);
                offer(&mut end, &timing.on_date.date, Ordering::Greater);
            }
            Some(TaskTiming::WithinDateRange(timing)) => {
                offer(&mut start, &timing.within_date_range.start, Ordering::Less);
                offer(&mut end, &timing.within_date_range.end, Ordering::Greater);
            }
            Some(TaskTiming::AtFrequency(_)) | None => {}
        }
        stack.extend(task.tasks.iter().rev());
    }

    (start, end)
}

/// Returns the bounds of all results in document order.
///
/// One result without an end makes the end empty. The start still uses the
/// earliest start of all results.
fn results_period(results: &AssessmentResults) -> (Option<Bound<'_>>, Option<Bound<'_>>) {
    let mut start = None;
    let mut end = None;
    let mut complete = true;

    for result in &results.results {
        offer(&mut start, &result.start, Ordering::Less);
        match &result.end {
            Some(value) => offer(&mut end, value, Ordering::Greater),
            None => complete = false,
        }
    }
    if !complete {
        end = None;
    }

    (start, end)
}

#[cfg(test)]
mod tests;
