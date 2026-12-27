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

//! The behavior tests of the document facade and the assessment period.
//!
//! The tests read the pinned archive through the shared archive helper. The
//! synthetic documents start with a valid corpus document and replace only the
//! task or result array. The parser checks each synthetic document, so a
//! schema fault cannot hide in a test fixture.

use std::fs;
use std::path::PathBuf;

use super::{AssessmentPeriod, DocumentBody, DocumentFacade};
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::{Value, read};
use crate::v1::model::{DateTimeWithTimezoneDatatype, Metadata, OscalDocument, TaskTiming};
use crate::v1::pattern::tests::pinned_archive;
use crate::v1::{
    Category, Error, OSCAL_RELEASE, parse, parse_assessment_plan, parse_assessment_results,
    parse_catalog, parse_component_definition, parse_file, parse_mapping_collection,
    parse_plan_of_action_and_milestones, parse_profile, parse_system_security_plan,
};

/// The eight root keys in the order of `OscalDocument`.
const DOCUMENTS: [&str; 8] = [
    "assessment-plan",
    "assessment-results",
    "catalog",
    "component-definition",
    "mapping-collection",
    "plan-of-action-and-milestones",
    "profile",
    "system-security-plan",
];

/// A typed parser that gives a facade for one document type.
type TypedParser = fn(&[u8]) -> Result<DocumentFacade, Error>;

/// Reads a document of the pinned corpus.
fn corpus_file(path: &str) -> Vec<u8> {
    let archive = pinned_archive();
    let path = format!("corpus/{OSCAL_RELEASE}/documents/{path}");
    archive
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has no {path}"))
        .to_vec()
}

/// Parses a corpus document with the generic parser.
fn corpus_document(path: &str) -> OscalDocument {
    parse(corpus_file(path)).unwrap_or_else(|error| panic!("{path} does not parse: {error}"))
}

