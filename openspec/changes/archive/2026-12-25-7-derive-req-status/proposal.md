# Proposal

## Why

A person sets each status in `requirements` of `openspec/traceability.json` by hand today. A
hand-set status is easy to leave wrong, and the badge shows the share of `implemented`. This change
derives the statuses from the tests. It also adds a check of the public surface against
`operations`. Then each later issue must add its record entries, or CI fails
([#7](https://github.com/cairn-proofs/oscal-bindings-rust/issues/7), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The issues that this change
needs are done: #2 (the crate) and #6 (the corpus runner).

## What Changes

1. Add the command `cargo xtask requirements`. It writes `requirements` in
   `openspec/traceability.json` and changes no other member.
   1. A requirement is `implemented` when at least one test cites it or one of its scenarios. It is
      `not-implemented` otherwise.
   2. A test cites an identifier in its name, in the Rust form `prs_001_03` of `PRS-001.03`, or in a
      `/// spec:` line of its doc comment.
   3. A requirement in the list of requirements that the binding does not offer is `not-offered`.
2. Add a test that fails when `requirements` differs from the derivation.
3. Add the list of requirements that the binding does not offer, `conformance/not-offered.txt`. It
   holds the 22 conditional requirements of the pinned index:
   1. CLI-001 to CLI-008, for the command-line validator.
   2. REF-012, for the built-in resolver.
   3. YML-002 to YML-010 and YML-012, for YAML.
   4. SRF-020, SRF-023 and SRF-024, because the pinned archive ships no evaluator for Rust, and the
      record schema allows no `rust` value for `evaluator`.
4. Add a test that compares the list with the `conditional` entries of the index.
5. YML-001 gets the status `implemented`. A test cites YML-001.01: the binding exposes no YAML
   operation, and the list holds each conditional YAML requirement.
6. Add the surface check `mise run surface`. It lists the public API with `cargo public-api` on a
   pinned nightly toolchain, and `cargo xtask surface` compares the list with `operations`.
   1. Each public item outside `oscal_bindings::v1::model` must be covered by one entry. The entry
      of a type covers the members of the type (SRF-003).
   2. Generated model types and their members need no entry (SRF-001.03, SRF-003.05).
   3. Each name occurs in one entry only.
   4. A new CI job `surface` runs the check.
   5. A unit test shows that a new public function with no record entry fails the check.
7. Add a test that runs the binding checker of the pinned archive over the working tree. The checker
   verifies the record against `openspec/traceability.schema.json` (SRF-015), the statuses
   (SRF-016), the badge (SRF-017) and the identifier rules of the binding specs (SRF-010). CI also
   keeps its step `mise run check-binding`.
8. Add the first binding-local capability, `crate-layout`, with the prefix `CRL`.
9. State in `DEVELOPING.md` how SRF-005 applies at a pin move, and how a binding-local operation
   meets SRF-002 and SRF-010.
10. Rename seven tests whose names cite PRS-010, PRS-020, PRS-023 and BMB-004. Their requirements
    stay `not-implemented`, because no parse operation and no back-matter builder exist yet.
11. Add `/// spec:` lines to the tests of the requirements that are `implemented` now, so that the
    derivation keeps them `implemented`.
12. The badge becomes `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`: 19
    of the 157 statuses that are not `not-offered`.

## Capabilities

### New Capabilities

- `crate-layout`: The modules that hold the public items of the crate, the module of the generated
  model types, and how the record names a public operation and covers its members.

### Modified Capabilities

None.

## Impact

1. New files: `xtask/src/requirements.rs`, `xtask/src/requirements/tests.rs`,
   `xtask/src/surface.rs`, `xtask/src/surface/tests.rs`, `xtask/tests/record.rs` and
   `conformance/not-offered.txt`.
2. Changed files: `xtask/src/lib.rs`, `xtask/src/main.rs`, `xtask/Cargo.toml`, `Cargo.lock`,
   `mise.toml`, `.github/workflows/ci.yml`, `openspec/traceability.json`, `docs/conformance.md`,
   `DEVELOPING.md`, `AGENTS.md` and `.agents/summary/`. The tests in `src/v1/error.rs`,
   `src/v1/json/read.rs`, `src/v1/uuid.rs`, `src/v1/corpus/tests.rs`, `tests/pin.rs` and
   `tests/error_model.rs` get new names or `/// spec:` lines.
3. Public API: none.
4. Dependencies: `xtask` turns on the feature `preserve_order` of `serde_json`. The library keeps
   `ryu-js` as its only dependency.
5. Tools: `cargo test --workspace` needs `node`, which `mise.toml` already installs. The surface
   check needs the toolchain `nightly-2025-11-22` and `cargo-public-api` 0.53.0.
