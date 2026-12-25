# Design

## Context

See `proposal.md` for the motivation. These facts about the repository shape the approach. Each one
was checked against the working tree and the pinned archive `0.14.0+oscal.1.2.3`.

1. The index `openspec/requirements.json` of the pinned archive holds 179 requirements. 22 of them
   have `conditional` `true`: CLI-001 to CLI-008, REF-012, SRF-020, SRF-023, SRF-024, YML-002 to
   YML-010 and YML-012. YML-001 is not conditional. Each index entry has `id`, `capability` and
   `title`, and the scenarios are headings `#### Scenario: <id> <title>` in
   `openspec/specs/<capability>/spec.md` of the archive.
2. `requirements` of `openspec/traceability.json` holds 179 statuses in index order: 11
   `implemented`, 22 `not-offered` and 146 `not-implemented`. The 11 are ERR-001, ERR-009, ERR-010,
   ERR-017, SRF-018, SRF-019, VER-001, VER-002, VER-005, VER-007 and VER-009. The badge is
   `0.14.0+oscal.1.2.3 | 7% implemented | 100% pass (632 expected failures)`.
3. `operations` holds six entries: `oscal_bindings::v1::OSCAL_RELEASE` (VER-002),
   `oscal_bindings::v1::SPEC_VERSION` (VER-009), `oscal_bindings::v1::Category` (ERR-001, ERR-009),
   `oscal_bindings::v1::Entry` (ERR-017), `oscal_bindings::v1::Error` (ERR-001, ERR-009, ERR-010)
   and `oscal_bindings::v1::Version` (ERR-010).
4. Test names already use the Rust form of an identifier: `err_009_01_subcategory_is_in_its_parent`
   to `err_009_05_...`, `err_010_01_...`, `err_010_02_...` and `err_017_entry_departure` in
   `src/v1/error.rs`. Seven other test names cite requirements that are `not-implemented`:
   `prs_020_01_duplicate_key`, `prs_020_02_duplicate_key_after_an_escape`,
   `prs_023_01_lone_high_surrogate`, `prs_023_02_lone_low_surrogate`, `prs_023_03_surrogate_pair`
   and `prs_010_02_depth_over_the_limit` in `src/v1/json/read.rs`, and
   `bmb_004_keys_give_their_identifiers` in `src/v1/uuid.rs`. No test has a `spec:` line. The other
   citations are prose in doc comments, such as `(VER-009.01, VER-009.03)` in `tests/pin.rs`.
5. The binding checker `templates/binding/bin/check-binding.mjs` of the archive validates the record
   against `openspec/traceability.schema.json`, checks the statuses (SRF-016), the badge (SRF-017),
   duplicate operation names, binding-local entries, and the identifier rules of `openspec/specs/`
   against `openspec/spec-ids.yaml`. It reads only `openspec/` and `docs/` of the repository. It
   ignores the specs below `openspec/changes/`. With `--write` it rewrites the record with
   `JSON.stringify(record, null, 2)` and a line end.
6. The CI job `test` already runs `mise run check-binding` after `cargo test`, on Linux and macOS,
   on stable and on the minimum supported Rust version 1.85. `mise.toml` installs Node.js, and the
   pre-commit hook needs `node`.
7. The record schema allows the `evaluator` languages `javascript`, `python` and `go` only, and the
   archive has `evaluator/go`, `evaluator/javascript` and `evaluator/python` only.
8. `xtask` depends on `serde_json` 1.0.157 without features, so a parsed object sorts its keys.
   `Cargo.lock` holds no `indexmap`. `xtask/tests/cli.rs` checks that the usage text holds
   `usage: cargo xtask vendor`.
9. `cargo-public-api` 0.53.0 is the current release. Its library constant
   `MINIMUM_NIGHTLY_RUST_VERSION` is `nightly-2025-11-22`. Its option `-sss` omits blanket, auto
   trait and auto-derived implementations. It prints one line for each public item, for example
   `pub fn crate::path::Type::method(&self)`, `pub crate::path::Enum::Variant`,
   `impl core::fmt::Display for crate::path::Type` and `pub mod crate::path`. An attribute such as
   `#[non_exhaustive]` can start a line. It selects a toolchain only through `cargo +<toolchain>`.
10. The Go binding derives its statuses in its capability `requirement-status`. Its tests cite
    scenarios with a fixed doc-comment line, and the check fails for a misplaced line or an
    identifier that the pinned archive does not hold.

