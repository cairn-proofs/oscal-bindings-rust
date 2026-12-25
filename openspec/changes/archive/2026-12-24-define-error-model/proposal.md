# Proposal

## Why

Each operation of the binding reports its failures through one error type. The categories, the
category tree, the portable properties and the structured entry must exist before any operation.
Each later issue maps its failures to them
([#3](https://github.com/cairn-proofs/oscal-bindings-rust/issues/3), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)).

## What Changes

1. Add the public enum `oscal_bindings::v1::Category` with the eleven categories of ERR-001.
   Document-type mismatch is a subcategory of parse error. Each other category has no parent
   (ERR-009).
2. Add the public type `oscal_bindings::v1::Error`. It holds the category, a message, the path
   when a path is involved, and the structured entries. It implements `std::error::Error`, and it
   is `Send + Sync + 'static`. The one test method `is(Category)` is true for the category of the
   error and for each ancestor of that category (ERR-009).
3. Give `Error` the two properties of ERR-010, independent of the category. `limit()` gives the
   name of a documented limit. `version()` gives the declared version and the active release.
4. Add the public type `oscal_bindings::v1::Entry` for a structured entry of PRS-006. It holds a
   location as RFC 9535 Normalized Path text, a message, and the manifest `id` for a constraint
   failure. It also holds `departure()`: `D-` and three digits, or none (ERR-017). `Error` also
   states whether its list of entries is incomplete. PRS-012 gives the rule that sets it.
5. Mark each new public enum and struct `#[non_exhaustive]`, because a later contract release can
   add a case or a member.
6. Add unit tests for ERR-009.01 to ERR-009.05, ERR-010.01 and ERR-010.02. Each test uses an error
   that the code builds by hand, because no operation of the binding reports an error yet.
7. Add the record entries for the four new public types, and set ERR-001, ERR-009, ERR-010 and
   ERR-017 to `implemented`. Refresh `badge` and `docs/conformance.md` with the binding checker.
   The issue does not list this item. The change needs it to be correct: SRF-003 requires an entry
   for each public type, and SRF-016 requires `implemented` for each identifier that an entry
   cites.
8. Add the new source file to the layout of `DEVELOPING.md`.

## Capabilities

### New Capabilities

None. The contract requirements ERR-001, ERR-009, ERR-010 and ERR-017 of the pinned archive define
each public item that this change adds. The change adds no binding-local operation, so it has no
binding-local requirement to write (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New file: `src/v1/error.rs`.
2. Changed files: `src/v1.rs`, `src/lib.rs` (the crate doc comment), `openspec/traceability.json`,
   `docs/conformance.md` and `DEVELOPING.md`.
3. Public API: `Category`, `Error`, `Entry` and `Version` in `oscal_bindings::v1`. No public
   function creates an error. The constructors are crate-private.
4. Dependencies: none added. The library keeps no `[dependencies]`.
