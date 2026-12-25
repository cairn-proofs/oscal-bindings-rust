//! The unit tests of the corpus runner and the archive-backed corpus run.
//!
//! The unit tests build a [`Value`] from a literal JSON text and need no
//! archive. `corpus_matches_the_record` reads the pinned archive through
//! [`xtask::pinned_archive`], which verifies it against `pin.sha256`. A missing
//! archive is a failure, never a skip.

use super::*;

/// Reads one JSON value from a literal text.
fn parse_value(text: &str) -> Value {
    read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"))
}

/// Returns an adapter with the given input forms and `expected` fields.
///
/// The adapter passes each case.
fn adapter(input_forms: &'static [&'static str], expected: &'static [&'static str]) -> Adapter {
    fn run(_case: &Case<'_>, _archive: &Archive) -> Result<(), String> {
        Ok(())
    }
    Adapter {
        input_forms,
        expected,
        run,
    }
}

/// Returns one expected-failure line.
fn expected_failure(id: &str, reason: &str, line: usize) -> ExpectedFailure {
    ExpectedFailure {
        id: id.to_string(),
        reason: reason.to_string(),
        line,
    }
}

/// Each rule of the selection gives its cause.
#[test]
fn select_gives_each_cause() {
    let value = parse_value(r#"{"id":"yaml-parse/x","operation":"yaml-parse"}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "the binding offers no YAML"
    );

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":true}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, false, &[]).unwrap_err(),
        "the binding offers no YAML"
    );

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":false}"#);
    let case = Case::new(&value).unwrap();
    assert_eq!(
        select(&case, true, &[]).unwrap_err(),
        "the binding offers YAML"
    );

    for offers_yaml in [false, true] {
        let value = parse_value(r#"{"id":"x/y","operation":"unknown-op"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown operation unknown-op"
        );

        let value = parse_value(r#"{"id":"parse/x","operation":"parse","input-form":"file"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown input-form file"
        );

        let value = parse_value(
            r#"{"id":"parse/x","operation":"parse","expected-category":"parse-error","expected-bogus":1}"#,
        );
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "unknown field expected-bogus"
        );

        let value = parse_value(r#"{"id":"parse/x","operation":"parse"}"#);
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &[]).unwrap_err(),
            "no adapter for parse"
        );

        let adapters = [("parse", adapter(&["path"], &["expected-category"]))];
        let value = parse_value(
            r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-category":"parse-error"}"#,
        );
        let case = Case::new(&value).unwrap();
        assert_eq!(
            select(&case, offers_yaml, &adapters).unwrap_err(),
            "the adapter of parse does not support input-form bytes"
        );

        let adapters = [("parse", adapter(&["bytes"], &[]))];
        assert_eq!(
            select(&case, offers_yaml, &adapters).unwrap_err(),
            "the adapter of parse does not support expected-category"
        );
    }

    let adapters = [("parse", adapter(&["bytes"], &["expected-category"]))];
    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","expected-category":"parse-error"}"#,
    );
    let case = Case::new(&value).unwrap();
    let selected = select(&case, false, &adapters).unwrap();
    assert!(std::ptr::eq(selected, &adapters[0].1));
}

