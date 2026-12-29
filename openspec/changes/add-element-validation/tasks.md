# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/add-element-validation/.kiro/workflow-output/`.
Each new source file starts with the license header of the other files in `src/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The element types of the compiled schema

- [x] 2.1 Add `ElementType`, the field `elements`, and the accessors `elements` and `element` of
  decision 3 to `src/v1/schema.rs`. Add `ElementSpec`, `element_type_name` and
  `compile_elements` of decision 3 to `src/v1/schema/compile.rs`, and call `compile_elements`
  after `compile_documents` in `Schema::compile`. Add the tests
  `element_type_names_are_kebab_case`, `element_types_follow_the_manifest` and
  `malformed_element_types_are_compile_errors` to the `tests` module of
  `src/v1/schema/compile.rs`, and the tests `sites_of_one_type_are_equal` and
  `vendored_element_types` to `src/v1/schema/tests.rs` (decision 10, other tests, items 1 and 2).
  Verify that `cargo test -p oscal-bindings --lib --locked v1::schema` reports 0 failed, and that
  its output names each of the five new tests as `ok`.

## 3. Element validation

- [x] 3.1 Add `select_document` and `Schema::check_element` of decision 4 to
  `src/v1/schema/check.rs`, and make `Schema::check` call `select_document`. Add `failure_entry`
  of decision 5, item 1, to `src/v1/parse.rs`, and make `constraint_entries` call it. Make the two
  attribute changes of decision 5, item 3, in `src/v1/constraint.rs`. Add `src/v1/element.rs` with
  `element_types`, `validate_element` and `ElementValidation` of decisions 1, 2 and 6, each public
  item with a rustdoc comment that states its results and errors. Declare `mod element;` in
  `src/v1.rs` and add `pub use element::{ElementValidation, element_types, validate_element};`.
  Verify that `cargo build --workspace --locked` exits 0 and prints no warning, that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::parse`,
  `cargo test -p oscal-bindings --lib --locked v1::schema` and
  `cargo test -p oscal-bindings --lib --locked v1::constraint` each report 0 failed.
- [x] 3.2 Add `src/v1/element/tests.rs` with the tests 1 to 26 of decision 10, and declare it in
  `src/v1/element.rs` with `#[cfg(test)] mod tests;`. When a test fails, fix the cause in
  `src/v1/element.rs`, `src/v1/schema/` or `src/v1/constraint/`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::element` passes 26 tests and reports 0 failed,
  and that
  `grep -o '\(ELV\|ERR\|CNS\)-[0-9]\{3\}\.[0-9][0-9]' src/v1/element/tests.rs | sort -u | grep -c .`
  prints 23.
- [x] 3.3 Write the module docs of decision 11, item 4, in `src/lib.rs` and `src/v1.rs`. Write the
  `docs/limits.md` changes of decision 7. Verify that
  `cargo doc -p oscal-bindings --no-deps --locked` exits 0 and prints no warning, that
  `grep -c 'validate_element' docs/limits.md` prints 2 or more, and that
  `grep -c 'LimitExceeded' docs/limits.md` prints 1 or more.
- [x] 3.4 Add the three `operations` entries of decision 11, item 1, to
  `openspec/traceability.json`. Make the `xtask/src/surface/tests.rs` change of decision 11, item
  3. Verify that `mise run surface` exits 0, that
  `jq '.operations | length' openspec/traceability.json` prints 37, and that
  `cargo test -p xtask --lib --locked surface` reports 0 failed.
- [x] 3.5 Write the `AGENTS.md` and `DEVELOPING.md` changes of decision 11, items 6 and 7. Verify
  that `grep -c 'src/v1/element' AGENTS.md` and `grep -c 'src/v1/element' DEVELOPING.md` each print
  2 or more, that `grep -c 'corpus/validate_element.rs\|corpus/element_types.rs' AGENTS.md` and
  the same command on `DEVELOPING.md` each print 2, and that `git diff AGENTS.md` changes no line
  between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 4. The corpus cases of element validation

- [x] 4.1 Add `boolean` of decision 9 to `src/v1/corpus/input.rs`. Add the modules
  `src/v1/corpus/validate_element.rs` and `src/v1/corpus/element_types.rs`, declare them in
  `src/v1/corpus.rs`, and add their two entries to `ADAPTERS` in the order of decision 9. Name the
  new adapters in the doc comment of `ADAPTERS`. Make the `src/v1/corpus/tests.rs` changes of
  decision 10, other tests, item 3. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::adapters_follow_the_operation_order`
  and
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::element_adapters_report_mismatches`
  each pass 1 test.
- [x] 4.2 Remove from `conformance/expected-failures.txt` the 17 lines with the reason
  `not run: no adapter for validate-element` and the 1 line with the reason
  `not run: no adapter for element-types`. Verify that
  `grep -c 'no adapter for validate-element\|no adapter for element-types' conformance/expected-failures.txt`
  prints 0, and that `grep -c -v '^\s*\(#\|$\)' conformance/expected-failures.txt` prints 253.
- [x] 4.3 Run `cargo xtask requirements`. Run
  `cargo test -p oscal-bindings --lib --locked v1::corpus` with its output in `corpus.log`. When a
  case fails, fix the cause in `src/v1/` and run the test again. When the only failure is the
  out-of-date `corpus` member, run
  `mise run check-binding --write --results target/corpus-results.json`, then run the test again
  with its output in `corpus.log`. Verify that the last run reports 0 failed, that
  `jq '.corpus.expected | length' openspec/traceability.json` prints 253, and that
  `jq '.corpus.failed | length' openspec/traceability.json` prints 0.
- [x] 4.4 Run `mise run check-binding --write`. Verify that
  `jq -r '.requirements["CNS-018","ELV-001","ELV-002","ELV-003","ELV-004","ELV-005","ELV-006","ERR-011"]' openspec/traceability.json`
  prints `implemented` 8 times, that `jq -r .badge openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 54% implemented | 100% pass (253 expected failures)`, and that
  `docs/conformance.md` has the headings `### implemented (86)` and `### not-implemented (71)` and
  the line `3. Expected failures: 253`. Verify that `mise run check-binding` prints
  `binding check: ok`, and that `cargo test -p xtask --test record --locked` passes.
- [x] 4.5 Write the `README.md` change of decision 11, item 5. Verify that
  `grep -c '253 expected failures' README.md` prints 1, that `grep -c '271' README.md` prints 0,
  that `grep -c 'It does not validate a standalone element yet' README.md` prints 0, and that
  `grep -c 'validate_element' README.md` prints 1 or more.

## 5. Integration checks

- [ ] 5.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::element` passes 26 tests. Verify that
  `openspec validate add-element-validation --strict` exits 0.
