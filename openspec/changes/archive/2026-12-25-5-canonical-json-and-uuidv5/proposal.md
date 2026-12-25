# Proposal

## Why

Three later features need the same two internal parts. The corpus comparison compares the
canonical form of two documents. The back-matter builder derives the `uuid` of a resource from a
key (BMB-004). Profile resolution derives the `uuid` of a resolved catalog from the canonical form
of the catalog (PRR-026). This change adds the canonical form and the UUID version 5 function, so
that each later feature uses one tested part
([#5](https://github.com/cairn-proofs/oscal-bindings-rust/issues/5), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). Issue #4 is done: the JSON
reader and the tree exist.

## What Changes

1. Add the canonical form of `docs/canonical-json.md` of the pinned archive, as a crate-private
   function over the JSON tree of the reader. The function does these steps:
   1. It normalizes each datetime value. A datetime value is a string value of a member with one of
      the names `collected`, `date`, `deadline`, `end`, `expires`, `last-modified`, `published`
      and `start`.
   2. It writes the tree with the JSON Canonicalization Scheme (JCS) of RFC 8785. Numbers use the
      ECMAScript number-to-string conversion.
   3. It reports an error for a number that has no finite IEEE 754 double value. RFC 8785,
      Section 3.2.2.3 requires an error for such a value.
2. Add a crate-private UUID version 5 function (RFC 9562, Section 5.5) over a namespace and the
   UTF-8 bytes of a name. Add the two namespace constants of the contract:
   `3942257f-e1cf-5e06-9c6f-eeb97ecabe77` for back-matter resources (BMB-004) and
   `97163b2a-fc30-5474-beff-01068438979c` for resolved catalogs (PRR-026).
3. Add a crate-private SHA-1 function (FIPS 180-4) for the UUID version 5 function.
4. Add the crate `ryu-js` as the first dependency of the library, for the ECMAScript number
   format. The Rust standard library format fails the RFC 8785 sample `43143ff3c1cb0959`: it
   gives `1424953923781206.3`, and RFC 8785 gives `1424953923781206.2`. `ryu-js` 1.0.4 gives the
   RFC 8785 value for each sample of Appendix B.
5. Add unit tests:
   1. The examples of `docs/canonical-json.md` and the samples of RFC 8785 (Sections 3.2.2 to
      3.2.4 and Appendix B).
   2. The identifier `51beb3e9-30bb-535f-ba49-e68d4661aaa9` for the key
      `https://example.org/policies/access-control` (BMB-004.01) and the identifier
      `daa01937-2576-5dc8-9fb0-4da240946a5e` for the key `https://example.org/policies/données`
      (BMB-004.03), with the namespace `3942257f-e1cf-5e06-9c6f-eeb97ecabe77`.
   3. A test that each namespace constant is the UUID version 5 of its URL in
      `docs/back-matter-keys.md` and `docs/resolved-catalog-uuid.md` of the pinned archive.
6. Add the new files and the dependency to `DEVELOPING.md`, `AGENTS.md`, `deny.toml` and
   `.agents/summary/dependencies.md`.

## Capabilities

### New Capabilities

None. The canonical form and the UUID version 5 function are crate-private. They add no public
operation and no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/json/canonical.rs`, `src/v1/uuid.rs` and `src/v1/uuid/sha1.rs`.
2. Changed files: `src/v1.rs`, `src/v1/json.rs`, `src/v1/json/tests.rs`, `Cargo.toml`,
   `Cargo.lock`, `fuzz/Cargo.lock`, `deny.toml`, `DEVELOPING.md`, `AGENTS.md` and
   `.agents/summary/dependencies.md`.
3. Public API: none.
4. Dependencies: the library gets `ryu-js` 1.0.4 (license `Apache-2.0 OR BSL-1.0`, no dependency
   of its own, `rust-version` 1.71). `deny.toml` allows `Apache-2.0`, so `cargo deny check`
   accepts the license expression.
5. The traceability record, `docs/conformance.md` and `docs/limits.md` do not change. BMB-004 and
   PRR-026 stay `not-implemented`, because the builder and profile resolution do not exist yet.
   The canonical form adds no limit.
