# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers refer to `design.md`.

## 1. The translator, the compiled pattern and the cache

- [x] 1.1 Write `src/v1/pattern/translate.rs` with `translate` (decision 3), the eleven reason
  constants of decision 4, and the six unit tests of decision 8 in an inline `mod tests`. Write
  `src/v1/pattern.rs` with a module doc comment, `mod translate;`, `Dialect` (decision 2), and
  `PatternError` with its `Display` (decision 4). Add the declaration of decision 1 item 4 to
  `src/v1.rs`. Verify that `cargo test -p oscal-bindings --lib --locked v1::pattern::translate`
  passes with six tests, and that `cargo build --workspace --locked` exits 0 and prints no
  warning.
- [x] 1.2 Add `regex = "1.13.2"` to `[dependencies]` of `Cargo.toml` (decision 7). Add `Pattern`,
  `SIZE_LIMIT` (decision 5) and `Cache` with its test-only `len` (decision 6) to
  `src/v1/pattern.rs`, and the declaration `#[cfg(test)] mod tests;`. Write
  `src/v1/pattern/tests.rs` with a module doc comment and tests 2 and 6 to 13 of decision 8. Run
  `cargo build --workspace` to add the packages to `Cargo.lock`, and
  `cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1 > /dev/null` to add them to
  `fuzz/Cargo.lock`. Verify that `cargo test -p oscal-bindings --lib --locked v1::pattern` passes
  with 15 tests, and that `cargo build --workspace --locked` exits 0 and prints no warning. Verify
  that `git diff Cargo.lock` adds the packages `aho-corasick`, `regex`, `regex-automata` and
  `regex-syntax`, adds `"regex"` to the dependencies of `oscal-bindings`, and changes no other
  version. Verify that `git diff fuzz/Cargo.lock` adds only the packages `aho-corasick`, `memchr`,
  `regex`, `regex-automata` and `regex-syntax`, and `"regex"` in the dependencies of
  `oscal-bindings`.
- [x] 1.3 Add the archive helpers and tests 1, 3, 4, 5, 14 and 15 of decision 8 to
  `src/v1/pattern/tests.rs`. Verify that `cargo test -p oscal-bindings --lib --locked v1::pattern`
  passes with 21 tests, that `grep -c '#\[test\]' src/v1/pattern/tests.rs` prints 15, and that
  `grep -c '#\[test\]' src/v1/pattern/translate.rs` prints 6.

## 2. Documentation

- [x] 2.1 Write `docs/regex.md` as decision 9 item 1 states. Verify that each example of the file
  is an assertion of the test that decision 9 item 1 names for its row, that the file names each
  reason text of decision 4, and that it states the size limit `10 * (1 << 20)` bytes (10 MiB) and
  why `docs/limits.md` has no row for it.
- [x] 2.2 Update `DEVELOPING.md`, the table "Where code lives" of `AGENTS.md` outside the contract
  store markers, the section "Library crate" of `.agents/summary/dependencies.md`, and the first
  comment of `deny.toml`, as decision 9 items 2 to 5 state. Verify that each path in the layout
  block of `DEVELOPING.md` exists in the working tree, that `git diff AGENTS.md` changes no line
  between `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`, that
  `cargo deny check` exits 0, and that `cargo tree -p oscal-bindings -e normal --depth 1` prints
  the line of `oscal-bindings`, one line for `regex v1.13.2` and one line for `ryu-js v1.0.4`, and
  no other line.

## 3. The record and the checks

- [x] 3.1 Run `cargo xtask requirements`, then `mise run check-binding --write` (decision 10).
  Verify that `git diff --exit-code openspec/traceability.json docs/conformance.md docs/limits.md conformance/`
  exits 0, so that PRS-007 stays `not-implemented` and `badge` is still
  `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. Verify that
  `grep -rn 'prs_007\|spec: PRS-007' src/v1/pattern` prints nothing, that `mise run check-binding`
  prints `binding check: ok`, and that `cargo test -p xtask --lib --locked requirements::tests` and
  `cargo test -p xtask --test record --locked` pass.
- [ ] 3.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `mise run surface` each exit
  0. Verify that `cargo +1.85 build --workspace --locked` exits 0 with no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::pattern` passes with 21 tests. Verify
  that `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that `cargo +nightly fuzz build --sanitizer none read_json`
  exits 0 and leaves `fuzz/Cargo.lock` as task 1.2 wrote it.
