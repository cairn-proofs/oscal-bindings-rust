# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Decision numbers and test numbers refer to `design.md`. Write each
log file of a long command to `openspec/changes/apply-7-constraint-kinds/.kiro/workflow-output/`.
Each new source file starts with the license header of the other files of `src/`.

## 1. Setup

- [x] 1.1 Run `mise run archive`. Verify that it exits 0 and that the file of
  `OSCAL_SPECS_ARCHIVE` exists.

## 2. Queries on an array that holds one node

- [x] 2.1 Add `Query::select_in` to `src/v1/query.rs` and `select_union_in` to `src/v1/query.rs`
  and `src/v1/query/eval.rs`, with the virtual array of decision 4. Change `apply_segments` so
  that `select` and `select_in` share its loop. Name the two functions in the module doc comment
  of `query.rs`. Add the 3 tests of `src/v1/query/tests.rs` of decision 11. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::query` passes 36 tests and reports 1 ignored
  test, and that `cargo build --workspace --locked` exits 0 and prints no warning.

## 3. The constraint check

- [x] 3.1 Write `src/v1/constraint.rs` with a module doc comment and the items of decision 1, and
  `src/v1/constraint/load.rs` with `load`, the reason constants and the rules of decision 2. Add
  the declaration of `constraint` and the new reason of the attribute of `query` to `src/v1.rs`
  (decision 1). Write `src/v1/constraint/tests.rs` with a module doc comment, the helper of the
  synthetic manifest, and the tests 1 to 3 of decision 11. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::constraint` passes 3 tests.
- [x] 3.2 Write `src/v1/constraint/nodes.rs` (the context and target nodes of decision 4),
  `src/v1/constraint/key.rs` (decision 5) and `src/v1/constraint/kinds.rs` (decisions 3 and 6 to
  8), and `Manifest::context_nodes` and `Manifest::check` (decision 9). Add `merge_unique` to `nodes.rs` (decision 4). Add the tests 4 to 7, 9 to
  12, 16, 17, 21, 23, 25 to 28, 30 to 34 and 38 of decision 11 to `src/v1/constraint/tests.rs`.
  Verify that `cargo test -p oscal-bindings --lib --locked v1::constraint` passes 25 tests, that
  `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo clippy -p oscal-bindings --all-targets --locked -- -D warnings` exits 0.
- [x] 3.3 Add the layout lines and the new text of the line of `src/v1/query.rs` of decision 12,
  item 1.1, to `DEVELOPING.md`, and the rows and the role change of decision 12, item 2, to the
  table "Where code lives" of `AGENTS.md`. Verify that each path of the layout block of
  `DEVELOPING.md` that starts with `src/v1/constraint` exists in the working tree, and that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`.
- [x] 3.4 Add the archive tests 8, 13 to 15, 18 to 20, 22, 24 and 29 of decision 11 to
  `src/v1/constraint/tests.rs`. Test 18 has the doc comment line `/// spec: CNS-024.01`. When a
  test fails, fix the cause in `src/v1/constraint/` or `src/v1/query/`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::constraint` passes 35 tests.
- [x] 3.5 Add the corpus tests 35 and 36 of decision 11 to `src/v1/constraint/tests.rs`. Run
  `cargo test -p oscal-bindings --lib --locked v1::constraint::tests::corpus` with its output in
  `corpus-constraints.log`. When a case differs, fix the cause in `src/v1/constraint/` or
  `src/v1/query/`, and run the command again. Do not change `conformance/expected-failures.txt`.
  Verify that the last run passes 2 tests, and that
  `cargo test -p oscal-bindings --lib --locked v1::constraint` passes 37 tests.
- [x] 3.6 Add the ignored benchmark `check_time_grows_linearly` (test 37 of decision 11) to
  `src/v1/constraint/tests.rs`, and the command line and the sentences of decision 12, items 1.2
  and 1.3, to `DEVELOPING.md`. Run
  `cargo test --release -p oscal-bindings --lib --locked -- --ignored check_time_grows_linearly --nocapture`
  with its output in `check-benchmark.log`. When the test fails, fix the cause in
  `src/v1/constraint/` or `src/v1/query/`, and run the benchmark again. Verify that the last run
  exits 0, that `check-benchmark.log` holds one line with `MiB/s` for each of 10, 25 and 50 MiB
  and the line `test result: ok. 1 passed`, that
  `cargo test -p oscal-bindings --lib --locked v1::constraint` passes 37 tests and reports 1
  ignored test, and that `grep -c 'check_time_grows_linearly' DEVELOPING.md` prints 2.

## 4. The record and the checks

- [x] 4.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 13).
  Verify that
  `jq -r '.requirements | to_entries[] | select(.key | startswith("CNS-")) | "\(.key) \(.value)"' openspec/traceability.json`
  prints `implemented` for CNS-006, CNS-007, CNS-008, CNS-010 to CNS-017 and CNS-023 to CNS-026,
  and `not-implemented` for CNS-018 and CNS-027 to CNS-030. Verify that `jq -r .badge
  openspec/traceability.json` prints
  `0.14.0+oscal.1.2.3 | 46% implemented | 100% pass (521 expected failures)`, that
  `docs/conformance.md` has the headings `### implemented (73)` and `### not-implemented (84)`,
  and that `git diff --exit-code docs/limits.md conformance/` exits 0. Verify that
  `git diff openspec/traceability.json` changes only the 15 CNS status lines and the `badge` line,
  that `mise run check-binding` prints `binding check: ok`, and that
  `cargo test -p xtask --lib --locked requirements::tests` and
  `cargo test -p xtask --test record --locked` pass.
- [x] 4.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `mise run headers` and `mise run surface` each exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::constraint` passes 37 tests and
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::query` passes 36 tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that
  `openspec validate apply-7-constraint-kinds --strict` exits 0.