## Goals / Non-Goals

**Goals:**

1. The statuses in the record follow from the tests, and `cargo test` fails when they do not.
2. CI fails when a public item has no record entry.
3. The badge counts only what a running test proves.

**Non-Goals:**

1. Corpus cases and operation entries do not count as evidence. Only tests count.
2. The surface check does not run in `cargo test`, because it needs a nightly toolchain.
3. No check that `oscal_bindings::v1::model` holds only generated code. The generator of a later
   issue writes that module.

## Decisions

### 1. Where the code lives

The derivation and the surface check are tooling, so they are modules of `xtask`:

1. `xtask/src/requirements.rs`, with its unit tests and its archive-backed tests in
   `xtask/src/requirements/tests.rs`.
2. `xtask/src/surface.rs`, with its unit tests in `xtask/src/surface/tests.rs`.
3. `xtask/tests/record.rs`, the test that runs the binding checker.
4. `xtask/src/lib.rs` declares `pub mod requirements;` and `pub mod surface;`, and adds
   `Archive::files`, which iterates over the path and the bytes of each regular file in path order.
5. `xtask/src/main.rs` adds the subcommands `requirements` and `surface <listing>`.

Reason: the repository puts tooling in `xtask` and its tests next to the code, as `src/v1/corpus.rs`
and `src/v1/corpus/tests.rs` do. The library gets no new code, so it adds no public operation and no
`expect(dead_code)` attribute changes.

The code compiles with Rust 1.85, the minimum supported version that CI tests. It uses no `let`
chains, which need Rust 1.88. Each new error message is a `String`, as in the rest of `xtask`.

### 2. What counts as a test

A test is a function that has the attribute `#[test]` and no attribute that starts with `#[ignore`,
in a `.rs` file below `src/`, `tests/`, `xtask/src/` or `xtask/tests/` of the repository root. Files
are read in sorted path order.

1. The scanner reads each file line by line. It collects a run of lines that, after leading white
   space, start with `///` or `#[`. A following line that starts with `fn `, `pub fn `,
   `pub(crate) fn ` or `async fn ` ends the run. The function belongs to the run, and its name is
   the identifier after `fn `. Any other line also ends the run, and the run then belongs to no
   function.
2. Reason for the ignored-test rule: `cargo test` does not run an ignored test, so the test proves
   nothing in CI. The benchmark `read_time_grows_linearly` and the child process
   `corpus_filter_child` are the ignored tests now. Neither cites an identifier.
3. `fuzz/` is not scanned. It is a separate workspace with no tests.

### 3. The two forms of a citation

1. **Name form.** The scanner splits the test name at `_`. A token of two to five lowercase letters,
   whose uppercase form is a prefix of an index requirement, followed by a token of three digits,
   cites the requirement `PREFIX-NNN`. When a token of two digits follows, it cites the scenario
   `PREFIX-NNN.NN`. Example: `err_009_01_subcategory_is_in_its_parent` cites ERR-009.01. A token
   that is not an index prefix is not a citation, so `fips_180_samples` cites nothing. Reason: a
   Rust function name cannot hold `-` or `.`, rustc warns about an uppercase function name, and the
   tests of `src/v1/error.rs` already use this form.
2. **Line form.** A doc line of the run whose text after `///` and white space starts with `spec:`
   holds one or more identifiers. Commas and spaces separate them. Example:
   `/// spec: VER-009.01, VER-009.03`. Reason: the issue names the `spec:` doc line, and one line
   can cite several identifiers without a long test name.

A citation of a scenario cites its requirement. Each identifier of a citation must resolve in the
pinned archive: a requirement must be in the index, and a scenario must be a scenario heading in the
spec of the capability of its requirement. A `spec:` line takes only contract identifiers. Reason:
the derivation gives statuses only to index requirements. This is also the rule of the Go binding. A
binding-local identifier, such as `CRL-001.03`, goes in the prose of a doc comment.

### 4. The list of requirements that the binding does not offer

The file is `conformance/not-offered.txt`. Reason: `conformance/` already holds the other file of
binding declarations, `conformance/expected-failures.txt`, and the new file uses the same format.

1. Each line holds one requirement identifier, one space and a reason. An empty line and a line that
   starts with `#` are comments. The parser splits a line at the first space.
