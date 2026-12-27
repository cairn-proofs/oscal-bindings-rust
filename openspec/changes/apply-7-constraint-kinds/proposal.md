# Proposal

## Why

The manifest `manifest/1.2.3/constraints.json` has 320 entries of seven kinds: `allowed-values`
(194), `is-unique` (47), `matches` (24), `index-has-key` (23), `index` (20), `has-cardinality` (7)
and `expect` (5). The archive ships no evaluator for Rust, so this binding applies the kinds
itself ([#16](https://github.com/cairn-proofs/oscal-bindings-rust/issues/16), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The parse operations (#17)
and element validation (#19) need this check. The dependencies #3, #8 and #15 are done.

## What Changes

1. Add the crate-private module `v1::constraint`. It loads the vendored manifest once, checks its
   `format` and its `oscal-release` before use, and builds the entries of the seven kinds.
2. The check of a document or of an element gives the failures of the manifest:
   1. The context nodes and the target nodes of each entry (CNS-007), and the context nodes of
      each item of a list of items of a `single-or-many` element (CNS-023).
   2. `allowed-values` with the applicable set of a node, and a character-for-character
      comparison (CNS-008, CNS-025).
   3. `matches` (CNS-010), `has-cardinality` (CNS-011) and `expect` (CNS-016).
   4. The keys of the key fields (CNS-012), `is-unique` (CNS-013), `index` with its partial flag
      (CNS-014), and `index-has-key` (CNS-015).
   5. Each failure has the position of its entry in the manifest and a location, and an entry
      gives at most one failure for one location, or for one location and one key (CNS-017).
3. A failure keeps its entry by its position in the manifest and not by `id`. The `index` entry
   and the `index-has-key` entry of `oscal-index-system-implementation-component-uuid-service`
   share an `id`, and only the second has `departure`.
4. An entry that is not `reportable` gives no failure. A non-reportable `allowed-values` entry
   stays in the applicable sets, because CNS-008 counts each entry that selects a node. This
   refines item 1 of #16 ("skip an entry that is not reportable"). `design.md` gives the reason.
5. Extend the crate-private query engine `v1::query` with the evaluation of a query on an array
   that holds only one node of the input (CNS-007, CNS-024).
6. No step is quadratic in the size of the input. The check adds no limit, so `docs/limits.md`
   does not change.
7. Add tests:
   1. Unit tests for the scenarios CNS-006.01, CNS-007.02, CNS-008.01, CNS-008.02, CNS-010.01,
      CNS-011.01, CNS-012.01, CNS-012.02, CNS-013.01, CNS-014.01, CNS-014.03, CNS-014.04,
      CNS-015.01, CNS-015.02, CNS-016.01, CNS-017.01 to CNS-017.03, CNS-023.01, CNS-023.02,
      CNS-024.01, CNS-025.01 and CNS-026.01 to CNS-026.04.
   2. An archive test that the check gives the `expected-constraints` of each of the 240 `parse`
      cases that have them, and no failure for each valid corpus document.
   3. An ignored benchmark on the generated input of the JSON reader benchmark. It shows that the
      time grows linearly.
8. The tests cite the requirements of the scenarios of item 7.1. CNS-006, CNS-007, CNS-008,
   CNS-010 to CNS-017, CNS-023 to CNS-026 become `implemented`. CNS-006, CNS-024 and CNS-026 are
   not in the contract list of #16. #4 and #15 left their citations to the change that checks a
   document, and this change does.

## Capabilities

### New Capabilities

None. The constraint check is crate-private. It adds no public operation and no binding-local
requirement (SRF-001, SRF-002). For this reason the change sets `skip_specs: true`, as #8, #9 and
#15 did.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/constraint.rs`, `src/v1/constraint/load.rs`,
   `src/v1/constraint/nodes.rs`, `src/v1/constraint/key.rs`, `src/v1/constraint/kinds.rs` and
   `src/v1/constraint/tests.rs`.
2. Changed files: `src/v1.rs`, `src/v1/query.rs`, `src/v1/query/eval.rs`,
   `src/v1/query/tests.rs`, `DEVELOPING.md`, `AGENTS.md`, `openspec/traceability.json` and
   `docs/conformance.md`.
3. Public API: none.
4. Dependencies: none.
5. The record: 15 requirements move from `not-implemented` to `implemented`, so the counts become
   `implemented (73)` and `not-implemented (84)`. The badge becomes
   `0.14.0+oscal.1.2.3 | 46% implemented | 100% pass (521 expected failures)`. `operations`,
   `corpus`, `conformance/expected-failures.txt` and `docs/limits.md` do not change. The 240
   `parse` cases with `expected-constraints` stay expected failures until #17 adds the parse step.
