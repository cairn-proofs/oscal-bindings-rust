# Proposal

## Why

A caller that reads common fields of an OSCAL document must branch on the eight document types.
No operation gives the assessment period of a plan or of results. This change adds the
document facade and its assessment-period accessor
([#14](https://github.com/cairn-proofs/oscal-bindings-rust/issues/14), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The issues #9 and #13, which
this change needs, are closed.

## What Changes

1. Add the public type `oscal_bindings::v1::DocumentFacade`. It wraps an `OscalDocument` or one
   of the eight document wrappers. It gives the wrapper, the body, the metadata, the OSCAL version
   and the body `uuid` with one shape for each document type, and no accessor fails (FAC-001).
2. Add the public enum `oscal_bindings::v1::DocumentBody`, which borrows the body of each of the
   eight document types. The facade returns it as the body (FAC-001).
3. Add `DocumentFacade::parse` for text and bytes and `DocumentFacade::parse_file` for a path.
   They call `parse` and `parse_file`, so they give the same errors (FAC-003).
4. Add `DocumentFacade::assessment_period` and the public type
   `oscal_bindings::v1::AssessmentPeriod`, with an optional start and an optional end. Another
   document type than an assessment plan or assessment results gives the access-error category
   (FAC-004).
5. For an assessment plan, the bounds are the earliest start and the latest end of the timing of
   each task, nested tasks included. An on-date is a start and an end, a within-date-range gives
   both, and an at-frequency timing gives none (FAC-005). For assessment results, the start is the
   earliest start, and the end is the latest end only when each result has an end (FAC-006).
6. Each bound is a datetime value of the document. The order is the order of the instants, with
   all fraction digits. When two values have the same instant, the bound is the first value in
   document order (FAC-007). An empty bound is `None`.
7. Add the corpus adapters of `facade` and `assessment-period`. They run the 9 `facade` cases and
   the 9 `assessment-period` cases of the pinned corpus.
8. Add the tests of FAC-004.04, FAC-005.01 to FAC-005.03, FAC-006.01 to FAC-006.03 and
   FAC-007.01 to FAC-007.03 that the issue names. Add also tests that cite the scenarios of
   FAC-001 and FAC-003. Reason: the issue lists FAC-001 and FAC-003 in its contract, and
   `cargo xtask requirements` marks a requirement `implemented` only when a test cites it.

## Capabilities

### New Capabilities

None. Each public item implements a contract requirement of the pinned spec artifact. The change
adds no binding-local requirement (SRF-001, SRF-002), so it sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/facade.rs`, `src/v1/facade/tests.rs`, `src/v1/corpus/facade.rs` and
   `src/v1/corpus/assessment_period.rs`.
2. Changed files: `src/v1.rs`, `src/v1/parse.rs`, `src/v1/datatype/datetime.rs`,
   `src/v1/json/canonical.rs`, `src/v1/corpus.rs`, `src/v1/corpus/input.rs`,
   `src/v1/corpus/round_trip.rs`, `src/v1/corpus/tests.rs`, `conformance/expected-failures.txt`, `openspec/traceability.json`, `docs/conformance.md`,
   `docs/limits.md`, `README.md`, `DEVELOPING.md` and `AGENTS.md`.
3. Public API: 3 new items in `oscal_bindings::v1`: `DocumentFacade`, `DocumentBody` and
   `AssessmentPeriod`, each with an `operations` entry.
4. Dependencies: none.
5. The record: FAC-001, FAC-003, FAC-004, FAC-005, FAC-006 and FAC-007 become `implemented`. The
   badge changes from `33% implemented | 100% pass (539 expected failures)` to
   `36% implemented | 100% pass (521 expected failures)` when the 18 cases pass.