2. A header comment states the format, that each identifier must be a conditional requirement of the
   pinned index, and that the issue of a feature removes the lines of that feature.
3. The file holds 22 lines, in index order:
   1. CLI-001 to CLI-008: `the binding offers no command-line validator`.
   2. REF-012: `the binding offers no built-in resolver`.
   3. SRF-020, SRF-023 and SRF-024:
      `the pinned archive ships no evaluator for Rust, and the record schema allows no rust evaluator`.
   4. YML-002 to YML-010 and YML-012: `the binding offers no YAML operation (YML-001)`.

The validation of the file is in decision 6.

### 5. The derivation

For each requirement of the index, in index order:

1. `not-offered` when the list holds it.
2. Otherwise `implemented` when at least one test cites it or one of its scenarios.
3. Otherwise `not-implemented`.

The result holds exactly one status for each index requirement, and no other identifier (SRF-016).
The derivation reads the index and the spec files from the archive that `xtask::pinned_archive`
opens and verifies, so it never reads the `main` branch of the contract store.

### 6. Failures of the derivation

The derivation collects every failure in the order in which it finds them, and returns them all.
Each failure is fatal: the command writes nothing and the tests fail. Each failure names its file
and line.

| Input | Failure condition | Message holds |
|---|---|---|
| Source file | Cannot be read, or is not UTF-8 | the path and the I/O error |
| `spec:` line | Not in the run of a test function | the path, the line and `is not in the doc comment of a test` |
| `spec:` line | In the run of an ignored test | the path, the line and the test name |
| `spec:` line | Holds no identifier, or a token that is not `[A-Z]{2,5}-NNN` or `[A-Z]{2,5}-NNN.NN` | the path, the line and the token |
| Citation | The identifier does not resolve (decision 3) | the identifier, the path and the line |
| Name form | The test is ignored and its name cites an identifier | the path and the test name |
| List file | Missing | the path. The binding must have the file |
| List line | No reason, an identifier twice, an identifier not in the index | the line number and the identifier |
| List line | The index entry is not `conditional` `true` (SRF-016.05) | the identifier |
| List line | A test cites the identifier or one of its scenarios | the identifier and each citing test |
| Archive | `OSCAL_SPECS_ARCHIVE` unset, wrong hash, no index, index not valid | the message of `pinned_archive` or the archive path |

A missing archive is a failure and never a skip, as for each archive-backed test of this repository.

### 7. `cargo xtask requirements`

1. The command takes no argument. Another argument prints the usage text and exits with code 2.
2. It runs the derivation over the repository root. On failures it prints each on its own line to
   standard error, writes nothing, and exits with code 1.
3. Otherwise it reads `openspec/traceability.json`, sets the member `requirements` to the derived
   statuses in index order, and writes the record. A record that cannot be read, that is not JSON,
   or that is not an object, is a failure with code 1 and no write.
4. The output is `serde_json::to_string_pretty` and a line end. With the feature `preserve_order`,
   the other members keep their order. For this record, the text is the same as the text that the
   checker writes with `JSON.stringify(record, null, 2)`, because the record holds only ASCII
   strings, integers, arrays and objects. A second run with no change of evidence changes no byte.
5. It prints one line to standard output:
   `wrote openspec/traceability.json: <I> implemented, <N> not-implemented, <O> not-offered`.
6. It does not refresh `badge` or `docs/conformance.md`. The checker owns both: run
   `mise run check-binding --write` after the command.

Alternative considered: splice the text of `requirements` into the record and keep the rest byte for
byte. Rejected, because a text splice depends on the layout of the file. `preserve_order` is the
usual `serde_json` way to keep member order, and it adds `indexmap` to `xtask` only. The licenses of
`indexmap`, `hashbrown` and `equivalent` are MIT or Apache-2.0, which `deny.toml` allows.

### 8. The tests of the derivation

The tests in `xtask/src/requirements/tests.rs`. The unit tests use inline text and a small index,
with no archive:

1. `name_form_cites_requirements_and_scenarios`: ERR-009.01 from
   `err_009_01_subcategory_is_in_its_parent`, ERR-017 from `err_017_entry_departure`, nothing from
   `fips_180_samples`.
2. `spec_lines_cite_each_identifier`: commas, spaces, a requirement and a scenario.
3. `misplaced_and_malformed_spec_lines_fail`: a line on a function that is not a test, on an ignored
   test, on a struct, with no identifier, and with a bad token.
