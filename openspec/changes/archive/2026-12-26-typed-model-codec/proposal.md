# Proposal

## Why

The parse and serialize operations of
[#13](https://github.com/cairn-proofs/oscal-bindings-rust/issues/13) need a typed document. They
also need one writer that gives OSCAL keys, omits each absent optional field, never writes null,
and keeps each datetime and each number as read. The typed model of #10 has no decoder and no
encoder. This change adds them as crate-private code
([#12](https://github.com/cairn-proofs/oscal-bindings-rust/issues/12), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #4, #5, #9
and #10 are done.

## What Changes

1. `cargo xtask gen` writes a fourth file, `src/v1/model/codec.rs`. It holds a decoder and an
   encoder for each of the 244 manifest types and for each of the 15 scalar types. The decoder
   reads a JSON tree that the schema check of #11 accepted. The encoder writes JSON text.
2. Add the crate-private module `v1::codec`. It holds the two traits, the helpers of the
   generated code, the one JSON writer, and the entry functions `decode`, `encode_text` and
   `encode_bytes`. `encode_bytes` returns the bytes of `encode_text`, so the two paths cannot
   write different keys (SER-001.02).
3. The encoder writes each member under its OSCAL key (SER-001.01). It writes no member for an
   absent optional field or an empty array, and it writes no null (SER-001.03, SER-001.04). It
   writes the members in the property order of the schema, with no whitespace.
4. An open enum keeps a value that is not in its list, at each depth (PRS-009). A datetime keeps
   its text, so the encoder writes the same offset, the same instant and each fraction digit
   (SER-005).
5. **BREAKING** (public model types): `IntegerDatatype`, `NonNegativeIntegerDatatype` and
   `PositiveIntegerDatatype` hold the number text, as `DecimalDatatype` already does. Their
   `new` takes text and checks the JSON number grammar, the integer value and the minimum. They
   dereference to `str` and are no longer `Copy`. Reason: item 5 of the issue scope requires
   that numbers keep their text through a round trip, and a `u64` or an `i64` cannot keep the
   text `1.0` or `1e2`, which the schema accepts as integers.
6. A decode failure is a parse error with a message that starts with `internal error`, and it
   never panics (item 6 of the issue scope).
7. `src/v1/model/keys.rs` becomes test-only (`#[cfg(test)]`). The tests use it to check that each
   member name of the encoder output is an OSCAL key.
8. Add unit tests with the vectors of SER-001.01 to SER-001.04, SER-005.01 to SER-005.03 and
   PRS-009.02, and a test that round-trips each of the 39 valid JSON documents of the corpus
   and compares the canonical forms.

## Capabilities

### New Capabilities

None. The codec is crate-private. It adds no public operation and no binding-local requirement
(SRF-001, SRF-002). For this reason the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/codec.rs`, `src/v1/codec/tests.rs` and the generated
   `src/v1/model/codec.rs`.
2. Changed files: `src/v1.rs`, `src/v1/model.rs`, the generated `src/v1/model/scalar.rs`,
   `src/v1/model/tests.rs`, `src/v1/json/canonical.rs`, `src/v1/schema.rs`,
   `src/v1/schema/number.rs`, `xtask/src/generate.rs`, `xtask/src/generate/tests.rs`,
   `xtask/tests/cli.rs`, `DEVELOPING.md` and `AGENTS.md`.
3. Public API: the three integer scalar types of item 5. No new public item, and no change to
   `operations` of the record.
4. Dependencies: none.
5. The record: no change. No test cites PRS-009, SER-001 or SER-005, so the three requirements
   stay `not-implemented`, and the badge text does not change. The public operations of #13
   cite the scenarios.
