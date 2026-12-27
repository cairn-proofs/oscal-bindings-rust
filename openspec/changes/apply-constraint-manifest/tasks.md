# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/apply-constraint-manifest/.kiro/workflow-output/`.
The change adds no source file.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The constraint step and the validity check

- [x] 2.1 Add `Kind::name` to `src/v1/constraint.rs` (decision 2). In `src/v1/parse.rs`, add
  `check_constraints` and the constraint step of `read_document` (decisions 1 and 2), and replace
  `valid` and its attribute with the public `is_valid` (decision 3). Re-export `is_valid` in
  `src/v1.rs`. Change the imports and the calls of `valid` in `src/v1/corpus/parse.rs` and
  `src/v1/corpus/round_trip.rs` to `is_valid`, and name `is_valid` in their module doc comments.
  Remove the attributes of decision 4, items 1 to 3. Add the item attributes of decision 4 for
  each item that `cargo build --workspace --locked` reports as dead, and remove each expectation
  that it reports as unfulfilled. Verify that `cargo build --workspace --locked` exits 0 and
  prints no warning, and that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning.
- [x] 2.2 In `src/v1/parse/tests.rs`, remove `valid_matches_parse` and add the tests 1 to 9 of
  decision 7. When a test fails, fix the cause in `src/v1/parse.rs` or `src/v1/constraint/`.
  Verify that `cargo test -p oscal-bindings --lib --locked v1::parse` passes 42 tests.
- [x] 2.3 Run `cargo test -p oscal-bindings --lib --locked v1::facade`, then `v1::serialize`,
  `v1::codec` and `v1::constraint` in the same form. When a test fails because its synthetic
  document fails the manifest, apply risk 1 of `design.md`. Verify that the four runs pass 21, 6,
  26 and 42 tests, and that the `v1::constraint` run reports 1 ignored test.
- [x] 2.4 Write the rustdoc of decision 8, item 2: the module doc and the function doc of `parse`
  in `src/v1/parse.rs` state the constraint step, the doc of `is_valid` names the `max-depth`
  limit, the module doc of `src/v1.rs` names `is_valid`, and `src/lib.rs` names the validity
  check. Write the `docs/limits.md` change of decision 8, item 1. Verify that
  `cargo doc -p oscal-bindings --no-deps --locked` exits 0 and prints no warning, and that
  `grep -c 'is_valid' docs/limits.md` prints 2.
- [x] 2.5 Add the entry of `is_valid` of decision 6 to `operations` of
  `openspec/traceability.json`. In `xtask/src/surface/tests.rs`, change `PUBLIC_OPERATIONS` to
  `[&str; 23]`, insert `"oscal_bindings::v1::is_valid",` after
  `"oscal_bindings::v1::parse_system_security_plan",`, and add the line
  `pub fn oscal_bindings::v1::is_valid` to the `listing` string of
  `current_operations_cover_their_items`, after the `parse_system_security_plan` line. Write the `AGENTS.md` and `DEVELOPING.md` changes of decision 8,
  item 4. Verify that `mise run surface` exits 0, and that `git diff AGENTS.md` changes no line
  between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 3. The corpus cases with expected constraints

- [x] 3.1 Add `constraints` to `src/v1/corpus/input.rs` and the comparison of decision 5 to
  `src/v1/corpus/parse.rs`, with `expected-constraints` in `ADAPTER.expected`. Make the
  `src/v1/corpus/tests.rs` changes of decision 7. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::constraint_reader_rejects_malformed_members`,
  `... v1::corpus::tests::parse_adapter_reports_mismatches` and
  `... v1::corpus::tests::adapters_follow_the_operation_order` each pass 1 test.
- [x] 3.2 Remove from `conformance/expected-failures.txt` each line that ends with
  `not run: the adapter of parse does not support expected-constraints` (decision 6). Verify that
  `grep -c 'does not support expected-constraints' conformance/expected-failures.txt` prints 0,
  and that `grep -c -v '^\s*\(#\|$\)' conformance/expected-failures.txt` prints 281.
- [x] 3.3 Run `cargo xtask requirements`. Run `cargo test -p oscal-bindings --lib --locked
  v1::corpus` with its output in `corpus.log`. When a case fails, fix the cause in `src/v1/`
  (decision 6) and run the test again. When the only failure is the out-of-date `corpus` member,
  run `mise run check-binding --write --results target/corpus-results.json`, then run the test
  again with its output in `corpus.log`. Verify that the last run passes 31 tests and reports 1
  ignored test, and that `jq '.corpus.expected | length' openspec/traceability.json` prints 281
  and `jq '.corpus.failed | length' openspec/traceability.json` prints 0.
- [x] 3.4 Run `mise run check-binding --write`. Verify that
  `jq -r '.requirements["ERR-002"], .requirements["PRS-015"], .requirements["PRS-029"]' openspec/traceability.json`
  prints `implemented` three times, that `jq -r .badge openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 48% implemented | 100% pass (281 expected failures)`, and that
  `docs/conformance.md` has the headings `### implemented (76)` and `### not-implemented (81)`
  and the line `3. Expected failures: 281`. Verify that `mise run check-binding` prints
  `binding check: ok`, and that `cargo test -p xtask --test record --locked` passes.
- [x] 3.5 Write the `README.md` change of decision 8, item 3. Verify that
  `grep -c '281 expected failures' README.md` prints 1, that `grep -c '521' README.md` prints 0,
  and that `grep -c 'is_valid' README.md` prints at least 1.

## 4. Integration checks

- [ ] 4.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::parse` passes 42 tests. Verify that
  `openspec validate apply-constraint-manifest --strict` exits 0, and that
  `cargo test --workspace --locked` exits 0 (the command of CI).
