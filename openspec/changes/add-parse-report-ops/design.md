# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `read_document` in `src/v1/parse.rs` is the one pipeline of each parse operation. It runs
   `json::read`, `schema::check`, `check_constraints` and `codec::decode`, in this order. It adds
   the version property to each schema, constraint and decode error with
   `with_version_property`. `parse`, `parse_file`, the eight typed parsers and `is_valid` call it.
2. `check_constraints` builds one `Entry` for each failure of `constraint::vendored().check`, in
   the order of the check. The entry has the location, the message
   `the node does not meet the <kind> constraint <id>`, the `id` and the departure of its manifest
   entry. Then the function wraps the entries in one error of `Category::Parse`.
3. `parse_file` reads the bytes with `std::fs::read`. A missing file gives `Category::NotFound`
   and each other read failure gives `Category::Read`. Both carry the path. A parse failure gets
   the path with `Error::with_path`.
4. The typed parsers call `read_document` and then compare the variant. A mismatch gives
   `type_mismatch(requested, &document, version)`, which has `Category::DocumentTypeMismatch` and
   the version property.
5. `Error`, `Entry` and `Version` in `src/v1/error.rs` and `AssessmentPeriod` in
   `src/v1/facade.rs` have private fields and public accessors. Only crate code builds them.
   `Entry` derives `Clone`, `Debug`, `PartialEq` and `Eq`. `OscalDocument` and the eight wrappers
   derive the same four traits.
6. The corpus README names the operations `parse-report`, `parse-report-file` and
   `parse-report-typed`. For a report case with `expected-constraints`, the triples of `id`,
   location and `departure` of the entries must equal the list as multisets. The canonical form
   of the serialized document must equal `expected`. A case with `expected-category` must
   give that category and no document. A `parse-report-file` error must name the path.
7. The 10 cases of the three operations have the reason `not run: no adapter for <operation>` in
   `conformance/expected-failures.txt`. No other case uses the input
   `documents/invalid/catalog-controls-without-statement.json`, so no test of this binding runs it
   now.
8. `docs/limits.md` documents one limit, `max-depth`, and states that no limit counts the
   structured entries of a parse error.
9. Child modules can read the private items of their parent module. Thus a module
   `src/v1/parse/report.rs` can call `read_document` and the other private functions of
   `src/v1/parse.rs`.

## Goals / Non-Goals

**Goals:**

1. One pipeline for the parse operations and the report forms. Thus the document and the entries
   of a report are equal to those of the parse operation.
2. No change to the behavior of an existing operation.

**Non-Goals:**

1. A report form of `DocumentFacade::parse` and `DocumentFacade::parse_file`. PRS-031 names only
   the operations of PRS-001, PRS-002 and PRS-003.
2. The YAML report forms of YML-012. The binding offers no YAML.
3. A limit on the number of entries of a report or of a parse error.

## Decisions

### 1. The names and the inputs of the ten report operations

| Parse operation | Report form |
|---|---|
| `parse(input: impl AsRef<[u8]>)` | `parse_report(input: impl AsRef<[u8]>) -> Result<Report<OscalDocument>, Error>` |
| `parse_file(path: impl AsRef<Path>)` | `parse_report_file(path: impl AsRef<Path>) -> Result<Report<OscalDocument>, Error>` |
| `parse_<type>(input: impl AsRef<[u8]>)` | `parse_report_<type>(input: impl AsRef<[u8]>) -> Result<Report<<Type>Document>, Error>` |

`<type>` is each of `assessment_plan`, `assessment_results`, `catalog`, `component_definition`,
`mapping_collection`, `plan_of_action_and_milestones`, `profile` and `system_security_plan`.
`<Type>Document` is the wrapper that the typed parser returns, for example `CatalogDocument`.

Source of the names: the corpus operation names `parse-report`, `parse-report-file` and
`parse-report-typed`, with the mapping that this binding already uses for `parse-file` to
`parse_file` and for `parse-typed` to `parse_<type>`. Source of the inputs: PRS-031 defines each
report form on the input of its parse operation.

### 2. `Report<D>` holds the document and the entries

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report<D> {
    document: D,
    entries: Vec<Entry>,
}

