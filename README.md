# oscal-bindings (Rust)

<p align="center">
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/blob/main/docs/conformance.md"><img alt="oscal-bindings-specs" src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fcairn-proofs%2Foscal-bindings-rust%2Fmain%2Fopenspec%2Ftraceability.json&query=%24.badge&label=oscal-bindings-specs"></a>
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/actions/workflows/ci.yml?query=branch%3Amain"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/cairn-proofs/oscal-bindings-rust/ci.yml?branch=main&label=CI"></a>
  <a href="https://www.rust-lang.org/"><img alt="Rust versions" src="https://img.shields.io/badge/Rust-%3E%3D1.85-blue"></a>
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache%202.0-blue"></a>
</p>

A Rust binding of [OSCAL](https://pages.nist.gov/OSCAL/) (Open Security Controls Assessment Language). It implements
the language-neutral contract of [cairn-proofs/oscal-bindings-specs](https://github.com/cairn-proofs/oscal-bindings-specs).

> [!IMPORTANT]
> **Early development.** The public API holds the version constants, the error model, the generated typed
> model of OSCAL 1.2.3, the document facade, the assessment period, the parse operations, the serialize
> operations, element validation, the back-matter builders, and the resolution of import references. The API can
> change without notice.

## What works today

The public API, in the module `oscal_bindings::v1`, is:

- **Version constants.** `OSCAL_RELEASE` is the OSCAL release of the binding (`"1.2.3"`). `SPEC_VERSION` is the version
  of the pinned spec artifact.
- **The error model.** Every failure is one `Error` with a `Category`. The eleven categories form the tree of the
  contract, so `Error::is` also matches an ancestor category. An `Error` can carry the file path, the name of the limit
  that it hit, the declared and active OSCAL versions (`Version`), and structured `Entry` values with a failing
  location in RFC 9535 form. Only the crate builds an `Error`.
- **The typed model.** `v1::model` holds the 244 types of the naming manifest and 15 constrained scalar types, with
  the canonical names of GEN-005 and GEN-006. `cargo xtask gen` writes the model from the manifest and the schema of
  the pinned archive, and `cargo xtask gen --check` compares the committed files with the output. The parse operations
  return these types, and the serialize operations accept them.
- **Parse and serialize.** `parse` reads OSCAL JSON text or bytes, checks the schema and the constraint manifest,
  and decodes one document. `parse_file` reads a file, and the eight typed parsers return one document wrapper
  each. `is_valid` returns whether an input parses, and returns false for each parse error. `serialize` writes
  compact OSCAL JSON text, and `serialize_bytes` writes the same JSON as bytes. The sealed `Document` trait covers
  `OscalDocument` and the eight wrappers. `parse_report`, `parse_report_file`, and the eight typed report forms
  return a `Report` with the document and one `Entry` for each constraint failure, so a constraint failure is not an
  error for these forms.
- **Document facade.** `DocumentFacade` wraps an `OscalDocument` or one of the eight document wrappers. Its
  accessors give the wrapper, body, metadata, OSCAL version, and body `uuid`. `DocumentFacade::parse` and
  `DocumentFacade::parse_file` have the same behavior as `parse` and `parse_file`. `assessment_period` reads the
  task timing of an assessment plan or the result dates of assessment results. `AssessmentPeriod` holds the two
  optional bounds, and `DocumentBody` holds the borrowed body of one document type.
- **Element validation.** `element_types` lists the 244 element-type names of OSCAL 1.2.3. `validate_element`
  reads one standalone element of JSON text or bytes and a name from that list. It checks the schema object of the
  type, and then the element context queries of the constraint manifest. It returns an `ElementValidation` with one
  `Entry` for each failure, and each location starts at `$[0]`. An unknown type gives
  `Category::UnknownElementType`, and a nesting depth over 128 gives `Category::LimitExceeded` with the `max-depth`
  limit.
- **Back-matter builders.** `HashBuilder` builds a hash from a digest and an optional algorithm. `RlinkBuilder`
  builds an rlink from a reference, an optional media type, and optional hashes. `ResourceBuilder` builds a resource
  from an optional title, description, rlinks, identifier, key, and document identifiers. The resource builder
  generates a UUID version 4 when the caller gives no identifier or key, and derives a UUID version 5 when the
  caller gives a key. Each builder validates its complete element. `DocumentIdInput` holds one raw document
  identifier for a resource.
- **Import resolution.** `resolve_import` resolves one import reference of a document through the `Resolver` of
  the caller, and returns a `ResolvedImport` with the parsed target and its base URI. `ImportReference` names the
  import, and `Retrieved` and `ResolverError` are the result and error types of the resolver.

The crate-private implementation includes:

- a JSON reader that keeps open containers on the heap and does not recurse, with a nesting-depth limit of 128;
- the canonical JSON form of RFC 8785;
- a translator from the XML Schema and I-Regexp patterns of OSCAL to the `regex` crate, with a compiled-pattern cache;
- UUID versions 4 and 5 with the two namespace constants of the contract;
- a runner for the conformance corpus of the pinned spec artifact.

The [conformance report](docs/conformance.md) gives the status of each requirement. The badge above states the same
result in one line. The corpus has 632 cases. Adapters run the `round-trip`, `parse`, `parse-typed`, `parse-file`,
`assessment-period`, `validate-element`, `element-types`, `build-resource`, `build-hash`, `build-rlink`, `facade`,
`resolve-import`, `parse-report`, `parse-report-file`, and `parse-report-typed` cases. The other operations wait
for their issues. The badge states the expected failures, "186 expected failures", for the cases that do not run.
[`conformance/expected-failures.txt`](conformance/expected-failures.txt) lists each case with its reason.

## Installation

Add the released crate to `Cargo.toml`:

```toml
[dependencies]
oscal-bindings = "0.2"
```

The release does not offer profile resolution or reference resolution yet.

To try code that is not released yet, depend on the repository:

```toml
[dependencies]
oscal-bindings = { git = "https://github.com/cairn-proofs/oscal-bindings-rust" }
```

The crate needs Rust 1.85 or later, uses edition 2024, forbids `unsafe` code, and has five dependencies:
`getrandom`, `regex`, `ryu-js`, `sha2`, and `sha3`.

## Quick start

Read the versions, and test the category of an error:

```rust
use oscal_bindings::v1::{Category, Error, OSCAL_RELEASE, SPEC_VERSION};

println!("OSCAL {OSCAL_RELEASE}, spec artifact {SPEC_VERSION}");

fn describe(error: &Error) -> String {
    // A document type mismatch is also a parse error, so test the parent category.
    if error.is(Category::Parse) {
        for entry in error.entries() {
            println!("{} {}", entry.location(), entry.message());
        }
    }
    error.message().to_string()
}
```

Parse a catalog, and write it back as compact OSCAL JSON:

```rust
use oscal_bindings::v1::{parse_catalog, serialize};

fn main() -> Result<(), oscal_bindings::v1::Error> {
    let document = parse_catalog(
        r#"{"catalog":{"uuid":"74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9","metadata":{"title":"T","last-modified":"2026-01-01T00:00:00Z","version":"1","oscal-version":"1.2.3"}}}"#,
    )?;
    println!("{}", serialize(&document));
    Ok(())
}
```

## OSCAL versions

The module `oscal_bindings::v1` is named for the OSCAL major version. A later OSCAL major version gets a new module.
The binding follows one OSCAL release, held in `OSCAL_RELEASE`.

## Documentation

- [Conformance report](docs/conformance.md): the status of each requirement of the contract.
- [Provenance](docs/provenance.md): how to check the attestation of a released crate.
- [Resource limits](docs/limits.md): every limit of the binding.
- [Regular expressions](docs/regex.md): how the two OSCAL pattern dialects map to the `regex` crate.
- [DEVELOPING.md](DEVELOPING.md): the tools, the spec pin, the commands, and how to move the pin.
- [AGENTS.md](AGENTS.md): how this binding relates to the contract store, and where each kind of change goes.

## Project information

- [Source](https://github.com/cairn-proofs/oscal-bindings-rust) · [Issues](https://github.com/cairn-proofs/oscal-bindings-rust/issues)
- Other languages: [oscal-bindings (Go)](https://github.com/cairn-proofs/oscal-bindings-go),
  [oscal-bindings (TypeScript)](https://github.com/cairn-proofs/oscal-bindings-typescript) and
  [oscal-bindings (Python)](https://github.com/cairn-proofs/oscal-bindings-python) follow the same
  [language-neutral contract](https://github.com/cairn-proofs/oscal-bindings-specs).

## License

Apache License 2.0. See [LICENSE](LICENSE).
