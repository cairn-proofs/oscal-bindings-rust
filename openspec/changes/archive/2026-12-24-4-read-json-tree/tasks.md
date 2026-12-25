# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers refer to `design.md`.

## 1. The tree and the location

- [x] 1.1 Write `src/v1/json.rs` with the module doc comment, `MAX_DEPTH`, `MAX_DEPTH_LIMIT`,
  `Value` and `Value::visit` (decisions 2 and 6), `mod location;` and the re-export of `Location`
  and `Step`. Write `src/v1/json/location.rs` with `Step`, `Location` and its `Display` (decision
  3), and its unit tests of decision 10. Add the declaration of decision 1 item 5 to `src/v1.rs`.
  Verify that `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `cargo test -p oscal-bindings --lib --locked v1::json::location` passes with the five tests of
  decision 10.

## 2. The reader

- [x] 2.1 Write `src/v1/json/read.rs` with `read` (decisions 4, 5 and 7) and the 20 unit tests of
  decision 10. Add `mod read;` and `pub(crate) use read::read;` to `src/v1/json.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::json::read` passes, and that
  `cargo test -p oscal-bindings --lib --locked -- --list` lists each test name of `read.rs` in
  decision 10. Add the attribute of decision 1 item 6 above the `read` re-export. Verify that
  `cargo build --workspace --locked` prints no warning. The test build of this task can warn about
  the re-export until task 3.2, so run no `-D warnings` check on it yet.

## 3. The archive tests, the limits file and the benchmark

- [x] 3.1 Write `docs/limits.md` as decision 12 item 1 states. Verify that the file has one table
  with the columns Name, Value, Measure and Operations, and one row that starts with
  `` | `max-depth` | 128 | ``.
- [x] 3.2 Write `src/v1/json/tests.rs` with the eight tests of decision 10 and the benchmark of
  decision 11 (two inputs for each size), and add `#[cfg(test)] mod tests;` to `src/v1/json.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::json::tests` passes with seven tests and one
  ignored test.
- [x] 3.3 Run
  `cargo test --release -p oscal-bindings --lib --locked -- --ignored read_time_grows_linearly --nocapture`.
  Verify that it passes and prints the name of the input, the size, the time and the MiB per
  second for 10, 25 and 50 MiB, for both inputs ("documents" and "one object").

## 4. The fuzz target

- [x] 4.1 Add the `[lints.rust]` table of decision 9 item 3 to `Cargo.toml`, `src/fuzzing.rs`,
  and the `#[cfg(fuzzing)]` module declaration to `src/lib.rs`. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that `cargo build --workspace --locked` prints no warning.
- [x] 4.2 Write `fuzz/Cargo.toml`, `fuzz/.gitignore` and `fuzz/fuzz_targets/read_json.rs` as
  decision 9 items 4 to 6 state, and the task `fuzz` of decision 9 item 7 in `mise.toml`. Run
  `rustup toolchain install nightly --profile minimal` and
  `cargo install cargo-fuzz --locked --version 0.13.2`. Verify that
  `cargo +nightly fuzz build --sanitizer none read_json` exits 0 and writes `fuzz/Cargo.lock`, and
  that `git status --short fuzz` lists no file below `fuzz/target`.
- [x] 4.3 Run `mise run fuzz`. Verify that it exits 0 after 300 seconds, and that
  `fuzz/artifacts/read_json` holds no `crash-` file. When the fuzzer finds a crash, fix the
  reader, add a unit test for that input to `src/v1/json/read.rs`, and run the task again.

## 5. Documentation and verification

- [x] 5.1 Update `DEVELOPING.md` as decision 12 item 3 states. Verify that each path in the
  layout block exists in the working tree, and that `grep -c 'mise run fuzz' DEVELOPING.md`
  prints 1 or more.
- [x] 5.2 Verify that `cargo fmt --all --check`,
  `cargo fmt --manifest-path fuzz/Cargo.toml --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo deny check` each
  exit 0. Verify that `cargo +1.85 build --workspace --locked` exits 0 with no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::json` passes. Verify that
  `cargo tree -p oscal-bindings -e normal --depth 1` prints only the line of `oscal-bindings`, so
  the library has no dependency and no `serde_json` in the parse path.
- [x] 5.3 Verify that `mise run check-binding` prints `binding check: ok`, and that
  `git diff --exit-code openspec/traceability.json docs/conformance.md` exits 0 (decision 13).