impl<D> Report<D> {
    pub(crate) fn new(document: D, entries: Vec<Entry>) -> Report<D>;
    pub fn document(&self) -> &D;
    pub fn entries(&self) -> &[Entry];
    pub fn into_parts(self) -> (D, Vec<Entry>);
}
```

`D` is `OscalDocument` or one of the eight wrappers. The type has no bound on `D`. The derives add
their bounds to `D`, and each document type meets them (Context 5).

1. `document` borrows the document.
2. `entries` returns one `Entry` for each constraint failure, in the order of the constraint
   check. An accepted document gives an empty slice.
3. `into_parts` gives the owned document and the owned entries.

The alternative is a tuple `(D, Vec<Entry>)`. The chosen named type follows the convention of the
crate (Context 5). Each public result type has private fields and public accessors, and only
crate code builds it. Source: the existing types `Error`, `Entry`, `Version` and
`AssessmentPeriod`. With the named type, a later release can add a member to the report with no break of the callers. The type
reuses `Entry`, because a report entry is the structured entry of PRS-015 (PRS-031).

### 3. The pipeline gets three shared steps

`src/v1/parse.rs` changes as follows. Each function stays private.

1. `checked_tree(input: &[u8]) -> Result<(Value, Option<Version>), Error>` runs `json::read`, gets
   the version property, and runs `schema::check` with `with_version_property`. These are the
   first three lines of the current `read_document`.
2. `constraint_entries(tree: &Value) -> Vec<Entry>` holds the entry mapping of the current
   `check_constraints`, with no change to the entries, their order or their messages.
   `check_constraints` calls it. An empty vector gives `Ok(())`. Otherwise `check_constraints`
   returns the current error with the current message.
3. `read_file(path: &Path) -> Result<Vec<u8>, Error>` holds the read of the current `parse_file`,
   with its two errors. `parse_file` calls it.
4. `read_document` calls `checked_tree`, then `check_constraints`, then `codec::decode`, in the
   current order.
5. The new `read_report(input: &[u8]) -> Result<(OscalDocument, Option<Version>, Vec<Entry>),
   Error>` calls `checked_tree`, then `constraint_entries`, then `codec::decode` with
   `with_version_property`.

Thus each parse operation keeps its behavior. The report form and the parse operation share the
reader, the schema check, the entries and the decode. Source: PRS-031 requires the rules of the
parse operation except PRS-015, and requires the document of the parse operation.

### 4. The report forms are in the child module `src/v1/parse/report.rs`

The new module holds `Report` and the ten functions. `src/v1/parse.rs` declares `mod report;` and
re-exports the eleven items with `pub use report::{...}`. `src/v1.rs` adds the eleven items to its
`pub use parse::{...}` list. The module calls `read_report`, `read_file`, `type_mismatch` and
`with_version_property` of its parent (Context 9). The tests are in
`src/v1/parse/report/tests.rs`, because `src/v1/parse/tests.rs` already has 1218 lines.

The bodies:

1. `parse_report` calls `read_report(input.as_ref())` and returns
   `Report::new(document, entries)`.
2. `parse_report_file` calls `read_file(path)?`, then `read_report(&bytes)`. It adds the path to
   an error of `read_report` with `with_path`, as `parse_file` does.
3. Each typed report form matches the result of `read_report`. Its variant gives
   `Report::new(document, entries)`. Another variant gives
   `type_mismatch(<root key>, &document, version)`, with the root key of its typed parser, for
   example `"catalog"`. A mismatch drops the entries.

Each function has a rustdoc comment in the form of the comments of the parse operations. The
comment states the parse operation, the result for each constraint failure and the errors.

### 5. The errors of a report form

A report form is a pure function of its input. It logs nothing, as the crate logs nothing. Each
failure is fatal for the call. The caller gets `Err(Error)` and no document.

| Condition | Error | Source |
|---|---|---|
| Invalid UTF-8, invalid JSON, a duplicate key, a lone surrogate | `Category::Parse` of the reader, no version property | PRS-031.08, PRS-001 |
| Nesting depth over 128 | `Category::Parse` with the limit `max-depth` | PRS-010, PRS-031 |
| A schema fault, including another major version | the schema error of the parse operation, with the version property under the conditions of PRS-027 | PRS-031.07, PRS-031.09 |
| A decode failure of a tree that conforms to the schema | the decode error, with the version property | Context 1 |
| A missing file (`parse_report_file`) | `Category::NotFound` with the message and the path of `parse_file` | PRS-031.06 |
| Another read failure (`parse_report_file`) | `Category::Read` with the message and the path of `parse_file` | ERR-012 |
| A parse error of `parse_report_file` | the error of `parse_report`, with the path | PRS-002 |
| A document of another type (typed form) | `Category::DocumentTypeMismatch` of the typed parser, with the version property | PRS-031.11 |

A constraint failure is not an error of a report form. It is an entry of the report.

A `Report` has no version property. Source: PRS-027 defines the version property on a parse
error, and the parse operation returns no version with its document.

A document can fail the constraint manifest and the decode. For it, the parse operation gives the
constraint error, and the report form gives the decode error. A decode failure of a tree that
conforms to the schema is a defect of the codec, not a case of the contract. Thus the two
operations agree on each input of the contract.

A document of another type can also fail the constraint manifest. For it, the typed parser gives
the constraint error, and the typed report form gives the type mismatch. Source: PRS-031 removes
only PRS-015 from the report form, and PRS-003 then applies.

### 6. The limits of the report forms

The report forms use the JSON reader, so `max-depth` applies to them (PRS-010). No limit counts
the entries of a report, so a report carries each entry (PRS-031.12). `docs/limits.md` changes as
follows:

1. The Operations cell of `max-depth` names `parse_report`, `parse_report_file`,
   `parse_report_assessment_plan`, `parse_report_assessment_results`, `parse_report_catalog`,
   `parse_report_component_definition`, `parse_report_mapping_collection`,
   `parse_report_plan_of_action_and_milestones`, `parse_report_profile` and
   `parse_report_system_security_plan`, after `parse_system_security_plan`.
2. The paragraph below the table gets the sentence: `No limit counts the entries of a report. A
   report form returns one entry for each constraint failure.` The sentence about the constraint
   step names the report forms.
3. The last paragraph states that a report form applies no limit to the size of its input.

### 7. Ownership of the invariants

1. A report entry equals the parse error entry for the same failure. `constraint_entries` owns
   this invariant, because it is the one function that builds both lists.
2. The document of a report equals the document of the parse operation. `checked_tree` and
   `codec::decode` own this invariant, because both pipelines call them.
3. Only crate code builds a `Report`. The private fields and the `pub(crate)` constructor own this
   invariant.

### 8. The corpus adapters

Three new modules below `src/v1/corpus/` get entries in `ADAPTERS`, after `facade`, in the order of
`OPERATIONS`: `parse-report`, `parse-report-file` and `parse-report-typed`.

| Module | `input_forms` | `expected` |
|---|---|---|
| `parse_report.rs` | `["bytes"]` | `["expected-constraints", "expected", "expected-category"]` |
| `parse_report_file.rs` | `[]` | the same three fields |
| `parse_report_typed.rs` | `[]` | the same three fields |

`src/v1/corpus/input.rs` gets two functions:

1. `typed_report(key, text) -> Result<Result<(Vec<u8>, Vec<Entry>), Error>, String>` runs the
   typed report form of `key`, as `typed` runs the typed parser. It serializes the document with
   `serialize_bytes`. An unknown key is an adapter error.
2. `check_report(case, archive, result: Result<(Vec<u8>, Vec<Entry>), Error>) -> Result<(),
   String>` compares a result with the case. It does not panic.
   1. With `expected-category`: an `Ok` gives `<id>: the report form succeeds`. An `Err` goes to
      `check_category`.
   2. Otherwise: an `Err` gives `<id>: the report form fails: <error>`. An entry with no `id` gives
      `<id>: the entry at <location> has no id`. The sorted triples of `id`, location and departure
      must equal the sorted `input::constraints(case, "expected-constraints")`, or the function
      gives `<id>: constraints <actual> differ from <expected>`. The canonical form of the bytes
      must equal the canonical form of `corpus/1.2.3/<expected>`, or the function gives
      `<id>: the serialized document differs from <expected>`.

The adapters:

1. `parse-report` calls `parse_report` with the text of the input, or with the bytes for the
   input form `bytes`.
2. `parse-report-file` calls `parse_report_file` with `input::path`. For an `Err`, the error path
   must be the input path, or the adapter gives the message of the `parse-file` adapter.
3. `parse-report-typed` calls `input::typed_report` with `document-type` and the text of the
   input.

Each adapter maps an `Ok` report to `(serialize_bytes(&document), entries)` with `into_parts` and
calls `check_report`. The change removes the 10 lines of Context 7 from
`conformance/expected-failures.txt`. When a case fails, the build fixes the cause in `src/v1/`.
Source: AGENTS.md, rule 7.

### 9. The tests

`src/v1/parse/report/tests.rs` has these tests. Each test cites its scenarios in a `/// spec:`
line. The tests reuse the helpers `corpus_file`, `canonical`, `catalog`, `parse_error` and
`temp_dir` of `src/v1/parse/tests.rs`, which become `pub(super)`.

