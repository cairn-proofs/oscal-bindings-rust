# Proposal

## Why

A caller must build a valid back-matter `hash`, `rlink` or `resource` without writing the property
keys by hand. BMB-001 to BMB-004 and ERR-013 define the three builders and the category of their
errors ([#20](https://github.com/cairn-proofs/oscal-bindings-rust/issues/20), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies are
complete: element validation (#19), the decoder and the encoder of the typed model (#12), and
UUID version 5 (#5).

## What Changes

1. Add the public type `oscal_bindings::v1::HashBuilder` (BMB-001). It takes a digest value and,
   optionally, an algorithm string. Its `build` returns a `v1::model::Hash`.
   1. An omitted algorithm gives `SHA-256`.
   2. The builder accepts each algorithm string that the schema accepts, also `SHA-999`.
2. Add the public type `oscal_bindings::v1::RlinkBuilder` (BMB-002). It takes a reference and,
   optionally, a media type and a list of `Hash` values. Its `build` returns a
   `v1::model::BackMatterResourceRlink`. An omitted input is absent from the result.
3. Add the public type `oscal_bindings::v1::ResourceBuilder` (BMB-003, BMB-004). It takes an
   optional title, description, list of rlinks, identifier, key and list of document identifiers.
   Its `build` returns a `v1::model::BackMatterResource`.
   1. With no identifier and no key, the builder generates a fresh UUID version 4.
   2. With a key, the identifier is the UUID version 5 of the key in the namespace
      `3942257f-e1cf-5e06-9c6f-eeb97ecabe77`.
   3. A key with an identifier, and an empty key, are errors.
   4. An omitted input is absent from the result.
   5. A document identifier is an item of the public type `oscal_bindings::v1::DocumentIdInput`.
4. Each builder checks the element that it makes with the element check of `validate_element`.
   That check applies the schema object of the element type with the datatype rules of #9. Then
   it applies the element context queries of the constraint manifest. Each error of a builder is in the builder-error
   category, and it is not a parse error (ERR-013).
5. The API uses builder structs, not functions with `Option` arguments, as #20 item 5 asks. The
   reason is in `design.md`, decision 1.
6. Add the library dependency `getrandom`. BMB-003.01 needs a fresh identifier, and the standard
   library has no documented random source.
7. Enable the corpus cases `build-hash` (5 cases), `build-rlink` (4 cases) and `build-resource`
   (9 cases) with three new adapters.
8. Add tests for BMB-001.01 to BMB-001.05, BMB-002.01, BMB-002.02, BMB-003.01 to BMB-003.04,
   BMB-004.01 to BMB-004.05, ERR-013.01 and ERR-013.02. Add a test for PRS-017.09, because that
   scenario of an existing requirement names the rlink builder.
9. Update the record: the four `operations` entries, the statuses, the corpus result and the
   badge. Update the counts and the text that this change makes wrong in `README.md`,
   `docs/conformance.md`, `docs/limits.md`, `deny.toml`, `AGENTS.md`, `DEVELOPING.md`,
   `.agents/summary/dependencies.md`, `src/lib.rs` and `src/v1.rs`.

## Capabilities

### New Capabilities

None. BMB-001 to BMB-004 and ERR-013 define each operation and its behavior. The change adds no
binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`, as the change of #19 did.

### Modified Capabilities

None.

## Impact

1. New source files: `src/v1/builder.rs`, `src/v1/builder/tests.rs`,
   `src/v1/corpus/build_resource.rs`, `src/v1/corpus/build_hash.rs` and
   `src/v1/corpus/build_rlink.rs`.
2. Changed source files: `src/lib.rs`, `src/v1.rs`, `src/v1/element.rs`, `src/v1/uuid.rs`,
   `src/v1/corpus.rs`, `src/v1/corpus/input.rs`, `src/v1/corpus/tests.rs` and
   `xtask/src/surface/tests.rs`.
3. Other changed files: `Cargo.toml`, `Cargo.lock`, `fuzz/Cargo.lock`, `deny.toml`,
   `conformance/expected-failures.txt`, `openspec/traceability.json`, `docs/conformance.md`,
   `docs/limits.md`, `README.md`, `AGENTS.md`, `DEVELOPING.md` and
   `.agents/summary/dependencies.md`.
4. Public API: four new types, `HashBuilder`, `RlinkBuilder`, `ResourceBuilder` and `DocumentIdInput`. No existing operation changes its behavior.
5. Dependencies: `getrandom` 0.4.4 (MIT OR Apache-2.0, Rust 1.85). `fuzz/Cargo.lock` already holds
   this version.
6. The record: BMB-001 to BMB-004 and ERR-013 move from `not-implemented` to `implemented`. The
   counts become `implemented (91)` and `not-implemented (66)`. The 18 lines of
   `conformance/expected-failures.txt` with the reasons `not run: no adapter for build-hash`,
   `not run: no adapter for build-rlink` and `not run: no adapter for build-resource` go out of
   the file, and 235 expected failures stay. The badge becomes
   `0.14.0+oscal.1.2.3 | 57% implemented | 100% pass (235 expected failures)`.
