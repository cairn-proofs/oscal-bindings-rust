# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/15-eval-rfc-9535-queries/.kiro/workflow-output/`.

## 1. The order of locations

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.
- [x] 1.2 Add `impl Ord for Location<'_>` and `impl PartialOrd for Location<'_>` to
  `src/v1/json/location.rs` (decision 2), name the order in the module doc comment and in the doc
  comment of `Location`, and add the tests 1 to 5 of `location.rs` of decision 8 to its inline
  `mod tests`. Change the line of `src/v1/json/location.rs` in the layout block of
  `DEVELOPING.md` (decision 9, item 1.2) and the role of the row of `src/v1/json.rs` in the table
  "Where code lives" of `AGENTS.md` (decision 9, item 2.1). Verify that
  `cargo test -p oscal-bindings --lib --locked v1::json::location` passes with 10 tests, that
  `cargo build --workspace --locked` exits 0 and prints no warning, and that `git diff AGENTS.md`
  changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`.

## 2. The query engine

- [x] 2.1 Write `src/v1/query.rs` with a module doc comment, the items and the syntax tree of
  decision 1, `src/v1/query/parse.rs` with the parser, the reason constants and the errors of
  decisions 3 to 5 and the parse tests 1 to 7 of decision 8 in an inline `mod tests`, and
  `src/v1/query/eval.rs` with the evaluation of decision 6. Write `src/v1/query/tests.rs` with a
  module doc comment and the 11 tests of decision 8 that need no archive. Add the declaration of
  decision 1 to `src/v1.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::query` passes with 18 tests and that its build
  prints no warning, and that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 2.2 Add the four layout lines of decision 9, item 1.1 to `DEVELOPING.md`, and the two rows
  of decision 9, item 2.2 to the table "Where code lives" of `AGENTS.md`. Verify that each path in
  the layout block of `DEVELOPING.md` exists in the working tree, and that `git diff AGENTS.md`
  changes no line between the contract store markers.

## 3. The archive tests and the benchmark of the queries

- [x] 3.1 Make `mod tests` of `src/v1/json.rs`, and `DOCUMENTS` and `build_documents` of
  `src/v1/json/tests.rs`, `pub(crate)` (decision 7). Add the archive tests
  `manifest_queries_parse` and `manifest_queries_select_in_the_corpus_documents` of decision 8 to
  `src/v1/query/tests.rs`. Verify that `cargo test -p oscal-bindings --lib --locked v1::query`
  passes with 20 tests and that its build prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::json` passes with the same number of tests as
  before this task.
- [x] 3.2 Add the ignored benchmark `select_time_grows_linearly` of decision 8 to
  `src/v1/query/tests.rs`. Add the command line and the sentences of decision 9, items 1.3 and
  1.4, to `DEVELOPING.md`. Verify that `cargo test -p oscal-bindings --lib --locked v1::query`
  passes with 20 tests and reports 1 ignored test, and that
  `grep -c 'select_time_grows_linearly' DEVELOPING.md` prints 2.
- [x] 3.3 Run
  `cargo test --release -p oscal-bindings --lib --locked -- --ignored select_time_grows_linearly --nocapture`
  with its output in `select-benchmark.log`. When the test fails, fix the cause in
  `src/v1/query/eval.rs` or `src/v1/query.rs`, and run the benchmark again. Verify that the last
  run exits 0, and that `select-benchmark.log` holds one line with `MiB/s` for each of 10, 25 and
  50 MiB and the line `test result: ok. 1 passed`.

## 4. The record and the checks

- [x] 4.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 10).
  Verify that
  `git diff --exit-code openspec/traceability.json docs/conformance.md docs/limits.md conformance/`
  exits 0, so that CNS-006 and CNS-026 stay `not-implemented` and `badge` is still
  `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. Verify that
  `grep -rn 'spec:\|cns_[0-9]' src/v1/query src/v1/json/location.rs` prints nothing, that
  `mise run check-binding` prints `binding check: ok`, and that
  `cargo test -p xtask --lib --locked requirements::tests` and
  `cargo test -p xtask --test record --locked` pass.
- [x] 4.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check` and
  `mise run surface` each exit 0. Verify that `cargo +1.85 build --workspace --locked` exits 0
  and prints no warning, and that `cargo +1.85 test -p oscal-bindings --lib --locked v1::query`
  passes with 20 tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that
  `openspec validate 15-eval-rfc-9535-queries --strict` exits 0.
