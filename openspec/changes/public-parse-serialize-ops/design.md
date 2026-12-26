# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `v1::json::read(&[u8]) -> Result<Value, Error>` checks UTF-8 first, rejects a duplicate key
   (PRS-020) and a lone surrogate escape (PRS-023), and stops at a depth of 128 with the limit
   property `max-depth`. Its UTF-8 error message starts with `input is not valid UTF-8` and has
   no source error.
2. `v1::schema::check(&Value) -> Result<&'static DocumentType, Error>` gives one structured entry
   for each fault, with the departure of the contract rule when the vendored schema accepts the
   value. An input with no root key gives the message `the input names no OSCAL document type`
   and no entry. The check has no rule for `oscal-version`: `oscal-version` refers to
   `StringDatatype`, so the check accepts `2.0.0`. `check_value` in `src/v1/schema/check.rs`
   computes one verdict for each scalar and takes the departure from
   `Departures::first(&verdict.requirements)`. `data/openspec/requirements.json` gives PRS-026
   the departure `D-014`.
3. `v1::codec` has `decode::<T>(&Value)`, `encode_text` and `encode_bytes`. `encode_bytes` returns
   the bytes of `encode_text`. The generated `OscalDocument` and the eight wrapper types
   (`CatalogDocument` and so on) implement `Decode` and `Encode`.
4. `Error` has the crate constructors `new`, `with_path`, `with_limit`, `with_version`,
   `with_entries` and `with_incomplete_entries`. `Version::new(declared)` sets `active` to
   `OSCAL_RELEASE` (`1.2.3`).
5. `src/v1.rs` declares `json`, `datatype`, `pattern`, `schema`, `codec`, `query` and `uuid` with
   `expect(dead_code)` outside a test build. `error.rs` has three `impl` blocks with
   `expect(dead_code)`. Rule 3 of the binding notes of `AGENTS.md` requires that a change removes
   each attribute that its first public use makes unfulfilled.
6. The corpus runner has `ADAPTERS = &[]`. `Case::value` has `expect(dead_code)`. An adapter is
   `fn(&Case<'_>, &Archive) -> Result<(), String>`, and the archive holds the corpus in memory.
   `select` reports `no adapter for <operation>`, or
   `the adapter of <operation> does not support <field>` for the first unsupported `expected`
   field in document order.
7. The pinned corpus has 632 cases. The four operations of this change have 333 cases: 33
   `round-trip`, 297 `parse` (240 with `expected-constraints`), 1 `parse-typed` and 2
   `parse-file`. `conformance/expected-failures.txt` holds 632 lines. 297 of them are
   `not run: no adapter for parse`, and 33 are `not run: no adapter for round-trip`. The 57
   `parse` cases with no `expected-constraints` use the fields `expected-category`,
   `expected-min-failures`, `expected-max-failures`, `expected-locations`,
   `expected-departures` and `expected-version-property`. One `parse` case and one `round-trip`
   case have `input-form` `bytes`, and one `round-trip` case has `path`.
