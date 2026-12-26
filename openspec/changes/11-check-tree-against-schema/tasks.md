# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when the archive file does not
exist. Decision numbers and test numbers refer to `design.md`. Write each log file of a long
command to `openspec/changes/11-check-tree-against-schema/.kiro/workflow-output/`.

## 1. The vendored requirement index

- [x] 1.1 In `xtask/src/lib.rs`, add `openspec/requirements.json` as the fourth path of
  `VENDORED`, make the test helper `archive_bytes` iterate `VERSION` and each path of `VENDORED`,
  and change the doc comments of `archive_bytes` and `mismatches` (decision 2). Run
  `cargo xtask vendor`. Verify that `git status --short data/` lists only
  `data/openspec/`, that `cargo test -p xtask --lib --locked` and
  `cargo test -p xtask --test cli --locked` pass, and that
  `cargo test -p oscal-bindings --test pin --locked` passes with 3 tests.
- [x] 1.2 Add `data/openspec/requirements.json` to the path list of the step "Check the package
  contents" of the job `lint` in `.github/workflows/ci.yml`. Verify that
  `cargo package --list --locked --allow-dirty -p oscal-bindings` prints the line
  `data/openspec/requirements.json` and the three other paths of that step.

## 2. The number keywords and the departure index

- [x] 2.1 Write `src/v1/schema.rs` with a module doc comment and `mod number;`, and write
  `src/v1/schema/number.rs` with `is_integer` and `compare` (decision 10) and tests 1 to 3 of
  decision 13 in an inline `mod tests`. Add the declaration of decision 1 to `src/v1.rs`. Verify
  that `cargo test -p oscal-bindings --lib --locked v1::schema` passes with 3 tests, and that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 2.2 Add the three constants of decision 2, `mod departure;`,
  `pub(crate) use departure::Departures;` and `#[cfg(test)] mod tests;` to `src/v1/schema.rs`.
  Write `src/v1/schema/departure.rs` with `Departures`, `IndexError` and its `Display`,
  `from_index`, `first` and `vendored` (decisions 2 and 8), and tests 4 to 6 of decision 13 in an
  inline `mod tests`. Remove the `cfg_attr(..., expect(unused_imports, ...))` attribute of
  `pub(crate) use read::read;` in `src/v1/json.rs` (decision 1). Write `src/v1/schema/tests.rs`
  with a module doc comment and test 43. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::schema` passes with 7 tests, and that
  `cargo build --workspace --locked` exits 0 and prints no warning.

## 3. The compiled schema and the walk

- [x] 3.1 Write `src/v1/schema/compile.rs` with `Schema::compile` and the compile errors of
  decision 3, and tests 7 to 9 of decision 13 in an inline `mod tests`. Write
  `src/v1/schema/check.rs` with `Schema::check` and the walk of decisions 4 to 9. Add `Schema`,
  `DocumentType`, `CompileError`, `NO_DOCUMENT_TYPE`, `REQUIRED_FLAGS`, `vendored` and `check`
  to `src/v1/schema.rs` (decision 1). Add tests 10 to 18, 33 to 35 and 37 to 41 to
  `src/v1/schema/tests.rs`. Verify that `cargo test -p oscal-bindings --lib --locked v1::schema`
  passes with 27 tests, and that `cargo build --workspace --locked` exits 0 and prints no
  warning.
- [x] 3.2 Add tests 19 to 32, 36 and 45 to 48 of decision 13 to `src/v1/schema/tests.rs`. When a test
  fails, fix the cause in `src/v1/schema/check.rs` or `src/v1/schema/departure.rs`, so that the
  result is the result that decisions 7 and 8 state. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::schema` passes with 46 tests, and that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 3.3 Add tests 42 and 44 of decision 13 to `src/v1/schema/tests.rs`. When test 42 fails,
  fix the cause in `src/v1/schema/compile.rs` or `src/v1/schema/check.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::schema` passes with 48 tests, and that
  `grep -c '#\[test\]' src/v1/schema/tests.rs` prints 39.

## 4. The benchmark

- [x] 4.1 Write `xtask/src/alloc.rs` with `Counting`, `live`, `peak`, `reset_peak` and the test
  `counting_tracks_live_and_peak_bytes`, and add `pub mod alloc;` to `xtask/src/lib.rs`
  (decision 14, item 1). Verify that `cargo test -p xtask --lib --locked alloc` passes with 1
  test, and that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 4.2 Add the global allocator and the ignored test `check_time_and_memory_grow_linearly`
  to `src/v1/schema/tests.rs` (decision 14, items 2 and 3). Run
  `cargo test --release -p oscal-bindings --lib -- --ignored check_time_and_memory_grow_linearly --nocapture --test-threads=1`
  with its output in `schema-benchmark.log`. Verify that the run exits 0, that the log holds one
  line with the time and the peak bytes for each of 10, 25 and 50 MiB, that
  `cargo test -p oscal-bindings --lib --locked v1::schema` passes with 48 tests and reports 1
  ignored test, and that `grep -c '#\[test\]' src/v1/schema/tests.rs` prints 40.

## 5. Documentation

- [x] 5.1 Update `DEVELOPING.md`, `AGENTS.md` and `docs/limits.md` as decision 16 states. Verify
  that each path in the layout block of `DEVELOPING.md` exists in the working tree, that
  `grep -c 'check_time_and_memory_grow_linearly' DEVELOPING.md` prints 2, that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`, and that
  `cargo test -p oscal-bindings --lib --locked v1::json::tests::limits_md_lists_each_limit`
  passes.

## 6. The record and the checks

- [x] 6.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 17).
  Verify that
  `git diff --exit-code openspec/traceability.json docs/conformance.md conformance/` exits 0, so
  that the nine requirements stay `not-implemented` and `badge` is still
  `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. Verify that
  `grep -rnE 'spec:|(prs|err)_[0-9]{3}' src/v1/schema` prints nothing, that
  `mise run check-binding` prints `binding check: ok`, and that
  `cargo test -p xtask --lib --locked requirements::tests` and
  `cargo test -p xtask --test record --locked` pass.
- [x] 6.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check` and
  `mise run surface` each exit 0. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that `cargo +1.85 build --workspace --locked` exits 0 and
  prints no warning, and that `cargo +1.85 test -p oscal-bindings --lib --locked v1::schema`
  passes with 48 tests. Verify that `openspec validate 11-check-tree-against-schema --strict`
  exits 0.
