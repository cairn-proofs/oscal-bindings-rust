# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers refer to `design.md`.

## 1. The corpus runner

- [x] 1.1 Write `src/v1/corpus.rs` with a module doc comment, `OPERATIONS`, `INPUT_FORMS`,
  `EXPECTED_FIELDS`, `Case` and `Case::new`, `Adapter`, an empty `ADAPTERS`, `Outcome`, `select`,
  the parser of the file of expected failures and `reconcile` (decisions 2 and 4 to 6). Add
  `#[cfg(test)] mod corpus;` after `mod error;` in `src/v1.rs` (decision 1). Write
  `src/v1/corpus/tests.rs` with the four unit tests of decision 9 items 1 to 4. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests` passes with four tests.
- [x] 1.2 Add the test `corpus_matches_the_record` to `src/v1/corpus/tests.rs` (decisions 6 to 8
  and 10). Verify that
  `cargo clippy --workspace --all-targets --locked -- -D warnings` exits 0, and that
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::corpus_matches_the_record`
  fails, that its message lists 632 missing lines, 40 of them with
  `not run: the binding offers no YAML` and 592 with `not run: no adapter for `, and that
  `target/corpus-results.json` does not exist after the run. Verify that the same command with
  `OSCAL_CORPUS_CASES=parse-file/` fails with two missing lines and no message about the
  `corpus` member, and that `OSCAL_CORPUS_CASES=no-such-case` fails with the message of
  decision 10 item 8.
- [x] 1.3 Write `conformance/expected-failures.txt` with the header comment of decision 5 item 4
  and the 632 missing lines of the message of task 1.2, in the order of `cases.json`. Verify that
  `grep -c ' not run: ' conformance/expected-failures.txt` prints 632, that
  `OSCAL_CORPUS_CASES=parse-file/ cargo test -p oscal-bindings --lib --locked v1::corpus -- --nocapture`
  passes and prints a summary line that ends with `(filter parse-file/)`, and that the full run of
  `cargo test -p oscal-bindings --lib --locked v1::corpus::tests::corpus_matches_the_record`
  fails only with the out-of-date `corpus` message of decision 7 item 4. Verify that
  `node -e 'const r=require("./target/corpus-results.json"); console.log(r.failed.length, r.expected.length)'`
  prints `0 632`.

## 2. The record and the documents

- [x] 2.1 Set VER-007, SRF-018 and SRF-019 to `implemented` in `openspec/traceability.json`, and
  run `mise run check-binding --write --results target/corpus-results.json` (decision 11 items 1
  and 2). Verify that `corpus.cases` is 632, `corpus.failed` is empty, `corpus.expected` holds
  632 identifiers, and `badge` is
  `0.14.0+oscal.1.2.3 | 7% implemented | 100% pass (632 expected failures)`. Verify that
  `docs/conformance.md` holds `### implemented (11)`, `1. Cases: 632` and
  `3. Expected failures: 632`, that `mise run check-binding` exits 0, and that
  `cargo test -p oscal-bindings --lib --locked v1::corpus` passes with five tests.
- [x] 2.2 Update `DEVELOPING.md` and `AGENTS.md` as decision 11 items 3 and 4 state. Verify that
  each path in the layout block of `DEVELOPING.md` exists in the working tree, that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`, and that the steps of the section "The corpus result" run
  as written and leave `git status --short openspec/traceability.json docs/conformance.md`
  with no change after task 2.1.
- [x] 2.3 Update the five files of `.agents/summary/` that decision 11 item 5 names. Verify that
  `grep -l 'src/v1/corpus' .agents/summary/components.md .agents/summary/architecture.md .agents/summary/codebase_info.md`
  lists the three files, that `grep -l 'corpus' .agents/summary/data_models.md .agents/summary/workflows.md`
  lists the two files, and that each path that the changed lines name exists in the working tree.

## 3. Integration checks

- [x] 3.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo deny check` each
  exit 0. Verify that `cargo +1.85 test -p oscal-bindings --lib --locked v1::corpus` passes with
  five tests. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning. Verify that
  `cargo package --list --locked --allow-dirty -p oscal-bindings | grep -c conformance` prints 0,
  and that `git status --short --ignored target/corpus-results.json` shows the file as ignored.
