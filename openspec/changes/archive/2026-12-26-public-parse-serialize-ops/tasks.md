# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/public-parse-serialize-ops/.kiro/workflow-output/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The declared version in the schema check

- [x] 2.1 Add `pub(crate) fn steps(&self) -> &[Step<'a>]` to `Location` in
  `src/v1/json/location.rs`. Write `src/v1/schema/version.rs` with a module doc comment, the three
  functions of decision 3 and the inline tests 36 to 38 of decision 11, and declare it in
  `src/v1/schema.rs`. Add the rule of PRS-026 to `check_value` in `src/v1/schema/check.rs`
  (decision 3). Add tests 39 and 40 to `src/v1/schema/tests.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::schema` passes, that the output lists the 5
  new tests, and that `cargo build --workspace --locked` exits 0 and prints no warning.

## 3. The public operations

- [x] 3.1 Write `src/v1/serialize.rs` and `src/v1/parse.rs` with module doc comments and the items
  of decisions 1, 2 and 4 to 8, each public item with a doc comment. In `src/v1.rs`, declare both
  modules, re-export the 13 public items, and make the attribute changes of decision 10. Add the 13
  `operations` entries of decision 1, item 4, to `openspec/traceability.json`. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo clippy --workspace --all-targets --locked -- -D warnings` exits 0. Verify that
  `mise run surface` exits 0.
- [x] 3.2 Write `src/v1/parse/tests.rs` with a module doc comment, the helpers of decision 11 and
  tests 1 to 30 and test 44. Run `cargo test -p oscal-bindings --lib --locked v1::parse` with its output in
  `parse-tests.log`. When a test fails, fix the cause in `src/v1/parse.rs`, `src/v1/serialize.rs`
  or `src/v1/schema/`, and run the tests again. Verify that the last run passes with 31 tests.
- [x] 3.3 Write `src/v1/serialize/tests.rs` with a module doc comment and tests 31 to 35. Verify
  that `cargo test -p oscal-bindings --lib --locked v1::serialize` passes with 5 tests.
- [x] 3.4 Make the documentation changes of decision 12, items 1 and 3 to 5. Verify that each path
  in the layout block of `DEVELOPING.md` exists in the working tree, that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`, and that
  `cargo test -p oscal-bindings --lib --locked limits_md_lists_each_limit` passes.

## 4. The corpus adapters

- [x] 4.1 Write `src/v1/corpus/input.rs` and the four adapter modules `round_trip.rs`, `parse.rs`,
  `parse_typed.rs` and `parse_file.rs` below `src/v1/corpus/`, each with a module doc comment, as
  decision 9 states. In `src/v1/corpus.rs`, declare the modules, set `ADAPTERS`, remove the
  `expect(dead_code)` of `Case::value`, remove the inputs directory at the end of `run_corpus`,
  and update the doc comment of `ADAPTERS`. Add tests 41 to 43 and 45 to `src/v1/corpus/tests.rs`, and update the asserted summary of
  `corpus_filtered_run_skips_the_record` as decision 11 states.
  Verify that `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::category_names`,
  `v1::corpus::tests::inputs_become`, `v1::corpus::tests::adapters_follow` and
  `v1::corpus::tests::check_category` each pass with 1 test, and that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 4.2 Run `cargo test -p oscal-bindings --lib --locked v1::corpus` with its output in
  `corpus.log`, and follow the steps of "The corpus result" in `DEVELOPING.md`: remove the line of
  each case that passes, and set each reason that the message asks for. When one of the 93 cases
  of decision 13 fails, fix the cause in this repository and run the test again. A case whose
  cause is outside this repository keeps a line with the reason of the failure (risk 1). Repeat
  until the only failure is the out-of-date `corpus` member of the record. Verify that
  `grep -cE '^(round-trip|parse-typed|parse-file)/' conformance/expected-failures.txt` prints the
  number of accepted defects of these operations, 0 when there is none, that
  `grep -c 'not run: the adapter of parse does not support expected-constraints$' conformance/expected-failures.txt`
  prints 240, that `grep -c 'no adapter for \(parse\|round-trip\)$' conformance/expected-failures.txt`
  prints 0, and that `grep -v '^#' conformance/expected-failures.txt | grep -c .` prints 539 plus
  the number of accepted defects.

## 5. The record

- [x] 5.1 Run `cargo xtask requirements`, then
  `mise run check-binding --write --results target/corpus-results.json` (decision 13). Verify that
  this command prints the 31 identifiers of fact 10 and of the contract list, each with the status
  `implemented`:
  `node -e 'const r=require("./openspec/traceability.json").requirements; for (const id of "PRS-001 PRS-002 PRS-003 PRS-025 PRS-026 PRS-027 ERR-012 SER-004 PRS-004 PRS-006 PRS-012 PRS-013 PRS-014 PRS-021 PRS-022 PRS-030 PRS-032 PRS-007 PRS-008 PRS-016 PRS-017 PRS-018 PRS-019 PRS-028 PRS-033 PRS-009 SER-001 SER-005 PRS-010 PRS-020 PRS-023".split(" ")) console.log(id, r[id])'`.
  Verify that ERR-002, PRS-015 and CNS-024 stay `not-implemented`, and that the record has 52
  `implemented`, 105 `not-implemented` and 22 `not-offered` statuses. Verify that `badge` is
  `0.14.0+oscal.1.2.3 | 33% implemented | 100% pass (539 expected failures)`, or the count of
  task 4.2 when a case is an accepted defect.
- [x] 5.2 Run `cargo test -p oscal-bindings --lib --locked v1::corpus` again. Verify that it
  passes and prints `corpus: 632 cases, ` followed by the count of passed cases (93 less the
  accepted defects). Verify that `cargo test -p xtask --test record --locked` passes and that
  `mise run check-binding` prints `binding check: ok`.
- [x] 5.3 Make the README changes of decision 12, item 2, with the badge count of task 5.1.
  Verify that `grep -n 'No adapter runs them yet' README.md` prints nothing and that the expected
  failure count in `README.md` equals the count in `badge`.

## 6. Integration checks

- [x] 6.1 Verify that
  `grep -rnE 'fn [a-z_]*(prs|ser|err)_[0-9]{3}' src/v1/parse src/v1/serialize src/v1/schema/version.rs src/v1/corpus`
  prints nothing. Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. For each item that decision 10 marks with a dead-code attribute, verify that the form of the condition (`not(test)` or `not(any(test, fuzzing))`) leaves no warning in the test build, the normal build and the `--cfg fuzzing` build. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::parse` passes with 31 tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that `openspec validate public-parse-serialize-ops --strict`
  exits 0.
