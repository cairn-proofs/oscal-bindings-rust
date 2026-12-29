# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/back-matter-builders/.kiro/workflow-output/`.
Each new source file starts with the license header of the other files in `src/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The random source and UUID version 4

- [x] 2.1 Add `getrandom = "0.4.4"` to `[dependencies]` in `Cargo.toml` (decision 5). Run
  `cargo build --workspace` to add the package to `Cargo.lock`, and
  `cargo update --manifest-path fuzz/Cargo.toml -p oscal-bindings` to add the dependency of the
  root crate to `fuzz/Cargo.lock`. Verify that `grep -c '^name = "getrandom"' Cargo.lock` prints 1,
  that the `version` line after it starts with `0.4.`, that `git diff fuzz/Cargo.lock` adds only
  the line ` "getrandom",` to the dependencies of `oscal-bindings`, and that `cargo deny check`
  exits 0.
- [x] 2.2 Add `Uuid::v4` of decision 5 to `src/v1/uuid.rs`, with a rustdoc comment, and the test
  `v4_sets_the_version_and_the_variant` of decision 9, other tests, item 1. Keep the
  `expect(dead_code)` attribute of `mod uuid` in this task. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::uuid` reports 0 failed and names
  `v4_sets_the_version_and_the_variant` as `ok`.

## 3. The builders

- [x] 3.1 Add the crate-private function `element::check` of decision 3, item 4, to
  `src/v1/element.rs`, and make `validate_element` call it after the read. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::element` passes 28 tests and reports 0 failed.
- [x] 3.2 Add `src/v1/builder.rs` with `HashBuilder`, `RlinkBuilder`, `ResourceBuilder`, `DocumentIdInput` and
  `finish` of decisions 1 to 5, each public item with a rustdoc comment that states its inputs,
  its result and each error of decision 4. Declare `mod builder;` in `src/v1.rs` and add
  `pub use builder::{DocumentIdInput, HashBuilder, ResourceBuilder, RlinkBuilder};`. Make the two attribute changes
  of decision 5 in `src/v1.rs` and `src/v1/uuid.rs`. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::uuid` reports 0 failed.
- [x] 3.3 Add `src/v1/builder/tests.rs` with the tests 1 to 24 of decision 9, and declare it in
  `src/v1/builder.rs` with `#[cfg(test)] mod tests;`. When a test fails, fix the cause in
  `src/v1/builder.rs`, `src/v1/element.rs` or `src/v1/uuid.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::builder` passes 24 tests and reports 0 failed,
  and that
  `grep -o '\(BMB\|ERR\|PRS\)-[0-9]\{3\}\.[0-9][0-9]' src/v1/builder/tests.rs | sort -u | grep -c .`
  prints 19.
- [x] 3.4 Write the module docs of decision 8, item 4, in `src/lib.rs` and `src/v1.rs`, and the
  `docs/limits.md` change of decision 8, item 5. Verify that
  `cargo doc -p oscal-bindings --no-deps --locked` exits 0 and prints no warning, that
  `grep -c 'HashBuilder' src/lib.rs` and `grep -c 'HashBuilder' src/v1.rs` each print 1 or more,
  and that `grep -c 'ResourceBuilder' docs/limits.md` prints 1 or more.
- [x] 3.5 Add the four `operations` entries of decision 8, item 1, to
  `openspec/traceability.json`. Make the `xtask/src/surface/tests.rs` change of decision 8, item
  3. Verify that `mise run surface` exits 0, that
  `jq '.operations | length' openspec/traceability.json` prints 41, and that
  `cargo test -p xtask --lib --locked surface` reports 0 failed.
- [x] 3.6 Write the `deny.toml`, `.agents/summary/dependencies.md`, `AGENTS.md` and
  `DEVELOPING.md` changes of decision 8, items 7 to 10. Verify that
  `grep -c 'getrandom' deny.toml` and `grep -c 'getrandom' .agents/summary/dependencies.md` each
  print 1 or more, that `grep -c 'src/v1/builder' AGENTS.md` and
  `grep -c 'src/v1/builder' DEVELOPING.md` each print 2 or more, that
  `grep -c 'corpus/build_resource.rs\|corpus/build_hash.rs\|corpus/build_rlink.rs' AGENTS.md` and
  the same command on `DEVELOPING.md` each print 3, and that `git diff AGENTS.md` changes no line
  between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 4. The corpus cases of the builders

- [x] 4.1 Add the readers of decision 7 to `src/v1/corpus/input.rs`. Add the modules
  `src/v1/corpus/build_resource.rs`, `src/v1/corpus/build_hash.rs` and
  `src/v1/corpus/build_rlink.rs`, declare them in `src/v1/corpus.rs`, and add their three entries
  to `ADAPTERS` in the order of decision 7. Name the new adapters in the doc comment of
  `ADAPTERS`. Make the `src/v1/corpus/tests.rs` changes of decision 9, other tests, item 3. Each builder adapter compares `expected-constraints` as decision 7, item 1, states. Verify
  that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::adapters_follow_the_operation_order`
  and
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::builder_adapters_report_mismatches`
  each pass 1 test.
- [x] 4.2 Remove from `conformance/expected-failures.txt` the 5 lines with the reason
  `not run: no adapter for build-hash`, the 4 lines with the reason
  `not run: no adapter for build-rlink` and the 9 lines with the reason
  `not run: no adapter for build-resource`. Verify that
  `grep -c 'no adapter for build-' conformance/expected-failures.txt` prints 0, and that
  `grep -c -v '^\s*\(#\|$\)' conformance/expected-failures.txt` prints 235.
- [x] 4.3 Run `cargo xtask requirements`. Run
  `cargo test -p oscal-bindings --lib --locked v1::corpus` with its output in `corpus.log`. When a
  case fails, fix the cause in `src/v1/` and run the test again. When the only failure is the
  out-of-date `corpus` member, run
  `mise run check-binding --write --results target/corpus-results.json`, then run the test again
  with its output in `corpus.log`. Verify that the last run reports 0 failed, that
  `jq '.corpus.expected | length' openspec/traceability.json` prints 235, and that
  `jq '.corpus.failed | length' openspec/traceability.json` prints 0.
- [x] 4.4 Run `mise run check-binding --write`. Verify that
  `jq -r '.requirements["BMB-001","BMB-002","BMB-003","BMB-004","ERR-013"]' openspec/traceability.json`
  prints `implemented` 5 times, that `jq -r .badge openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 57% implemented | 100% pass (235 expected failures)`, and that
  `docs/conformance.md` has the headings `### implemented (91)`, `### not-implemented (66)` and
  `### not-offered (22)` and the line `3. Expected failures: 235`. Verify that
  `mise run check-binding` exits 0, and that `cargo test -p xtask --test record --locked` passes.
- [x] 4.5 Write the `README.md` changes of decision 8, item 6. Verify that
  `grep -c '235 expected failures' README.md` prints 1, that `grep -c '253' README.md` prints 0,
  that `grep -c 'two dependencies' README.md` prints 0, and that `grep -c 'ResourceBuilder' README.md`
  and `grep -c 'build-resource' README.md` each print 1 or more.

## 5. Integration checks

- [ ] 5.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::builder` passes 24 tests. Verify that
  `openspec validate back-matter-builders --strict` exits 0.