4. `unresolved_identifiers_fail`: an unknown requirement, an unknown scenario, and a name form of an
   unknown requirement.
5. `not_offered_list_rejects_bad_lines`: no reason, a duplicate, an identifier outside the index, an
   identifier that is not conditional, and an identifier that a test cites.
6. `derive_gives_each_status_in_index_order`.
7. `write_requirements_keeps_the_other_members`: a record in the format of `JSON.stringify` with
   two-space indentation gives the same text except for `requirements`.

The archive-backed tests read the repository and the pinned archive:

1. `requirements_match_the_record`, with `/// spec: SRF-016.01, SRF-016.02`: the derivation has no
   failure, and its statuses equal `requirements` of the record. A difference names each identifier
   with both statuses, and the message holds the commands `cargo xtask requirements` and
   `mise run check-binding --write`.
2. `not_offered_list_matches_the_conditional_entries`, with `/// spec: SRF-016.04, SRF-016.05`: each
   listed identifier is conditional in the index, and each conditional identifier is in the list.
   The second half holds only while the binding offers none of the conditional features. The issue
   that adds a feature removes its lines and changes this assertion to the features that are still
   not offered.
3. `cited_requirements_are_implemented`, with `/// spec: SRF-016.03`: each identifier that an
   operation entry cites has the derived status `implemented`.
4. `yml_001_01_binding_without_yaml_offers_no_yaml_requirement`: no operation entry cites a YML
   requirement, and the list holds each conditional YML requirement of the index. The name form
   cites YML-001.01, so YML-001 is `implemented`. Reason: YML-001.01 states that a binding with no
   YAML operation conforms.

### 9. Citations that keep the current statuses

The derivation must give `implemented` to the 11 requirements of context item 2, and to no
requirement that an earlier change kept `not-implemented`.

1. Add `spec:` lines:
   1. `tree_has_one_edge` in `src/v1/error.rs`: `/// spec: ERR-001`. The test checks that the eleven
      categories of ERR-001 are distinct.
   2. `public_error_model_is_available_from_v1` in `tests/error_model.rs`: `/// spec: VER-001`. The
      test uses the public paths below `oscal_bindings::v1`.
   3. In `tests/pin.rs`: `spec_version_is_the_pinned_version` gets
      `/// spec: VER-009.01, VER-009.03`, `oscal_release_is_the_release_of_the_pinned_version` gets
      `/// spec: VER-002`, and `vendored_copies_are_the_archive_files` gets `/// spec: VER-005`.
   4. `corpus_matches_the_record` in `src/v1/corpus/tests.rs`:
      `/// spec: VER-007, SRF-018.01, SRF-019`.
2. ERR-009, ERR-010 and ERR-017 keep their name-form citations.
3. Rename the seven tests of context item 4, and keep the scenario identifier in the prose of each
   doc comment:
   1. `prs_020_01_duplicate_key` to `rejects_a_duplicate_key`.
   2. `prs_020_02_duplicate_key_after_an_escape` to `rejects_a_duplicate_key_after_an_escape`.
   3. `prs_023_01_lone_high_surrogate` to `rejects_a_lone_high_surrogate`.
   4. `prs_023_02_lone_low_surrogate` to `rejects_a_lone_low_surrogate`.
   5. `prs_023_03_surrogate_pair` to `reads_a_surrogate_pair`.
   6. `prs_010_02_depth_over_the_limit` to `rejects_depth_over_the_limit`.
   7. `bmb_004_keys_give_their_identifiers` to `keys_give_their_identifiers`.

Reason for the renames: the archived designs of the changes `4-read-json-tree` and
`5-canonical-json-and-uuidv5` keep PRS-010, PRS-020, PRS-023 and BMB-004 `not-implemented` until the
parse operation and the back-matter builder exist. With the name form of the issue, the old names
would make them `implemented`.

SRF-005 stays `not-implemented`. Reason: the issue asks for the pin-move procedure in
`DEVELOPING.md`, and no test can check a decision of a future pin move. The derivation counts only
tests.

### 10. The test that runs the binding checker

`xtask/tests/record.rs` holds `binding_checker_passes`, with
`/// spec: SRF-002, SRF-003, SRF-010, SRF-015, SRF-016, SRF-017`.