8. The `parse` operation of the corpus README also requires that the non-raising validity check
   returns false for the same input. ERR-002 and the public validity check belong to
   [#17](https://github.com/cairn-proofs/oscal-bindings-rust/issues/17).
9. `cargo xtask requirements` marks a requirement `implemented` when a test cites it in its name
   or in a `/// spec:` line. The record has 21 `implemented`, 136 `not-implemented` and 22
   `not-offered` statuses, and the badge is
   `0.14.0+oscal.1.2.3 | 13% implemented | 100% pass (632 expected failures)`.
10. The designs of the changes of #4, #8, #9, #11 and #12 left these citations to the public
    parse and serialize operations: PRS-010, PRS-020 and PRS-023 (#4), PRS-007 (#8), PRS-008,
    PRS-016 to PRS-019, PRS-028 and PRS-033 (#9), PRS-004, PRS-006, PRS-012 to PRS-014, PRS-021,
    PRS-022, PRS-030 and PRS-032 (#11), and PRS-009, SER-001 and SER-005 (#12). Each is
    `not-implemented` now. CNS-024 waits for the constraint evaluator.
11. CRL-004 exempts items below `oscal_bindings::v1::model` from the surface check, and the model
    module holds only generated items. CRL-001.03 names `oscal_bindings::v1::parse` as the path of
    a parse function.
12. CI runs on `ubuntu-latest` and `macos-latest` as a user that is not root. The MSRV is 1.85.

## Goals / Non-Goals

**Goals:**

1. The 13 public items of proposal item 3, each with an `operations` entry.
2. The 93 corpus cases of proposal item 6 pass, and the file of expected failures holds only cases
   that this change cannot run.
3. Each requirement of fact 10 and of the contract list of #13 has a test that cites a scenario
   that the public operations meet.

**Non-Goals:**

1. The public validity check, and the constraint manifest in parse (#17).
2. The report forms of the parse operations (#18), and a typed parser from a file path. PRS-003
   requires a typed parser for each type, and PRS-002 requires one file-path operation.
3. A limit on the input size or on the depth of a model that a caller builds (decision 7).
4. A change of `.agents/summary/`. Its scope note states that it describes the repository at the
   time it was written, and the changes of #8 to #12 left it as it was.

## Decisions

### Decision 1: The public items

Two new private modules hold the operations. `src/v1.rs` re-exports them, so each public path is
`oscal_bindings::v1::<name>`, as CRL-001.03 shows. Reason: CRL-004 forbids hand-written items in
`v1::model`, and a method on a model type would need no record entry, which hides an operation
from SRF-003.

`src/v1/parse.rs` (with `#[cfg(test)] mod tests;` and `src/v1/parse/tests.rs`):

```rust
pub fn parse(input: impl AsRef<[u8]>) -> Result<OscalDocument, Error>;
pub fn parse_file(path: impl AsRef<Path>) -> Result<OscalDocument, Error>;
pub fn parse_assessment_plan(input: impl AsRef<[u8]>) -> Result<AssessmentPlanDocument, Error>;
pub fn parse_assessment_results(input: impl AsRef<[u8]>) -> Result<AssessmentResultsDocument, Error>;
pub fn parse_catalog(input: impl AsRef<[u8]>) -> Result<CatalogDocument, Error>;
pub fn parse_component_definition(input: impl AsRef<[u8]>) -> Result<ComponentDefinitionDocument, Error>;
pub fn parse_mapping_collection(input: impl AsRef<[u8]>) -> Result<MappingCollectionDocument, Error>;
pub fn parse_plan_of_action_and_milestones(input: impl AsRef<[u8]>) -> Result<PlanOfActionAndMilestonesDocument, Error>;
pub fn parse_profile(input: impl AsRef<[u8]>) -> Result<ProfileDocument, Error>;
pub fn parse_system_security_plan(input: impl AsRef<[u8]>) -> Result<SystemSecurityPlanDocument, Error>;
pub(crate) fn valid(input: &[u8]) -> bool;
```

`src/v1/serialize.rs` (with `#[cfg(test)] mod tests;` and `src/v1/serialize/tests.rs`):

```rust
pub trait Document: sealed::Sealed {}
pub fn serialize<D: Document>(document: &D) -> String;
pub fn serialize_bytes<D: Document>(document: &D) -> Vec<u8>;
mod sealed {
    pub trait Sealed {
        fn text(&self) -> String;   // codec::encode_text(self)
        fn bytes(&self) -> Vec<u8>; // codec::encode_bytes(self)
    }
}
```

`Sealed` and `Document` have an implementation for `OscalDocument` and for each of the eight
wrapper types. `serialize` calls `text` and `serialize_bytes` calls `bytes`.

1. `impl AsRef<[u8]>` is the generic function of item 1 of the issue scope. `&str`, `String`,
   `&[u8]` and `Vec<u8>` all implement it, and the function calls `as_ref` once, so bytes reach
   the reader with no decode step (PRS-001).
2. The typed parsers have one name for each type, `parse_` and the root key with `_` in place of
   `-`. Reason: PRS-003 asks for one typed operation for each type, and a named function needs no
   type parameter at the call. A generic `parse_as::<T>` would need a second public trait for
   parse.
3. `Document` is sealed. Reason: the bound must hold only for the nine types that the codec can
   encode, and the private `Sealed` keeps the crate-private `Writer` out of the public API. A
   `Sealed` method returns `String` or `Vec<u8>`, so the lints `private_bounds` and
   `private_interfaces` do not fire.
4. The `operations` entries, in this order after the existing six:

   | Name | Requirements |
   |---|---|
   | `oscal_bindings::v1::parse` | PRS-001 |
   | `oscal_bindings::v1::parse_file` | PRS-002, ERR-012 |
   | `oscal_bindings::v1::parse_assessment_plan` and the seven other typed parsers, one entry each | PRS-003 |
   | `oscal_bindings::v1::Document` | SER-004 |
   | `oscal_bindings::v1::serialize` | SER-001, SER-004 |
   | `oscal_bindings::v1::serialize_bytes` | SER-001, SER-004 |

   Each entry holds the requirements that define the operation (SRF-003). PRS-025 to PRS-027
   state rules of each parse operation and define none of them.

### Decision 2: The parse pipeline

One private function holds the steps of each parse operation:

```rust
fn read_document(input: &[u8]) -> Result<(OscalDocument, Option<Version>), Error>
```

1. `json::read(input)`. Its error returns as it is.
2. `version = schema::declared_version(&tree)` filtered to a text that is not `OSCAL_RELEASE`,
   mapped to `Version::new` (decision 4).
3. `schema::check(&tree)`. This step also gives the fault of PRS-026 (decision 3).
4. `codec::decode::<OscalDocument>(&tree)`.
5. Each error of steps 3 and 4 gets the version property of step 2 (decision 4).

The function returns the version with the document, because a typed parser needs it for the
mismatch error (decision 5). `parse` returns the document of `read_document`. `valid` returns
`read_document(input).is_ok()`.

The tree and the model are both in memory until the function returns. The crate logs nothing:
each failure returns to the caller as an `Error`, and no operation panics for an input.
`schema::vendored()` panics only for a defect of the vendored data, as before.

### Decision 3: The declared version and the fault of PRS-026

A new crate-private module `src/v1/schema/version.rs`, declared in `src/v1/schema.rs`, holds the
definitions of PRS-025, with inline unit tests:

1. `pub(crate) fn declared_version(tree: &Value) -> Option<&str>`. The root is an object, the
   root keys name exactly one document type of `vendored().documents` (the rule of PRS-013), the
   member of that key is an object with an object `metadata`, and its `oscal-version` is a
   string. Each other tree gives `None`. A `revisions` entry is never read (PRS-025.03).
2. `pub(crate) fn major(value: &str) -> Option<&str>`: the leading ASCII digits with the leading
   zeros removed, `"0"` for digits that are all zeros, and `None` when the value does not start
   with an ASCII digit. The function compares text, so a value with more digits than `u64` holds
   has a major number and no overflow.
3. `pub(crate) fn other_major(value: &str) -> bool`: `major(value)` is `Some` and differs from
   `major(OSCAL_RELEASE)`.

The schema check owns the fault. `check_value` adds the rule after it computes the verdict:
when the verdict accepts the value, the location has exactly the three steps
`Name(<body>)`, `Name("metadata")`, `Name("oscal-version")`, the value is a string and
`other_major` is true, the verdict rejects it with the requirement `PRS-026` and the reason
`the major version of the declared version <value> is not <major>, the major version of OSCAL
<release>`. The vendored schema accepts the value, so `Departures::first(&["PRS-026"])` gives
`D-014`. `Location` gets `pub(crate) fn steps(&self) -> &[Step<'a>]` for this test.

1. Reason for the schema check: the corpus README states that an input conforms to the schema only
   when its declared version has no major number or the major number of the active release. The
   walk then keeps the entries in document order, and the message counts the fault with the other
   faults.
2. `walk_object` descends only into the members that the schema defines, and the root branch
   defines only `$schema` and the root key of its document type. So a three-step location that
   ends with `metadata` and `oscal-version` is the declared version. Element validation of #19
   uses locations that start with `$[0]`, so the rule never applies to it.
3. A value that the schema already rejects, such as `2.0 ` with a trailing space, gives one fault
   and no version fault. Reason: PRS-021 item 1 states that a value is one fault, also when it
   fails several keywords. That fault carries no departure, because the vendored schema rejects
   the value.

### Decision 4: The version property

Step 5 of decision 2 calls `error.with_version(version.clone())` when step 2 gave a version and
`error.limit()` is `None`. Each error of `json::read` returns before step 2. Reason, from the
conditions of PRS-027:

1. Condition 1 excludes each input with a fault of PRS-020 or PRS-023, and the reader gives only
   such inputs and inputs that are not JSON.
2. Condition 2 compares the text of the declared version with `1.2.3`, so `1.2.2` gets the
   property and `1.2.3` does not.
3. Condition 3 excludes a limit. Only the reader has a limit, and the guard keeps the rule true if
   a later step gets one.

The document-type mismatch is a parse error (ERR-009), so it also carries the property
(decision 5).

### Decision 5: The typed parsers

Each typed parser calls `read_document`, returns the wrapper of its variant, and maps each other
variant to:

```text
Error::new(Category::DocumentTypeMismatch, "the document is not a <requested key>: it is a <actual key>")
```

with the version of `read_document` when it is `Some`. The keys are the root keys, for example
`the document is not a catalog: it is a profile`. A private `fn root_key(&OscalDocument) ->
&'static str` gives the key of each variant. Reason for the parse before the type test: PRS-003
compares the type of the parsed document, so an invalid document of another type gives its parse
error, and the error of an input is the same in the generic and the typed parser.

### Decision 6: The file-path parser

`parse_file` calls `std::fs::read(path)` and maps its error:

| Failure | Category | Message | Path |
|---|---|---|---|
| `io::ErrorKind::NotFound` | `NotFound` | `the file does not exist: <path>` | yes |
| Each other I/O error: a directory, no permission, a loop of symbolic links, `ENOTDIR`, a read error | `Read` | `the file cannot be read: <path>: <io error>` | yes |

`<path>` is `path.display()`. Then it calls `read_document` on the bytes and adds the path to
each parse error with `with_path`, so a caller of many files can tell which file failed.

1. Reason for `NotFound` only for `ErrorKind::NotFound`: ERR-012 excludes only a path that the
   platform reports as missing, which is `ENOENT` on both CI platforms. An empty path gives
   `ENOENT` and so `NotFound`.
2. The function does not test the path first, so no race exists between a test and the read.
3. The read loads the whole file into memory. The binding documents no size limit, and PRS-010.04
   forbids a limit that a document of 50 MiB exceeds.

### Decision 7: Serialization has no limit and no error

`serialize` returns `String` and `serialize_bytes` returns `Vec<u8>`. The writer cannot fail
(fact 3), and SER-001 sets no duty to validate a document before serialization, so a model that a
caller builds against the schema gives output that need not conform.

The encoder recurses once for each model level. A model from a parse has at most 128 levels.
A model that a caller builds can be deeper, but such a model also recurses in its own drop, so
the stack depth that the encoder needs has the same order as the depth that the caller already
needs to drop the value. A depth limit in `serialize` would need an error type, and the contract
defines no serialization error. Source: non-goal 2 of the change of #12 left this choice to this
change. `docs/limits.md` states that the serialize operations apply no limit.

### Decision 8: The validity check of the parse adapter

The `parse` adapter calls the crate-private `valid` of decision 1 for the check of fact 8, and
the `round-trip` adapter calls it for the check that the corpus README requires of each
`round-trip` input (it must return true).
Reason: issue #13 enables the `parse` cases with no `expected-constraints`, and #17 owns the
public validity check. `valid` gives the result of a parse with no constraint step, which is the
check that #17 extends and makes public. No test cites ERR-002. `valid` has
`#[cfg_attr(not(test), expect(dead_code, reason = "the validity check of #17 makes it public"))]`.

### Decision 9: The corpus adapters

Rule 7 of the binding notes places each adapter in a module below `src/v1/corpus/`. `corpus.rs`
declares the modules and sets:

```rust
pub(crate) const ADAPTERS: &[(&str, Adapter)] = &[
    ("round-trip", round_trip::ADAPTER),
    ("parse", parse::ADAPTER),
    ("parse-typed", parse_typed::ADAPTER),
    ("parse-file", parse_file::ADAPTER),
];
```

The `expect(dead_code)` of `Case::value` goes. A shared module `src/v1/corpus/input.rs` holds:

1. `string(case, name) -> Result<&str, String>` and the other member readers of the case object.
   A missing or wrong member is an adapter error that names the member.
2. `bytes(case, archive) -> Result<&[u8], String>`: the bytes of `corpus/1.2.3/<input>`.
3. `text(case, archive) -> Result<&str, String>`: the bytes as UTF-8, or the error
   `the input is not UTF-8 text`.
4. `path(case, archive, dir: &Path) -> Result<PathBuf, String>`: the path below the inputs
   directory `dir`, which the caller owns. `run_corpus` passes
   `env::temp_dir()/oscal-bindings-corpus-inputs-<process id>`, and test 42 passes its own
   directory from the `temp_dir` helper, so the two never share a directory. When the archive has a file at
   the input path, the function writes it there. When the archive has a file below
   `<input>/`, the function creates the directory. Otherwise it creates nothing, so the path does
   not exist. `run_corpus` removes its directory after the run and ignores a removal
   error, because the directory is in the system temporary directory. Test 42 removes only its own.
5. `category(name) -> Option<Category>`: the ten names of the `categories` list of `cases.json`
   (`parse-error`, `document-type-mismatch`, `not-found`, `access-error`,
   `unknown-element-type`, `read-error`, `builder-error`, `reference-error`, `integrity-error`,
   `resolution-error`) to their variants. The corpus README requires that the test of a category
   is true for `expected-category` and its ancestors, and false for each other category.
   `check_category(error, expected) -> Result<(), String>` implements this. It requires
   `error.category() == expected`, then requires `error.is(c)` for each of the ten categories `c`
   exactly when `c` is `expected`, or when `c` is `Parse` and `expected` is
   `DocumentTypeMismatch` (the only parent in `cases.json`). The `parse`, `parse-typed` and
   `parse-file` adapters call it.
6. `typed(key, text) -> Result<Result<Vec<u8>, Error>, String>`: calls the typed parser of the
   root key and returns `serialize_bytes` of its result. An unknown key is an adapter error.

The adapters:

| Operation | `input_forms` | `expected` | Steps |
|---|---|---|---|
| `round-trip` | `bytes`, `path` | `expected` | Read the input bytes (for a `path` input, the file bytes of the archive) and require `valid(bytes)` to be true (the validity check of the corpus README, uncited so that ERR-002 stays `not-implemented`). Then parse with `parse` (no form: text, `bytes`: bytes, `path`: `parse_file`), and with the typed parser of `document-type` on the text. Each must succeed. The canonical form of `json::read` of `serialize` of the generic result, and of `serialize_bytes` of the typed result, must equal the bytes of the `expected` file. |
| `parse` | `bytes` | `expected-category`, `expected-min-failures`, `expected-max-failures`, `expected-locations`, `expected-departures`, `expected-version-property` | `parse` must fail, and `check_category` must pass. The entry count is within the two bounds. The entry locations equal `expected-locations` as multisets. The pairs of location and departure of the entries with a departure equal `expected-departures` as multisets, and an empty list when the field is absent. `null` requires no version property, and an object requires `declared` and `release` equal to `declared()` and `active()`. `valid` returns false. |
| `parse-typed` | none | `expected-category` | The typed parser of `document-type` on the text must fail, and `check_category` must pass. |
| `parse-file` | none | `expected-category` | `parse_file` of `path` must fail, `check_category` must pass, and `Error::path()` is the given path. |

Each failure is `Err` with a message that names the first difference, and no adapter panics. The
240 `parse` cases with `expected-constraints` then give the cause
`the adapter of parse does not support expected-constraints`.

### Decision 10: The dead-code attributes

The first public use makes these attributes unfulfilled, and the change removes them (rule 3):

1. In `src/v1.rs`, the `expect` and the `allow(dead_code)` of `json` and `datatype`, and the
   `expect` of `pattern`, `schema` and `codec`. The attributes of `query` and `uuid` stay, because
   no public operation uses them yet.
2. In `src/v1/error.rs`, each of the three `expect(dead_code)` that the build reports as
   unfulfilled.

After that, `cargo build --workspace --locked` can report an item that only tests or a later
issue use, for example `json::canonical::canonical_form`. Such an item that only tests use gets
`#[cfg_attr(not(test), expect(dead_code, reason = "<the user>"))]`. An item that only tests and
the fuzz entry points of `src/fuzzing.rs` use, such as `Value::visit`, gets
`#[cfg_attr(not(any(test, fuzzing)), expect(dead_code, reason = "<the user>"))]`, because the
attribute is unfulfilled under `--cfg fuzzing` otherwise. The reason names the test code or the
issue that uses the item. Task 6.1 decides the form for each item: the build with `--cfg fuzzing`
must print no warning. No item is deleted for this reason.

### Decision 11: The tests

The tests cite scenarios only in `/// spec:` lines, and no test name holds a citation token
(two to five lowercase letters of an index prefix and three digits). "Corpus `<file>`" means the
bytes of `corpus/1.2.3/documents/<file>` of the pinned archive, read with
`crate::v1::pattern::tests::pinned_archive`. "Round trip" means that the canonical form of
`json::read` of `serialize` of the parsed document equals the canonical form of `json::read` of
the input. The minimal catalog is the catalog of the schema tests: the uuid
`74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9` and the metadata `{"title": "T", "last-modified":
"2026-01-01T00:00:00Z", "version": "1", "oscal-version": "1.2.3"}`. A helper builds it with a
metadata member replaced or added, and with extra members of the catalog.

`src/v1/parse/tests.rs`:

1. `parses_text_and_bytes` (PRS-001.01, PRS-001.02): corpus `valid/catalog.json` as `&str`,
   `String`, `&[u8]` and `Vec<u8>` gives four equal `OscalDocument::Catalog` values.
2. `rejects_invalid_encoding_and_invalid_json` (PRS-001.03, PRS-001.04, PRS-027.04): the minimal
   catalog with the byte `0xFF` in the title gives `Category::Parse`, a message that starts with
   `input is not valid UTF-8`, no `source()` and no version. Corpus `invalid/not-json.json` gives
   `Category::Parse` and no version.
3. `parses_a_file_and_reports_a_missing_file` (PRS-002.01, PRS-002.02, PRS-002.03): in a
   temporary directory, a written corpus `valid/catalog.json` gives the value of `parse`. A
   missing path gives `Category::NotFound`, `path()` equal to the path, a message that holds the
   path, and `is(Category::Parse)` false.
4. `unreadable_paths_are_read_errors` (ERR-012.01, ERR-012.02, ERR-012.03), `#[cfg(unix)]`: a
   directory, a file with mode `0o000`, and two symbolic links to each other each give
   `Category::Read`, `path()` equal to the path, and `is` false for `Parse` and for `NotFound`.
   The test restores the mode before it removes the directory. It needs a user that is not root
   (fact 12).
5. `typed_parsers_return_their_wrapper` (PRS-003.01): corpus `valid/<key>.json` for each of the
   eight root keys gives the wrapper of its typed parser, equal to the variant of `parse`.
6. `typed_parsers_reject_another_type` (PRS-003.02): `parse_catalog` of corpus
   `valid/profile.json` gives `Category::DocumentTypeMismatch`, `is(Category::Parse)` true, the
   message `the document is not a catalog: it is a profile`, and the version property with the
   declared version `1.2.2`. Each of the other seven typed parsers on corpus `valid/catalog.json`
   gives the mismatch message for its key.
7. `another_major_version_is_one_fault` (PRS-026.01, PRS-026.02): the minimal catalog with the
   `oscal-version` `2.0.0` gives exactly one entry, at `$['catalog']['metadata']['oscal-version']`,
   with the departure `D-014`. The values `0.9.0`, `10.0.0`, `2.0.0-rc1` and `2` each give one
   entry at the same location.
8. `same_or_no_major_number_parses` (PRS-026.03, PRS-026.04, PRS-026.06): the values `1.0.0`,
   `1.1.3`, `1.3.0`, `1.0.0-rc2`, `1.0.0-milestone1`, `1.2` and `abc` parse. The minimal catalog
   with `1.2.3` and the revision `{"version": "1", "oscal-version": "2.0.0"}` parses.
9. `parse_errors_carry_the_version_property` (PRS-027.01, PRS-027.02, PRS-027.03, PRS-027.05):
   `2.0.0` gives the declared version `2.0.0` and the active release `1.2.3`. `1.2.2` with a
   member that the schema does not define gives the declared version `1.2.2`. `1.2.3` with that
   member gives no property. A metadata with no `oscal-version` gives no property.
10. `depth_limit_stops_the_parse` (PRS-010.02, PRS-027.06): the minimal catalog with the
    `oscal-version` `2.0.0` and an undefined member that holds 129 nested arrays gives
    `Category::Parse`, `limit()` equal to `Some("max-depth")` and no version.
11. `undefined_members_are_faults` (PRS-004.01, PRS-004.02): corpus
    `invalid/unknown-field-top.json` and `invalid/unknown-field-nested.json` each give a parse
    error with one entry or more.
12. `each_fault_gives_one_entry` (PRS-006.01, PRS-022.01): corpus `invalid/two-failures.json`
    gives two entries, each at `$['catalog']['metadata']`.
13. `many_faults_give_each_entry` (PRS-012.01): the minimal catalog whose metadata holds 101
    links with the `href` `a b` gives 101 entries, `entries_incomplete()` false and no limit.
14. `root_key_selects_the_document_type` (PRS-013.01, PRS-013.02): corpus
    `invalid/name-keyed-field.json` gives one entry at
    `$['catalog']['back-matter']['resources'][0]['rlinks'][0]`. `{"not-an-oscal-document": {}}`
    gives the message `the input names no OSCAL document type` and no entry.
15. `distinguishing_property_selects_the_branch` (PRS-014.01, PRS-014.02): corpus
    `invalid/closed-enum-out-of-set.json` gives one entry at
    `$['catalog']['params'][0]['select']['how-many']`. Corpus
    `valid/group-without-distinguishing-property.json` parses.
16. `faults_have_the_location_of_the_failing_node` (PRS-021.01 to PRS-021.04): in the minimal
    catalog, `last-modified` `2026-01-01T00:00:00z` and `2024-01-02T03:04:05` each give one entry
    at `$['catalog']['metadata']['last-modified']`. An undefined member of the catalog gives
    `$['catalog']`. A metadata with no `title` gives `$['catalog']['metadata']`.
17. `schema_faults_carry_their_departures` (PRS-030.01, PRS-030.02, PRS-030.04, PRS-030.05,
    PRS-030.08): corpus `invalid/datetime-two-digit-year.json` gives `D-012`,
    `invalid/uri-reference-space.json` gives `D-008`, `invalid/datetime-leap-day-1997.json` and
    `invalid/string-interior-carriage-return.json` give no departure.
    `invalid/departures-three-faults.json` gives three entries: `$['catalog']` with no departure,
    `$['catalog']['metadata']['last-modified']` with `D-012`, and
    `$['catalog']['metadata']['links'][0]['href']` with `D-008`. PRS-030.03, PRS-030.06 and
    PRS-030.07 need an index other than the pinned one, so the schema tests keep them.
18. `required_flags_are_faults` (PRS-032.01 to PRS-032.06): corpus `invalid/party-without-uuid.json`,
    `party-without-type.json`, `parameter-without-id.json`, `import-without-href.json`,
    `set-parameter-without-param-id.json` and `assessment-subject-without-type.json` each give
    exactly one entry with the departure `D-030`. The locations are
    `$['catalog']['metadata']['parties'][0]` (two times),
    `$['catalog']['groups'][0]['groups'][0]['controls'][0]['params'][0]`,
    `$['profile']['imports'][0]`, `$['profile']['modify']['set-parameters'][0]` and
    `$['assessment-plan']['assessment-subjects'][0]`.
19. `xsd_white_space_and_line_ends` (PRS-007.04, PRS-007.05, PRS-007.06): corpus
    `valid/xsd-white-space.json` parses and round-trips. Corpus
    `invalid/string-interior-carriage-return.json` gives one entry at
    `$['catalog']['metadata']['version']`.
20. `datetime_keeps_seven_fraction_digits` (PRS-008.02): `parse_catalog` of corpus
    `valid/seven-fraction-digits.json` gives a `last_modified` whose text is
    `2024-01-02T03:04:05.1234567Z`.
21. `open_enum_keeps_an_unlisted_value` (PRS-009.02): corpus `valid/open-enum-off-list.json`
    round-trips, and the output holds `"BLAKE3"`.
22. `patterns_decide_a_value` (PRS-016.01, PRS-016.02): the minimal catalog with the party
    `{"uuid": "11111111-1111-4111-8111-111111111111", "type": "person", "email-addresses":
    ["a@b"]}` parses. The `last-modified` `2026-01-01T00:00:00z` gives a parse error.
23. `uri_values_follow_rfc_3986` (PRS-017.01 to PRS-017.07, PRS-017.10 to PRS-017.13): corpus
    `invalid/uri-reference-space.json`, `uri-reference-invalid-escape.json`,
    `uri-reference-open-bracket.json`, `uri-reference-trailing-space.json`,
    `uri-reference-control-character.json`, `uri-space.json`, `uri-reference-non-ascii.json`,
    `uri-reference-backslash.json`, `uri-reference-trailing-line-feed.json` and
    `uri-no-path-after-scheme.json` each give a parse error with one entry. Corpus
    `valid/uri-forms.json` round-trips.
24. `email_addresses_hold_no_control_character` (PRS-018.01 to PRS-018.03): corpus
    `invalid/email-control-character.json` and `invalid/email-delete-character.json` give a parse
    error. Corpus `valid/email-forms.json` round-trips.
25. `datetime_with_a_two_digit_year` (PRS-019.01): corpus `invalid/datetime-two-digit-year.json`
    gives a parse error.
26. `dates_and_offsets` (PRS-028.01 to PRS-028.13): corpus `valid/leap-day-date-time.json`,
    `leap-day-date.json`, `leap-day-date-1904.json`, `offset-minus-0230.json`,
    `offset-plus-1345-date.json`, `offset-minus-1400.json` and `leap-day-offset.json` round-trip.
    Corpus `invalid/datetime-leap-day-1997.json`, `date-two-digit-year.json`,
    `date-leap-day-1997.json`, `date-leap-day-1900.json`, `datetime-leap-day-2100.json` and
    `offset-plus-1430.json` give a parse error.
27. `base64_values_follow_rfc_4648` (PRS-033.01 to PRS-033.03): corpus
    `invalid/base64-without-padding.json` and `invalid/base64-pad-bits.json` give one entry at
    `$['catalog']['back-matter']['resources'][0]['base64']['value']`. Corpus
    `valid/base64-padded.json` round-trips.
28. `duplicate_keys_are_parse_errors` (PRS-020.01, PRS-020.02): corpus
    `invalid/duplicate-key.json` and `invalid/duplicate-key-escaped.json` give `Category::Parse`
    and no entry.
29. `surrogate_escapes` (PRS-023.01, PRS-023.02, PRS-023.03): corpus
    `invalid/lone-high-surrogate.json` and `invalid/lone-low-surrogate.json` give a parse error.
    `parse_catalog` of corpus `valid/surrogate-pair.json` gives the title `"\u{1F600}"`.
30. `valid_matches_parse` (no citation): `valid` is true for corpus `valid/catalog.json`, and
    false for `invalid/not-json.json` and for the catalog of test 7.

44. `parses_50_mib_without_size_limit` (PRS-010.04), in `src/v1/parse/tests.rs`: the minimal
    catalog whose metadata `remarks` is a string of 52428800 ASCII letters `a` (50 MiB) parses
    with `Ok`, and the parsed `remarks` has that length. The input is built in the test, so no
    file is added. The test is not ignored.

`src/v1/serialize/tests.rs`:

31. `round_trip_keeps_the_canonical_form` (SER-004.01): each of the 39 `.json` files below corpus
    `valid/` round-trips.
32. `key_order_and_white_space_do_not_matter` (SER-004.02, SER-004.03): the minimal catalog with
    its metadata members in reverse order, and with a space and a line feed between each two
    tokens, gives the same `serialize` text as the compact minimal catalog.
33. `output_uses_oscal_keys_and_omits_absent_fields` (SER-001.01, SER-001.03, SER-001.04): the
    minimal catalog with the back-matter resource
    `{"uuid": "22222222-2222-4222-8222-222222222222", "rlinks": [{"href": "#a", "media-type":
    "text/plain"}]}` gives output that holds `"media-type":"text/plain"` and no `media_type`. The
    minimal catalog gives exactly
    `{"catalog":{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","metadata":{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}}}`.
    No output of test 31 has a `null` value in its tree.
34. `serialization_paths_agree` (SER-001.02): for each document of test 31, `serialize_bytes`
    equals the bytes of `serialize`, and `serialize` of the wrapper of its typed parser equals
    `serialize` of the `OscalDocument`.
35. `datetimes_keep_their_offset_and_digits` (SER-005.01, SER-005.02, SER-005.03): the minimal
    catalog with `last-modified` `2024-01-02T03:04:05-05:00` and `2024-01-02T03:04:05.1234567Z`
    gives output that holds the same text. With `2024-01-02T03:04:05.120+00:00` it round-trips.

`src/v1/schema/version.rs` (inline `mod tests`):

36. `major_numbers` (PRS-025.01): `1.0.0-rc2`, `1.2`, `2`, `2.0.0-rc1`, `10.0.0` and `0.9.0` give
    `1`, `1`, `2`, `2`, `10` and `0`. `01.0` gives `1`, and a value of 25 digits gives the 25
    digits.
37. `no_major_number` (PRS-025.02): `abc`, the empty string, `+1` and ` 1` give `None`.
38. `declared_version_of_the_metadata` (PRS-025.03): a catalog with `1.2.3` in the metadata and
    `2.0.0` in a revision gives `1.2.3`. A root array, a root with `catalog` and `profile`, a
    metadata that is not an object, and an `oscal-version` that is a number each give `None`.

`src/v1/schema/tests.rs` (no citation, because the parse tests cite the scenarios):

39. `version_fault_has_its_departure`: `check` of the minimal catalog with `2.0.0` gives one entry
    with `D-014`, and with a revision of `2.0.0` gives `Ok`.
40. `version_fault_is_one_fault_of_its_value`: the `oscal-version` `2.0 ` gives exactly one entry
    at the declared version, with no departure.

`src/v1/corpus/tests.rs` (no citation):

41. `category_names_map_to_categories`: each of the ten names of `input::category` gives its
    variant, and `limit-exceeded` and `x` give `None`.
42. `inputs_become_files_and_directories`: with the pinned archive, `input::path` with its own `temp_dir("inputs")` writes
    `documents/valid/catalog.json` with the archive bytes, creates the directory
    `documents/valid`, and creates nothing for `documents/does-not-exist.json`.
43. `adapters_follow_the_operation_order`: the names of `ADAPTERS` are `round-trip`, `parse`,
    `parse-typed` and `parse-file`, and the `expected` list of `parse` does not hold
    `expected-constraints`.
45. `check_category_follows_the_tree`: `check_category` accepts an error of `DocumentTypeMismatch`
    for the expected `DocumentTypeMismatch`, and an error of `Parse` for `Parse`. It rejects an
    error of `Parse` for `DocumentTypeMismatch` and an error of `NotFound` for `Parse`.

`corpus_filtered_run_skips_the_record` (`src/v1/corpus/tests.rs`) changes: the `parse-file`
filter now runs two passing cases, so its asserted summary becomes
`corpus: 2 cases, 2 passed, 0 failed, 0 expected failures, 0 not run (filter parse-file/)`.

`corpus_matches_the_record` runs the 93 cases of the adapters.

### Decision 12: Documentation

1. `docs/limits.md`: the Operations cell of `max-depth` lists `parse`, `parse_file` and the eight
   typed parsers. A new paragraph states that `serialize` and `serialize_bytes` apply no limit,
   and that a parse operation applies no limit to the size of its input. The test
   `limits_md_lists_each_limit` reads only the start of the row, so it needs no change.
2. `README.md`: the typed model bullet no longer says that the types have no parse or serialize
   operation. A new bullet lists the parse and serialize operations. The list of crate-private
   parts drops the sentence that they wait for the first public operation. The corpus sentence
   states that adapters run the `round-trip`, `parse`, `parse-typed` and `parse-file` cases and
   that the badge states the expected failures. The quick start gets a parse and serialize
   example with `parse_catalog` and `serialize`.
3. `src/lib.rs` and `src/v1.rs`: the module docs name the parse and serialize operations.
4. `DEVELOPING.md`, layout block: add each new file of proposal item 1 with one line.
5. `AGENTS.md`, binding notes, outside the contract store markers: the row of `src/v1.rs` names
   the parse and serialize operations, the row of `src/v1/json.rs` drops "No public operation
   calls them yet", and new rows name `src/v1/parse.rs`, `src/v1/parse/tests.rs`,
   `src/v1/serialize.rs`, `src/v1/serialize/tests.rs`, `src/v1/schema/version.rs` and the
   adapter modules below `src/v1/corpus/`.

### Decision 13: The record and the expected failures

1. `conformance/expected-failures.txt` loses the line of each of the 93 cases that pass, and the
   240 `parse` lines with `expected-constraints` get the reason
   `not run: the adapter of parse does not support expected-constraints`. A case of the 93 that
   runs and fails as an accepted defect keeps a line with the reason of the failure.
2. `cargo xtask requirements` makes the 31 requirements of fact 10 and of the contract list
   `implemented`: 52 `implemented`, 105 `not-implemented` and 22 `not-offered`.
3. `mise run check-binding --write --results target/corpus-results.json` writes `corpus`,
   `badge` and `docs/conformance.md`. With the 93 cases passing, the badge is
   `0.14.0+oscal.1.2.3 | 33% implemented | 100% pass (539 expected failures)`.

## Risks / Trade-offs

1. [A `parse` case of the 57 fails because of a schema-check defect of #11.] → The build fixes
   the defect in this change when the fix is in this repository. A case whose cause is outside
   this repository keeps a line with the reason of the failure, and the report of the build step
   names it.
2. [The test of a file without read permission fails for the root user.] → CI runs as a user that
   is not root (fact 12). The test states this need in its doc comment.
3. [`parse` holds the tree and the model at once, so the peak memory is about two times the
   tree.] → PRS-010.04 sets no memory bound, and the tree is dropped when `parse` returns.
4. [A future pin move can change the departure of PRS-026 or the root keys.] → The departure comes
   from `requirements.json` and the root keys from `names.json`, so the code holds neither.
5. [`valid` is crate-private and its result can differ from the check of #17 for a document that
   fails only the constraint manifest.] → No case of the 57 has such a document, because each of
   them fails the schema or the reader.

## Migration Plan

No migration. The crate is not published, and the change adds public items and changes none.
