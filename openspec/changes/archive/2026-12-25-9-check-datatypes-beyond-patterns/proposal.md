# Proposal

## Why

For six datatypes, the schema pattern is not the full rule. The contract adds these rules:

1. The grammar of RFC 3339 and of RFC 3986.
2. No control character in an email address.
3. Strict base64.
4. A correction of the two date patterns.
5. The `format` keyword decides nothing.

No Rust standard type keeps seven fraction digits of a datetime. This change adds one
crate-private check for the six datatypes. The schema check, element validation and the builders
of later issues then call the same code
([#9](https://github.com/cairn-proofs/oscal-bindings-rust/issues/9), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The dependencies #3 and #8
are done.

## What Changes

1. Add the crate-private module `v1::datatype`. It has one check function for the six datatypes
   `DateDatatype`, `DateTimeWithTimezoneDatatype`, `URIDatatype`, `URIReferenceDatatype`,
   `EmailAddressDatatype` and `Base64Datatype`. The function returns a fault that names each rule
   that rejects the value.
2. Add a crate-private datetime type. It keeps the instant, the offset and each significant
   fraction digit of the written text (PRS-008). It compares two values by instant, with all
   fraction digits and with no floating point.
3. Apply the correction of PRS-028 to the `DateDatatype` and `DateTimeWithTimezoneDatatype`
   patterns. A leap day of a year from 1904 to 1996 is valid. Each offset from `-14:00` to
   `+14:00`, with minutes from `00` to `59`, is valid. `19-02-29` and `19-02-29T00:00:00Z` are
   invalid. A datetime must also match the production `date-time` of RFC 3339 (PRS-019).
4. Add a parser of the productions `URI` and `URI-reference` of RFC 3986 (PRS-017). It applies the
   ABNF strictly and changes no value. It gives the five components scheme, authority, path, query
   and fragment.
5. Apply the email rule of PRS-018: the schema patterns, and no ASCII control character. Apply no
   other email rule.
6. Apply base64 as RFC 4648, Section 4, with padding and zero pad bits (PRS-033).
7. Read no `format` keyword (PRS-016). An archive test proves that the four datatypes with a
   `format` keyword in the vendored schema have a check of this module.
8. Add the fuzz target `parse_uri` and the task `mise run fuzz-uri`, which runs it for 300
   seconds.
9. Add tests with the vectors of PRS-008.02, PRS-016.01, PRS-017.01 to PRS-017.13, PRS-018.01 to
   PRS-018.03, PRS-019.01, PRS-028.01 to PRS-028.13 and PRS-033.01 to PRS-033.03. The tests do not
   cite these identifiers, so the traceability record does not change. Each scenario describes a
   parse, a serialization, element validation or a builder, and none of these operations exists
   yet. This follows the decision of #8 for PRS-007. The operation that meets a scenario cites it.

## Capabilities

### New Capabilities

None. The check, the datetime type and the URI parser are crate-private. They add no public
operation and no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/datatype.rs`, `src/v1/datatype/datetime.rs`, `src/v1/datatype/uri.rs`,
   `src/v1/datatype/base64.rs`, `src/v1/datatype/tests.rs` and
   `fuzz/fuzz_targets/parse_uri.rs`.
2. Changed files: `src/v1.rs`, `src/fuzzing.rs`, `src/v1/pattern.rs`, `src/v1/pattern/tests.rs`,
   `fuzz/Cargo.toml`, `mise.toml`, `DEVELOPING.md` and `AGENTS.md`.
3. Public API: none.
4. Dependencies: none. The library keeps `ryu-js` and `regex`.
5. The record: no change. The seven requirements stay `not-implemented`, and the badge text does
   not change. `docs/limits.md` does not change, because the checks add no limit.
