# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/imports-reference-resolution/.kiro/workflow-output/`.
Each new source file starts with the license header of the other files in `src/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The digest dependencies

- [x] 2.1 Add `sha2 = { version = "0.11", default-features = false }` and
  `sha3 = { version = "0.12", default-features = false }` to `[dependencies]` in `Cargo.toml`
  (decision 9). Run `cargo build --workspace` to update `Cargo.lock`, and
  `cargo update --manifest-path fuzz/Cargo.toml -p oscal-bindings` to update `fuzz/Cargo.lock`.
  Verify that `grep -c '^name = "sha2"' Cargo.lock` and `grep -c '^name = "sha3"' Cargo.lock` each
  print 1, that `grep -c '^name = "sha3"' fuzz/Cargo.lock` prints 1, that
  `cargo metadata --manifest-path fuzz/Cargo.toml --locked --format-version 1 > /dev/null` exits
  0, and that `cargo deny check` exits 0.

## 3. Reference resolution and the base64 decoder

- [x] 3.1 Add `resolve` and `remove_dot_segments` of decision 3 to `src/v1/datatype/uri.rs`, each
  with a rustdoc comment and the attribute
  `#[expect(dead_code, reason = "resolve_import of the next task group uses it")]`. Add the tests
  `resolve_gives_the_rfc_3986_examples`, `resolve_without_a_base` and
  `remove_dot_segments_of_section_5_2_4` of decision 12, other tests, item 1, to its `tests`
  module. Verify that `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::datatype::uri` reports 0 failed and names the
  three tests as `ok`.
- [x] 3.2 Add `decode` of decision 5, item 4, to `src/v1/datatype/base64.rs`, with a rustdoc comment
  and the attribute of task 3.1. Change `mod base64;` to `pub(crate) mod base64;` in
  `src/v1/datatype.rs`. Add the test `decode_gives_the_rfc_4648_vectors` of decision 12, other
  tests, item 2. Verify that `cargo build --workspace --locked` exits 0 and prints no warning, and
  that `cargo test -p oscal-bindings --lib --locked v1::datatype::base64` reports 0 failed and
  names `decode_gives_the_rfc_4648_vectors` as `ok`.

## 4. The resolve operation

- [x] 4.1 Add `src/v1/resolve.rs` with the public items of decision 1 and the pipeline of
  decisions 2 and 4 to 8, each public item with a rustdoc comment that states its inputs, its
  result and each error of decision 7. Declare `mod resolve;` in `src/v1.rs` and add
  `pub use resolve::{ImportReference, ResolvedImport, Resolver, ResolverError, Retrieved, resolve_import};`.
  Remove the two `expect(dead_code)` attributes of tasks 3.1 and 3.2. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning, that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that `grep -c 'expect(dead_code' src/v1/datatype/uri.rs src/v1/datatype/base64.rs`
  prints 0 for each file.
- [x] 4.2 Add `src/v1/resolve/tests.rs` with the tests 1 to 50 of decision 12, and declare it in
  `src/v1/resolve.rs` with `#[cfg(test)] mod tests;`. When a test fails, fix the cause in
  `src/v1/resolve.rs`, `src/v1/datatype/uri.rs` or `src/v1/datatype/base64.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::resolve` passes 50 tests and reports 0 failed,
  and that
  `grep -o '\(REF\|ERR\)-[0-9]\{3\}\.[0-9][0-9]' src/v1/resolve/tests.rs | sort -u | grep -c .`
  prints 56.
- [x] 4.3 Write the module docs of decision 11, item 4, in `src/lib.rs` and `src/v1.rs`, and the
  `docs/limits.md` change of decision 11, item 5. Verify that
  `cargo doc -p oscal-bindings --no-deps --locked` exits 0 and prints no warning, that
  `grep -c 'resolve_import' src/lib.rs` and `grep -c 'resolve_import' src/v1.rs` each print 1 or
  more, and that `grep -c 'resolve_import' docs/limits.md` prints 2 or more.
