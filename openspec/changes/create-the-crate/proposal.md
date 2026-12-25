# Proposal

## Why

The repository holds only the contract store scaffolding. Each later issue needs a Rust crate, the
three data files that the binding reads from the pinned archive, a check that the code and the
traceability record agree on the pin, and CI ([#2](https://github.com/cairn-proofs/oscal-bindings-rust/issues/2)).

## What Changes

1. Add a Cargo workspace. The root package is the library crate `oscal-bindings` (library name
   `oscal_bindings`). The workspace member `xtask` is not published. Edition 2024, with a
   `rust-version` that CI tests together with stable. The library forbids unsafe code.
2. Add the public module `oscal_bindings::v1` [VER-001]. It holds two constants of the same form:
   `OSCAL_RELEASE` with the value `"1.2.3"` [VER-002] and `SPEC_VERSION` with the value
   `"0.14.0+oscal.1.2.3"` [VER-009]. The code holds the version text and never the archive hash.
3. Copy three files from the pinned archive into the crate, byte for byte, and include them in the
   package: `schemas/1.2.3/oscal_complete_schema.json`, `manifest/1.2.3/names.json` and
   `manifest/1.2.3/constraints.json`.
4. Add tests that read the archive from `OSCAL_SPECS_ARCHIVE` and verify it by `pin.sha256` of the
   record before use [VER-005]. One test fails and names each copy whose bytes differ from its file
   in the archive. One test compares `SPEC_VERSION` with `VERSION` of the archive [VER-009.03].
5. Add the record entries for `OSCAL_RELEASE` and `SPEC_VERSION` [VER-009.04]. Set the status of
   VER-001, VER-002, VER-005 and VER-009 to `implemented`, and refresh `badge` and
   `docs/conformance.md` with the binding checker.
6. Add CI on Linux and macOS: `mise run archive`, build, test, and the binding checker over the
   working tree. Also add `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo deny`.
7. Update `DEVELOPING.md` with the commands and the layout of the crate. Remove the sentence of
   `README.md` that states that no requirement is implemented, because the change makes it false.

## Capabilities

### New Capabilities

None. The contract requirements VER-001, VER-002, VER-005 and VER-009 of the pinned archive define
each public item that this change adds. The change adds no binding-local operation, so it has no
binding-local requirement to write (SRF-001, SRF-002). The other work is build, test and CI tooling.
For this reason the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `Cargo.toml`, `Cargo.lock`, `src/`, `tests/`, `data/`, `xtask/`, `.cargo/config.toml`,
   `deny.toml`, `.gitattributes` and `.github/workflows/ci.yml`.
2. Changed files: `mise.toml` (the tool `cargo-deny` and the task `check-binding`),
   `openspec/traceability.json`, `docs/conformance.md`, `DEVELOPING.md` and `README.md`.
3. Public API: the module `oscal_bindings::v1` with two `&str` constants.
4. Dependencies: the library has none. The `xtask` member uses `flate2`, `tar`, `sha2` and
   `serde_json`. The library uses `xtask` only as a dev-dependency.
5. Publishing to crates.io is not part of this change.
