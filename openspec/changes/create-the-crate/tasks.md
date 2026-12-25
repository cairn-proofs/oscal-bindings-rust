# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so
`OSCAL_SPECS_ARCHIVE` is set. Decision numbers refer to `design.md`.

## 1. Workspace and crate

- [x] 1.1 Create the root `Cargo.toml` with the values of decision 2, `src/lib.rs` and `src/v1.rs`
  as decision 3 states, `xtask/Cargo.toml`, an empty `xtask/src/lib.rs`, an `xtask/src/main.rs`
  with an empty `main`, and `.cargo/config.toml` with the alias
  `xtask = "run --package xtask --"`. Verify that `cargo build --workspace` succeeds and writes
  `Cargo.lock`.
- [x] 1.2 Add `flate2`, `tar`, `sha2` and `serde_json` to `xtask` with
  `cargo add --package xtask flate2 tar sha2 serde_json`. Run
  `rustup toolchain install 1.85 --profile minimal`. Verify that `cargo build --workspace --locked`
  and `cargo +1.85 build --workspace --locked` both succeed.

## 2. Archive reader and vendored copies

- [x] 2.1 Implement the public items of decision 4 and the errors of decision 5 in
  `xtask/src/lib.rs`, with the six unit tests of decision 6. Verify that `cargo test -p xtask`
  passes, and that it runs the test that changes one byte of a copy.
- [x] 2.2 Implement `cargo xtask vendor` in `xtask/src/main.rs` as decision 7 states. Run
  `mise run archive`, then `cargo xtask vendor`. Verify for each path `P` of `VENDORED` that
  `tar -xzOf "$OSCAL_SPECS_ARCHIVE" "oscal-bindings-specs-0.14.0+oscal.1.2.3/P" | cmp - data/P`
  prints nothing and exits 0. Verify that `cargo xtask` with no argument exits with code 2.
- [x] 2.3 Add `.gitattributes` with the line `/data/** -text`. Verify that
  `git check-attr text data/manifest/1.2.3/names.json` prints `text: unset`.

## 3. Pin tests and package contents

- [x] 3.1 Write `tests/pin.rs` with the three tests of decision 6. Verify that
  `cargo test --test pin` passes. Change the first byte of `data/manifest/1.2.3/names.json` with
  `printf 'X' | dd of=data/manifest/1.2.3/names.json bs=1 count=1 conv=notrunc`, and verify that
  `cargo test --test pin` fails with a message that names `data/manifest/1.2.3/names.json`. Run
  `cargo xtask vendor` to restore the copy, and verify that `cargo test --test pin` passes again.
  Verify that `env -u OSCAL_SPECS_ARCHIVE cargo test --test pin` fails with a message that names
  `OSCAL_SPECS_ARCHIVE`.
- [x] 3.2 Verify that `cargo package --list --allow-dirty -p oscal-bindings` lists
  `data/schemas/1.2.3/oscal_complete_schema.json`, `data/manifest/1.2.3/names.json`,
  `data/manifest/1.2.3/constraints.json`, `LICENSE`, `NOTICE` and `README.md`, and lists no path
  that starts with `openspec/`, `tests/`, `xtask/` or `.github/`.

## 4. Tooling and the traceability record

- [x] 4.1 Add the tool `cargo-deny = "0.22"` and the task `check-binding` of decision 9 to
  `mise.toml`. Run `mise install`. Verify that `cargo deny --version` prints a 0.22 version and that
  `mise run check-binding` prints `binding check: ok`.
- [x] 4.2 Add `deny.toml` as decision 10 states. Verify that `cargo deny check` exits 0.
- [x] 4.3 Add the two `operations` entries of decision 8 to `openspec/traceability.json`, and set
  VER-001, VER-002, VER-005 and VER-009 to `implemented`. Run `mise run check-binding --write`.
  Verify that `badge` is `0.14.0+oscal.1.2.3 | 2% implemented`, that `docs/conformance.md` has the
  headings `### implemented (4)` and `### not-implemented (153)`, and that `mise run check-binding`
  prints `binding check: ok`.
- [x] 4.4 Verify that `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings` both exit 0.

## 5. Documentation

- [x] 5.1 Update `DEVELOPING.md` as item 1 and item 2 of decision 13 state. Verify that each
  documented command exits 0 when run as written. After the run, verify that
  `cargo test --test pin` passes and that `mise run check-binding` prints `binding check: ok`.
- [x] 5.2 Remove the sentence "No requirement is implemented yet." from `README.md`. Verify that
  `grep -c 'No requirement is implemented yet' README.md` prints `0`.

## 6. CI

- [x] 6.1 Get the commit SHA of the newest release tag of `actions/checkout` and of
  `jdx/mise-action` with `gh api repos/<owner>/<repo>/releases/latest --jq .tag_name` and
  `gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`. Write `.github/workflows/ci.yml` as
  decision 11 states, with each action pinned by that SHA and the tag in a comment. Verify that
  `grep -c '@[0-9a-f]\{40\}' .github/workflows/ci.yml` equals the number of `uses:` lines.