1. The test opens the pinned archive with `xtask::pinned_archive`. It removes
   `target/check-binding/` below the repository root, and writes each file of `Archive::files` to
   `target/check-binding/store/<path>`. Git ignores `target/`, and the path does not follow
   `CARGO_TARGET_DIR`, as for `target/corpus-results.json`.
2. It runs
   `node target/check-binding/store/templates/binding/bin/check-binding.mjs --contract-store target/check-binding/store --record openspec/traceability.json`
   in the repository root.
3. It passes when the exit code is 0. Otherwise the message holds the exit code, the standard output
   and the standard error of the checker.
4. When `node` cannot start, the test fails with the error and the text
   `run the test in a shell that loads the mise environment`. It never skips.

Reason: the issue lists SRF-015 and SRF-017 as contract requirements of this change, and only a test
makes a requirement `implemented`. The checker of the pinned archive is the contract's own check of
the schema (SRF-015), the statuses (SRF-016), the badge (SRF-017), duplicate names (SRF-003),
binding-local entries (SRF-002) and the prefixes of the binding ledger (SRF-010). Node.js is already
a tool of `mise.toml`, and the CI job `test` loads it.

Alternative considered: validate the record against the schema in Rust. Rejected, because it adds a
JSON Schema crate to `xtask` and repeats the checker.

The CI step `mise run check-binding` stays as it is, so CI runs the checker over the working tree
also outside `cargo test`.

### 11. The surface check

The check has two parts:

1. `mise run surface` runs
   `cargo +nightly-2025-11-22 public-api --package oscal-bindings -sss --color never` and writes the
   standard output to `target/public-api.txt`. Then it runs
   `cargo xtask surface target/public-api.txt`. The task starts with `set -eu` and
   `mkdir -p target`, as the other tasks do.
2. `cargo xtask surface <listing>` reads the listing and `operations` of the record, and prints each
   failure on its own line to standard error. It exits with code 1 when a failure exists, and prints
   `surface check: ok (<items> items, <entries> entries)` and exits with 0 otherwise. A missing
   argument or an extra argument prints the usage text and exits with code 2. A listing or a record
   that cannot be read, or an `operations` member that is not an array of objects with a string
   `name`, is a failure with code 1.

The toolchain is `nightly-2025-11-22`, the `MINIMUM_NIGHTLY_RUST_VERSION` of `cargo-public-api`
0.53.0. Reason: the test suite of that release proves that toolchain, and a pinned toolchain keeps
the rustdoc JSON format fixed. `cargo-public-api` is installed with
`cargo +stable install cargo-public-api --locked --version 0.53.0`, as `DEVELOPING.md` installs
`cargo-fuzz`.

Alternative considered: the library crates `public-api` and `rustdoc-json` in a `cargo test`.
Rejected, because each test job would then need the nightly toolchain, and the new dependencies
would have to build on Rust 1.85. The issue names `cargo public-api` and a nightly toolchain for the
rustdoc JSON only.

### 12. How the surface check reads a listing line

The rules of `crate-layout` define the behavior. The reader of `xtask/src/surface.rs`:

1. Skips an empty line.
2. Removes each leading attribute `#[...]`. It counts brackets and skips the text of string
   literals, so `#[doc = "a]b"]` is one attribute.
3. A **crate path** is `oscal_bindings` followed by zero or more `::` and an identifier
   (`[A-Za-z_][A-Za-z0-9_]*`). The character before it is not a letter, a digit, `_` or `:`.
4. A line that starts with `pub mod ` is a module. Its crate path must be `oscal_bindings` or start
   with `oscal_bindings::v1`. A module needs no entry (CRL-003).
5. A line that starts with `impl` or `unsafe impl` belongs to the type after the first ` for ` at
   angle-bracket depth 0, when that text holds a crate path. Otherwise it belongs to the first crate
   path of the line. Example:
   `impl core::convert::From<oscal_bindings::v1::model::Catalog> for oscal_bindings::v1::Error`
   belongs to `oscal_bindings::v1::Error` (CRL-004.02).
6. Each other line belongs to its first crate path.
   `pub fn oscal_bindings::v1::Error::category(&self) -> oscal_bindings::v1::Category` belongs to
   `oscal_bindings::v1::Error::category`.
7. A line with no crate path fails, and the failure holds the line (CRL-002).
8. A path that does not start with `oscal_bindings::v1::` fails (CRL-003).
9. A path equal to `oscal_bindings::v1::model` or below `oscal_bindings::v1::model::` needs no entry
   (CRL-004).
