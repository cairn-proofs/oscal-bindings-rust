# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/add-parse-report-ops/.kiro/workflow-output/`.
Each new source file starts with the license header of the other files in `src/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The shared pipeline

- [x] 2.1 In `src/v1/parse.rs`, add `checked_tree`, `constraint_entries` and `read_file` of
  decision 3, items 1 to 3. Change `read_document`, `check_constraints` and `parse_file` to call
  them, with no change to their results. Verify that `cargo build --workspace --locked` exits 0 and
  prints no warning, and that `cargo test -p oscal-bindings --lib --locked v1::parse` passes 46
  tests.

## 3. The report forms

- [x] 3.1 Add `read_report` of decision 3, item 5, to `src/v1/parse.rs`. Add
  `src/v1/parse/report.rs` with `Report` of decision 2 and the ten functions of
  decisions 1 and 4, each with the rustdoc comment of decision 4. Declare the module and the
  re-export in `src/v1/parse.rs`, and add the eleven items to the `pub use parse::{...}` list of
  `src/v1.rs`. Verify that `cargo build --workspace --locked` exits 0 and prints no warning, and
  that `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning.
- [x] 3.2 Make `corpus_file`, `canonical`, `catalog`, `parse_error` and `temp_dir` of
  `src/v1/parse/tests.rs` `pub(super)`. Add `src/v1/parse/report/tests.rs` with the tests 1 to 12
  of decision 9, and declare it in `src/v1/parse/report.rs` with `#[cfg(test)] mod tests;`. When a
  test fails, fix the cause in `src/v1/parse.rs`, `src/v1/parse/report.rs` or
  `src/v1/constraint/`. Verify that `cargo test -p oscal-bindings --lib --locked v1::parse` passes
  58 tests, and that `grep -o 'PRS-031\.[0-9][0-9]' src/v1/parse/report/tests.rs | sort -u | grep -c .`
  prints 13.
- [x] 3.3 Write the module docs of decision 10, item 4, in `src/lib.rs` and `src/v1.rs`. Write the
  `docs/limits.md` changes of decision 6. Verify that
  `cargo doc -p oscal-bindings --no-deps --locked` exits 0 and prints no warning, and that
  `grep -o 'parse_report[a-z_]*' docs/limits.md | sort -u | grep -c .` prints 10.
- [x] 3.4 Add the eleven `operations` entries of decision 10, item 1, to
  `openspec/traceability.json`. Make the `xtask/src/surface/tests.rs` change of decision 10, item
  3. Verify that `mise run surface` exits 0, that `jq '.operations | length'
  openspec/traceability.json` prints 34, and that
  `cargo test -p xtask --lib --locked surface` passes.
- [x] 3.5 Write the `AGENTS.md` and `DEVELOPING.md` changes of decision 10, items 6 and 7. Verify
  that `grep -c 'src/v1/parse/report' AGENTS.md` and `grep -c 'src/v1/parse/report' DEVELOPING.md`
  each print 2 or more, and that `git diff AGENTS.md` changes no line between
  `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 4. The corpus cases of the report forms

- [x] 4.1 Add `typed_report` and `check_report` of decision 8 to `src/v1/corpus/input.rs`. Add the
  modules `src/v1/corpus/parse_report.rs`, `src/v1/corpus/parse_report_file.rs` and
  `src/v1/corpus/parse_report_typed.rs`, declare them in `src/v1/corpus.rs`, add their three
  entries to `ADAPTERS`, and name the new adapters in the doc comment of `ADAPTERS`. Make the
  `src/v1/corpus/tests.rs` changes of decision 9. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::adapters_follow_the_operation_order`
  and `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::report_adapters_report_mismatches`
  each pass 1 test.
- [x] 4.2 Remove from `conformance/expected-failures.txt` the 10 lines with the reasons
  `not run: no adapter for parse-report`, `not run: no adapter for parse-report-file` and
  `not run: no adapter for parse-report-typed`. Verify that
  `grep -c 'no adapter for parse-report' conformance/expected-failures.txt` prints 0, and that
  `grep -c -v '^\s*\(#\|$\)' conformance/expected-failures.txt` prints 271.
- [x] 4.3 Run `cargo xtask requirements`. Run `cargo test -p oscal-bindings --lib --locked
  v1::corpus` with its output in `corpus.log`. When a case fails, fix the cause in `src/v1/` and
  run the test again. When the only failure is the out-of-date `corpus` member, run
  `mise run check-binding --write --results target/corpus-results.json`, then run the test again
  with its output in `corpus.log`. Verify that the last run passes 33 tests and reports 1 ignored
  test, and that `jq '.corpus.expected | length' openspec/traceability.json` prints 271 and
  `jq '.corpus.failed | length' openspec/traceability.json` prints 0.
- [x] 4.4 Run `mise run check-binding --write`. Verify that
  `jq -r '.requirements["PRS-031"]' openspec/traceability.json` prints `implemented`, that
  `jq -r .badge openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 49% implemented | 100% pass (271 expected failures)`, and that
  `docs/conformance.md` has the headings `### implemented (77)` and `### not-implemented (80)` and
  the line `3. Expected failures: 271`. Verify that `mise run check-binding` prints
  `binding check: ok`, and that `cargo test -p xtask --test record --locked` passes.
- [x] 4.5 Write the `README.md` change of decision 10, item 5. Verify that
  `grep -c '271 expected failures' README.md` prints 1, that `grep -c '281' README.md` prints 0,
  and that `grep -c 'parse_report' README.md` prints at least 1.

## 5. Integration checks

- [x] 5.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::parse` passes 58 tests. Verify that
  `openspec validate add-parse-report-ops --strict` exits 0.
