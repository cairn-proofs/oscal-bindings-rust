# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `src/v1/parse.rs` has `parse(impl AsRef<[u8]>) -> Result<OscalDocument, Error>` and
   `parse_file(impl AsRef<Path>) -> Result<OscalDocument, Error>`. `src/v1.rs` re-exports them. A
   private function `root_key(&OscalDocument) -> &'static str` in `src/v1/parse.rs` gives the root
   key of a document.
2. The generated `OscalDocument` is a `#[non_exhaustive]` enum with one variant for each of the
   eight wrappers, for example `Catalog(CatalogDocument)`. Each wrapper has a body member, for
   example `catalog: Catalog`. Each of the eight body types has `uuid: UuidDatatype` and
   `metadata: Metadata`. `Metadata` has `oscal_version: StringDatatype`. `UuidDatatype` and
   `StringDatatype` implement `Deref<Target = str>`. The model has no `From` implementation
   between these types.
3. `AssessmentPlan` has `tasks: Vec<Task>`. `Task` has `timing: Option<TaskTiming>` and
   `tasks: Vec<Task>`. `TaskTiming` has the variants `AtFrequency`, `WithinDateRange` and
   `OnDate`. The datetime of an on-date is `on_date.date`, and the datetimes of a
   within-date-range are `within_date_range.start` and `within_date_range.end`.
   `AssessmentResults` has `results: Vec<Result>`. `Result` has
   `start: DateTimeWithTimezoneDatatype` and `end: Option<DateTimeWithTimezoneDatatype>`.
4. `DateTimeWithTimezoneDatatype` holds its text in a private field, and `new` is its only
   constructor. `new` calls `datatype::check`, which returns the result of
   `datatype::parse_date_time` for this datatype. The decoder calls `new`. So each value of the
   type gives `Ok` from `datatype::parse_date_time`.
5. `datatype::DateTime::instant_cmp` compares the instants of two values with integer seconds,
   then the fraction digits, with no floating point. The `impl DateTime` block has
   `cfg_attr(not(test), expect(dead_code))` with the reason "the datetime tests inspect the parsed
   fields". No code outside a test calls `instant_cmp` or `unix_seconds` now.
6. `Category::Access` exists. `Error::new(Category, impl Into<String>)` is a crate constructor.
7. The pinned corpus has 9 `facade` cases and 9 `assessment-period` cases.
   `conformance/expected-failures.txt` holds 539 lines that are not comments. 18 of them are
   `not run: no adapter for facade` or `not run: no adapter for assessment-period`, and 259 lines
   hold `no adapter for`. The `facade` cases use the input forms `bytes` and `path` and the fields
   `expected` and `expected-category`. The `assessment-period` cases have no input form and use
   the fields `expected-category` and `expected-period`.
8. The corpus README states the two operations. `facade` reads the five items. It compares the
   wrapper with `expected`, the body with the member `document-type` of `expected`, and the
   metadata with its `metadata`. It compares the OSCAL version and the body identifier as strings. A missing path
   must give `not-found` and name the path. `assessment-period` parses the input with the generic
   parser, wraps it, and compares each bound, after the datetime normalization of
   `docs/canonical-json.md`, with `expected-period`. An empty bound matches `null`.
9. `src/v1/json/canonical.rs` has the private `normalize_datetime(&str) -> Option<String>`. The
   module `canonical` has `cfg_attr(not(test), expect(dead_code))`. `src/v1/corpus/round_trip.rs`
   has a private `canonical(&[u8]) -> Result<String, String>`. `src/v1/corpus.rs` has the private
   `object_member(&Value, &str) -> Option<&Value>`, which its child modules can call.
10. The record has 52 `implemented`, 105 `not-implemented` and 22 `not-offered` statuses. FAC-001,
    FAC-003, FAC-004, FAC-005, FAC-006 and FAC-007 are `not-implemented`. The badge is
    `0.14.0+oscal.1.2.3 | 33% implemented | 100% pass (539 expected failures)`. The binding checker
    computes the share with `Math.floor`, so 58 of 157 gives 36%.
