# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers and test numbers refer to `design.md`. Write each log file of a long command to
`openspec/changes/10-generate-typed-models-from-naming-manifest/.kiro/workflow-output/`.

## 1. The compile time before the change

- [x] 1.1 Before any code change, run `cargo clean -p oscal-bindings`, then
  `/usr/bin/time -p cargo build -p oscal-bindings --locked`, then `cargo clean -p oscal-bindings`,
  then `/usr/bin/time -p cargo build -p oscal-bindings --release --locked`, with the output in
  `compile-time-before.log`. Add the output of `rustc --version` and of
  `sysctl -n machdep.cpu.brand_string` to the log. Verify that the log holds two `real` lines,
  the `rustc` version and the CPU name.

## 2. The generator

- [x] 2.1 Write `xtask/src/generate.rs` with a module doc, `MODEL_DIR`, `OUTPUT`, `generate`,
  `write` and `check` (decisions 1, 3, 4, 5, 6, 8 and 10), add `pub mod generate;` to
  `xtask/src/lib.rs`, and write `xtask/src/generate/tests.rs` with tests 8 to 14 of decision 11.
  Verify that `cargo test -p xtask --lib --locked generate::tests` passes with 7 tests, and that
  `cargo clippy -p xtask --all-targets --locked -- -D warnings` exits 0.
- [x] 2.2 Add the arms `gen` and `gen --check` and the two usage lines to `xtask/src/main.rs`, and
  name the subcommand in its module doc (decision 1). Verify that `cargo xtask` and
  `cargo xtask gen --all` each exit with code 2 and print the line `cargo xtask gen --check`.

## 3. The model

- [x] 3.1 Make `is_json_number` of `src/v1/json/read.rs` `pub(crate)` and add
  `pub(crate) use read::is_json_number;` to `src/v1/json.rs` (decision 4). Write
  `src/v1/model.rs` as decision 2 states, with `#[cfg(test)] mod tests;` and an empty
  `src/v1/model/tests.rs` that holds only a module doc. Add `pub mod model;` to `src/v1.rs` and name
  the model in its module doc. Run `cargo xtask gen`. Verify that it prints
  `wrote 3 files (259 types)`, that `src/v1/model/` holds `keys.rs`, `scalar.rs`, `types.rs` and
  `tests.rs`, and that `cargo xtask gen --check` prints `gen --check: ok (3 files)`.
- [x] 3.2 Verify that `cargo build --workspace --locked` exits 0 and prints no warning. When it
  reports `unfulfilled_lint_expectations`, remove the attribute that it names (decision 12) and
  build again. Verify that `cargo fmt --all --check` exits 0, and that
  `cargo clippy --workspace --all-targets --locked -- -D warnings` exits 0. For each clippy lint
  in a generated file other than the two of decision 2, change the generator output, run
  `cargo xtask gen`, and run clippy again. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning.
- [x] 3.3 Add tests 15 and 16 of decision 11 to `xtask/src/generate/tests.rs`. Verify that
  `cargo test -p xtask --lib --locked generate::tests` passes with 9 tests.
- [x] 3.4 Write tests 1 to 7 of decision 11 in `src/v1/model/tests.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::model` passes with 7 tests, and that
  `grep -c '#\[test\]' src/v1/model/tests.rs` prints 7.
- [x] 3.5 Run `cargo doc -p oscal-bindings --no-deps --locked` with the output in `doc.log`.
  Verify that `grep -c 'src/v1/model/' doc.log` prints 0, so no rustdoc warning names a generated
  file (decision 8).
- [x] 3.6 Verify that `cargo +1.85 build --workspace --locked` exits 0 and prints no warning, and
  that `cargo +1.85 test -p oscal-bindings --lib --locked v1::model` passes with 7 tests.

## 4. CI and the documentation

- [x] 4.1 Add the step `- run: cargo +stable xtask gen --check` after the clippy step of the job
  `lint` in `.github/workflows/ci.yml`, and name the check in the comment at the top of the file
  (decision 1). Verify that
  `grep -c 'run: cargo +stable xtask gen --check' .github/workflows/ci.yml` prints 1, and
  that `cargo +stable xtask gen --check` exits 0.
- [x] 4.2 Repeat the commands of task 1.1 with the output in `compile-time-after.log`. Update
  `DEVELOPING.md` as decision 13, items 1 and 2 state, with the four `real` times of the two logs.
  Verify that each path in the layout block of `DEVELOPING.md` exists in the working tree, that
  `grep -c 'cargo xtask gen' DEVELOPING.md` prints at least 3, and that the four times in
  `DEVELOPING.md` equal the `real` lines of the two logs.
- [x] 4.3 Add the rows of decision 13, item 3 to the table "Where code lives" of `AGENTS.md`, and
  change `README.md` as decision 13, item 4 states. Verify that `git diff AGENTS.md` changes no
  line between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`, and
  that `grep -c 'v1::model' README.md` prints at least 1.

## 5. The record and the checks

- [x] 5.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 13,
  item 5). Verify that GEN-005 and GEN-006 are `implemented` in `openspec/traceability.json`, that
  `badge` is `0.14.0+oscal.1.2.3 | 13% implemented | 100% pass (632 expected failures)`, that
  `operations` still has its 6 entries, that `git diff --exit-code docs/limits.md conformance/`
  exits 0, that `mise run check-binding` prints `binding check: ok`, and that
  `cargo test -p xtask --test record --locked` passes.
- [x] 5.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`,
  `cargo xtask gen --check` and `mise run surface` each exit 0, and that
  `openspec validate 10-generate-typed-models-from-naming-manifest --strict` exits 0.
