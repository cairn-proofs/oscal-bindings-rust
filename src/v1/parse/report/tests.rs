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

//! Tests of the report forms of the parse operations.
//!
//! The tests read documents of the pinned corpus and build small documents
//! in memory. Each scenario citation is in a `spec:` line, so the
//! requirement scan can derive the implemented requirements.

use std::fs;

use super::super::tests::{canonical, catalog, corpus_file, parse_error, temp_dir};
use super::{
    parse_report, parse_report_assessment_plan, parse_report_assessment_results,
    parse_report_catalog, parse_report_component_definition, parse_report_file,
    parse_report_mapping_collection, parse_report_plan_of_action_and_milestones,
    parse_report_profile, parse_report_system_security_plan,
};
use crate::v1::constraint;
use crate::v1::json::read;
use crate::v1::model::OscalDocument;
use crate::v1::pattern::tests::pinned_archive;
use crate::v1::{
    Category, parse, parse_assessment_plan, parse_assessment_results, parse_catalog,
    parse_component_definition, parse_file, parse_mapping_collection,
    parse_plan_of_action_and_milestones, parse_profile, parse_system_security_plan, serialize,
};

/// A catalog that fails three constraint checks gives the document and the
/// three entries of the parse error.
///
/// spec: PRS-031.01, PRS-031.02
#[test]
fn reports_the_constraint_failures() {
    let text = String::from_utf8(corpus_file(
        "invalid/catalog-controls-without-statement.json",
    ))
    .expect("the corpus document is UTF-8");
    let report = parse_report(&text).expect("the schema accepts the document");
    assert!(matches!(report.document(), OscalDocument::Catalog(_)));

    let mut actual = report
        .entries()
        .iter()
        .map(|entry| (entry.id(), entry.location(), entry.departure()))
        .collect::<Vec<_>>();
    let mut expected = vec![
        (
            Some("oscal-catalog-control-require-statement-when-appropriate"),
            "$['catalog']['controls'][0]",
            None,
        ),
        (
            Some("oscal-catalog-control-require-statement-when-appropriate"),
            "$['catalog']['controls'][1]",
            None,
        ),
        (
            Some("oscal-back-matter-resource-prop-published-datatype"),
            "$['catalog']['back-matter']['resources'][0]['props'][0]['value']",
            Some("D-012"),
        ),
    ];
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);

    let error = parse_error(&text);
    assert_eq!(report.entries(), error.entries());
}

/// A conformant document gives the document of `parse` and no entry.
///
/// spec: PRS-031.03
#[test]
fn conformant_document_gives_no_entry() {
    let bytes = corpus_file("valid/catalog.json");
    let report = parse_report(&bytes).expect("the document is conformant");
    assert!(report.entries().is_empty());
    assert_eq!(
        report.document(),
        &parse(&bytes).expect("the document parses")
    );
}

/// Raw bytes give the report of the text form.
///
/// spec: PRS-031.04
#[test]
fn reports_from_bytes() {
    let bytes = corpus_file("invalid/catalog-controls-without-statement.json");
    let report = parse_report(bytes.as_slice()).expect("the bytes give a report");
    let text = String::from_utf8(bytes).expect("the corpus document is UTF-8");
    assert_eq!(
        report,
        parse_report(&text).expect("the text gives a report")
    );
}