- [x] 4.4 Add the six `operations` entries of decision 11, item 1, to
  `openspec/traceability.json`. Make the `xtask/src/surface/tests.rs` change of decision 11, item
  3. Verify that `mise run surface` exits 0, that
  `jq '.operations | length' openspec/traceability.json` prints 47, and that
  `cargo test -p xtask --lib --locked surface` reports 0 failed.
- [x] 4.5 Write the `deny.toml`, `.agents/summary/dependencies.md`, `AGENTS.md` and
  `DEVELOPING.md` changes of decision 11, items 7 to 10. Verify that `grep -c 'sha3' deny.toml`
  and `grep -c 'sha3' .agents/summary/dependencies.md` each print 1 or more, that
  `grep -c 'src/v1/resolve' AGENTS.md` and `grep -c 'src/v1/resolve' DEVELOPING.md` each print 2
  or more, that `grep -c 'corpus/resolve_import.rs' AGENTS.md` and the same command on
  `DEVELOPING.md` each print 1, and that `git diff AGENTS.md` changes no line between
  `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 5. The corpus cases of resolve-import

- [x] 5.1 Add the readers of decision 10 to `src/v1/corpus/input.rs`. Add the module
  `src/v1/corpus/resolve_import.rs`, declare it in `src/v1/corpus.rs`, and add its entry to
  `ADAPTERS` after `facade`. Name the new adapter in the doc comment of `ADAPTERS`. Make the
  `src/v1/corpus/tests.rs` changes of decision 12, other tests, item 3. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::adapters_follow_the_operation_order`
  and
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::resolve_import_adapter_reports_mismatches`
  each pass 1 test.
- [x] 5.2 Remove from `conformance/expected-failures.txt` the 49 lines with the reason
  `not run: no adapter for resolve-import`. Keep the 3 `resolve-import` lines with the reason
  `not run: the binding offers no YAML`. Verify that
  `grep -c 'no adapter for resolve-import' conformance/expected-failures.txt` prints 0, that
  `grep -c '^resolve-import/' conformance/expected-failures.txt` prints 3, and that
  `grep -c -v '^\s*\(#\|$\)' conformance/expected-failures.txt` prints 186.
- [x] 5.3 Run `cargo xtask requirements`. Run
  `cargo test -p oscal-bindings --lib --locked v1::corpus` with its output in `corpus.log`. When a
  case fails, fix the cause in `src/v1/` and run the test again. When the only failure is the
  out-of-date `corpus` member, run
  `mise run check-binding --write --results target/corpus-results.json`, then run the test again
  with its output in `corpus.log`. Verify that the last run reports 0 failed, that
  `jq '.corpus.expected | length' openspec/traceability.json` prints 186, and that
  `jq '.corpus.failed | length' openspec/traceability.json` prints 0.
- [x] 5.4 Run `mise run check-binding --write`. Verify that
  `jq -r '.requirements["REF-001","REF-002","REF-003","REF-004","REF-005","REF-006","REF-007","REF-008","REF-009","REF-010","REF-013","REF-014"]' openspec/traceability.json`
  prints `implemented` 12 times, that `jq -r '.requirements["REF-012"]' openspec/traceability.json`
  prints `not-offered`, that `jq -r .badge openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 65% implemented | 100% pass (186 expected failures)`, and that
  `docs/conformance.md` has the headings `### implemented (103)`, `### not-implemented (54)` and
  `### not-offered (22)` and the line `3. Expected failures: 186`. Verify that
  `mise run check-binding` exits 0, and that `cargo test -p xtask --test record --locked` passes.
- [x] 5.5 Write the `README.md` changes of decision 11, item 6. Verify that
  `grep -c '186 expected failures' README.md` prints 1, that `grep -c '235' README.md` prints 0,
  that `grep -c 'three dependencies' README.md` prints 0, and that
  `grep -c 'resolve_import' README.md` and `grep -c 'resolve-import' README.md` each print 1 or
  more.

## 6. Integration checks

- [x] 6.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::resolve` passes 55 tests. Verify that
  `openspec validate imports-reference-resolution --strict` exits 0.
