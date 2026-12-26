# Proposal

## Why

The constraint manifest `manifest/1.2.3/constraints.json` holds 5,709 RFC 9535 queries, and 555
of them are distinct. A binding evaluates these queries, and it does not implement Metapath
(CNS-006). The archive ships no evaluator for Rust. This change adds the query engine that the
constraint kinds of #16 then use
([#15](https://github.com/cairn-proofs/oscal-bindings-rust/issues/15), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #4 and #8
are done.

## What Changes

1. Add the crate-private module `v1::query`. It parses one query text into a compiled query, and
   it evaluates a compiled query on a JSON tree of `v1::json`. The input is the tree, and the
   output is the selected nodes, each with its location.
2. The engine supports the syntax that the pinned manifest uses, as RFC 9535 defines it:
   1. The root identifier `$` and the child segment in bracket notation.
   2. The name selector, the wildcard selector and the index selector.
   3. The descendant segment in bracket notation, `..[...]`.
   4. A segment with more than one selector.
   5. The filter selector with `==`, `&&`, `||`, `!`, parentheses, existence tests, and the
      function `match()`.
3. The engine returns an error for each other query text. The error tells an invalid RFC 9535
   query from a valid query with syntax that the engine does not support, for example `!=`, a
   comparison operator, a slice, `count`, `length`, `search`, `value` or the dot notation.
4. The location of each selected node is its RFC 9535 Normalized Path. The union of several
   queries gives each node once, because two selections with the same location are the same
   node. The union is in the order of locations.
5. Add the order of locations of CNS-026 to the existing type `v1::json::Location`, as one
   comparison function. Index segments compare as numbers, name segments by Unicode code point,
   and a prefix comes first.
6. `match()` compiles its pattern with the I-Regexp dialect of `v1::pattern`, the mapping of
   #8.
7. The engine identifies a node by its location. It does no search of a list to find a node, and
   a union sorts the locations once.
8. Add tests:
   1. Unit tests for each selector, each filter operator, `match()`, the location form and the
      location order, with the cases of RFC 9535 and the vectors of CNS-006.01 and CNS-026.01
      to CNS-026.04.
   2. A test that each of the 555 distinct queries of the pinned manifest parses.
   3. An ignored benchmark on the generated input of the JSON reader benchmark (#4).
9. Leave the traceability record and `docs/conformance.md` as they are. The tests do not cite
   CNS-006, CNS-026 or their scenarios, so the two requirements stay `not-implemented`. Each
   scenario describes the selection or the order of nodes in the constraint check of a document,
   and no operation of this change checks a document. The operation that meets a scenario cites
   it, as #8 and #9 decided for PRS-007 and the datatype requirements.

## Capabilities

### New Capabilities

None. The query engine and the order of locations are crate-private. They add no public operation
and no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`, as #8 and #9 did.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/query.rs`, `src/v1/query/parse.rs`, `src/v1/query/eval.rs` and
   `src/v1/query/tests.rs`.
2. Changed files: `src/v1.rs`, `src/v1/json.rs`, `src/v1/json/location.rs`,
   `src/v1/json/tests.rs`, `DEVELOPING.md` and `AGENTS.md`.
3. Public API: none.
4. Dependencies: none. The engine uses `regex` through `v1::pattern`.
5. The record: no change. CNS-006 and CNS-026 stay `not-implemented`, and the badge text does not
   change. `docs/limits.md` does not change, because the nesting limit of the parser applies to
   the vendored queries and to no input of an operation.
