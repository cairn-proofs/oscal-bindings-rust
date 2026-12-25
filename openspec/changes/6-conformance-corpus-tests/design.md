# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `xtask::pinned_archive` opens the file that `OSCAL_SPECS_ARCHIVE` names, verifies it against
   `pin.sha256` of `openspec/traceability.json`, and returns an `Archive` with the files below the
   top directory. `src/v1/json/tests.rs` and `tests/pin.rs` use it, and they panic on its error.
2. `corpus/1.2.3/cases.json` of the pinned archive has the members `oscal-release` (`"1.2.3"`),
   `categories` and `cases`. `cases` holds 632 cases in 26 operations. Each case `id` is unique
   and holds no white space.
3. `corpus/1.2.3/README.md` of the archive defines the 26 operations, the `input-form` values
   `bytes` and `path`, and 15 fields whose names start with `expected`. The corpus uses each of
   these 15 fields. A runner reports a case as not run when it does not support the operation,
   the `input-form` or an `expected` field of the case. A binding that offers no YAML skips each
   operation whose name starts with `yaml-`, and a case with `yaml` `true`.
4. 36 cases have an operation that starts with `yaml-`. 4 other cases have `yaml` `true`. 5
   cases have `yaml` `false`. So 40 cases run only in a binding that offers YAML.
5. The record marks YML-002 to YML-010 and YML-012 `not-offered`. This binding offers no YAML.
6. The binding checker of the archive, run with `--write --results <file>`, reads a JSON object
   with the string arrays `failed` and `expected`. It rejects an empty identifier, a repeat, an
   identifier that is not a case, and a case in both arrays. It writes
   `corpus = { cases, failed, expected }` with the arrays in the order of the file, then `badge`
   and `docs/conformance.md`. `mise run check-binding --write --results <file>` passes the options
   to the checker.
7. The badge adds `| <P>% pass` with P = (cases − failed − expected) / (cases − expected), and
   100 when the divisor is 0. It adds `(<n> expected failures)` when `expected` is not empty.
8. The crate-private reader `read` gives a `Value`, and `canonical_form` gives its RFC 8785 form
   with sorted members. The library crate has no `serde_json`. Its only dev-dependency is
   `xtask`.
9. `src/v1.rs` declares `json` with `expect(dead_code)` outside a test or a fuzz build. A test
   build uses `json`, so a new test module that calls `read` needs no new attribute.
10. Today the record marks 8 of the 157 requirements that are not `not-offered` as
    `implemented`, and the badge is `0.14.0+oscal.1.2.3 | 5% implemented`.

## Goals / Non-Goals

**Goals:**

1. One test runs each case of the pinned corpus, or reports the cause that it does not run it.
2. The test holds the file of expected failures and the `corpus` member of the record to the run.
3. An operation issue adds one adapter module and one table entry, and changes no runner code.

**Non-Goals:**

1. An adapter of any operation. No public operation exists yet.
2. A runner for a binding that offers YAML. The YAML rule of decision 4 covers both values of
   `yaml`, but no code selects the typed YAML operations of a binding with YAML.
3. A command that writes the file of expected failures. The failure message of the test gives
   the missing lines (decision 6).
4. A change of the binding checker, the corpus or another file of the contract store.

## Decisions

### Decision 1: The corpus runner is a unit test module of the library crate

The runner is `src/v1/corpus.rs`, which `src/v1.rs` declares as `#[cfg(test)] mod corpus;`
after `mod error;`. Its tests are in `src/v1/corpus/tests.rs`, which `corpus.rs` declares as
`#[cfg(test)] mod tests;`. An adapter needs the crate-private reader, tree and `canonical_form`,
and a test in `tests/` can call only the public API. The module layout follows `src/v1/json.rs`
and `src/v1/json/tests.rs`. Reason: the issue requires that the canonical form compare uses the
helper of #5, and that helper is crate-private.

The runner reads `cases.json` and the record with `read`. Reason: the reader exists, and a new
dev-dependency (`serde_json`) adds a second JSON parser for no gain.

### Decision 2: The case model

`corpus.rs` defines these crate-private items. The names are fixed.

1. The path of the case index is `format!("corpus/{OSCAL_RELEASE}/cases.json")`, with
   `super::OSCAL_RELEASE`. A pin move to another OSCAL release then needs no runner change.
2. `OPERATIONS: [&str; 26]`: the operation names of the operation list of the corpus README, in
   its order: `round-trip`, `parse`, `parse-typed`, `parse-file`, `assessment-period`,
   `validate-element`, `yaml-round-trip`, `yaml-parse`, `yaml-parse-file`, `yaml-parse-typed`,
   `element-types`, `build-resource`, `build-hash`, `build-rlink`, `facade`, `resolve-import`,
   `resolve-link`, `resolve-document-link`, `resolve-profile`, `check-remote-constraints`,
   `parse-report`, `parse-report-file`, `parse-report-typed`, `yaml-parse-report`,
   `yaml-parse-report-file`, `yaml-parse-report-typed`.