/// Returns the body of `document` in the matching facade variant.
fn expected_body(document: &OscalDocument) -> DocumentBody<'_> {
    match document {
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

/// Reads the common fields from one body type.
macro_rules! fields {
    ($body:expr) => {
        (&$body.metadata, &$body.metadata.oscal_version, &$body.uuid)
    };
}

/// Returns the metadata, OSCAL version, and UUID of a document body.
fn expected_fields(document: &OscalDocument) -> (&Metadata, &str, &str) {
    match document {
        OscalDocument::AssessmentPlan(wrapper) => fields!(&wrapper.assessment_plan),
        OscalDocument::AssessmentResults(wrapper) => fields!(&wrapper.assessment_results),
        OscalDocument::Catalog(wrapper) => fields!(&wrapper.catalog),
        OscalDocument::ComponentDefinition(wrapper) => fields!(&wrapper.component_definition),
        OscalDocument::MappingCollection(wrapper) => fields!(&wrapper.mapping_collection),
        OscalDocument::PlanOfActionAndMilestones(wrapper) => {
            fields!(&wrapper.plan_of_action_and_milestones)
        }
        OscalDocument::Profile(wrapper) => fields!(&wrapper.profile),
        OscalDocument::SystemSecurityPlan(wrapper) => fields!(&wrapper.system_security_plan),
    }
}

/// Returns one result object with the supplied dates.
fn result(uuid: &str, start: &str, end: Option<&str>) -> String {
    let end = end
        .map(|value| format!(r#","end":"{value}""#))
        .unwrap_or_default();
    format!(
        r#"{{"uuid":"{uuid}","title":"Result","description":"Result","start":"{start}"{end},"reviewed-controls":{{"control-selections":[{{"include-all":{{}}}}]}}}}"#
    )
}

/// Returns one task object, its optional timing, and its nested tasks.
fn task(uuid: &str, timing: Option<&str>, nested: &[String]) -> String {
    let timing = timing
        .map(|value| format!(r#","timing":{value}"#))
        .unwrap_or_default();
    let nested = if nested.is_empty() {
        String::new()
    } else {
        format!(r#","tasks":[{}]"#, nested.join(","))
    };
    format!(r#"{{"uuid":"{uuid}","type":"action","title":"Task"{timing}{nested}}}"#)
}

/// Returns an on-date timing object.
fn on_date(date: &str) -> String {
    format!(r#"{{"on-date":{{"date":"{date}"}}}}"#)
}

/// Returns an at-frequency timing object.
fn at_frequency() -> String {
    r#"{"at-frequency":{"period":1,"unit":"days"}}"#.to_string()
}

/// Returns an array that holds the supplied object texts.
fn array(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

/// Returns the value of `name` in an object.
fn member_mut<'a>(value: &'a mut Value, name: &str) -> &'a mut Value {
    let Value::Object(members) = value else {
        panic!("the synthetic root is an object");
    };
    &mut members
        .iter_mut()
        .find(|(member, _)| member == name)
        .unwrap_or_else(|| panic!("the synthetic root has {name}"))
        .1
}

/// Sets or adds the member `name` of an object.
fn set_member(value: &mut Value, name: &str, new_value: Value) {
    let Value::Object(members) = value else {
        panic!("the synthetic body is an object");
    };
    match members.iter_mut().find(|(member, _)| member == name) {
        Some((_, slot)) => *slot = new_value,
        None => members.push((name.to_string(), new_value)),
    }
}

/// Removes the member `name` from an object.
fn remove_member(value: &mut Value, name: &str) {
    let Value::Object(members) = value else {
        panic!("the synthetic body is an object");
    };
    members.retain(|(member, _)| member != name);
}

/// Builds a synthetic plan from the on-date corpus document.
///
/// `tasks` replaces the tasks member. `None` removes that member.
fn synthetic_plan(tasks: Option<&str>) -> DocumentFacade {
    let mut root = read(&corpus_file("valid/assessment-plan-on-date.json"))
        .expect("the plan template is JSON");
    let plan = member_mut(&mut root, "assessment-plan");
    match tasks {
        Some(tasks) => {
            let tasks = read(tasks.as_bytes()).expect("the tasks are JSON");
            set_member(plan, "tasks", tasks);
        }
        None => remove_member(plan, "tasks"),
    }
    let text = canonical_form(&root).expect("the synthetic plan has a canonical form");
    DocumentFacade::parse(text).expect("the synthetic plan parses")
}

/// Builds synthetic results from the open-result corpus document.
fn synthetic_results(results: &[String]) -> DocumentFacade {
    let mut root = read(&corpus_file("valid/assessment-results-open-result.json"))
        .expect("the results template is JSON");
    let body = member_mut(&mut root, "assessment-results");
    let results = Value::Array(
        results
            .iter()
            .map(|result| read(result.as_bytes()).expect("the result is JSON"))
            .collect(),
    );
    set_member(body, "results", results);
    let text = canonical_form(&root).expect("the synthetic results have a canonical form");
    DocumentFacade::parse(text).expect("the synthetic results parse")
}

/// Builds the corpus catalog with another declared OSCAL version.
fn catalog_with_oscal_version(version: &str) -> String {
    let mut root = read(&corpus_file("valid/catalog.json")).expect("the catalog template is JSON");
    let catalog = member_mut(&mut root, "catalog");
    let metadata = member_mut(catalog, "metadata");
    set_member(
        metadata,
        "oscal-version",
        Value::String(version.to_string()),
    );
    canonical_form(&root).expect("the synthetic catalog has a canonical form")
}

/// Compares the text of both bounds with the expected values.
fn assert_period(period: &AssessmentPeriod<'_>, start: Option<&str>, end: Option<&str>) {
    assert_eq!(period.start().map(bound_text), start);
    assert_eq!(period.end().map(bound_text), end);
}

/// Asserts that two errors carry the same portable properties and entries.
fn assert_same_error(actual: &Error, expected: &Error) {
    assert_eq!(actual.category(), expected.category());
    assert_eq!(actual.message(), expected.message());
    assert_eq!(actual.path(), expected.path());
    assert_eq!(actual.limit(), expected.limit());
    assert_eq!(actual.version(), expected.version());
    assert_eq!(actual.entries(), expected.entries());
    assert_eq!(actual.entries_incomplete(), expected.entries_incomplete());
}

/// Returns the text of a datetime value.
fn bound_text(value: &DateTimeWithTimezoneDatatype) -> &str {
    value
}

/// A temporary directory that is unique to this test process and name.
fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "oscal-bindings-facade-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}

/// The facade gives the wrapper, body, metadata, version, and UUID of each type.
///
/// spec: FAC-001.01, FAC-001.03, FAC-001.04
#[test]
fn facade_reads_each_document_type() {
    for key in DOCUMENTS {
        let document = corpus_document(&format!("valid/{key}.json"));
        let facade = DocumentFacade::from(document.clone());
        let (metadata, version, uuid) = expected_fields(&document);

        assert_eq!(facade.wrapper(), &document, "{key}");
        assert_eq!(facade.body(), expected_body(&document), "{key}");
        assert_eq!(facade.metadata(), metadata, "{key}");
        assert_eq!(facade.oscal_version(), version, "{key}");
        assert_eq!(facade.uuid(), uuid, "{key}");
    }
}

/// Each document wrapper moves into the same facade as its generic document.
///
/// spec: FAC-001.01
#[test]
fn facade_wraps_each_wrapper() {
    let parsers: [(&str, TypedParser); 8] = [
        ("assessment-plan", |input| {
            parse_assessment_plan(input).map(DocumentFacade::from)
        }),
        ("assessment-results", |input| {
            parse_assessment_results(input).map(DocumentFacade::from)
        }),
        ("catalog", |input| {
            parse_catalog(input).map(DocumentFacade::from)
        }),
        ("component-definition", |input| {
            parse_component_definition(input).map(DocumentFacade::from)
        }),
        ("mapping-collection", |input| {
            parse_mapping_collection(input).map(DocumentFacade::from)
        }),
        ("plan-of-action-and-milestones", |input| {
            parse_plan_of_action_and_milestones(input).map(DocumentFacade::from)
        }),
        ("profile", |input| {
            parse_profile(input).map(DocumentFacade::from)
        }),
        ("system-security-plan", |input| {
            parse_system_security_plan(input).map(DocumentFacade::from)
        }),
    ];

    for (key, parse_typed) in parsers {
        let bytes = corpus_file(&format!("valid/{key}.json"));
        let expected = DocumentFacade::from(parse(&bytes).expect("the corpus document parses"));
        assert_eq!(
            parse_typed(&bytes).expect("the wrapper parses"),
            expected,
            "{key}"
        );
    }
}

/// Text and bytes give the same facade as the generic parser.
///
/// spec: FAC-003.01
#[test]
fn facade_builds_from_text_and_bytes() {
    let bytes = corpus_file("valid/profile.json");
    let text = std::str::from_utf8(&bytes).expect("the corpus document is UTF-8");
    let expected = DocumentFacade::from(parse(&bytes).expect("the corpus document parses"));

    assert_eq!(DocumentFacade::parse(text).expect("text parses"), expected);
    assert_eq!(
        DocumentFacade::parse(bytes.as_slice()).expect("bytes parse"),
        expected
    );
}

/// A file gives the same facade as `parse_file`, with the same path error.
///
/// spec: FAC-003.02
#[test]
fn facade_builds_from_a_file() {
    let directory = temp_dir("file");
    let path = directory.join("component-definition.json");
    fs::write(&path, corpus_file("valid/component-definition.json"))
        .expect("the test file is written");

    let expected =
        DocumentFacade::from(crate::v1::parse_file(&path).expect("the corpus file parses"));
    assert_eq!(
        DocumentFacade::parse_file(&path).expect("the facade file parses"),
        expected
    );

    let missing = directory.join("missing.json");
    let error = DocumentFacade::parse_file(&missing).expect_err("the path is missing");
    assert_eq!(error.category(), Category::NotFound);
    assert_eq!(error.path(), Some(missing.as_path()));

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// Construction returns the parse error without a change.
///
/// spec: FAC-003
#[test]
fn facade_construction_reports_parse_errors() {
    let bytes = corpus_file("invalid/not-json.json");
    let expected = parse(&bytes).expect_err("the corpus input is invalid");
    let error = DocumentFacade::parse(&bytes).expect_err("the facade parse fails");

    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.message(), expected.message());
}

/// Each non-assessment document gives an access error that names its root key.
///
/// spec: FAC-004.04
#[test]
fn other_document_types_report_an_access_error() {
    let error = DocumentFacade::parse(corpus_file("valid/catalog.json"))
        .expect("the catalog parses")
        .assessment_period()
        .expect_err("a catalog has no assessment period");

    assert_eq!(error.category(), Category::Access);
    assert!(!error.is(Category::Parse));
    assert_eq!(
        error.message(),
        "the assessment period needs an assessment plan or assessment results: \
         the document is a catalog"
    );

    for key in [
        "component-definition",
        "mapping-collection",
        "plan-of-action-and-milestones",
        "profile",
        "system-security-plan",
    ] {
        let error = DocumentFacade::parse(corpus_file(&format!("valid/{key}.json")))
            .unwrap_or_else(|error| panic!("{key} parses: {error}"))
            .assessment_period()
            .expect_err("the document has no assessment period");
        assert_eq!(error.category(), Category::Access, "{key}");
    }
}

/// Task timing gives the earliest start and the latest end, including nesting.
///
/// spec: FAC-005.01
#[test]
fn plan_period_aggregates_task_timing() {
    let facade = DocumentFacade::parse(corpus_file("valid/assessment-plan-timing-kinds.json"))
        .expect("the plan parses");
    let period = facade.assessment_period().expect("the plan has a period");

    assert_period(
        &period,
        Some("2026-01-15T08:00:00Z"),
        Some("2026-03-31T23:59:59Z"),
    );
}

/// At-frequency timing, missing timing, and missing tasks give empty bounds.
///
/// spec: FAC-005.02
#[test]
fn at_frequency_timing_gives_empty_bounds() {
    let nested = task(
        "5c1d0100-0000-4000-8000-000000000002",
        Some(&at_frequency()),
        &[],
    );
    let parent = task(
        "5c1d0100-0000-4000-8000-000000000001",
        Some(&at_frequency()),
        &[nested],
    );
    let facade = synthetic_plan(Some(&array(&[parent])));
    assert_period(
        &facade.assessment_period().expect("the plan has a period"),
        None,
        None,
    );

    let untimed = task("5c1d0100-0000-4000-8000-000000000003", None, &[]);
    let facade = synthetic_plan(Some(&array(&[untimed])));
    assert_period(
        &facade.assessment_period().expect("the plan has a period"),
        None,
        None,
    );

    let facade = synthetic_plan(None);
    assert_period(
        &facade.assessment_period().expect("the plan has a period"),
        None,
        None,
    );
}

/// An on-date supplies one value as both the start and the end.
///
/// spec: FAC-005.03
#[test]
fn on_date_is_the_start_and_the_end() {
    let facade = DocumentFacade::parse(corpus_file("valid/assessment-plan-on-date.json"))
        .expect("the plan parses");
    let period = facade.assessment_period().expect("the plan has a period");

    assert_period(
        &period,
        Some("2026-05-04T10:30:00-04:00"),
        Some("2026-05-04T10:30:00-04:00"),
    );
    let start = period.start().expect("the start is present");
    let end = period.end().expect("the end is present");
    assert!(std::ptr::eq(start, end));
}

/// Results give the earliest start and the latest end.
///
/// spec: FAC-006.01
#[test]
fn results_period_aggregates_result_dates() {
    let later = result(
        "5c1d0200-0000-4000-8000-000000000001",
        "2026-03-02T09:00:00Z",
        Some("2026-03-02T10:00:00Z"),
    );
    let earlier = result(
        "5c1d0200-0000-4000-8000-000000000002",
        "2026-03-01T09:00:00Z",
        Some("2026-03-01T10:00:00Z"),
    );
    let facade = synthetic_results(&[later, earlier]);
    let period = facade
        .assessment_period()
        .expect("the results have a period");

    assert_period(
        &period,
        Some("2026-03-01T09:00:00Z"),
        Some("2026-03-02T10:00:00Z"),
    );
}

/// One result without an end makes the end empty and keeps the earliest start.
///
/// spec: FAC-006.02, FAC-006.03
#[test]
fn result_with_no_end_gives_an_empty_end() {
    for file in [
        "valid/assessment-results-open-result.json",
        "valid/assessment-results-open-last-result.json",
    ] {
        let facade = DocumentFacade::parse(corpus_file(file)).expect("the results parse");
        let period = facade
            .assessment_period()
            .expect("the results have a period");
        assert_period(&period, Some("2026-03-01T09:00:00Z"), None);
    }
}

/// A caller-built results value with no result gives two empty bounds.
///
/// spec: FAC-006
#[test]
fn results_with_no_result_give_empty_bounds() {
    let mut document = corpus_document("valid/assessment-results.json");
    let OscalDocument::AssessmentResults(wrapper) = &mut document else {
        panic!("the corpus file holds assessment results");
    };
    wrapper.assessment_results.results.clear();

    let facade = DocumentFacade::from(document);
    let period = facade
        .assessment_period()
        .expect("the results have a period");
    assert_period(&period, None, None);
}

/// The bounds use instants across different UTC offsets.
///
/// spec: FAC-007.01
#[test]
fn bounds_order_by_instant_across_offsets() {
    let utc = task(
        "5c1d0300-0000-4000-8000-000000000001",
        Some(&on_date("2026-03-02T01:00:00Z")),
        &[],
    );
    let offset = task(
        "5c1d0300-0000-4000-8000-000000000002",
        Some(&on_date("2026-03-01T23:00:00-05:00")),
        &[],
    );
    let facade = synthetic_plan(Some(&array(&[utc, offset])));
    let period = facade.assessment_period().expect("the plan has a period");

    assert_period(
        &period,
        Some("2026-03-02T01:00:00Z"),
        Some("2026-03-01T23:00:00-05:00"),
    );
}

/// An equal instant keeps the first value in document order.
///
/// spec: FAC-007.02
#[test]
fn equal_instant_gives_the_first_value() {
    let nested = task(
        "5c1d0400-0000-4000-8000-000000000002",
        Some(&on_date("2026-03-01T07:00:00-05:00")),
        &[],
    );
    let parent = task(
        "5c1d0400-0000-4000-8000-000000000001",
        Some(&on_date("2026-03-01T12:00:00Z")),
        &[nested],
    );
    let facade = synthetic_plan(Some(&array(&[parent])));
    let period = facade.assessment_period().expect("the plan has a period");
    assert_period(
        &period,
        Some("2026-03-01T12:00:00Z"),
        Some("2026-03-01T12:00:00Z"),
    );

    let first = task(
        "5c1d0400-0000-4000-8000-000000000003",
        Some(&on_date("2026-03-01T07:00:00-05:00")),
        &[],
    );
    let second = task(
        "5c1d0400-0000-4000-8000-000000000004",
        Some(&on_date("2026-03-01T12:00:00Z")),
        &[],
    );
    let facade = synthetic_plan(Some(&array(&[first, second])));
    let period = facade.assessment_period().expect("the plan has a period");
    assert_period(
        &period,
        Some("2026-03-01T07:00:00-05:00"),
        Some("2026-03-01T07:00:00-05:00"),
    );
}

/// The seventh fraction digit decides the order after the seconds and offset.
///
/// spec: FAC-007.03
#[test]
fn seventh_fraction_digit_orders_the_bounds() {
    let facade = DocumentFacade::parse(corpus_file(
        "valid/assessment-results-seventh-fraction-digit.json",
    ))
    .expect("the results parse");
    let period = facade
        .assessment_period()
        .expect("the results have a period");

    assert_period(
        &period,
        Some("2026-03-01T05:00:00.1234567-05:00"),
        Some("2026-03-01T06:00:00.0000001-05:00"),
    );
}

/// Each construction returns the parse error with every portable property.
///
/// spec: FAC-003
#[test]
fn facade_construction_preserves_each_error_property() {
    let bytes = corpus_file("invalid/not-json.json");
    let expected = parse(&bytes).expect_err("the corpus input is invalid");
    let actual = DocumentFacade::parse(&bytes).expect_err("the facade parse fails");
    assert_same_error(&actual, &expected);

    let nested = format!("{}0{}", "[".repeat(129), "]".repeat(129));
    let text = format!(
        r#"{{"catalog":{{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","metadata":{{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}},"deep":{nested}}}}}"#
    );
    let expected = parse(text.as_bytes()).expect_err("the depth exceeds max-depth");
    assert_eq!(expected.limit(), Some("max-depth"));
    let actual = DocumentFacade::parse(text.as_bytes()).expect_err("the facade parse fails");
    assert_same_error(&actual, &expected);

    let text = catalog_with_oscal_version("2.0.0");
    let expected = parse(text.as_bytes()).expect_err("the major version is unknown");
    assert_eq!(
        expected.version().map(|version| version.declared()),
        Some("2.0.0")
    );
    let actual = DocumentFacade::parse(text.as_bytes()).expect_err("the facade parse fails");
    assert_same_error(&actual, &expected);
}

/// The file construction returns the `parse_file` error with every property.
///
/// spec: FAC-003
#[test]
fn facade_file_errors_are_unchanged() {
    let directory = temp_dir("file-error-parity");

    let invalid = directory.join("invalid.json");
    fs::write(&invalid, b"{").expect("the test file is written");
    let expected = parse_file(&invalid).expect_err("the file is not JSON");
    let actual = DocumentFacade::parse_file(&invalid).expect_err("the facade file parse fails");
    assert_same_error(&actual, &expected);
    assert_eq!(actual.path(), Some(invalid.as_path()));

    let version = directory.join("version.json");
    fs::write(&version, catalog_with_oscal_version("2.0.0").as_bytes())
        .expect("the test file is written");
    let expected = parse_file(&version).expect_err("the major version is unknown");
    let actual = DocumentFacade::parse_file(&version).expect_err("the facade file parse fails");
    assert_same_error(&actual, &expected);
    assert_eq!(actual.path(), Some(version.as_path()));
    assert!(!actual.entries().is_empty());

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// Facade construction preserves a constraint error of `parse` or
/// `parse_file`, including its entries and path.
///
/// spec: PRS-015.01, FAC-003
#[test]
fn facade_preserves_constraint_parse_errors() {
    let bytes = corpus_file("invalid/constraints/oscal-control-prop-name.json");
    let expected = parse(&bytes).expect_err("the corpus input fails the manifest");
    assert!(
        expected
            .entries()
            .iter()
            .any(|entry| entry.id() == Some("oscal-control-prop-name"))
    );
    let actual = DocumentFacade::parse(&bytes).expect_err("the facade parse fails");
    assert_same_error(&actual, &expected);

    let directory = temp_dir("constraint-error");
    let path = directory.join("catalog.json");
    fs::write(&path, &bytes).expect("the test file is written");
    let expected = parse_file(&path).expect_err("the file parse fails the manifest");
    let actual = DocumentFacade::parse_file(&path).expect_err("the facade file parse fails");
    assert_same_error(&actual, &expected);
    assert_eq!(actual.path(), Some(path.as_path()));

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// Each bound points at the datetime value that the document holds.
///
/// spec: FAC-007
#[test]
fn bounds_borrow_the_document_values() {
    let facade = DocumentFacade::parse(corpus_file("valid/assessment-plan-on-date.json"))
        .expect("the plan parses");
    let period = facade.assessment_period().expect("the plan has a period");
    let DocumentBody::AssessmentPlan(plan) = facade.body() else {
        panic!("the document is an assessment plan");
    };
    let Some(TaskTiming::OnDate(timing)) = &plan.tasks[0].timing else {
        panic!("the task has an on-date");
    };
    assert!(std::ptr::eq(
        period.start().expect("the start is present"),
        &timing.on_date.date
    ));
    assert!(std::ptr::eq(
        period.end().expect("the end is present"),
        &timing.on_date.date
    ));

    let facade = DocumentFacade::parse(corpus_file("valid/assessment-results.json"))
        .expect("the results parse");
    let period = facade
        .assessment_period()
        .expect("the results have a period");
    let DocumentBody::AssessmentResults(results) = facade.body() else {
        panic!("the document is assessment results");
    };
    let result = &results.results[0];
    assert!(std::ptr::eq(
        period.start().expect("the start is present"),
        &result.start
    ));
    assert!(std::ptr::eq(
        period.end().expect("the end is present"),
        result.end.as_ref().expect("the result has an end")
    ));
}

/// Equal result instants keep the first values in document order.
///
/// spec: FAC-007.02
#[test]
fn equal_instant_results_keep_the_first_values() {
    let first = result(
        "5c1d0500-0000-4000-8000-000000000001",
        "2026-03-01T12:00:00Z",
        Some("2026-03-01T13:00:00Z"),
    );
    let second = result(
        "5c1d0500-0000-4000-8000-000000000002",
        "2026-03-01T07:00:00-05:00",
        Some("2026-03-01T08:00:00-05:00"),
    );
    let facade = synthetic_results(&[first, second]);
    let period = facade
        .assessment_period()
        .expect("the results have a period");

    assert_period(
        &period,
        Some("2026-03-01T12:00:00Z"),
        Some("2026-03-01T13:00:00Z"),
    );
}

/// The task walk uses the heap for a caller-built model below the reader limit.
///
/// spec: FAC-005
#[test]
fn deep_task_nesting_uses_the_heap() {
    let mut document = corpus_document("valid/assessment-plan-on-date.json");
    let OscalDocument::AssessmentPlan(wrapper) = &mut document else {
        panic!("the corpus file holds an assessment plan");
    };
    let mut base = wrapper.assessment_plan.tasks[0].clone();
    base.tasks.clear();

    let mut nested = base.clone();
    for _ in 0..10_000 {
        let mut parent = base.clone();
        parent.tasks.push(nested);
        nested = parent;
    }
    wrapper.assessment_plan.tasks = vec![nested];

    let facade = DocumentFacade::from(document);
    {
        let period = facade.assessment_period().expect("the plan has a period");
        assert_period(
            &period,
            Some("2026-05-04T10:30:00-04:00"),
            Some("2026-05-04T10:30:00-04:00"),
        );
    }
    // The drop of the model is recursive. The test only needs the walk.
    std::mem::forget(facade);
}

/// An access error leaves the facade usable for later calls.
///
/// spec: FAC-004.04
#[test]
fn access_error_does_not_consume_the_facade() {
    let facade =
        DocumentFacade::parse(corpus_file("valid/catalog.json")).expect("the catalog parses");

    for _ in 0..2 {
        let error = facade
            .assessment_period()
            .expect_err("a catalog has no assessment period");
        assert_eq!(error.category(), Category::Access);
    }
    assert!(matches!(facade.body(), DocumentBody::Catalog(_)));
    assert!(!facade.uuid().is_empty());
    assert!(!facade.oscal_version().is_empty());
}