10. Another path is covered when an entry name equals it or is a prefix of it followed by `::`.
    Otherwise it fails, and the failure names the path (CRL-001).
11. Each entry name must equal the path of a line that is not a module and not an implementation.
    Otherwise it fails (CRL-002). A name in two or more entries fails once, with the count.

The failures keep the order of the listing, then the order of the entries.

### 13. The tests of the surface check

The unit tests in `xtask/src/surface/tests.rs` use inline listings and need no toolchain:

1. `srf_003_04_new_function_without_an_entry_fails`: a listing with
   `pub fn oscal_bindings::v1::parse(bytes: &[u8])` and the six current entries fails, and the
   failure names `oscal_bindings::v1::parse`. This is the test that the issue asks for. The name
   form cites SRF-003.04.
2. `members_and_implementations_are_covered_by_their_type`, with `/// spec: SRF-003.03`: a method, a
   variant, a field, an inherent `impl`, and a trait `impl` (CRL-001.01, CRL-001.02).
3. `model_items_need_no_entry`, with `/// spec: SRF-001.03, SRF-003.05`: a struct and a field below
   `oscal_bindings::v1::model`, and an `impl` for a type outside it that has no entry (CRL-004.01,
   CRL-004.02).
4. `entry_without_an_item_fails` and `name_in_two_entries_fails` (CRL-002.01, CRL-002.02).
5. `item_outside_v1_fails` and `modules_need_no_entry` (CRL-003.01, CRL-003.02).
6. `line_without_a_crate_path_fails` and `attributes_are_removed_before_the_path` (CRL-002.03).
7. `current_operations_cover_their_items`, with `/// spec: SRF-001`: a listing of the six items of
   context item 3, with members and trait implementations, passes against `operations` of
   `openspec/traceability.json`.
8. `entry_names_reads_the_operations_member`: the reader of `operations` rejects a record with no
   `operations` array and an entry with no string `name`.

The listing that `cargo public-api` prints for the real crate is checked by `mise run surface`,
locally and in the CI job `surface`.

### 14. CI

`.github/workflows/ci.yml` gets the job `surface` on `ubuntu-latest`. Its steps:

1. `actions/checkout` and `jdx/mise-action`, at the pinned commits of the other jobs.
2. `rustup toolchain install stable --profile minimal` and
   `rustup toolchain install nightly-2025-11-22 --profile minimal`.
3. `cargo +stable install cargo-public-api --locked --version 0.53.0`.
4. `mise run surface`.

The comment at the top of the file names the new job. The job needs no `OSCAL_SPECS_ARCHIVE`,
because the surface check reads no archive.

### 15. Usage text of `xtask`

`USAGE` becomes three lines: `usage: cargo xtask vendor`, `       cargo xtask requirements` and
`       cargo xtask surface <listing>`. The tests of `xtask/tests/cli.rs` check for
`usage: cargo xtask vendor`, so they pass with no change. New tests in that file:
`requirements_with_an_argument_prints_usage_and_exits_2`,
`surface_without_a_listing_prints_usage_and_exits_2` and
`surface_with_a_missing_listing_exits_1_and_names_the_path`. No test runs a successful
`requirements`, because that command writes the committed record.

### 16. Documents

1. `DEVELOPING.md`:
   1. The layout block lists the new files of decision 1 and `conformance/not-offered.txt`.
   2. "Build and checks" lists `cargo xtask requirements` and `mise run surface`, and states that
      `cargo test --workspace` needs `node`.
   3. A new section "The requirement statuses" states the two citation forms, the list file, the
      derivation, and the refresh: run `cargo xtask requirements`, then
      `mise run check-binding --write`, and commit the record and `docs/conformance.md`.
   4. A new section "The public surface" states the surface check, the install commands of the
      toolchain and of `cargo-public-api`, and the module `oscal_bindings::v1::model`.
   5. A new section "Binding-local operations" states the three conditions of SRF-002, that the
      requirement goes in `openspec/specs/` with a prefix of `openspec/spec-ids.yaml` that is not a
      prefix of the contract store (SRF-010), and that the entry uses `binding-local`.
   6. "The spec pin" gets the SRF-005 step: for each entry with `binding-local`, read the index of
      the new release. When a contract requirement defines the operation, make the operation conform
      and replace `binding-local` with the contract identifiers (SRF-005.01), or mark it
      `#[deprecated]` in the same release (SRF-005.02). It also states that a new conditional
      requirement of a feature that the binding does not offer gets a line in
      `conformance/not-offered.txt`, and that `cargo xtask requirements` runs before
      `mise run check-binding --write`.
