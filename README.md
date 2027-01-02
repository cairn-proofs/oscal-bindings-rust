# oscal-bindings: OSCAL library for Rust

<p align="center">
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/blob/main/docs/conformance.md"><img alt="oscal-bindings-specs" src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Fcairn-proofs%2Foscal-bindings-rust%2Fmain%2Fopenspec%2Ftraceability.json&query=%24.badge&label=oscal-bindings-specs"></a>
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/actions/workflows/ci.yml?query=branch%3Amain"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/cairn-proofs/oscal-bindings-rust/ci.yml?branch=main&label=CI"></a>
  <a href="https://www.rust-lang.org/"><img alt="Rust versions" src="https://img.shields.io/badge/Rust-%3E%3D1.85-blue"></a>
  <a href="https://github.com/cairn-proofs/oscal-bindings-rust/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache%202.0-blue"></a>
</p>

A Rust library and SDK for [OSCAL](https://pages.nist.gov/OSCAL/) (Open Security Controls Assessment Language). Parse,
validate, build and serialize OSCAL v1.2.3 JSON and YAML as typed Rust structs, generated from the NIST JSON Schema and
the naming manifest of [cairn-proofs/oscal-bindings-specs](https://github.com/cairn-proofs/oscal-bindings-specs).

- **Every OSCAL document type.** Catalog, Profile, Component Definition, System Security Plan, Assessment Plan,
  Assessment Results, Plan of Action and Milestones, and Mapping Collection, each with a typed parser.
- **Strict input.** A parse rejects unknown fields, values that break an OSCAL pattern, and documents that break an
  OSCAL constraint. It reports each failure with its location.
- **JSON and YAML.** Read and write both.
- **Profile and reference resolution.** Resolve a profile to a catalog, and resolve imports and links.
- **No `unsafe` code.** The crate forbids it.
- **Consistent interoperability.** The crate implements the
  [language-neutral OSCAL bindings spec](https://github.com/cairn-proofs/oscal-bindings-specs) and passes its full
  conformance corpus. [The conformance report](docs/conformance.md) gives the result. The same
  corpus tests the [formally verified constraint evaluator](https://github.com/cairn-proofs/oscal-bindings-specs/blob/main/formal/README.md)
  of the spec. The constraint checker of this library is not itself formally verified.

## Installation

Add the released crate to `Cargo.toml`:

```toml
[dependencies]
oscal-bindings = "0.2"
```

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

## Validate an OSCAL document

The JSON Schema alone does not catch every invalid OSCAL document. A parse checks the schema and also the OSCAL constraints, such as allowed values, unique identifiers and required statements.

```rust
use oscal_bindings::v1::parse_file;

fn main() {
    match parse_file("catalog.json") {
        Ok(_) => println!("valid"),
        Err(error) => {
            for entry in error.entries() {
                println!("{} {}", entry.location(), entry.message());
            }
        }
    }
}
```

For a catalog with a control that has no statement, which the JSON Schema accepts, this prints:

```text
$['catalog']['controls'][0] the node does not meet the expect constraint oscal-catalog-control-require-statement-when-appropriate
```

`is_valid` gives a yes or no answer for JSON text.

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
- OSCAL libraries for other languages: [Python](https://github.com/cairn-proofs/oscal-bindings-python), [TypeScript](https://github.com/cairn-proofs/oscal-bindings-typescript) and [Go](https://github.com/cairn-proofs/oscal-bindings-go). All follow the same [language-neutral contract](https://github.com/cairn-proofs/oscal-bindings-specs).

## License

Apache License 2.0. See [LICENSE](LICENSE).