3. `INPUT_FORMS: [&str; 2] = ["bytes", "path"]`.
4. `EXPECTED_FIELDS: [&str; 15]`: `expected`, `expected-category`, `expected-valid`,
   `expected-period`, `expected-uuid`, `expected-element`, `expected-min-failures`,
   `expected-max-failures`, `expected-constraints`, `expected-locations`,
   `expected-absent-keys`, `expected-base-uri`, `expected-requests`,
   `expected-version-property`, `expected-departures`.
5. `struct Case<'a>`: `id: &'a str`, `operation: &'a str`, `input_form: Option<&'a str>`,
   `yaml: Option<bool>`, `expected: Vec<&'a str>` (the member names that start with `expected`,
   in document order), and `value: &'a Value` (the case object, for the adapter).
   `Case::new(value: &'a Value) -> Result<Case<'a>, String>` validates the case:
   1. The value is an object. Else the error is `a case is not an object`.
   2. `id` is a string that is not empty. Else the error is `a case has no string id`.
   3. `operation` is a string. Else the error names the `id` and `operation`.
   4. `input-form`, when present, is a string. `yaml`, when present, is a boolean. Else the error
      names the `id` and the member.
6. `struct Adapter`: `input_forms: &'static [&'static str]` (the forms it supports),
   `expected: &'static [&'static str]` (the `expected` fields it supports), and
   `run: fn(&Case<'_>, &Archive) -> Result<(), String>`. `Ok(())` means the case passed, and
   `Err(message)` means it failed with that message. An adapter must not panic: it returns
   `Err` for each failure. A panic stops the run of all later cases.
7. `ADAPTERS: &[(&str, Adapter)] = &[]`: the operation name and the adapter of each supported
   operation. An operation issue adds one module `src/v1/corpus/<operation>.rs` (the operation
   name with `-` written as `_`), declares it in `corpus.rs`, and adds its entry here.
8. `enum Outcome { Passed, Failed(String), NotRun(String) }`. The string of `NotRun` is the
   cause, the text after `not run: ` in the file of expected failures.

`Adapter` gets no `expect(dead_code)` attribute: the unit tests of decision 9 construct an
`Adapter`, and the runner reads each field. The field `Case::value` gets
`#[expect(dead_code, reason = "the adapters of the operation issues read the case object")]`,
because only an adapter reads it. The change that adds the first adapter removes the attribute,
as rule 3 of the binding notes requires.

### Decision 3: A case that is not run is an expected failure with the reason `not run: <cause>`

The file of expected failures holds one line for each case that the runner does not run. Reason:
the record schema allows only `cases`, `failed` and `expected` in `corpus`, and the badge counts a
case in neither array as a pass. The corpus README forbids a report of a case that is not run as
passed. Issue #6 requires that the record lists no `failed` case and that `corpus.expected`
equals the file. A line for each case that is not run meets the three rules.

With no adapter, the run gives 632 cases that are not run, and the record and the badge state
632 expected failures (`100% pass (632 expected failures)`).

### Decision 4: The selection of a case

`fn select(case: &Case<'_>, offers_yaml: bool, adapters: &[(&str, Adapter)]) -> Result<&Adapter,
String>` gives the adapter of the case, or the cause that the case is not run. It applies these
rules in this order, and the first rule that applies gives the cause:

1. `offers_yaml` is false, and the operation starts with `yaml-` or `yaml` is `true`: the cause
   is `the binding offers no YAML`.
2. `offers_yaml` is true and `yaml` is `false`: the cause is `the binding offers YAML`.
3. The operation is not in `OPERATIONS`: the cause is `unknown operation <operation>`.
4. `input-form` is present and not in `INPUT_FORMS`: the cause is
   `unknown input-form <value>`.
5. A member that starts with `expected` is not in `EXPECTED_FIELDS`: the cause is
   `unknown field <name>`, for the first such member.
6. `adapters` has no entry for the operation: the cause is `no adapter for <operation>`.
7. The adapter does not list the `input-form` of the case: the cause is
   `the adapter of <operation> does not support input-form <value>`.
8. The adapter does not list an `expected` field of the case: the cause is
   `the adapter of <operation> does not support <name>`, for the first such field.

A member that does not start with `expected` and that the README does not define does not stop a
case. Reason: the README names only the operation, the `input-form` and the `expected` fields as
the parts that a runner must support.

`offers_yaml` is `true` when the record gives YML-002 another status than `not-offered`. Reason:
the record is the one place that states what the binding offers, and YML-002 is the first
requirement of the YAML operations. A record with no string status for YML-002 is a fatal error.

