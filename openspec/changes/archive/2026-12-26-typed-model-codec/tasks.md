# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/typed-model-codec/.kiro/workflow-output/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. The number types

- [x] 2.1 Make `is_integer` and `compare` of `src/v1/schema/number.rs` `pub(crate)`, and add
  `pub(crate) use number::{compare, is_integer};` to `src/v1/schema.rs` (decision 4).
- [x] 2.2 Change the scalar table of `xtask/src/generate.rs` as decision 4 states: the three
  integer types hold `String`, `Inner` keeps only `String` and `Bool`, `Check::Integer` replaces
  `Check::Positive` and the `Check::None` of the integer types, and the generator writes the
  checks and messages of decision 4 and fails for a different `minimum`. Add test 19 of
  decision 8 to `xtask/src/generate/tests.rs`, and update the small schema and the expected text
  of the existing generator tests. Run `cargo xtask gen`. Change
  `scalar_constructors_apply_the_datatype_rules` and
  `scalar_constructor_errors_name_the_definition_and_reason` in `src/v1/model/tests.rs` to the
  text form (decision 8). Verify that `cargo xtask gen --check` prints
  `gen --check: ok (3 files)`, that `cargo test -p xtask --lib --locked generate` passes with 22
  tests, that `cargo test -p oscal-bindings --lib --locked v1::model` passes with 8 tests,
  that `grep -c 'u64\|i64' src/v1/model/scalar.rs` prints 0, and that `cargo build --workspace --locked`
  exits 0 and prints no warning.

## 3. The codec and its generator

- [x] 3.1 Make `write_escaped` of `src/v1/json/canonical.rs` `pub(crate)`. Write `src/v1/codec.rs`
  with a module doc comment and the items of decision 1: the traits `Decode` and `Encode`, the
  entry functions `decode`, `encode_text` and `encode_bytes`, `INTERNAL`, the decode helpers and
  errors of decisions 2 and 5, the `Writer` and `Object` of decision 3, and the `bool` impls.
  Add the declaration of decision 1 to `src/v1.rs`. Write `src/v1/codec/tests.rs` with a module
  doc comment and test 16 of decision 8. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::codec` passes with 1 test and that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 3.2 Add the renderer of `codec.rs` to `xtask/src/generate.rs` (decision 2), set `OUTPUT`
  and the two result texts of decision 6, and update the texts of fact 11 in
  `xtask/src/generate/tests.rs` and `xtask/tests/cli.rs`. Add test 17 of decision 8. In
  `src/v1/model.rs`, declare `#[rustfmt::skip] mod codec;` and make `keys` test-only (decision
  6). Run `cargo xtask gen`. Verify that it prints `wrote 4 files (259 types)`, that
  `cargo xtask gen --check` prints `gen --check: ok (4 files)`, that
  `cargo test -p xtask --lib --locked generate` passes with 23 tests, that
  `cargo test -p xtask --test cli --locked` passes, that
  `grep -c 'unwrap\|expect(\|unreachable!\|panic!' src/v1/model/codec.rs` prints 0, and that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 3.3 Make the documentation changes of decision 9 in `DEVELOPING.md` and in the table
  "Where code lives" of `AGENTS.md`. Verify that each path in the layout block of
  `DEVELOPING.md` exists in the working tree, and that `git diff AGENTS.md` changes no line
  between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 4. The behavior tests of the codec

- [x] 4.1 Add tests 1, 3 and 5 to 12 of decision 8 to `src/v1/codec/tests.rs`, with the
  catalog helper of decision 8. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::codec` passes with 11 tests. When a test fails,
  fix the cause in `src/v1/codec.rs` or in the generator, run `cargo xtask gen`, and run the
  tests again.
- [x] 4.2 Add the archive tests 2, 4, 13, 14 and 15 of decision 8 to `src/v1/codec/tests.rs`.
  Test 15 builds the catalog of 62 nested part levels in the same way as
  `deepest_catalog_checks_on_a_small_stack` in `src/v1/schema/tests.rs`. Run
  `cargo test -p oscal-bindings --lib --locked v1::codec` with its output in `codec-tests.log`.
  When a test fails, fix the cause in `src/v1/codec.rs`, in the generator (then run
  `cargo xtask gen`) or, for a valid corpus document that the schema check rejects, in
  `src/v1/schema/` (risk 3), and run the tests again. Verify that the last run passes with 16
  tests, that `cargo test -p oscal-bindings --lib --locked v1::schema` passes, and that
  `cargo xtask gen --check` prints `gen --check: ok (4 files)`.

## 5. The record and the checks

- [x] 5.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 10).
  Verify that
  `git diff --exit-code openspec/traceability.json docs/conformance.md docs/limits.md conformance/`
  exits 0, so that PRS-009, SER-001 and SER-005 stay `not-implemented` and `badge` is still
  `0.14.0+oscal.1.2.3 | 13% implemented | 100% pass (632 expected failures)`. Verify that
  `grep -rn 'spec:' src/v1/codec src/v1/codec.rs` prints nothing, that
  `grep -rnE 'fn [a-z_]*(prs|ser)_?[0-9]{3}' src/v1/codec` prints nothing, that
  `mise run check-binding` prints `binding check: ok`, and that
  `cargo test -p xtask --test record --locked` passes.
- [x] 5.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::codec` passes with 16 tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that `openspec validate typed-model-codec --strict`
  exits 0.
