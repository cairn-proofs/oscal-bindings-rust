# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers and test numbers refer to `design.md`. Write each log file of a long command to
`openspec/changes/9-check-datatypes-beyond-patterns/.kiro/workflow-output/`.

## 1. The base64 rule, the datetime grammar and the URI parser

- [x] 1.1 Write `src/v1/datatype.rs` with a module doc comment and `mod base64;`, and write
  `src/v1/datatype/base64.rs` with `is_valid` (decision 6) and tests 13 and 14 of decision 8 in
  an inline `mod tests`. Add the declaration of decision 1 to `src/v1.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::datatype::base64` passes with 2 tests, and
  that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 1.2 Write `src/v1/datatype/datetime.rs` with `DateTime`, its accessors, `parse_rfc3339` and
  `correct` (decision 4), and tests 1 to 7 of decision 8 in an inline `mod tests`. Add
  `pub(crate) mod datetime;` to `src/v1/datatype.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::datatype::datetime` passes with 7 tests, and
  that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 1.3 Write `src/v1/datatype/uri.rs` with `Reference` and its `Display`, `UriError`, the
  seven reason constants, `parse_reference` and `parse_uri` (decision 5), and tests 8 to 12 of
  decision 8 in an inline `mod tests`. Add `pub(crate) mod uri;` to `src/v1/datatype.rs`. Verify
  that `cargo test -p oscal-bindings --lib --locked v1::datatype::uri` passes with 5 tests, and
  that `cargo build --workspace --locked` exits 0 and prints no warning.

## 2. The check of the six datatypes

- [x] 2.1 Add `Datatype`, `Rule`, `Fault` and its `Display`, the six pattern constants and their
  statics, the email rule, `check`, `parse_date_time`, `pub(crate) use datetime::DateTime;` and
  `#[cfg(test)] mod tests;` to `src/v1/datatype.rs` (decisions 1 to 4). In `src/v1/pattern.rs`,
  declare `#[cfg(test)] pub(crate) mod tests;`, and make `pinned_archive`, `archive_value`,
  `member` and `datatype_pattern` of `src/v1/pattern/tests.rs` `pub(crate)`. Write
  `src/v1/datatype/tests.rs` with a module doc comment and tests 15 to 31 of decision 8. Verify
  that `cargo test -p oscal-bindings --lib --locked v1::datatype` passes with 31 tests, that
  `grep -c '#\[test\]' src/v1/datatype/tests.rs` prints 17, that
  `cargo test -p oscal-bindings --lib --locked v1::pattern` passes with 29 tests, and that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 2.2 Update the layout block of `DEVELOPING.md` with the five lines of `src/v1/datatype`
  (decision 10, item 1.1, without the fuzz line), and add the rows of decision 10, item 2 for
  `src/v1/datatype.rs` and its submodules and for `src/v1/datatype/tests.rs` to the table "Where
  code lives" of `AGENTS.md`. Verify that each path in the layout block of `DEVELOPING.md` exists
  in the working tree, and that `git diff AGENTS.md` changes no line between
  `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`.

## 3. The fuzz target of the URI parser

- [x] 3.1 Add `parse_uri` to `src/fuzzing.rs` and change its module doc (decision 7, item 1).
  Write `fuzz/fuzz_targets/parse_uri.rs` and add its `[[bin]]` entry to `fuzz/Cargo.toml`
  (decision 7, item 2). Add the task `fuzz-uri` to `mise.toml` (decision 7, item 3). Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, that `cargo +nightly fuzz build --sanitizer none parse_uri` and
  `cargo +nightly fuzz build --sanitizer none read_json` each exit 0, and that
  `git diff --exit-code fuzz/Cargo.lock` exits 0.
- [x] 3.2 Run `mise run fuzz-uri` with its output in `fuzz-uri.log`. When libFuzzer reports a
  crash, fix the cause in `src/v1/datatype/uri.rs`, add the input to test 11 or test 12 of
  decision 8, and run the task again. Verify that the last run exits 0, that `fuzz-uri.log` holds
  the libFuzzer line `Done` and no line with `panicked` or `deadly signal`, and that
  `fuzz/artifacts/parse_uri` holds no `crash-` file.
- [x] 3.3 Update `DEVELOPING.md` as decision 10, item 1 states for the fuzz target: the layout
  line of `fuzz/fuzz_targets/parse_uri.rs`, the line of `src/fuzzing.rs`, the command
  `mise run fuzz-uri` and the sentence of the fuzz paragraph. Change the row of `src/fuzzing.rs`,
  `fuzz/` in the table "Where code lives" of `AGENTS.md` as decision 10, item 2 states. Verify that
  each path in the layout block of `DEVELOPING.md` exists in the working tree, that
  `grep -c 'mise run fuzz-uri' DEVELOPING.md` prints 2, and that `git diff AGENTS.md` changes no
  line between the contract store markers.

## 4. The record and the checks

- [x] 4.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 11).
  Verify that
  `git diff --exit-code openspec/traceability.json docs/conformance.md docs/limits.md conformance/`
  exits 0, so that the seven requirements stay `not-implemented` and `badge` is still
  `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. Verify that
  `grep -rn 'spec:\|prs_' src/v1/datatype` prints nothing, that `mise run check-binding` prints
  `binding check: ok`, and that `cargo test -p xtask --lib --locked requirements::tests` and
  `cargo test -p xtask --test record --locked` pass.
- [x] 4.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check` and
  `mise run surface` each exit 0. Verify that `cargo +1.85 build --workspace --locked` exits 0
  and prints no warning, and that `cargo +1.85 test -p oscal-bindings --lib --locked v1::datatype`
  passes with 31 tests. Verify that
  `openspec validate 9-check-datatypes-beyond-patterns --strict` exits 0.
