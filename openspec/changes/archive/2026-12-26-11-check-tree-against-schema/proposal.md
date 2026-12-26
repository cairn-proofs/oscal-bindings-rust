# Proposal

## Why

A parse error must carry one structured entry for each fault of the schema. The entry must have
the location of the failing node, and the entries must come from the document type that the root
key selects and from the union branch that a distinguishing property selects. An entry must also
carry the departure of a contract rule that the vendored schema does not have. A general JSON
Schema crate counts faults in its own way and knows no departure, so it cannot give these results.
This change adds a crate-private schema check that the parse operations of
[#13](https://github.com/cairn-proofs/oscal-bindings-rust/issues/13) call
([#11](https://github.com/cairn-proofs/oscal-bindings-rust/issues/11), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #3, #4, #8
and #9 are done.

## What Changes

1. Add the crate-private module `v1::schema`. It compiles the vendored
   `oscal_complete_schema.json` and `names.json` once, and checks a JSON tree from the reader of
   `v1::json` against them. It applies the keywords `type`, `$ref`, `properties`, `items`,
   `minItems`, `required`, `additionalProperties`, `anyOf`, `allOf`, `enum`, `pattern`, `minimum`
   and, at the root, `oneOf`. It reads no `format` keyword (PRS-016). It applies the datatype
   checks of `v1::datatype` and compiles each other pattern with `v1::pattern` (PRS-007).
2. Give each fault one failing node (PRS-021). A rejected value is one fault at the value, also
   when it fails several keywords. An unknown member is a fault at the object that holds it. An
   absent required member is a fault at the object that lacks it. Each other fault is a fault at
   its node. Each fault gives one structured entry (PRS-006, PRS-022).
3. Select the document type by the root key (PRS-013). An input that is not an object, or that has
   no root key, gives a parse error that states that the input names no OSCAL document type, with
   no entry. Select the branch of a union of `names.json` by its distinguishing property
   (PRS-014).
4. Require the five flags of PRS-032: `type` of an assessment subject, `id` of a parameter,
   `uuid` and `type` of a party, `href` of an import, and `param-id` of a set-parameter.
5. Carry each entry. The binding has no limit that counts the entries, so no parse error states
   that its list is incomplete (PRS-012). `docs/limits.md` states this.
6. Give an entry the departure of ERR-017 as PRS-030 states. Vendor `openspec/requirements.json`
   of the pinned archive into `data/` without change, with the byte test of `tests/pin.rs`.
7. Check the tree in one walk with time and memory linear in the input. The walk identifies each
   node by its location and recurses once for each level of the tree, so the depth limit of the
   reader bounds the recursion.
8. Add unit tests on in-memory trees with the vectors of PRS-013.01, PRS-013.02, PRS-014.01,
   PRS-014.02, PRS-021.01 to PRS-021.04, PRS-022.01, PRS-030.01 to PRS-030.08 and PRS-032.01 to
   PRS-032.06. The tests do not cite these identifiers, so the traceability record does not
   change. Each scenario describes a parse, and the parse operation of #13 cites them when it runs
   the corpus cases. This follows the decision of #8 and #9.
9. Add an ignored benchmark that checks a large document with one invalid field and fails when
   the time or the memory for each input byte grows. A counting allocator in `xtask` measures the
   memory.

## Capabilities

### New Capabilities

None. The schema check is crate-private. It adds no public operation and no binding-local
requirement (SRF-001, SRF-002). For this reason the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/schema.rs`, `src/v1/schema/compile.rs`, `src/v1/schema/check.rs`,
   `src/v1/schema/departure.rs`, `src/v1/schema/number.rs`, `src/v1/schema/tests.rs`,
   `data/openspec/requirements.json` and `xtask/src/alloc.rs`.
2. Changed files: `src/v1.rs`, `src/v1/json.rs`, `xtask/src/lib.rs`, `.github/workflows/ci.yml`,
   `docs/limits.md`, `DEVELOPING.md` and `AGENTS.md`.
3. Public API: none.
4. Dependencies: none. The library keeps `ryu-js` and `regex`.
5. The record: no change. The nine requirements stay `not-implemented`, and the badge text does
   not change.
