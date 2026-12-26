# Proposal

## Why

The crate has a JSON reader, a schema check and a codec, but no public operation. A caller cannot
parse or serialize an OSCAL document, and the corpus runner runs no case: all 632 cases are
expected failures. This change adds the first public operations
([#13](https://github.com/cairn-proofs/oscal-bindings-rust/issues/13), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #3, #6, #7,
#11 and #12 are done.

## What Changes

1. Add `oscal_bindings::v1::parse`. One generic function over `AsRef<[u8]>` accepts text and bytes
   and returns an `OscalDocument` (PRS-001). It reads the JSON, checks the schema and decodes the
   model. Invalid UTF-8 and invalid JSON are parse errors.
2. Add `oscal_bindings::v1::parse_file`. A missing file gives the not-found category, and each
   other read failure gives the read-error category. Both errors name the path (PRS-002,
   ERR-012).
3. Add eight typed parsers, one for each document type, for example `parse_catalog`. Each returns
   the document wrapper, for example `CatalogDocument`. A document of another type gives the
   document-type mismatch category, and the message states that the document is not the
   requested type (PRS-003).
4. The schema check gets the rule of PRS-026: a declared version (PRS-025) whose major number is
   not 1 is one fault at the declared version, with the departure of PRS-026. A parse error
   carries the version property when the declared version is not `1.2.3` (PRS-027).
5. Add `oscal_bindings::v1::serialize` and `oscal_bindings::v1::serialize_bytes`, and the sealed
   trait `oscal_bindings::v1::Document` that the `OscalDocument` and the eight wrappers implement.
   A parsed and serialized document has the canonical form of its input (SER-004).
6. Add the corpus adapters of `round-trip`, `parse`, `parse-typed` and `parse-file`. They run 93
   cases: 33 `round-trip`, the 57 `parse` cases with no `expected-constraints`, 1 `parse-typed`
   and 2 `parse-file`. The 240 `parse` cases with `expected-constraints` stay not run until the
   constraint manifest of #17 exists.
7. Add the operations to `operations` of the record and to `docs/limits.md`. Add the tests that
   cite the scenarios of this change. Add also the citations that the changes of #4, #8, #9, #11
   and #12 left to the public parse and serialize operations.

## Capabilities

### New Capabilities

None. Each operation implements a contract requirement of the pinned spec artifact. The change
adds no binding-local requirement (SRF-001, SRF-002), so it sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/parse.rs`, `src/v1/parse/tests.rs`, `src/v1/serialize.rs`,
   `src/v1/serialize/tests.rs`, `src/v1/schema/version.rs`, and the adapter modules
   `src/v1/corpus/input.rs`, `round_trip.rs`, `parse.rs`, `parse_typed.rs` and `parse_file.rs`.
2. Changed files: `src/lib.rs`, `src/v1.rs`, `src/v1/error.rs`, `src/v1/json/location.rs`,
   `src/v1/schema.rs`, `src/v1/schema/check.rs`, `src/v1/schema/tests.rs`, `src/v1/corpus.rs`,
   `src/v1/corpus/tests.rs`, `conformance/expected-failures.txt`, `openspec/traceability.json`,
   `docs/conformance.md`, `docs/limits.md`, `README.md`, `DEVELOPING.md` and `AGENTS.md`, and
   each file whose item gets a dead-code attribute once its module is in use.
3. Public API: 13 new items in `oscal_bindings::v1`: 10 parse functions, 2 serialize functions
   and the trait `Document`.
4. Dependencies: none.
5. The record: 31 requirements become `implemented`, so the badge changes from
   `13% implemented | 100% pass (632 expected failures)` to
   `33% implemented | 100% pass (539 expected failures)` when the 93 cases pass.