/// `Case::new` rejects each bad case shape.
#[test]
fn case_new_rejects_bad_cases() {
    let value = parse_value("[]");
    assert_eq!(Case::new(&value).unwrap_err(), "a case is not an object");

    for text in [
        r#"{"operation":"parse"}"#,
        r#"{"id":"","operation":"parse"}"#,
        r#"{"id":1,"operation":"parse"}"#,
    ] {
        let value = parse_value(text);
        assert_eq!(Case::new(&value).unwrap_err(), "a case has no string id");
    }

    let value = parse_value(r#"{"id":"parse/x","operation":1}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("operation"));

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","input-form":1}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("input-form"));

    let value = parse_value(r#"{"id":"parse/x","operation":"parse","yaml":"yes"}"#);
    let error = Case::new(&value).unwrap_err();
    assert!(error.contains("parse/x") && error.contains("yaml"));

    let value = parse_value(
        r#"{"id":"parse/x","operation":"parse","input-form":"bytes","yaml":false,"expected":"expected/x","expected-category":"parse-error","notes":"text"}"#,
    );
    let case = Case::new(&value).unwrap();
    assert_eq!(case.id, "parse/x");
    assert_eq!(case.operation, "parse");
    assert_eq!(case.input_form, Some("bytes"));
    assert_eq!(case.yaml, Some(false));
    assert_eq!(case.expected, vec!["expected", "expected-category"]);
}

/// The parser of the file of expected failures accepts comments and valid
/// lines, and rejects a line with no reason and a repeated identifier.
#[test]
fn expected_failures_parse() {
    let text = "\n# a comment\n   \nparse/x not run: no adapter for parse\n";
    let parsed = parse_expected_failures(text).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "parse/x");
    assert_eq!(parsed[0].reason, "not run: no adapter for parse");
    assert_eq!(parsed[0].line, 4);

    let problems = parse_expected_failures("parse/x\n").unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("line 1"));

    let problems = parse_expected_failures("parse/x one\nparse/x two\n").unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("line 2"));
    assert!(problems[0].contains("repeated identifier parse/x"));
    assert!(problems[0].contains("line 1"));
}

/// `reconcile` applies each rule, keeps the order of `cases.json`, and checks
/// rule 9 for a case outside the selection.
#[test]
fn reconcile_applies_each_rule() {
    let all_case_ids: BTreeSet<&str> = [
        "passed",
        "passed-listed",
        "failed-listed",
        "failed",
        "failed-not-run",
        "not-run",
        "not-run-missing",
        "not-run-wrong",
        "unselected",
    ]
    .into_iter()
    .collect();
    let outcomes = vec![
        ("passed", Outcome::Passed),
        ("passed-listed", Outcome::Passed),
        ("failed-listed", Outcome::Failed("defect".to_string())),
        ("failed", Outcome::Failed("defect".to_string())),
        ("failed-not-run", Outcome::Failed("defect".to_string())),
        (
            "not-run",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
        (
            "not-run-missing",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
        (
            "not-run-wrong",
            Outcome::NotRun("no adapter for parse".to_string()),
        ),
    ];
    let expected = vec![
        expected_failure("unselected", "not run: no adapter for parse", 1),
        expected_failure("not-run-wrong", "not run: the binding offers no YAML", 2),
        expected_failure("not-run", "not run: no adapter for parse", 3),
        expected_failure("failed-not-run", "not run: no adapter for parse", 4),
        expected_failure("failed-listed", "accepted defect", 5),
        expected_failure("passed-listed", "accepted defect", 6),
        expected_failure("ghost", "not run: no adapter for parse", 7),
    ];

    let reconciliation = reconcile(&outcomes, &expected, &all_case_ids);

    assert_eq!(reconciliation.failed, vec!["failed"]);
    assert_eq!(reconciliation.expected, vec!["failed-listed", "not-run"]);
    assert_eq!(
        reconciliation.missing,
        vec!["not-run-missing not run: no adapter for parse"]
    );
    assert!(
        reconciliation
            .problems
            .contains(&"passed-listed passes; remove its line".to_string())
    );
    assert!(
        reconciliation
            .problems
            .contains(&"failed fails: defect".to_string())
    );
    assert!(
        reconciliation.problems.contains(
            &"failed-not-run runs and fails: defect; give its line the reason of the failure"
                .to_string()
        )
    );
    assert!(
        reconciliation
            .problems
            .contains(&"not-run-missing: no line for the cause no adapter for parse".to_string())
    );
    assert!(reconciliation.problems.contains(
        &"not-run-wrong is not run: no adapter for parse; set its reason to \"not run: no adapter for parse\""
            .to_string()
    ));
    assert!(
        reconciliation
            .problems
            .contains(&"ghost is not a case of the pinned corpus".to_string())
    );
    assert!(
        !reconciliation
            .problems
            .iter()
            .any(|problem| problem.contains("unselected"))
    );
}

/// Runs the corpus and reconciles it with the file and the record.
///
/// A missing archive is a failure, never a skip. A full run writes the results
/// file and compares the `corpus` member of the record. A run selected by
/// `OSCAL_CORPUS_CASES` does neither.
#[test]
fn corpus_matches_the_record() {
    run_corpus();
}