11. SRF-003.03 states that the entry of the facade type holds FAC-004 and that its
    assessment-period accessor has no entry. CRL-001 states that the entry of a type covers its
    members and implementations.
12. PRS-010 counts an operation that the contract defines through a parse operation as a parse
    operation. FAC-003 defines the construction from text, bytes and a path through the parse
    operations. `docs/limits.md` lists the operations of the limit `max-depth`.
13. CI builds with the MSRV 1.85, so the code cannot use let chains.

## Goals / Non-Goals

**Goals:**

1. The 3 public items of proposal item 3, each with an `operations` entry.
2. The 18 corpus cases of proposal item 7 pass, and their lines leave the file of expected
   failures.
3. Each of FAC-001, FAC-003, FAC-004, FAC-005, FAC-006 and FAC-007 has a test that cites it or
   one of its scenarios.

**Non-Goals:**

1. A YAML construction of the facade. The binding offers no YAML.
2. A facade method that is not in FAC-001 to FAC-007, such as a method that gives back the owned
   document. The contract defines no such operation (SRF-001).
3. A change of `.agents/summary/`. Its scope note states that it describes the repository at the
   time it was written, and that `openspec/changes/` holds the most recent intent.

## Decisions

### Decision 1: The public items

A new private module `src/v1/facade.rs` (with `#[cfg(test)] mod tests;` and
`src/v1/facade/tests.rs`) holds the three items. `src/v1.rs` declares it and re-exports
`AssessmentPeriod`, `DocumentBody` and `DocumentFacade`. Reason: the parse and serialize
operations use the same layout, and CRL-004 forbids hand-written items in `v1::model`.

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentFacade { document: OscalDocument }

impl DocumentFacade {
    pub fn parse(input: impl AsRef<[u8]>) -> Result<Self, Error>;
    pub fn parse_file(path: impl AsRef<Path>) -> Result<Self, Error>;
    pub fn wrapper(&self) -> &OscalDocument;
    pub fn body(&self) -> DocumentBody<'_>;
    pub fn metadata(&self) -> &Metadata;
    pub fn oscal_version(&self) -> &str;
    pub fn uuid(&self) -> &str;
    pub fn assessment_period(&self) -> Result<AssessmentPeriod<'_>, Error>;
}