With the pinned corpus, rule 1 gives 40 cases and rule 6 gives 592 cases.

### Decision 5: The file of expected failures

The file is `conformance/expected-failures.txt` at the repository root. The runner reads it at
run time from `env!("CARGO_MANIFEST_DIR")`. It is not below `src/`, so `cargo package` does not
ship it (the `include` list of `Cargo.toml`).

The format:

1. A line that is empty after trimming, or that starts with `#`, is a comment.
2. Each other line is `<case id> <reason>`: the identifier, one space, and the reason, which is
   not empty after trimming. The runner splits at the first space.
3. The file has no order rule. The task writes the lines in the order of `cases.json`.
4. The file starts with a comment that states the format and the meaning of `not run:`.
5. A file that does not exist (`io::ErrorKind::NotFound`) reads as an empty file, so that the
   first run, before the file exists, lists every missing line. Any other read error is fatal
   (decision 10 item 6).

A line with no space or no reason, and a repeated identifier, are fatal errors. The panic message
names each such line with its line number. An identifier that is not a case of the pinned corpus
is a problem of decision 6, so that a pin move shows each removed case in one run.

### Decision 6: The reconciliation of the run with the file

The test `corpus_matches_the_record` in `src/v1/corpus/tests.rs` runs each selected case and
compares each outcome with the file. `fn reconcile` takes the outcomes in the order of
`cases.json` and the parsed file, and returns the results (`failed`, `expected`) and a list of
problems. Each problem is one line of text. The rules:

1. `Passed`, with no line: the case passed.
2. `Passed`, with a line: problem `<id> passes; remove its line`.
3. `Failed(m)`, with a line whose reason does not start with `not run:`: the case is in
   `expected`.
4. `Failed(m)`, with no line: the case is in `failed`, and problem `<id> fails: <m>`.
5. `Failed(m)`, with a line whose reason starts with `not run:`: problem
   `<id> runs and fails: <m>; give its line the reason of the failure`.
6. `NotRun(c)`, with the line `<id> not run: <c>`: the case is in `expected`.
7. `NotRun(c)`, with no line: problem; the message adds the line `<id> not run: <c>` to the list
   of missing lines.
8. `NotRun(c)`, with a line that has another reason: problem
   `<id> is not run: <c>; set its reason to "not run: <c>"`.
9. A line whose identifier is not a case: problem `<id> is not a case of the pinned corpus`.

An unexpected failure (rule 4) fails the test. Reason: the purpose of an expected-failures file
(VER-007) is that each other failure is a defect, and issue #6 requires that the record lists no
`failed` case. So the `failed` array of a written results file is always empty. The runner still
writes the array, because the checker requires it.

The panic message lists the problems, then the header
`add these lines to conformance/expected-failures.txt:` and the missing lines of rule 7, one on
each line and in the order of `cases.json`. A developer copies the lines into the file. The test
prints one summary line to standard output for each run:
`corpus: <n> cases, <p> passed, <f> failed, <e> expected failures, <r> not run`.

### Decision 7: The results file and the record comparison

A full run is a run with no case filter (decision 8). After a full run, the test does these steps
in this order:

1. When the problems of decision 6 are not empty, the test panics with them. It writes no results
   file. Reason: a results file of a run with problems gives a record that the next run rejects.
2. The test writes `target/corpus-results.json` below `env!("CARGO_MANIFEST_DIR")`. The text is
   the canonical form of `{"expected": [...], "failed": [...]}` and one line end. Each array
   holds the identifiers in the order of `cases.json`. The test creates `target/` when it does not
   exist. A write failure panics with the path and the I/O error. The path is fixed, also when
   `CARGO_TARGET_DIR` names another directory, so that `DEVELOPING.md` can name it.
3. The test reads the record and compares the canonical form of its `corpus` member with the
   canonical form of `{"cases": <number of cases>, "expected": [...], "failed": [...]}`. The
   comparison uses `canonical_form`, so the order of the members does not matter. The order of the
   identifiers matters, because the checker writes them in the order of the results file.
4. When the record has no `corpus` or another `corpus`, the test panics with the message
   `the corpus member of openspec/traceability.json is out of date; run mise run check-binding
   --write --results target/corpus-results.json`. The message also gives both canonical forms.

### Decision 8: A run of some cases

When `OSCAL_CORPUS_CASES` is set and not empty, the test runs only the cases whose `id` starts
with its value. Reason: the issue requires that a run of only some cases skips the record
comparison, and the case identifiers start with the operation, so `parse/` selects the cases of
one operation. A filter that selects no case is a fatal error that names the value.

A filtered run applies the rules of decision 6 to the selected cases and the lines of those
cases, and rule 9 to every line. It writes no results file and does not compare the record. Its
summary line ends with `(filter <value>)`.

### Decision 9: Tests

`src/v1/corpus/tests.rs` holds these tests. The unit tests build a `Value` with `read` from a
literal JSON text, and need no archive.