/// A file gives the report of its content.
///
/// spec: PRS-031.05
#[test]
fn reports_from_a_file() {
    let directory = temp_dir("report-file");
    let path = directory.join("catalog.json");
    let bytes = corpus_file("invalid/catalog-controls-without-statement.json");
    fs::write(&path, &bytes).expect("the test file is written");

    let report = parse_report_file(&path).expect("the file gives a report");
    assert_eq!(
        report,
        parse_report(&bytes).expect("the bytes give a report")
    );

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// A missing path and a directory give the read errors of `parse_file`, with
/// the path and the message.
///
/// spec: PRS-031.06
#[test]
fn missing_and_unreadable_files() {
    let directory = temp_dir("report-read-errors");

    let missing = directory.join("missing.json");
    let error = parse_report_file(&missing).expect_err("the path is missing");
    let parse_error = parse_file(&missing).expect_err("the path is missing");
    assert_eq!(error.category(), Category::NotFound);
    assert_eq!(error.path(), Some(missing.as_path()));
    assert_eq!(error.message(), parse_error.message());

    let error = parse_report_file(&directory).expect_err("a directory is not a file");
    let parse_error = parse_file(&directory).expect_err("a directory is not a file");
    assert_eq!(error.category(), Category::Read);
    assert_eq!(error.path(), Some(directory.as_path()));
    assert_eq!(error.message(), parse_error.message());

    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// A schema failure gives the category, message and entries of the parse
/// error. The file form also carries the path.
///
/// spec: PRS-031.07
#[test]
fn schema_failure_gives_the_parse_error() {
    let bytes = corpus_file("invalid/unknown-field-top.json");
    let expected = parse_error(&bytes);
    for error in [
        parse_report(&bytes).expect_err("the schema rejects the document"),
        parse_report_catalog(&bytes).expect_err("the schema rejects the document"),
    ] {
        assert_eq!(error.category(), expected.category());
        assert_eq!(error.message(), expected.message());
        assert_eq!(error.entries(), expected.entries());
    }

    let directory = temp_dir("report-schema-failure");
    let path = directory.join("unknown-field.json");
    fs::write(&path, &bytes).expect("the test file is written");
    let error = parse_report_file(&path).expect_err("the schema rejects the document");
    assert_eq!(error.category(), expected.category());
    assert_eq!(error.message(), expected.message());
    assert_eq!(error.entries(), expected.entries());
    assert_eq!(error.path(), Some(path.as_path()));
    fs::remove_dir_all(&directory).expect("the test directory is removed");
}

/// Invalid JSON gives the parse error of `parse`, and a depth over 128 gives
/// the `max-depth` limit.
///
/// spec: PRS-031.08
#[test]
fn reader_errors_give_the_parse_error() {
    let bytes = corpus_file("invalid/not-json.json");
    let error = parse_report(&bytes).expect_err("the input is not JSON");
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.message(), parse_error(&bytes).message());

    let nested = format!("{}0{}", "[".repeat(129), "]".repeat(129));
    let error = parse_report(&nested).expect_err("the depth is over 128");
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.limit(), Some("max-depth"));
}

/// A document of another major version gives the parse error, with its
/// version property.
///
/// spec: PRS-031.09
#[test]
fn another_major_version_gives_the_parse_error() {
    let bytes = corpus_file("invalid/oscal-version-major-2.json");
    let expected = parse_error(&bytes);
    let error = parse_report(&bytes).expect_err("the major version is another one");
    assert_eq!(error.category(), expected.category());
    assert_eq!(error.message(), expected.message());
    assert_eq!(error.entries(), expected.entries());
    assert_eq!(error.version(), expected.version());
}

