# Developing

## Tools

Install the tools of `mise.toml` with `mise install`. This installs Node.js for the binding checker, OpenSpec and
Rust.

## The crate

The Cargo workspace has two members. The root package `oscal-bindings` is the library crate `oscal_bindings`. The
member `xtask` is not published, and `cargo xtask` runs its commands.

```text
Cargo.toml            workspace root and the package oscal-bindings
Cargo.lock            committed
.cargo/config.toml    alias: cargo xtask = cargo run --package xtask --
src/lib.rs            #![forbid(unsafe_code)], pub mod v1
src/v1.rs             OSCAL_RELEASE, SPEC_VERSION, re-exports of the error model
src/v1/error.rs       Category, Error, Entry, Version and their unit tests
src/v1/json.rs        the JSON tree, the depth limit, Value and Value::visit
src/v1/json/canonical.rs  the canonical JSON form and its unit tests
src/v1/json/location.rs  Step, Location and the RFC 9535 Normalized Path rendering
src/v1/json/read.rs   the JSON reader and its unit tests
src/v1/json/tests.rs  the archive tests, the canonical form tests, the small-stack tests and the benchmark
src/v1/corpus.rs     the corpus runner: selection, expected failures and the results file
src/v1/corpus/tests.rs  the unit tests of the runner and the archive-backed corpus run
src/v1/uuid.rs        UUID version 5 and the two namespace constants
src/v1/uuid/sha1.rs   SHA-1 for UUID version 5 and its unit tests
src/fuzzing.rs        the entry point of the fuzz target, in a --cfg fuzzing build
conformance/expected-failures.txt  the expected failures of this binding (VER-007)
docs/limits.md        the limits of the binding and their operations
fuzz/Cargo.toml       the fuzz crate, its own workspace, not a member of the root
fuzz/Cargo.lock       committed
fuzz/.gitignore       target, corpus, artifacts and coverage
fuzz/fuzz_targets/read_json.rs  the libFuzzer target of the reader
data/                 the vendored files of the pinned archive, byte for byte
tests/pin.rs          the tests that compare the crate with the pinned archive
xtask/src/lib.rs      archive reader, VENDORED list, mismatch check
xtask/src/main.rs     cargo xtask vendor
```

The paths below `data/` repeat the paths below the top directory of the pinned archive. `cargo xtask vendor` writes
them, and `tests/pin.rs` compares them with the archive.

## Build and checks

Run each command in the repository root, in a shell that loads the mise environment:

```sh
mise run archive
cargo build --workspace
cargo test --workspace
cargo test -p oscal-bindings --lib v1::corpus
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
mise run check-binding
mise run check-binding --write
cargo xtask vendor
cargo test --release -p oscal-bindings --lib -- --ignored read_time_grows_linearly --nocapture
mise run fuzz
```

`mise run archive` downloads the pinned archive and verifies its sha256. `cargo test --workspace` verifies the
crate and the vendored copies against the archive, so it needs `OSCAL_SPECS_ARCHIVE`. `mise run check-binding`
verifies the archive and runs its binding checker on the working tree. With `--write`, the checker refreshes `badge`
and `docs/conformance.md`. `cargo xtask vendor` copies the files of the archive into `data/`.

`read_time_grows_linearly` is the benchmark of the JSON reader. It is an ignored test, so the default test run does
not run it. It reads generated inputs of 10, 25 and 50 MiB, built from the corpus documents, and it prints the time
and the MiB per second of each input. `mise run fuzz` runs the fuzz target `read_json` for 300 seconds, with the
corpus documents as seeds. The task `fuzz` needs the nightly toolchain
(`rustup toolchain install nightly --profile minimal`) and `cargo-fuzz`
(`cargo install cargo-fuzz --locked --version 0.13.2`).

## The corpus result

The test `v1::corpus` runs each case of `corpus/<release>/cases.json` from the pinned archive. It reads the file of
expected failures, `conformance/expected-failures.txt`, and reconciles it with the run. A full run writes
`target/corpus-results.json`, and the test compares the `corpus` member of `openspec/traceability.json` with the run.
Git ignores `target/`, and the path does not follow `CARGO_TARGET_DIR`.

Refresh the result after a pin move and after a change of the expected failures:

1. Run `cargo test -p oscal-bindings --lib v1::corpus`.
2. Fix each problem. Copy the missing lines of the message into `conformance/expected-failures.txt`. Remove the line
   of each case that passes. Replace the line of each case that runs and fails as an accepted defect with the reason
   for the failure.
3. When the only failure is the out-of-date `corpus`, run
   `mise run check-binding --write --results target/corpus-results.json`.
4. Run the test again, and commit `openspec/traceability.json`, `docs/conformance.md` and
   `conformance/expected-failures.txt` together.

## The spec pin

The pin is in `pin` of `openspec/traceability.json`: `sha256` fixes the archive, and `archive` is the URL of the release
asset. No other file holds the pin. The repository holds no copy of the archive.

The pre-commit hook reads the archive from the file that `OSCAL_SPECS_ARCHIVE` names. It has no default path.
`mise.toml` sets the variable to `.cache/oscal-bindings-specs.tar.gz` in the root of the repository, which Git
ignores.

1. Run `mise run archive` once in each clone and in each worktree, and again after a switch to a branch that has
   another pin. The task downloads the archive from `pin.archive` and writes the file only when the sha256 is the pin.
2. A shell that does not load the mise environment must set `OSCAL_SPECS_ARCHIVE` itself, to the absolute path of
   that file.

To move the pin, follow "A pin move" in the contract store block of `AGENTS.md`. Extract the new archive to a temporary
directory, and run its `templates/binding/bin/install.sh` in the root of the repository with no `--sha256`. Then run
`cargo xtask vendor`, and set `SPEC_VERSION` in `src/v1.rs`. On a new OSCAL release, set `OSCAL_RELEASE` and
`VENDORED` as well.

This binding registers no OpenSpec store with `--openspec`: the first install wrote `openspec/spec-ids.yaml` and
`openspec/config.yaml` by hand. The store id is in the `references` entry of `openspec/config.yaml`. Run the script
without `--openspec` on a pin move, and set that id by hand to `oscal-bindings-specs-` and the new `VERSION`, with
each run of other characters written as `-`. Register the new store with `openspec store register`.
