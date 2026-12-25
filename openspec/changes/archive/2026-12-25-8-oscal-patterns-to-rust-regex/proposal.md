# Proposal

## Why

The schema check, the `matches` entries of the constraint manifest and the `match()` function of
the manifest queries each match a string against a pattern. These patterns are XML Schema patterns
or I-Regexps (RFC 9485). The `regex` crate gives other meanings to `\s`, `\S`, `.` and `$`, so a
direct use of a pattern changes which documents are valid (PRS-007). This change adds one tested
translator and one compiled form of each pattern, so that each later feature uses the same mapping
([#8](https://github.com/cairn-proofs/oscal-bindings-rust/issues/8), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). Issues #2 and #3 are done.

## What Changes

1. Add a crate-private translator from a pattern to a pattern of the `regex` crate. It has two
   dialects:
   1. The schema dialect, for a `pattern` keyword of the vendored schema. `\s` is TAB, LF, CR and
      SPACE, and `\S` is each other character. `.` is each character except LF and CR. `\p{L}` and
      `\p{N}` are the Unicode categories. `^` and `$` are the start and the end of the string only,
      never the point before a final LF.
   2. The I-Regexp dialect, for the `pattern` of a `matches` entry and for the second argument of
      `match()`. The parser accepts only the syntax of RFC 9485 and rejects other syntax. `.` has
      the same meaning as in the schema dialect. A pattern matches the full string, as CNS-010 and
      RFC 9535 `match()` state.
2. Add a crate-private compiled pattern. It compiles the translated pattern once with the `regex`
   crate, with Unicode mode on and an explicit size limit on the compiled program. A crate-private
   cache gives one shared compiled pattern for each dialect and source text. The `regex` crate
   matches in linear time, so no pattern gives a backtracking attack.
3. Add the crate `regex` as a dependency of the library.
4. Add tests:
   1. Tests with the vectors of PRS-007.01 and PRS-007.03 to PRS-007.06. They use the characters U+00A0, U+FEFF,
      U+3000, U+000B, U+2028 and U+000D, and the patterns of the pinned archive.
   2. A test that each `pattern` keyword of the schema and each `matches` pattern of the manifest
      compiles.
   3. A test that each `match()` pattern of the manifest queries is an I-Regexp.
5. Add `docs/regex.md`: the mapping, with one example for each rule, and the size limit.
6. Leave the traceability record and `docs/conformance.md` as they are. The tests do not cite PRS-007
   or its scenarios, because PRS-007.04 to PRS-007.06 need parse and serialize (#12 and #13) and
   PRS-007 needs the PRS-028 correction (#9). The citations arrive with #12 and #13. This differs from
   the wording of issue #8, "tests for PRS-007.01 and PRS-007.03 to PRS-007.06", which asks for
   cited scenario tests. The tests and vectors are here, and only the citation moves.

## Capabilities

### New Capabilities

None. The translator, the compiled pattern and the cache are crate-private. They add no public
operation and no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/pattern.rs`, `src/v1/pattern/translate.rs`, `src/v1/pattern/tests.rs` and
   `docs/regex.md`.
2. Changed files: `src/v1.rs`, `Cargo.toml`, `Cargo.lock`, `fuzz/Cargo.lock`, `deny.toml`,
   `DEVELOPING.md`, `AGENTS.md` and `.agents/summary/dependencies.md`.
3. Public API: none.
4. Dependencies: the library gets `regex` 1.13.2 (license `MIT OR Apache-2.0`, `rust-version`
   1.65) and its dependencies `regex-syntax`, `regex-automata`, `aho-corasick` and `memchr`. The
   licenses of `deny.toml` allow each of them.
5. The record: no change. PRS-007 stays `not-implemented`, and the badge text does not change. `docs/limits.md` does not change, because the size limit rejects no pattern of the
   pinned archive and no input of an operation.