impl From<OscalDocument> for DocumentFacade { .. }
impl From<AssessmentPlanDocument> for DocumentFacade { .. }
// and one `From` for each of the seven other wrapper types

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentBody<'a> {
    AssessmentPlan(&'a AssessmentPlan),
    AssessmentResults(&'a AssessmentResults),
    Catalog(&'a Catalog),
    ComponentDefinition(&'a ComponentDefinition),
    MappingCollection(&'a MappingCollection),
    PlanOfActionAndMilestones(&'a PlanOfActionAndMilestones),
    Profile(&'a Profile),
    SystemSecurityPlan(&'a SystemSecurityPlan),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentPeriod<'a> {
    start: Option<&'a DateTimeWithTimezoneDatatype>,
    end: Option<&'a DateTimeWithTimezoneDatatype>,
}

impl<'a> AssessmentPeriod<'a> {
    pub fn start(&self) -> Option<&'a DateTimeWithTimezoneDatatype>;
    pub fn end(&self) -> Option<&'a DateTimeWithTimezoneDatatype>;
}
```

1. The facade owns its `OscalDocument`. Reason: FAC-003 builds the facade from text, bytes or a
   path, and then no caller holds the document that the facade could borrow. A wrapper moves into
   the facade through `From`. Each wrapper `From` builds the `OscalDocument` variant of the
   wrapper.
2. `wrapper` returns `&OscalDocument`. Reason: the enum of the eight wrappers is the one shape
   that FAC-001 asks for, and it implements `Document`, so `serialize(facade.wrapper())` writes
   the wrapper.
3. `body` returns the borrowed enum `DocumentBody`, with the variant names of `OscalDocument`.
   Reason: the eight body types have no shared type in the model, and a borrowed enum gives the
   body with no copy. `DocumentBody` is `#[non_exhaustive]` as `OscalDocument` is. It does not
   implement `Document`, because SER-001 defines the serialization of a document, not of a body.
4. `metadata`, `oscal_version` and `uuid` read the body through one `match` in a crate-private
   method of `DocumentBody`. `oscal_version` and `uuid` return `&str`, because FAC-001 and the
   corpus compare both as strings, and both datatypes dereference to `str`.
5. The names follow the contract terms: "document facade", "body", "wrapper", "metadata", "OSCAL
   version" and the member `uuid`. The two constructors have the names of the free functions that
   they call. Reason: the names of the parse operations already exist, and the same name gives the
   same behavior.
6. `AssessmentPeriod` borrows the two datetime values of the document. Reason: FAC-007 requires
   that a bound is a datetime value of the document as PRS-008 keeps it. A reference is that value
   with no copy and no new text form. An empty bound is `None`, as the corpus README allows.
7. The `operations` entries, in this order after the existing 19:

   | Name | Requirements |
   |---|---|
   | `oscal_bindings::v1::DocumentFacade` | FAC-001, FAC-003, FAC-004, FAC-005, FAC-006, FAC-007 |
   | `oscal_bindings::v1::DocumentBody` | FAC-001 |
   | `oscal_bindings::v1::AssessmentPeriod` | FAC-004, FAC-007 |

   The entry of `DocumentFacade` covers its methods and its nine `From` implementations (CRL-001,
   SRF-003.03).

### Decision 2: Construction

`DocumentFacade::parse` returns `parse(input).map(DocumentFacade::from)`, and
`DocumentFacade::parse_file` returns `parse_file(path).map(DocumentFacade::from)`. Each error of
the parse operation returns unchanged: the category, the message, the path, the limit, the
version property and the entries. Reason: FAC-003 requires the behavior of PRS-001 and PRS-002,
and a call to the same function cannot differ from it.

`docs/limits.md` adds `DocumentFacade::parse` and `DocumentFacade::parse_file` to the operations
of `max-depth`, because PRS-010 counts both as parse operations (fact 12).

### Decision 3: The common accessors

The accessors cannot fail. Each one is a `match` on `OscalDocument` that has an arm for each
variant and no wildcard arm. The enum is `#[non_exhaustive]` only for code outside the crate, so
a new variant fails to compile in the crate until it has an arm. The arms of `body` map each
variant to its body reference. `metadata` returns `&body.metadata`, `oscal_version` returns
`&body.metadata.oscal_version` as `&str`, and `uuid` returns `&body.uuid` as `&str`.

### Decision 4: The assessment-period accessor

`assessment_period` matches `self.document`:

1. `OscalDocument::AssessmentPlan(wrapper)`: the plan rule of decision 5 on
   `wrapper.assessment_plan`.
2. `OscalDocument::AssessmentResults(wrapper)`: the results rule of decision 6 on
   `wrapper.assessment_results`.
3. Each other variant: `Err(Error::new(Category::Access, message))`. The message is
   `the assessment period needs an assessment plan or assessment results: the document is a
   <root key>`, with the root key of `root_key`. The error has no path, no limit, no version and
   no entry. This failure is a fault of the caller and does not change the facade, so the caller
   can call other accessors after it.

`root_key` in `src/v1/parse.rs` becomes `pub(crate)` so the facade uses the same root keys as
the mismatch message of the typed parsers. The crate logs nothing.

The bounds use one crate-private helper:

```rust
struct Bound<'a> { value: &'a DateTimeWithTimezoneDatatype, instant: DateTime }
fn offer<'a>(slot: &mut Option<Bound<'a>>, value: &'a DateTimeWithTimezoneDatatype, wanted: Ordering);
```

`offer` parses `value` with `datatype::parse_date_time`. It replaces the bound when the slot is
empty, or when `instant.instant_cmp(&slot.instant)` is `wanted`. The start uses
`Ordering::Less` and the end uses `Ordering::Greater`. An equal instant never replaces the bound,
so the bound is the first value in the order of the calls (FAC-007 item 2). The comparison is the
instant with all fraction digits (FAC-007 item 1). The parsed `DateTime` stays in the slot, so
each value is parsed once.

`parse_date_time` cannot fail for a value of the type (fact 4). `offer` calls
`.expect("a DateTimeWithTimezoneDatatype value is a valid RFC 3339 datetime")`. Reason: the
private field and the checked constructor of the scalar type own this invariant. An `Err` here is
a defect of the crate, not a fault of an input. The doc comment of `assessment_period`
states that the method does not panic for a document of the model.

### Decision 5: The plan rule

The walk visits the tasks in document order: the items of an array in their order, and each task
before the tasks that it holds. It uses a stack on the heap:

```rust
let mut stack: Vec<&Task> = plan.tasks.iter().rev().collect();
while let Some(task) = stack.pop() {
    // offer the datetimes of task.timing
    stack.extend(task.tasks.iter().rev());
}
```

1. `Some(TaskTiming::OnDate(timing))`: offer `timing.on_date.date` to the start and to the end.
2. `Some(TaskTiming::WithinDateRange(timing))`: offer `timing.within_date_range.start` to the start
   and `timing.within_date_range.end` to the end.
3. `Some(TaskTiming::AtFrequency(_))` and `None`: no datetime.

A plan with no task, or with no on-date and no within-date-range, gives an empty start and an
empty end (FAC-005.02). Reason for the stack: a caller can build a model with nesting deeper than
the depth limit of the reader. A walk with no recursion has no stack overflow at any depth.

### Decision 6: The results rule

The walk visits `results.results` in order. It offers each `start` to the start. It offers each
`Some(end)` to the end, and it sets a flag for each `None`. When the flag is set, the end is
empty (FAC-006 item 2). Only a caller-built model can have a results value with no result. That
value gives an empty start and an empty end, because no result gives a start or an end.

### Decision 7: The datetime and canonical helpers

1. `src/v1/datatype/datetime.rs`: `unix_seconds` and `instant_cmp` move to a second `impl DateTime`
   block with no attribute. Reason: the facade calls both outside a test build. The first block
   keeps the attribute for the field accessors, which only tests call. Its reason text then
   matches each method that it covers.
2. `src/v1/json/canonical.rs`: `normalize_datetime` becomes `pub(crate)`. Reason: the
   `assessment-period` adapter normalizes each bound as fact 8 states. A second copy of the rule
   could differ from the rule of the canonical form.

### Decision 8: The corpus adapters

The canonical helper of `round_trip.rs` moves to `input.rs` as
`pub(crate) fn canonical(bytes: &[u8]) -> Result<String, String>`, and `round_trip.rs` calls it.
Reason: the `facade` adapter needs the same helper, and `input.rs` holds the shared readers.

`src/v1/corpus/facade.rs`:

```rust
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &["bytes", "path"],
    expected: &["expected", "expected-category"],
    run,
};
```

1. The facade comes from the input form: no form gives `parse(input::text(..))` wrapped with
   `DocumentFacade::from`. `bytes` gives `DocumentFacade::parse(input::bytes(..))`. `path` gives
   `DocumentFacade::parse_file` of `input::path(case, archive, &input::inputs_dir())`. Another form
   is an adapter error.
2. With `expected-category`: a facade is a failure. The error path must be the input path for the
   form `path`. Then `input::check_category` with `input::expected_category`.
3. With `expected`: a construction error is a failure. The adapter reads the expected file
   `corpus/1.2.3/<expected>` with `json::read`, and `B` is the member `document-type` of that
   tree, found with `super::object_member`. The five checks of fact 8 then run in order, and the
   first difference is the failure:
   1. `input::canonical(&serialize_bytes(facade.wrapper()))` equals `input::canonical` of the
      expected file.
   2. `input::canonical` of the body bytes equals `canonical_form(B)`. The body bytes come from a
      local `match` on `DocumentBody` that calls `codec::encode_bytes` on the body reference.
   3. `input::canonical(&codec::encode_bytes(facade.metadata()))` equals the canonical form of the
      member `metadata` of `B`.
   4. `facade.oscal_version()` equals the string `oscal-version` of that metadata.
   5. `facade.uuid()` equals the string `uuid` of `B`.

   A missing member or a member that is not a string is an adapter error that names the case.

`src/v1/corpus/assessment_period.rs`:

```rust
pub(crate) const ADAPTER: Adapter = Adapter {
    input_forms: &[],
    expected: &["expected-category", "expected-period"],
    run,
};
```

1. The adapter parses `input::text(..)` with `parse`, and wraps the document with
   `DocumentFacade::from`. A parse error is a failure.
2. With `expected-category`: a period is a failure. Then `input::check_category`.
3. With `expected-period`: an error is a failure. The value must be an object with the members
   `start` and `end`, each `null` or a string. Another shape is an adapter error. For each bound,
   `None` matches only `null`. A value matches only a string, and the string must equal
   `normalize_datetime(value).unwrap_or_else(|| value.to_string())`.

`src/v1/corpus.rs` declares both modules and sets `ADAPTERS` to the order of `OPERATIONS`:
`round-trip`, `parse`, `parse-typed`, `parse-file`, `assessment-period`, `facade`. The doc
comment of `ADAPTERS` names the six operations. The adapters return `Err` for each failure and do
not panic, as the doc comment of `Adapter` requires.

### Decision 9: The tests

The tests cite scenarios only in `/// spec:` lines, and no test name holds a citation token.
"Corpus `<file>`" means the bytes of `corpus/1.2.3/documents/<file>` of the pinned archive, read
with `crate::v1::pattern::tests::pinned_archive`. A synthetic plan is the plan of corpus
`valid/assessment-plan-on-date.json` with the supplied `tasks` array. A synthetic results value
is the results of corpus `valid/assessment-results-open-result.json` with the supplied `results`
array. The test helpers build both as JSON text and parse them with `parse`. A test of a bound
compares the text of the bound with `Option<&str>`.

`src/v1/facade/tests.rs`:

1. `facade_reads_each_document_type` (FAC-001.01, FAC-001.03, FAC-001.04): for each of the eight
   root keys, corpus `valid/<key>.json` gives a document `d`. The facade `DocumentFacade::from(d.clone())`
   gives these values:
   1. `wrapper()` equal to `&d`.
   2. `body()` equal to the `DocumentBody` variant of the key with the body of `d`.
   3. `metadata()` equal to the metadata of that body.
   4. `oscal_version()` equal to its `oscal-version`, and `uuid()` equal to the body `uuid`.
2. `facade_wraps_each_wrapper` (FAC-001.01): for each of the eight typed parsers on corpus
   `valid/<key>.json`, `DocumentFacade::from(wrapper)` equals `DocumentFacade::from` of the
   `parse` result.
3. `facade_builds_from_text_and_bytes` (FAC-003.01): corpus `valid/profile.json` as `&str` and as
   `&[u8]` gives a facade equal to `DocumentFacade::from` of the `parse` result.
4. `facade_builds_from_a_file` (FAC-003.02): in a temporary directory, a written corpus
   `valid/component-definition.json` gives a facade equal to `DocumentFacade::from` of the
   `parse_file` result. A missing path gives `Category::NotFound` and `path()` equal to the path.
5. `facade_construction_reports_parse_errors` (FAC-003): corpus `invalid/not-json.json` gives
   `Category::Parse` from `DocumentFacade::parse`, with the message of `parse` for the same input.
6. `other_document_types_report_an_access_error` (FAC-004.04): corpus `valid/catalog.json` gives
   `Category::Access`, `is(Category::Parse)` false, and the message of decision 4 with `catalog`.
   Each of the other five types that are not assessment types gives `Category::Access`.
7. `plan_period_aggregates_task_timing` (FAC-005.01): corpus
   `valid/assessment-plan-timing-kinds.json` gives the start `2026-01-15T08:00:00Z` and the end
   `2026-03-31T23:59:59Z`.
8. `at_frequency_timing_gives_empty_bounds` (FAC-005.02): a synthetic plan with one at-frequency
   task that holds one at-frequency task gives `None` and `None`. A synthetic plan with one task
   and no timing gives `None` and `None`. A synthetic plan with no `tasks` member gives `None` and
   `None`.
9. `on_date_is_the_start_and_the_end` (FAC-005.03): corpus `valid/assessment-plan-on-date.json`
   gives the start and the end `2026-05-04T10:30:00-04:00`, and `std::ptr::eq` of the two
   references is true.
10. `results_period_aggregates_result_dates` (FAC-006.01): a synthetic results value with the
    results `2026-03-02T09:00:00Z` to `2026-03-02T10:00:00Z` and `2026-03-01T09:00:00Z` to
    `2026-03-01T10:00:00Z` gives the start `2026-03-01T09:00:00Z` and the end
    `2026-03-02T10:00:00Z`.
11. `result_with_no_end_gives_an_empty_end` (FAC-006.02, FAC-006.03): the two documents of the
    scenarios each give the start `2026-03-01T09:00:00Z` and `None` as the end.
12. `results_with_no_result_give_empty_bounds` (FAC-006): corpus `valid/assessment-results.json`
    with `results` cleared in code gives `None` and `None`.
13. `bounds_order_by_instant_across_offsets` (FAC-007.01): a synthetic plan with the on-date tasks
    `2026-03-01T23:00:00-05:00` and `2026-03-02T01:00:00Z` gives the start `2026-03-02T01:00:00Z`
    and the end `2026-03-01T23:00:00-05:00`.
14. `equal_instant_gives_the_first_value` (FAC-007.02): a synthetic plan with one on-date task
    `2026-03-01T12:00:00Z` that holds an on-date task `2026-03-01T07:00:00-05:00` gives
    `2026-03-01T12:00:00Z` as the start and the end. Two sibling on-date tasks
    `2026-03-01T07:00:00-05:00` and `2026-03-01T12:00:00Z` give `2026-03-01T07:00:00-05:00` as the
    start and the end.
15. `seventh_fraction_digit_orders_the_bounds` (FAC-007.03): a synthetic results value with the
    results of the scenario gives the start `2026-03-01T05:00:00.1234567-05:00` and the end
    `2026-03-01T06:00:00.0000001-05:00`.

Test 8 omits the member `tasks`, because the schema gives `tasks` the `minItems` 1.
`src/v1/corpus/tests.rs`:
`adapters_follow_the_operation_order` asserts the six names of decision 8.

### Decision 10: Documentation

1. `src/v1.rs`: the module doc names `DocumentFacade`, `DocumentBody` and `AssessmentPeriod`.
2. `README.md`: the early-development note names the document facade. A new bullet in "What
   works today" describes the facade, its constructors and the assessment period. The corpus
   paragraph names the six operations that adapters run, and the expected failure count equals the
   count in `badge`.
3. `DEVELOPING.md`: the layout block lists `src/v1/facade.rs`, `src/v1/facade/tests.rs`,
   `src/v1/corpus/facade.rs` and `src/v1/corpus/assessment_period.rs`.
4. `AGENTS.md`, outside the markers: the table "Where code lives" gets rows for the same four
   files, and the row of `src/v1.rs` names the facade items.
5. `docs/limits.md`: decision 2.

### Decision 11: The record and the expected failures

The change removes the 18 `facade` and `assessment-period` lines of
`conformance/expected-failures.txt`. A case that runs and fails for a cause outside this
repository keeps a line with the reason of the failure. After `cargo xtask requirements` and
`mise run check-binding --write --results target/corpus-results.json`, the record has 58
`implemented`, 99 `not-implemented` and 22 `not-offered` statuses, and the badge is
`0.14.0+oscal.1.2.3 | 36% implemented | 100% pass (521 expected failures)`.

## Risks / Trade-offs

1. [A corpus case fails for a cause outside this repository] → The case keeps a line with the
   reason of the failure (rule 7 of the binding notes). The badge count of decision 11 grows by
   one for each such case.
2. [The facade owns the document, so a caller that keeps its own wrapper must clone it] → `From`
   moves the wrapper with no copy. `wrapper()` gives the document back by reference.
3. [`offer` panics if a future change adds a constructor of `DateTimeWithTimezoneDatatype` that
   skips the check] → The generator writes the scalar types. The private field keeps `new` as the
   only constructor. Test 9 and the corpus cases exercise the parse path.
