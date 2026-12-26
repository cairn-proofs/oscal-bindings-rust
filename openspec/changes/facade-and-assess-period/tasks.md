# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/facade-and-assess-period/.kiro/workflow-output/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The document facade

- [x] 2.1 Make the helper changes of decision 4 (`root_key` becomes `pub(crate)`) and decision 7
  (the second `impl DateTime` block, and `normalize_datetime` becomes `pub(crate)`). Write
  `src/v1/facade.rs` with the license header, a module doc comment and the items of decisions 1
  to 6, each public item and each public method with a doc comment. Task 2.2 adds the
  `#[cfg(test)] mod tests;` line, so this task leaves it out. In `src/v1.rs`, declare the
  module, re-export the 3 public items and update the module doc (decision 10, item 1). Add the 3
  `operations` entries of decision 1, item 7, to `openspec/traceability.json`. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, that
  `cargo clippy --workspace --all-targets --locked -- -D warnings` exits 0, and that
  `mise run surface` exits 0.
- [x] 2.2 Write `src/v1/facade/tests.rs` with the license header, a module doc comment, the
  helpers of decision 9 and tests 1 to 15, and add `#[cfg(test)] mod tests;` to
  `src/v1/facade.rs`. Run `cargo test -p oscal-bindings --lib --locked
  v1::facade` with its output in `facade-tests.log`. When a test fails, fix the cause in
  `src/v1/facade.rs` and run the tests again. Verify that the last run passes with 15 tests.
- [x] 2.3 Make the documentation changes of decision 10, items 3 to 5, for the facade files, and
  add `DocumentFacade::parse` and `DocumentFacade::parse_file` to the operations of `max-depth` in
  `docs/limits.md`. Verify that each path in the layout block of `DEVELOPING.md` exists in the
  working tree, that `git diff AGENTS.md` changes no line between
  `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`, and that
  `cargo test -p oscal-bindings --lib --locked limits_md_lists_each_limit` passes.

## 3. The corpus adapters

- [x] 3.1 Move the `canonical` helper of `src/v1/corpus/round_trip.rs` to `src/v1/corpus/input.rs`
  (decision 8). Write `src/v1/corpus/facade.rs` and `src/v1/corpus/assessment_period.rs`, each
  with the license header and a module doc comment, as decision 8 states. In `src/v1/corpus.rs`,
  declare the modules, set `ADAPTERS` to the six entries of decision 8 and update its doc comment.
  Update `adapters_follow_the_operation_order` in `src/v1/corpus/tests.rs` to the six names. Add
  the rows and lines of the two adapter files to `AGENTS.md` and `DEVELOPING.md` (decision 10,
  items 3 and 4). Verify that `cargo build --workspace --locked` exits 0 and prints no warning,
  that `cargo clippy --workspace --all-targets --locked -- -D warnings` exits 0, and that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::adapters_follow_the_operation_order`
  passes with 1 test.
- [x] 3.2 Run `cargo test -p oscal-bindings --lib --locked v1::corpus` with its output in
  `corpus.log`, and follow the steps of "The corpus result" in `DEVELOPING.md`: remove the line
  of each case that passes. When one of the 18 cases fails, fix the cause in this repository and
  run the test again. A case whose cause is outside this repository keeps a line with the reason
  of the failure (risk 1). Repeat until the only failure is the out-of-date `corpus` member of the
  record. Verify that `grep -cE '^(facade|assessment-period)/' conformance/expected-failures.txt`
  prints the number of accepted defects, 0 when there is none, that
  `grep -c 'no adapter for' conformance/expected-failures.txt` prints 241, and that
  `grep -v '^#' conformance/expected-failures.txt | grep -c .` prints 521 plus the number of
  accepted defects.

## 4. The record

- [x] 4.1 Run `cargo xtask requirements`, then
  `mise run check-binding --write --results target/corpus-results.json`. Verify that this command
  prints each of the 6 identifiers with the status `implemented`:
  `node -e 'const r=require("./openspec/traceability.json").requirements; for (const id of "FAC-001 FAC-003 FAC-004 FAC-005 FAC-006 FAC-007".split(" ")) console.log(id, r[id])'`.
  Verify that the record has 58 `implemented`, 99 `not-implemented` and 22 `not-offered`
  statuses, and that `badge` is
  `0.14.0+oscal.1.2.3 | 36% implemented | 100% pass (521 expected failures)`, or the count of task
  3.2 when a case is an accepted defect.
- [x] 4.2 Run `cargo test -p oscal-bindings --lib --locked v1::corpus` again. Verify that it
  passes and prints `corpus: 632 cases, ` followed by the count of passed cases (111 less the
  accepted defects). Verify that `cargo test -p xtask --test record --locked` passes and that
  `mise run check-binding` prints `binding check: ok`.
- [x] 4.3 Make the README changes of decision 10, item 2, with the badge count of task 4.1.
  Verify that the expected failure count in `README.md` equals the count in `badge`, that
  `grep -n '539 expected failures' README.md` prints nothing, and that
  `grep -c 'DocumentFacade' README.md` prints 1 or more.

## 5. Integration checks

- [x] 5.1 Verify that
  `grep -rnE 'fn [a-z_]*fac_[0-9]{3}' src/v1/facade src/v1/corpus` prints nothing. Verify that
  `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo deny check`, `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::facade` passes with 15 tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that
  `openspec validate facade-and-assess-period --strict` exits 0.
