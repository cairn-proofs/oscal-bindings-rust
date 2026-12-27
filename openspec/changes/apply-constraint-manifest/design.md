# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `read_document` in `src/v1/parse.rs` is the one pipeline of each parse operation. It runs
   `json::read`, `schema::check` and `codec::decode`, in this order. It adds the version property
   to a schema error and to a decode error with `with_version_property`. `DocumentFacade::parse`
   and `DocumentFacade::parse_file` call `parse` and `parse_file`.
2. `schema::check` includes the rule of PRS-026. Thus a document of another major version fails
   the schema step.
3. `src/v1/parse.rs` has the crate-private `valid(input: &[u8]) -> bool`, with
   `expect(dead_code, reason = "the validity check of #17 makes it public")`. The corpus adapters
   `src/v1/corpus/parse.rs` and `src/v1/corpus/round_trip.rs` and the test `valid_matches_parse`
   call it.
4. `v1::constraint` (#16) has `vendored() -> &'static Manifest`, `Manifest::check(&Input) ->
   Vec<Failure>`, `Manifest::entry(position)`, `Entry::id()`, `Entry::departure()` and
   `Entry::kind()`. A `Failure` has the entry position and a `Location`. The check returns the
   failures in entry order and location order. The load rejects a reportable entry with no `id`
   (`NO_ID`). The load does not check the form of `departure`.
5. `src/v1.rs` declares `query` and `constraint` with `cfg_attr(not(test), expect(dead_code,
   ...))`, and `query` also with `cfg_attr(not(test), allow(unfulfilled_lint_expectations))` for
   Rust 1.85. `Entry::with_id` in `src/v1/error.rs` has
   `expect(dead_code, reason = "the error model tests cover the constraint id")`.
6. `Entry::with_departure` panics when the value is not `D-` and three ASCII digits.
7. The `parse` adapter does not list `expected-constraints`, so the runner reports each of the 240
   `parse` cases with that member as not run. `conformance/expected-failures.txt` has 521 case
   lines, and 240 of them have the reason
   `not run: the adapter of parse does not support expected-constraints`.
8. The test `corpus_constraint_cases_give_their_failures` of `src/v1/constraint/tests.rs` shows that
   the check gives the `expected-constraints` of each of the 240 cases. The test
   `corpus_valid_documents_give_no_failure` shows that the 31 distinct inputs of the `round-trip`
   cases give no failure. The `parse-typed`, `facade`, `assessment-period` and `parse-file` cases
   that expect success use 8 other inputs in `documents/valid/`. No test checks these 8 inputs
   against the manifest.
9. The corpus README states for `parse`: "With `expected-constraints`, the pairs of `id` and
   location of the constraint failures in the parse error must equal the list, with each repeat.
   The exception is a parse error that identifies a limit". It also states: "The departure of an
   entry for a constraint failure is the `departure` of its object in `expected-constraints`, or
   none."

## Goals / Non-Goals

**Goals:**

1. One parse pipeline for the parse operations and the validity check, so that the two never
   disagree.
2. The constraint entries of a parse error match the corpus cases.

**Non-Goals:**

1. The report forms of PRS-031 and element validation (#19). The design changes no part of
   `v1::constraint` that only they need.
2. A limit on the number of constraint entries.

## Decisions

### 1. The constraint step is between the schema check and the decode

`read_document` becomes:

```rust
let tree = json::read(input)?;
let version = /* unchanged */;
schema::check(&tree).map_err(|error| with_version_property(error, &version))?;
check_constraints(&tree).map_err(|error| with_version_property(error, &version))?;
let document = codec::decode(&tree).map_err(|error| with_version_property(error, &version))?;
```

The step runs only after the schema check succeeds. Source: PRS-015 requires no constraint entry
for a document that fails the schema, and `Manifest::check` requires a schema check first. The
step runs before the decode, because a decode error of a tree that conforms to the schema is an
internal defect, and a constraint failure is not. The constraint error gets the version property.
Source: PRS-027 applies to each parse error with no limit.

### 2. One parse error for all constraint failures

The new private function `check_constraints(tree: &Value) -> Result<(), Error>` of
`src/v1/parse.rs` calls `constraint::vendored().check(&constraint::Input::Document(tree))`. An
empty result gives `Ok(())`. Otherwise the function returns one error:

1. Category: `Category::Parse` (PRS-015).
2. Message: `the input does not meet the OSCAL 1.2.3 constraint manifest: <count> failure`, with
   `failures` for a count above 1. The text follows the message of the schema error
   `the input does not conform to the OSCAL 1.2.3 schema: <count> fault`. It uses
   `OSCAL_RELEASE`.
3. Entries: one `Entry` for each `Failure`, in the order of the check. The location is
   `failure.location.to_string()`. The message is
   `the node does not meet the <kind> constraint <id>`, where `<kind>` is the manifest name of the
   kind. The entry gets `with_id(id)`, and `with_departure(departure)` when the manifest entry has
   one (PRS-029, ERR-017). The function sets the entries with `with_entries`, so the list is
   complete and has no limit (PRS-006, PRS-012).

The structured detail of an entry has a language-specific form (PRS-006). Thus the two message
texts are a choice of this binding. They state the release, the count, the kind and the `id`.

`id` comes from `Entry::id().expect("a reportable entry has an id")`. The load enforces this
invariant (`NO_ID`), and the check gives failures only for reportable entries. Thus the `expect`
cannot fail for a manifest that loads.

`v1::constraint` gets `Kind::name(self) -> &'static str`. It returns `allowed-values`, `matches`,
`has-cardinality`, `is-unique`, `index`, `index-has-key` or `expect`. The parse module owns the
mapping from a failure to an `Entry`, because `v1::constraint` does not use the error model, and
no other public operation needs the mapping in this change.

### 3. `is_valid` calls the parse pipeline

```rust
pub fn is_valid(input: impl AsRef<[u8]>) -> bool {
    read_document(input.as_ref()).is_ok()
}
```

1. Name: `is_valid`. Source: the Rust API Guidelines name a predicate that returns `bool` with
   `is_`.
2. Input: `impl AsRef<[u8]>`, the input type of `parse`. Source: ERR-002 defines the check on the
   input of a parse.
3. Body: the full pipeline, with the decode. Source: ERR-002 requires false for each input that is
   not conformant, and the corpus `parse` and `round-trip` operations require that the check and
   `parse` agree. A pipeline without the decode is faster, but it can disagree with `parse` when
   the decode has a defect.

The function does not return the error and does not log it. The crate has no logging. The
rustdoc names the `max-depth` limit and states that the function returns false for an input over
it (ERR-002). The helper `valid` and its test `valid_matches_parse` are removed. The corpus
adapters import `is_valid` from `crate::v1::parse`. `src/v1.rs` re-exports `is_valid` with the
parse operations.

### 4. The dead-code attributes

The first public use of `v1::constraint` and `v1::query` makes their module attributes
unfulfilled (rule 3 of the binding notes). The change removes these attributes from `src/v1.rs`:

1. The `expect(dead_code, ...)` and the `allow(unfulfilled_lint_expectations)` of `query`, and the
   comment above the `allow`.
2. The `expect(dead_code, ...)` of `constraint`.
3. The `expect(dead_code, ...)` of `Entry::with_id` in `src/v1/error.rs`.

Some items are still used only by tests. This analysis expects these items:
`Manifest::entries`, `Manifest::context_nodes`, `Entry::reportable` and the variant
`Input::Element`. Each item that `cargo build` then reports as dead gets
`#[cfg_attr(not(test), expect(dead_code, reason = "..."))]` on the item. The reason names element
validation of #19 for `Input::Element` and `Manifest::context_nodes`, and the tests for the
other items. This follows the item attributes of `src/v1/error.rs` and `src/v1/pattern.rs`. When
the compiler reports another expectation of the crate as unfulfilled, the change removes that
expectation.

### 5. The `parse` adapter compares the constraint entries

`src/v1/corpus/input.rs` gets
`constraints<'a>(case: &Case<'a>, name: &str) -> Result<Vec<(&'a str, &'a str, Option<&'a str>)>, String>`.
It returns the `id`, the `location` and the optional `departure` of each item. It follows
`departures`:

1. An absent member gives an empty vector.
2. A member that is not an array gives `<case id>: <name> is not an array`.
3. An item that is not an object gives `<case id>: <name> has a non-object item`.
4. An item without a string `id` or `location` gives
   `<case id>: <name> has an item without a string id`, or `... string location`.
5. An item with a `departure` that is not a string gives
   `<case id>: <name> has an item with a non-string departure`.

`src/v1/corpus/parse.rs` adds `expected-constraints` to `ADAPTER.expected`, after
`expected-max-failures`. The run splits the entries of the error into constraint entries (with an
`id`) and schema entries (without an `id`):

1. When the case has `expected-constraints` and the error has no limit, the multiset of
   `(id, location, departure)` of the constraint entries must equal the list. A mismatch gives
   `<case id>: constraints <actual> differ from <expected>`, with both lists sorted.
2. When the case has no `expected-constraints`, a constraint entry must have no departure.
3. The comparison of `expected-departures` uses only the schema entries. Otherwise it does not
   change.

Source: item 9 of the context restates the README rule. A constraint entry and a schema entry
never occur in one error (decision 1), so the split loses no case.

### 6. The expected failures and the record

The change removes the 240 lines of item 7 of the context. A case of these 240 that runs and
fails is a defect of this change, and the change fixes the cause in `src/v1/`. Source: rule 7 of
the binding notes, and the test of context item 8 shows that the check gives the expected
failures. The same rule applies to a case that passed before this change and fails after it.

`openspec/traceability.json` gets the entry
`{"name": "oscal_bindings::v1::is_valid", "requirements": ["ERR-002"]}` after the entry of
`oscal_bindings::v1::parse_system_security_plan` (SRF-003). The parse entries do not change.
The unit test `current_operations_cover_their_items` of `xtask/src/surface/tests.rs` reads the real
record, so it changes too: `PUBLIC_OPERATIONS` becomes `[&str; 23]` with `is_valid` after
`parse_system_security_plan`, and its `listing` string gets the line
`pub fn oscal_bindings::v1::is_valid` after the `parse_system_security_plan` line, because
`check` fails for a record entry that is not a public item of the listing.
`cargo xtask requirements` derives the statuses. The full corpus run writes
`target/corpus-results.json`, and `mise run check-binding --write --results
target/corpus-results.json` writes `corpus`, `badge` and `docs/conformance.md`.

### 7. The tests

Each test is a unit test. A test that reads the corpus needs `OSCAL_SPECS_ARCHIVE` and fails
without it. The citations are in `/// spec:` lines, as in the other tests of the file.

`src/v1/parse/tests.rs` loses `valid_matches_parse` and gets these 9 tests:

1. `constraint_failures_are_parse_errors` (spec: PRS-015.01, PRS-015.04, PRS-029.02). The input
   is the text of the corpus file `invalid/constraints/oscal-control-prop-name.json`, with
   `"zz-invalid"` replaced by `"priority"`. Thus the first property of the first control has the
   name `priority` and no `ns`. The error has the category `Parse`, no limit and at least one
   entry. Each entry has an `id` and the location
   `$['catalog']['controls'][0]['props'][0]['name']`. One entry has the `id`
   `oscal-control-prop-name`, no departure and the message
   `the node does not meet the allowed-values constraint oscal-control-prop-name`.
2. `schema_failure_gives_no_constraint_entry` (spec: PRS-015.02). The corpus file
   `invalid/schema-and-constraint-failure.json` gives one entry with no `id`, at
   `$['catalog']['metadata']`.
3. `validity_check_of_a_constraint_failure` (spec: PRS-015.03). `is_valid` returns false for the
   catalog of test 1 and for `invalid/constraints/oscal-control-prop-name.json`.
4. `constraint_failures_carry_their_departures` (spec: PRS-029.01, PRS-029.03). The file
   `invalid/constraints/oscal-system-implementation-component-depends-on-link-index.json` gives
   an entry with that `id`, at
   `$['system-security-plan']['system-implementation']['components'][0]['links'][0]`, with the
   departure `D-007`. The file
   `invalid/constraints/oscal-component-release-date-value-datatype-defined-component.json` gives
   an entry with the `id` `oscal-component-release-date-value-datatype`, at
   `$['component-definition']['components'][0]['props'][0]['value']`, with the departure `D-012`.
   The test also compares each of the two departures with the departure of a vendored manifest
   entry of that `id`.
5. `constraint_errors_carry_the_version_property` (spec: PRS-027). The input of test 1 with
   `"oscal-version": "1.2.3"` replaced by `"oscal-version": "1.2.2"` gives a constraint error
   with the declared version `1.2.2` and the active release `1.2.3`. The input of test 1 gives an
   error with no version property.
6. `validity_check_accepts_conformant_documents` (spec: ERR-002.01, PRS-026.07). `is_valid`
   returns true for `valid/catalog.json`, `valid/minimal-catalog.json` and the catalog of
   `catalog_with_metadata(&metadata_with("abc", LAST_MODIFIED, ""), "")`.
7. `validity_check_rejects_invalid_input` (spec: ERR-002.02, PRS-026.05). `is_valid` returns false
   for `invalid/not-json.json`, `invalid/duplicate-key.json`, `invalid/lone-high-surrogate.json`,
   `invalid/oscal-version-major-2.json`, `invalid/two-failures.json` and the bytes `[0xff]`.
8. `validity_check_over_the_depth_limit` (spec: ERR-002.03). Each control is
   `{"id":"c<n>","title":"T","parts":[{"name":"statement"}],"controls":[...]}`, because the
   manifest entry `oscal-catalog-control-require-statement-when-appropriate` requires a statement
   part. A catalog with 62 nested controls has depth 128: the part of the innermost control is at
   depth 2 × 62 + 4. `is_valid` returns true for it. A catalog with 63 nested controls has depth
   130. Its parse error has the limit `max-depth`, and `is_valid` returns false.
9. `vendored_departures_have_the_entry_form`. `Entry::with_departure` accepts the departure of each
   entry of `constraint::vendored().entries()`. This test protects the panic of context item 6,
   because the load does not check the form.

The count of `v1::parse` goes from 34 to 42 tests.

`src/v1/corpus/tests.rs` changes:

1. `adapters_follow_the_operation_order` asserts that the `parse` adapter lists
   `expected-constraints`.
2. `parse_adapter_reports_mismatches` gets two cases. The input
   `documents/invalid/constraints/oscal-control-prop-name.json` with an `expected-constraints`
   list of one item gives an error that contains `constraints` and `differ from`. The input
   `documents/invalid/constraints/oscal-system-implementation-component-depends-on-link-index.json`
   with its item without `departure` gives the same kind of error.
3. The new test `constraint_reader_rejects_malformed_members` covers the five rules of decision 5
   and one well-formed list with and without `departure`.

The count of `v1::corpus` goes from 31 to 32 tests.

### 8. The documents

1. `docs/limits.md`: the `max-depth` row adds `is_valid` to the list of operations. After the
   sentence about the structured entries, a new sentence states: "The constraint step of the parse
   operations and of `is_valid` adds no limit. A parse error carries one entry for each constraint
   failure."
2. The rustdoc of `parse`, of the module `parse` and of the module `v1` states the constraint step
   and names `is_valid`. `src/lib.rs` names the validity check.
3. `README.md`: the note replaces "It has no operation to validate an OSCAL document yet" with "It
   does not validate a standalone element yet". The bullet "Parse and serialize" states the
   constraint step and `is_valid`. The corpus paragraph removes the sentence part about the
   `parse` cases with expected constraints, and `521` becomes `281`.
4. `AGENTS.md`, outside the markers: the rows of `src/v1.rs`, `src/v1/parse.rs` and
   `src/v1/parse/tests.rs` name the validity check. `DEVELOPING.md`: the layout line of
   `src/v1/parse.rs` names `is_valid`.

## Error handling

1. Reader failure, schema failure and decode failure: no change.
2. Constraint failure: a recoverable `Err` of category `Parse`, with an entry for each failure and
   the version property of PRS-027. The crate does not log it.
3. A defect of the vendored manifest: `constraint::vendored()` panics at the first parse. This is
   fatal, because the file comes from the pinned archive. The tests of #16 load the file.
4. A departure of a bad form: `Entry::with_departure` panics. Test 9 of decision 7 makes this a
   test failure and not a failure for a user.
5. `is_valid` maps each `Err` to false. It panics only for items 3 and 4.
6. A malformed `expected-constraints` of a case: the reader of decision 5 returns an error text,
   and the runner reports the case as failed.

## Risks / Trade-offs

1. [A synthetic document of an existing test fails the manifest and the test now fails.] → When
   the manifest rejects the document correctly, the change edits the document of the test so that
   it meets the manifest. When the check is wrong, the change fixes the check.
2. [One of the 8 inputs of context item 8 fails the manifest.] → The full corpus run shows it.
   The change fixes the cause in `src/v1/` (decision 6).
3. [Each parse now runs the check, so a parse takes more time.] → The check of #16 grows linearly
   with the input. No limit is added.
4. [`is_valid` decodes the document and then drops it.] → The cost buys the agreement with
   `parse` of decision 3.