2. `AGENTS.md`, outside the markers: the table "Where code lives" gets rows for
   `xtask/src/requirements.rs`, `xtask/src/surface.rs`, `xtask/tests/record.rs` and
   `conformance/not-offered.txt`. Rule 4 states that `mise run surface` fails for a public item with
   no entry. A new rule states that `cargo xtask requirements` writes `requirements`, that a test
   cites an identifier in its name or in a `/// spec:` line, and that a person never edits a status
   by hand.
3. `.agents/summary/`: `components.md` (the `xtask` table and the files table), `interfaces.md` (the
   commands table), `workflows.md` (the pin move, adding a public operation, and refreshing the
   statuses), `architecture.md` (the verification layers), `data_models.md` (the `requirements`
   row), `codebase_info.md` (the directory map and the generated files) and `dependencies.md`
   (`serde_json` with `preserve_order`, and the tools of the surface check).

### 17. The record and the badge

After the change, 19 requirements are `implemented`: the 11 of context item 2, and SRF-001, SRF-002,
SRF-003, SRF-010, SRF-015, SRF-016, SRF-017 and YML-001. 22 are `not-offered` and 138 are
`not-implemented`. `mise run check-binding --write` writes the badge
`0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`: 19 of 157 is 12.1%,
rounded down (SRF-017). `docs/conformance.md` then holds `### implemented (19)` and
`### not-implemented (138)`. `operations`, `corpus` and `pin` do not change.

### 18. The binding-local capability

The capability `crate-layout` gets the prefix `CRL`. Reason: the prefix is not in the ledger of the
contract store, whose prefixes are BMB, CLI, CNS, ELV, ERR, FAC, GEN, MDL, NAM, PRR, PRS, REF, SER,
SITE, SRF, STO, VER and YML (SRF-010). The ledger `openspec/spec-ids.yaml` gets the entry
`CRL: { capability: crate-layout, next: 5 }` in the commit that archives this change, as the rules
of the ledger state.

## Invariants and who enforces them

1. One status for each index requirement, and the status follows from the tests:
   `requirements_match_the_record`. Reason: only the tests see both the evidence and the record.
2. `not-offered` only for a conditional requirement: the derivation (decision 6) and the checker.
3. Each public item outside the model module has one entry: `cargo xtask surface` in the CI job
   `surface`. Reason: the public API is only visible in rustdoc JSON, which needs nightly.
4. The record conforms to the schema and the badge is correct: the checker, in the test
   `binding_checker_passes`, the CI step and the pre-commit hook.
5. Only generated code is in `oscal_bindings::v1::model`: the generator of the generated-models
   issue. No check of this change can tell a generated item from a written one.

## Risks / Trade-offs

1. [A later nightly changes the rustdoc JSON format] → The toolchain is pinned. A move of
   `cargo-public-api` moves the toolchain to its new minimum in the same commit.
2. [`cargo public-api` changes its line format] → The version is pinned, and a line that the reader
   cannot read fails the check, so a format change cannot pass in silence.
3. [A test name cites a requirement by chance] → Only a token pair with an index prefix counts, and
   the identifier must resolve. The task that checks the derivation lists the 19 implemented
   requirements, so an extra one is visible.
4. [The scanner misses a test with a multi-line attribute] → A `spec:` line of such a test is not in
   a run that ends at a test function, so the derivation fails and names the line. No current test
   has a multi-line attribute.
5. [The CI job `surface` takes minutes to compile `cargo-public-api`] → It runs in parallel with the
   other jobs.
6. [`cargo test --workspace` now needs `node`] → `mise.toml` installs it, and the failure message
   names the mise environment.

## Testability

1. Unit tests: the scanner, the citation forms, the list parser, the derivation, the record writer,
   the listing reader and the coverage rules. They need no archive and no toolchain.
2. Archive-backed tests: `requirements_match_the_record`, the list against the index, the cited
   identifiers, YML-001.01, and `binding_checker_passes`. They need `OSCAL_SPECS_ARCHIVE` and, for
   the checker, `node`.
3. Integration: `mise run surface` locally and in the CI job `surface`, with the real listing.
