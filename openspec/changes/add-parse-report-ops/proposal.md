# Proposal

## Why

A caller sometimes needs the document and its constraint failures together, for example to show
warnings to a user. The parse operations reject a document that fails only the constraint manifest,
so the caller gets the failures and no document. PRS-031 defines a report form of each parse
operation that returns both
([#18](https://github.com/cairn-proofs/oscal-bindings-rust/issues/18), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependency #17 (the
constraint step of the parse operations) is complete.

## What Changes

1. Add ten public report operations to `oscal_bindings::v1`:
   1. `parse_report`, the report form of `parse` (PRS-001).
   2. `parse_report_file`, the report form of `parse_file` (PRS-002).
   3. `parse_report_assessment_plan`, `parse_report_assessment_results`, `parse_report_catalog`,
      `parse_report_component_definition`, `parse_report_mapping_collection`,
      `parse_report_plan_of_action_and_milestones`, `parse_report_profile` and
      `parse_report_system_security_plan`, the report forms of the eight typed parsers (PRS-003).
2. Add the public type `oscal_bindings::v1::Report<D>`. It holds the document and one `Entry` for
   each constraint failure. Only crate code builds it.
3. A report operation applies each rule of its parse operation except PRS-015, and the limits that
   `docs/limits.md` documents for it:
   1. When only the constraint manifest rejects the input, the operation returns the document and
      one entry for each failure. Each entry has the `id`, the location, the message and the
      departure that the parse error of PRS-015 gives for the same failure.
   2. The document equals the value that the parse operation returns for the input without the
      failures. An accepted document gives no entry.
   3. Some inputs give the error of the parse operation and no document. These inputs are a
      schema failure, invalid JSON, a missing or unreadable file, another major version and a
      document-type mismatch.
   4. No limit counts the entries of a report (PRS-031.12).
4. Add three corpus adapters: `parse-report`, `parse-report-file` and `parse-report-typed`. The 10
   cases of these operations then run: `parse-report` (6), `parse-report-file` (2) and
   `parse-report-typed` (2).
5. Add tests for PRS-031.01 to PRS-031.13.
6. Update `docs/limits.md`. The `max-depth` row names the ten report operations, and the text
   states that no limit counts the entries of a report.
7. Update the record: the eleven `operations` entries, the statuses, the corpus result and the
   badge. Update the counts and the text that this change makes wrong in `README.md`,
   `docs/conformance.md`, `AGENTS.md`, `DEVELOPING.md` and `src/lib.rs`.

## Capabilities

### New Capabilities

None. PRS-031 defines each report operation and its behavior. The change adds no binding-local
requirement (SRF-001, SRF-002). For this reason the change sets `skip_specs: true`, as #17 did.

### Modified Capabilities

None.

## Impact

1. New source files: `src/v1/parse/report.rs`, `src/v1/parse/report/tests.rs`,
   `src/v1/corpus/parse_report.rs`, `src/v1/corpus/parse_report_file.rs` and
   `src/v1/corpus/parse_report_typed.rs`.
2. Changed source files: `src/lib.rs`, `src/v1.rs`, `src/v1/parse.rs`, `src/v1/corpus.rs`,
   `src/v1/corpus/input.rs`, `src/v1/corpus/tests.rs` and `xtask/src/surface/tests.rs`.
3. Other changed files: `conformance/expected-failures.txt`, `openspec/traceability.json`,
   `docs/conformance.md`, `docs/limits.md`, `README.md`, `AGENTS.md` and `DEVELOPING.md`.
4. Public API: eleven new items. No existing operation changes its behavior.
5. Dependencies: none.
6. The record: PRS-031 moves from `not-implemented` to `implemented`. The counts become
   `implemented (77)` and `not-implemented (80)`. The 10 lines of
   `conformance/expected-failures.txt` with the reasons `not run: no adapter for parse-report`,
   `not run: no adapter for parse-report-file` and `not run: no adapter for parse-report-typed`
   go out of the file, and 271 expected failures stay. The badge becomes
   `0.14.0+oscal.1.2.3 | 49% implemented | 100% pass (271 expected failures)`.
