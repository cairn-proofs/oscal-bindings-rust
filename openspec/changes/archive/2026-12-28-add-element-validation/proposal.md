# Proposal

## Why

A caller must validate a fragment, such as an observation or a back-matter block, without a whole
document. The result must list each failure with a location, a message and, for a constraint, the
`id` of the manifest entry. ELV-001 to ELV-006, ERR-011 and CNS-018 define this operation and the
list of element types ([#19](https://github.com/cairn-proofs/oscal-bindings-rust/issues/19), part
of [#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #10 (the
typed model), #11 (the schema check) and #16 (the constraint kinds) are complete.

## What Changes

1. Add the public function `oscal_bindings::v1::element_types`. It returns the 244 element-type
   names: the kebab-case form of each canonical name of `names.json`, sorted by code point
   (ELV-002).
2. Add the public function `oscal_bindings::v1::validate_element`. It takes an element as JSON text
   or bytes and an element-type name, and returns a result (ELV-001):
   1. An unknown element-type name gives the unknown-element-type error and no result (ELV-003).
   2. The schema check uses the schema object that `names.json` gives for the type (`sites`). Each
      location is a Normalized Path in an array that holds only the element, so it starts with
      `$[0]` (ELV-006). The nested-union rule of PRS-014 applies.
   3. When the element conforms to the schema, the constraint check applies the element context
      queries of the type. An entry with no element context queries for the type gives no failure.
      The index of an element holds the keys of the nodes in the element (CNS-018). Each
      constraint failure carries the `id` and the location (ELV-005).
   4. A result with a schema failure lists no constraint failure (ELV-005).
3. Add the public type `oscal_bindings::v1::ElementValidation`, the result of `validate_element`. It
   states whether the element is valid and holds the failures as `Entry` values. It can state that
   the list is incomplete and identify the limit (ELV-004). Only crate code builds it.
4. Limits (ELV-004, ERR-011). `docs/limits.md` documents each limit:
   1. The `max-depth` limit of the JSON reader applies to `validate_element`. Over this limit, the
      operation reports the limit-exceeded category with the limit property, and returns no
      result.
   2. No limit counts the failures. Thus a result lists each failure and never states that its list
      is incomplete.
5. Enable the corpus cases `validate-element` (17 cases) and `element-types` (1 case) with two new
   adapters.
6. Add tests for ELV-001.01, ELV-001.02, ELV-002.01, ELV-002.02, ELV-003.01, ELV-004.01 to
   ELV-004.03, ELV-005.01 to ELV-005.04, ELV-006.01 to ELV-006.04, ERR-011.01, ERR-011.02 and
   CNS-018.01 to CNS-018.05.
7. Update the record: the three `operations` entries, the statuses, the corpus result and the
   badge. Update the counts and the text that this change makes wrong in `README.md`,
   `docs/conformance.md`, `docs/limits.md`, `AGENTS.md`, `DEVELOPING.md`, `src/lib.rs` and
   `src/v1.rs`.

The tests of ELV-002.01 and ELV-002.02 are not in the "Done when" list of #19. They are in this
change because #19 lists ELV-002 under "Contract", and `cargo xtask requirements` sets a
requirement to `implemented` only when a test cites it (AGENTS.md, rule 8).

## Capabilities

### New Capabilities

None. ELV-001 to ELV-006, ERR-011 and CNS-018 define each operation and its behavior. The change
adds no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`, as #17 and #18 did.

### Modified Capabilities

None.

## Impact

1. New source files: `src/v1/element.rs`, `src/v1/element/tests.rs`,
   `src/v1/corpus/validate_element.rs` and `src/v1/corpus/element_types.rs`.
2. Changed source files: `src/lib.rs`, `src/v1.rs`, `src/v1/parse.rs`, `src/v1/schema.rs`,
   `src/v1/schema/compile.rs`, `src/v1/schema/check.rs`, `src/v1/schema/tests.rs`,
   `src/v1/constraint.rs`, `src/v1/corpus.rs`, `src/v1/corpus/input.rs`,
   `src/v1/corpus/tests.rs` and `xtask/src/surface/tests.rs`.
3. Other changed files: `conformance/expected-failures.txt`, `openspec/traceability.json`,
   `docs/conformance.md`, `docs/limits.md`, `README.md`, `AGENTS.md` and `DEVELOPING.md`.
4. Public API: three new items. No existing operation changes its behavior.
5. Dependencies: none.
6. The record: CNS-018, ELV-001 to ELV-006 and ERR-011 move from `not-implemented` to
   `implemented`. The counts become `implemented (86)` and `not-implemented (71)`. The 18 lines of
   `conformance/expected-failures.txt` with the reasons `not run: no adapter for validate-element`
   and `not run: no adapter for element-types` go out of the file, and 253 expected failures stay.
   The badge becomes `0.14.0+oscal.1.2.3 | 54% implemented | 100% pass (253 expected failures)`.