| # | Test | spec | Check |
|---|---|---|---|
| 1 | `reports_the_constraint_failures` | PRS-031.01, PRS-031.02 | The text of `invalid/catalog-controls-without-statement.json` gives a catalog and three entries with the `id`, the locations and the departure `D-012` of the case `parse-report/constraint-failures`. The other two entries have no departure. The entries equal the entries of the parse error. |
| 2 | `conformant_document_gives_no_entry` | PRS-031.03 | `valid/catalog.json` gives no entry and the document of `parse`. |
| 3 | `reports_from_bytes` | PRS-031.04 | The bytes give the report of test 1. |
| 4 | `reports_from_a_file` | PRS-031.05 | A temporary file with the input of test 1 gives the report of test 1. |
| 5 | `missing_and_unreadable_files` | PRS-031.06 | A missing path gives `Category::NotFound`, and a directory gives `Category::Read`. Each error has the path, and the message of `parse_file`. |
| 6 | `schema_failure_gives_the_parse_error` | PRS-031.07 | `invalid/unknown-field-top.json` gives the category, the message and the entries of the parse error in `parse_report` and `parse_report_catalog`. In `parse_report_file`, the error also has the path. |
| 7 | `reader_errors_give_the_parse_error` | PRS-031.08 | `invalid/not-json.json` gives `Category::Parse` and the message of `parse`. A nesting depth of 129 gives the limit `max-depth`. |
| 8 | `another_major_version_gives_the_parse_error` | PRS-031.09 | `invalid/oscal-version-major-2.json` gives the message, the entries and the version property of the parse error. |
| 9 | `typed_reports_return_their_wrapper` | PRS-031.10 | The input of test 1 gives a `CatalogDocument` and the entries of test 1 in `parse_report_catalog`. Each of the eight typed forms gives the wrapper of `valid/<type>.json` and no entry. |
| 10 | `typed_reports_reject_another_type` | PRS-031.11 | `valid/profile.json` in `parse_report_catalog` gives `Category::DocumentTypeMismatch` and the message `the document is not a catalog: it is a profile`. Each other typed form rejects `valid/catalog.json`. |
| 11 | `entries_have_no_limit` | PRS-031.12 | A catalog of 1000 controls, each with the property name `zz-invalid` and a statement part, gives at least 1000 entries. The count equals the count of `constraint::vendored().check`, and the entries equal the entries of the parse error. |
| 12 | `report_document_holds_the_input` | PRS-031.13 | The canonical form of `serialize` of the document of test 1 equals the canonical form of the input and of `expected/catalog-controls-without-statement.json`. |

