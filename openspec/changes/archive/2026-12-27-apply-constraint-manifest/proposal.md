# Proposal

## Why

The parse operations check the schema but not the constraint manifest. Thus a document that
conforms to the schema and fails the manifest parses with no error. A downstream tool rejects that
document. The binding also has no public validity check
([#17](https://github.com/cairn-proofs/oscal-bindings-rust/issues/17), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #13 (the
parse operations) and #16 (the constraint check of the seven kinds) are closed.

## What Changes

1. The parse pipeline of `src/v1/parse.rs` applies the vendored manifest after the schema check
   and before the decode. Thus `parse`, `parse_file`, the eight typed parsers,
   `DocumentFacade::parse` and `DocumentFacade::parse_file` all apply it.
   1. A document that conforms to the schema and fails the manifest gives a parse error. The error
      has one structured entry for each failure of the check. The entry has the `id` of its
      manifest entry and the location of the failing node (PRS-015).
   2. A document that fails the schema gets no constraint check. Thus its parse error has no
      constraint entry (PRS-015.02).
   3. An entry has the `departure` of its manifest entry when the manifest entry has one. No other
      constraint entry has a departure (PRS-029).
   4. The constraint parse error has the version property under the same conditions as the schema
      parse error (PRS-027).
2. Add the public operation `oscal_bindings::v1::is_valid`. It returns a `bool` and never returns
   an error (ERR-002). It returns true only when `parse` gives a document. Thus it returns false
   for each input that `parse` rejects. Examples are invalid JSON, a duplicate key, a lone
   surrogate, a document of another major version, a constraint failure and an input over the
   depth limit. The crate-private helper `parse::valid` is removed, and the corpus adapters call
   `is_valid`.
3. The `parse` adapter of the corpus runner supports `expected-constraints`. It compares the
   `id`, the location and the departure of each constraint entry with the case. The 240 `parse`
   cases with `expected-constraints` then run. These include the 234 generated cases
   `parse/constraint/` of the inputs in `documents/invalid/constraints/`.
4. Add tests for PRS-015.01 to PRS-015.04, PRS-029.01 to PRS-029.03 and ERR-002.01 to
   ERR-002.03. The validity check tests also cite PRS-026.05 and PRS-026.07, because these two
   scenarios of the implemented requirement PRS-026 apply to the validity check. Item 3 of the
   scope of #17 includes a document of another major version.
5. Update `docs/limits.md`. The `max-depth` row names `is_valid`, because ERR-002 requires that
   the documentation names a validity check that a limit applies to. A new sentence states that
   the constraint step adds no limit.
6. Update the record: the `operations` entry of `is_valid`, the statuses, the corpus result and
   the badge. Update the counts and the text that this change makes wrong in `README.md`,
   `docs/conformance.md`, `AGENTS.md` and `DEVELOPING.md`.

## Capabilities

### New Capabilities

None. ERR-002 defines `is_valid`, and PRS-015 and PRS-029 define the constraint step. The change
adds no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`, as #16 did.

### Modified Capabilities

None.

## Impact

1. Changed source files: `src/lib.rs`, `src/v1.rs`, `src/v1/parse.rs`, `src/v1/parse/tests.rs`,
   `src/v1/error.rs`, `src/v1/constraint.rs`, `src/v1/corpus/input.rs`, `src/v1/corpus/parse.rs`,
   `src/v1/corpus/round_trip.rs` and `src/v1/corpus/tests.rs`. Other files in `src/v1/constraint/`
   and `src/v1/query/` change only when the compiler reports dead code or an unfulfilled lint
   expectation. No new source file.
2. Other changed files: `xtask/src/surface/tests.rs`, `conformance/expected-failures.txt`, `openspec/traceability.json`,
   `docs/conformance.md`, `docs/limits.md`, `README.md`, `AGENTS.md` and `DEVELOPING.md`.
3. Public API: one new function, `oscal_bindings::v1::is_valid`. Each parse operation now rejects
   a document that fails the manifest. Before this change, such a document parsed.
4. Dependencies: none.
5. The record: ERR-002, PRS-015 and PRS-029 move from `not-implemented` to `implemented`. The
   counts become `implemented (76)` and `not-implemented (81)`. The 240 lines of
   `conformance/expected-failures.txt` with the reason
   `not run: the adapter of parse does not support expected-constraints` are removed, and 281
   expected failures stay. The badge becomes
   `0.14.0+oscal.1.2.3 | 48% implemented | 100% pass (281 expected failures)`.
