# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so
`OSCAL_SPECS_ARCHIVE` is set. Decision numbers refer to `design.md`.

## 1. The error model

- [x] 1.1 Write `src/v1/error.rs` with `Category`, `Error`, `Version` and `Entry` as decisions 2
  to 5 state. Add the crate-private constructors and the `cfg_attr` attribute of decision 6, and
  the departure check of decision 7 item 2. Add `mod error;` and
  `pub use error::{Category, Entry, Error, Version};` to `src/v1.rs`. Update the doc comments of
  `src/lib.rs` and `src/v1.rs` as decision 11 items 1 and 2 state. Verify that
  `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 1.2 Add the unit tests of decision 9 to `src/v1/error.rs`. Verify that
  `cargo test -p oscal-bindings --lib` passes, and that
  `cargo test -p oscal-bindings --lib -- --list` lists each test name of
  decision 9, with three `should_panic` tests for the departure check.
- [x] 1.3 Verify that `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings` both exit 0. Verify that
  `cargo +1.85 build --workspace --locked` exits 0 and prints no warning.

## 2. The traceability record

- [x] 2.1 Add the four `operations` entries of decision 10 item 1 to `openspec/traceability.json`,
  and set ERR-001, ERR-009, ERR-010 and ERR-017 to `implemented`. Run
  `mise run check-binding --write`. Verify that `badge` is
  `0.14.0+oscal.1.2.3 | 5% implemented`, that `docs/conformance.md` has the headings
  `### implemented (8)` and `### not-implemented (149)`, and that `mise run check-binding` prints
  `binding check: ok`.

## 3. Documentation

- [x] 3.1 Update the layout block of `DEVELOPING.md` as decision 11 item 3 states. Verify that
  `grep -c 'src/v1/error.rs' DEVELOPING.md` prints `1`, and that each path in the layout block
  exists in the working tree.