/// The typed report forms return the wrapper of their document type.
///
/// spec: PRS-031.10
#[test]
fn typed_reports_return_their_wrapper() {
    let bytes = corpus_file("invalid/catalog-controls-without-statement.json");
    let report = parse_report_catalog(&bytes).expect("the schema accepts the catalog");
    let (document, entries) = parse_report(&bytes)
        .expect("the document gives a report")
        .into_parts();
    let OscalDocument::Catalog(catalog) = document else {
        panic!("the document is not a catalog");
    };
    assert_eq!(report.document(), &catalog);
    assert_eq!(report.entries(), entries.as_slice());

    macro_rules! check {
        ($report:path, $parse:path, $key:literal) => {{
            let bytes = corpus_file(concat!("valid/", $key, ".json"));
            let report = $report(&bytes).expect("the typed report accepts its type");
            assert!(report.entries().is_empty(), "{}", $key);
            assert_eq!(
                report.document(),
                &$parse(&bytes).expect("the typed parser accepts its type"),
                "{}",
                $key
            );
        }};
    }

    check!(
        parse_report_assessment_plan,
        parse_assessment_plan,
        "assessment-plan"
    );
    check!(
        parse_report_assessment_results,
        parse_assessment_results,
        "assessment-results"
    );
    check!(parse_report_catalog, parse_catalog, "catalog");
    check!(
        parse_report_component_definition,
        parse_component_definition,
        "component-definition"
    );
    check!(
        parse_report_mapping_collection,
        parse_mapping_collection,
        "mapping-collection"
    );
    check!(
        parse_report_plan_of_action_and_milestones,
        parse_plan_of_action_and_milestones,
        "plan-of-action-and-milestones"
    );
    check!(parse_report_profile, parse_profile, "profile");
    check!(
        parse_report_system_security_plan,
        parse_system_security_plan,
        "system-security-plan"
    );
}

/// A typed report form rejects a document of another type with the message
/// of the typed parser.
///
/// spec: PRS-031.11
#[test]
fn typed_reports_reject_another_type() {
    let profile = corpus_file("valid/profile.json");
    let error = parse_report_catalog(&profile).expect_err("a profile is not a catalog");
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
    assert!(error.is(Category::Parse));
    assert_eq!(
        error.message(),
        "the document is not a catalog: it is a profile"
    );

    let catalog = corpus_file("valid/catalog.json");
    macro_rules! check {
        ($report:path, $requested:literal) => {{
            let error = $report(&catalog).expect_err("a catalog is not the requested type");
            assert_eq!(error.category(), Category::DocumentTypeMismatch);
            assert_eq!(
                error.message(),
                format!("the document is not a {}: it is a catalog", $requested)
            );
        }};
    }
    check!(parse_report_assessment_plan, "assessment-plan");
    check!(parse_report_assessment_results, "assessment-results");
    check!(parse_report_component_definition, "component-definition");
    check!(parse_report_mapping_collection, "mapping-collection");
    check!(
        parse_report_plan_of_action_and_milestones,
        "plan-of-action-and-milestones"
    );
    check!(parse_report_profile, "profile");
    check!(parse_report_system_security_plan, "system-security-plan");
}

/// No limit counts the entries of a report. A large number of constraint
/// failures gives one entry for each failure.
///
/// spec: PRS-031.12
#[test]
fn entries_have_no_limit() {
    let controls = (0..1000)
        .map(|number| {
            format!(
                r#"{{"id":"c{number}","title":"T","props":[{{"name":"zz-invalid","value":"x"}}],"parts":[{{"name":"statement"}}]}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let text = catalog(&format!(r#""controls":[{controls}]"#));
    let tree = read(text.as_bytes()).expect("the synthetic catalog is JSON");
    let manifest = constraint::vendored();
    let failures = manifest.check(&constraint::Input::Document(&tree));
    assert!(failures.len() >= 1000, "{} failures", failures.len());

    let report = parse_report(&text).expect("the schema accepts the catalog");
    assert!(report.entries().len() >= 1000);
    assert_eq!(report.entries().len(), failures.len());

    let error = parse_error(&text);
    assert_eq!(report.entries(), error.entries());
}

/// The document of a report holds the input in canonical form.
///
/// spec: PRS-031.13
#[test]
fn report_document_holds_the_input() {
    let bytes = corpus_file("invalid/catalog-controls-without-statement.json");
    let (document, _) = parse_report(&bytes)
        .expect("the document gives a report")
        .into_parts();
    let encoded = serialize(&document);
    let archive = pinned_archive();
    let expected = archive
        .file("corpus/1.2.3/expected/catalog-controls-without-statement.json")
        .expect("the archive has the expected document");

    assert_eq!(canonical(encoded.as_bytes()), canonical(&bytes));
    assert_eq!(canonical(encoded.as_bytes()), canonical(expected));
}