`src/v1/corpus/tests.rs` changes as follows:

1. `adapters_follow_the_operation_order` gets the three new names, and checks that the
   `parse-report` adapter lists `expected-constraints`.
2. The new test `report_adapters_report_mismatches` runs the adapters on synthetic cases. It checks
   the messages `the report form succeeds`, `the report form fails`, `constraints ... differ from`
   and `the serialized document differs from`.

The tests of the report forms are unit tests of the crate with the pinned archive. The corpus run
of `run_corpus` is the integration test. The filter `v1::parse` then runs 58 tests (46 now), and
the filter `v1::corpus` runs 33 tests and 1 ignored test (32 now).

### 10. The record and the documents

1. `openspec/traceability.json` gets eleven `operations` entries, after `is_valid`:
   `oscal_bindings::v1::Report` with `PRS-031`, `oscal_bindings::v1::parse_report` with `PRS-031`
   and `PRS-001`, `oscal_bindings::v1::parse_report_file` with `PRS-031`, `PRS-002` and
   `ERR-012`, and each typed report form with `PRS-031` and `PRS-003`. Source: each entry cites the
   requirements of the parse operation that it applies, as the entries of the parse operations do.
2. `cargo xtask requirements` sets PRS-031 to `implemented`. The binding checker with `--write`
   refreshes the corpus result, the badge and `docs/conformance.md`.
3. `xtask/src/surface/tests.rs`: `PUBLIC_OPERATIONS` becomes `[&str; 34]` with the eleven names,
   and the listing of `current_operations_cover_their_items` gets the line
   `pub struct oscal_bindings::v1::Report<D>` and one `pub fn` line for each report form.
4. `src/lib.rs`: the module doc names the report operations. `src/v1.rs`: the module doc names the
   report forms and `Report`.
5. `README.md`: the bullet "Parse and serialize" gets one sentence on the report forms. The corpus
   paragraph names the `parse-report`, `parse-report-file` and `parse-report-typed` cases, and
   states "271 expected failures".
6. `AGENTS.md`, outside the contract block: rows for `src/v1/parse/report.rs`,
   `src/v1/parse/report/tests.rs` and the three adapters. The row of `src/v1.rs` names the report
   forms.
7. `DEVELOPING.md`: lines for the two new files below `src/v1/parse/` and the three new adapters in
   the source layout.

## Risks / Trade-offs

1. [The constraint check gives other failures for
   `documents/invalid/catalog-controls-without-statement.json` than the corpus states, because no
   test runs this input now (Context 7).] → Test 1 and the corpus run show the difference. The
   build fixes the cause in `src/v1/constraint/` and does not list the case as an expected failure.
2. [Eleven new public items increase the surface.] → Each item has a record entry, and
   `mise run surface` checks the entries (CRL-001).
3. [The report form and the parse operation differ for a decode failure after a constraint failure
   (Decision 5).] → The difference occurs only for a defect of the codec. The round-trip corpus
   cases test the codec.

## Migration Plan

No migration. The change adds items and changes no existing behavior.