1. `select_gives_each_cause`: one case for each rule of decision 4, with `offers_yaml` true and
   false, and a test-local `Adapter` whose `run` returns `Ok(())`. It checks each cause text.
2. `case_new_rejects_bad_cases`: one case for each error of decision 2 item 5.
3. `expected_failures_parse`: comments, a valid line, a line with no reason, and a repeated
   identifier.
4. `reconcile_applies_each_rule`: one outcome for each rule of decision 6, and the order of the
   arrays.
5. `corpus_matches_the_record`: the archive-backed run of decisions 6 to 8.

The unit tests run in each `cargo test`. `corpus_matches_the_record` needs the archive, and fails
when it is missing (rule 1 of the binding notes).

### Decision 10: Fatal errors

Each of these errors panics at once with the message, because the run cannot continue:

1. The archive does not open: the message of `xtask::pinned_archive`.
2. The archive has no `corpus/<OSCAL_RELEASE>/cases.json`: `the archive has no <path>`.
3. `cases.json` or the record does not read as JSON: the path and the error of `read`.
4. `cases.json` is not an object with the string `oscal-release` equal to `OSCAL_RELEASE` and
   the array `cases`: the path and the member.
5. A case fails `Case::new`, or two cases have one `id`: the error.
6. The file of expected failures exists and cannot be read, or fails decision 5: the path and the
   I/O error or each bad line. A missing file is not an error (decision 5 item 5).
7. The record has no string status for YML-002: the record path and `YML-002`.
8. The filter selects no case: the value. The check runs before the file of expected failures is
   read, so item 8 comes before item 6.

### Decision 11: The record and the documents

1. VER-007, SRF-018 and SRF-019 become `implemented` in `openspec/traceability.json`. The
   binding keeps its expected failures in its own repository (VER-007). The record states a corpus
   result that lists each expected failure (SRF-018). The checker and the test hold `corpus` to
   the pinned corpus (SRF-019). Then 11 of 157 requirements are `implemented`.
2. `mise run check-binding --write --results target/corpus-results.json` writes `corpus` as
   `{ "cases": 632, "failed": [], "expected": [<632 identifiers>] }`, the badge
   `0.14.0+oscal.1.2.3 | 7% implemented | 100% pass (632 expected failures)`, and
   `docs/conformance.md` with the section `## Corpus`.
3. `DEVELOPING.md` gets the new files in its layout block, the command
   `cargo test -p oscal-bindings --lib v1::corpus` in "Build and checks", and a section
   "The corpus result". The section states the steps after a pin move and after a change of the
   expected failures:
   1. Run `cargo test -p oscal-bindings --lib v1::corpus`.
   2. Fix each problem. Copy the missing lines of the message into
      `conformance/expected-failures.txt`. Remove the line of each case that passes, and replace
      the line of each case that runs and fails as an accepted defect with the reason for the
      failure.
   3. When the only failure is the out-of-date `corpus`, run
      `mise run check-binding --write --results target/corpus-results.json`.
   4. Run the test again, and commit the record, `docs/conformance.md` and the file.
4. `AGENTS.md` gets rows for `src/v1/corpus.rs`, `src/v1/corpus/tests.rs` and
   `conformance/expected-failures.txt` in the table "Where code lives", outside the contract
   store markers. It gets the repo-specific rule: a new adapter is a module below
   `src/v1/corpus/` with an entry in `ADAPTERS`, the change removes the `not run:` line of each
   case that the adapter runs and that passes, and replaces the line of each case that runs and
   fails as an accepted defect with the reason for the failure, and the first adapter removes the `expect(dead_code)` attribute
   of `Case::value`.
5. `.agents/summary/` gets the same facts: `components.md` (rows for the runner),
   `architecture.md` (the runner in "Verification layers"), `codebase_info.md` (the
   `conformance/` directory, and `target/corpus-results.json` and `corpus` in "Files that a tool
   writes"), `data_models.md` (the `corpus` row of the record table), `workflows.md` (the
   section "Refreshing the corpus result", and the adapter step in "Adding a public operation").

`docs/limits.md` does not change. The runner is test code and adds no limit of a public operation.

## Risks / Trade-offs

1. [The report and the record list 632 expected failures, so the diff of each operation issue is
   long.] → The lists are in the order of `cases.json`, so each issue removes a contiguous block
   of lines.
2. [A developer sets `CARGO_TARGET_DIR` and looks for the results file in that directory.] →
   `DEVELOPING.md` and the panic message name the fixed path.
3. [An adapter panics and stops the run of each later case.] → Decision 2 item 6 requires that
   an adapter returns `Err`. The panic location names the adapter module.
4. [The 40 YAML lines never go away while the binding offers no YAML.] → They are correct: they
   state that the binding does not run those cases.
