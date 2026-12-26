# Proposal

## Why

The decoder, the encoder and the public parse operations of later issues need a typed model of
OSCAL 1.2.3. The naming manifest `names.json` of the pinned archive records 244 types: 177
objects, 44 enums (24 open, 20 closed), 13 unions, 8 documents, 1 type of kind `single-or-many`
and the document union `OscalDocument`. A generator that reads the manifest and the schema keeps
the type names equal to the names of the other bindings (GEN-005). It also keeps the model in step
with the schema at each pin move
([#10](https://github.com/cairn-proofs/oscal-bindings-rust/issues/10), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #2 and #9
are done.

## What Changes

1. Add the command `cargo xtask gen`. It reads `names.json` and `oscal_complete_schema.json` from
   `data/` and writes the generated files of `src/v1/model/`. The output is committed.
   `cargo xtask gen --check` writes no file and fails when a committed file differs from the
   output. CI runs the check.
2. Add the public module `oscal_bindings::v1::model`. Each type of the manifest has its canonical
   name, also the two `control-implementation` types `ComponentDefinitionControlImplementation`
   and `SspControlImplementation` (GEN-005.01).
3. Generate one Rust form for each kind of the manifest:
   1. An object is a struct.
   2. A closed enum is an enum with one variant for each allowed value.
   3. An open enum is an enum with one variant for each allowed value, and one variant that keeps
      a value that is not in the list.
   4. A union is an enum with one variant for each `property` of its manifest entry.
   5. A document is a struct that holds the body and the optional `$schema` member.
   6. The type of kind `single-or-many` is an enum of one item or a list of items.
   7. `OscalDocument` is an enum with one variant for each of the eight document types.
4. Expose each schema definition that wraps one scalar value as a constrained scalar type
   (GEN-006.01). In Rust this is a newtype with a checked constructor and `Deref` to the scalar,
   because a type alias holds no constraint. The model has 15 such types: one for each schema datatype that a field reaches, for example
   `UuidDatatype` and `TokenDatatype`, and `IntegerDatatype`, which no field reaches and GEN-006
   still covers.
   `BooleanDatatype` has no constraint beyond its JSON type, so a field of that datatype is a
   `bool`. The document union and the type of kind `single-or-many` stay types with their
   manifest names (GEN-006.02).
5. Put the 15 scalar types in `oscal_bindings::v1::model`, next to the 244 manifest types, with no
   record entry. Reason: they are generated model types (item 4 of the issue scope), and CRL-004
   puts the generated model types in that module.
6. Name each field in snake case of its OSCAL key, with a raw identifier for a Rust keyword. Keep a
   crate-private table from each field to its OSCAL key for the codec of #12.
7. Let a caller build each value with public fields and a constructor that takes the required
   fields. Each generated struct and enum is `#[non_exhaustive]`, so a later OSCAL 1.x release can
   add an optional field or an allowed value in the same namespace (VER-001.01). The design records
   the reason.
8. Write the `description` of the schema as the doc comment of each type and field.
9. Add tests that cite GEN-005 and GEN-006. The issue asks for a test that each of the 244 manifest
   types exists with its name, and that no other public type is under `v1::model`. This change
   reads that test as: the public types under `v1::model` are the 244 manifest types and the 15
   scalar types, and no other type. A further test checks that the generator output is
   deterministic.
10. Record the compile time of the crate with the generated model in `DEVELOPING.md`.

## Capabilities

### New Capabilities

None. The contract requirements GEN-005 and GEN-006 define the model types. SRF-001 and SRF-003
give a generated model type and its members no record entry, and the binding-local requirement
CRL-004 already puts the model types in `oscal_bindings::v1::model`. The generator is a tool of
the repository, not a public operation. For these reasons the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `xtask/src/generate.rs`, `xtask/src/generate/tests.rs`, `src/v1/model.rs`, the
   generated files `src/v1/model/types.rs`, `src/v1/model/scalar.rs` and `src/v1/model/keys.rs`,
   and the tests `src/v1/model/tests.rs`.
2. Changed files: `xtask/src/lib.rs`, `xtask/src/main.rs`, `src/v1.rs`, `src/v1/json.rs`,
   `src/v1/json/read.rs`, `.github/workflows/ci.yml`, `DEVELOPING.md`, `README.md`, the table
   "Where code lives" of `AGENTS.md`, `openspec/traceability.json` and `docs/conformance.md`.
3. Public API: the module `oscal_bindings::v1::model` and its 259 types.
4. Dependencies: none. The library keeps `ryu-js` and `regex`. The generator uses the
   `serde_json` and `sha2` dependencies that `xtask` already has.
5. The record: GEN-005 and GEN-006 change from `not-implemented` to `implemented`, and the badge
   changes from `12% implemented` to `13% implemented` (21 of 157 statuses).
   `docs/limits.md` does not change, because the model adds no limit.
