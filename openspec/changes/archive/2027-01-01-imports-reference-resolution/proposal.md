# Proposal

Source: [#21](https://github.com/cairn-proofs/oscal-bindings-rust/issues/21), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)

## Why

A profile, a system security plan, an assessment plan, assessment results and a component
definition import other documents by `href`. Each binding must read the same target for the same
reference. The binding must read a target only through a resolver that the caller gives. The
dependencies are complete: the public parse operations (#13) and the URI parser of the datatype
checks (#9).

## What Changes

1. Add a public resolver trait, with an implementation for closures (REF-001). The resolver takes
   an absolute URI with no fragment. It gives the bytes and the retrieval URI, or an error in the
   not-found or the read-error category. The resolver is synchronous.
2. Add a public operation that resolves one import reference of a parsed document (REF-010). It
   takes the document, the import reference, a base URI or none, and a resolver. It returns the
   parsed target and the base URI of the target.
3. The operation checks the base URI against the production `URI` of RFC 3986 before any other
   step. A base URI that does not match gives the reference-error category (REF-002).
4. The operation resolves an `href` by RFC 3986, Section 5, with a strict parser, on the URI
   parser of #9. It removes the fragment and applies no other normalization. A relative `href`
   with no base URI gives the reference-error category (REF-003).
5. The operation checks the document type of the target against the types that each import
   reference allows (REF-004).
6. A fragment reference names the first back-matter resource whose `uuid` is the text after `#`,
   character for character. The search covers the back matter of the document. For
   `import-component-definition`, it also covers the targets of earlier imports. Each earlier
   import resolves once, and only when the search reaches it (REF-005, REF-013).
7. The operation selects the first candidate of the resource by its media type (REF-006,
   REF-014). It reads its bytes (REF-007), and selects JSON or YAML by the first byte
   (REF-009). This binding offers no YAML. A YAML candidate is not a candidate, and a target
   that does not start with `{` gives the parse-error category.
8. The operation checks each `hash` of an `rlink` before the parse (REF-008). It supports the eight
   algorithms of the schema enum: SHA-224, SHA-256, SHA-384, SHA-512, SHA3-224, SHA3-256, SHA3-384
   and SHA3-512. It compares hexadecimal digits in any case. An unsupported algorithm or a digest
   that differs gives the integrity-error category.
9. Add the library dependencies `sha2` and `sha3` of the RustCrypto project for the digests, as #21
   states.
10. Enable the 52 corpus cases of `resolve-import` with a new adapter. The 3 cases with `yaml`
    `true` stay not run, because the binding offers no YAML. The runner runs the 5 cases with
    `yaml` `false`.
11. Add tests for the scenarios of REF-001 to REF-010, REF-013 and REF-014. Add a test that the
    operation does not call the resolver for a fragment with no resource, for a relative `href`
    with no base URI, and for a relative base URI.
12. Update the record: the `operations` entries, the statuses, the corpus result and the badge.
    Update the counts and the text that this change makes wrong.

## Capabilities

### New Capabilities

None. REF-001 to REF-010, REF-013 and REF-014 define each operation and its behavior. The change
adds no binding-local requirement (SRF-001, SRF-002). For this reason the change sets
`skip_specs: true`, as the changes of #19 and #20 did.

### Modified Capabilities

None.

## Impact

1. Public API: the resolver trait, the resolve operation, and four types. The types name an import
   reference, a resolver result, a resolver error and a resolved target. No existing operation
   changes its behavior.
2. Dependencies: `sha2` 0.11 and `sha3` 0.12, each MIT OR Apache-2.0 with Rust 1.85. `Cargo.lock`
   already holds `sha2` 0.11.0 as a dependency of `xtask`.
3. The record: REF-001 to REF-010, REF-013 and REF-014 move from `not-implemented` to
   `implemented`. The counts become `implemented (103)` and `not-implemented (54)`. The 49 lines of
   `conformance/expected-failures.txt` with the reason `not run: no adapter for resolve-import` go
   out of the file, and 186 expected failures stay. The badge becomes
   `0.14.0+oscal.1.2.3 | 65% implemented | 100% pass (186 expected failures)`.
4. REF-011, REF-012, REF-015 and REF-016 are not in this change. REF-012 stays `not-offered`.
