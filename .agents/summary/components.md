# Components

## Library crate `oscal_bindings` (`src/`)

| Path | Responsibility |
|---|---|
| `src/lib.rs` | Crate root. `#![forbid(unsafe_code)]`, declares `pub mod v1`, and `pub mod fuzzing` (doc-hidden) under `cfg(fuzzing)`. |
| `src/v1.rs` | `OSCAL_RELEASE` and `SPEC_VERSION` constants, re-exports of the error types, and the private `json` module. |
| `src/v1/error.rs` | `Category` (eleven categories with a parent tree), `Error`, `Entry`, `Version`, and their unit tests. |
| `src/v1/json.rs` | `Value` tree, `Value::visit`, `MAX_DEPTH`, `MAX_DEPTH_LIMIT`; re-exports `Location`, `Step` and `read`. |
| `src/v1/json/read.rs` | The reader `read(&[u8]) -> Result<Value, Error>` and its unit tests. |
| `src/v1/json/location.rs` | `Step`, `Location` and the RFC 9535 Normalized Path `Display`. |
| `src/v1/json/tests.rs` | Archive-backed corpus tests, small-stack tests, the `docs/limits.md` test and the benchmark. |
| `src/v1/corpus.rs` | The corpus runner: it selects each case, runs the adapters, reconciles the run with the expected failures and writes the results. |
| `src/v1/corpus/tests.rs` | The unit tests of the runner and the archive-backed corpus run. |
| `src/fuzzing.rs` | `read_json(&[u8])`: reads, then visits every node and renders every location. |

### The reader in detail (`read.rs`)

```mermaid
stateDiagram-v2
    [*] --> Value
    Value --> ArrayFirst: "["
    Value --> ObjectFirst: "{"
    Value --> AfterValue: scalar
    ArrayFirst --> Value: first item
    ArrayFirst --> AfterValue: "]"
    ObjectFirst --> ObjectName: first member
    ObjectFirst --> AfterValue: "}"
    ObjectName --> Value: name and colon
    AfterValue --> Value: "," in array
    AfterValue --> ObjectName: "," in object
    AfterValue --> AfterValue: closing bracket or brace
    AfterValue --> [*]: stack empty and no trailing data
```

- Checks UTF-8 first. An invalid input gives a parse error with the byte offset of the first invalid byte.
- White space is space, tab, line feed and carriage return. A byte order mark is an unexpected character.
- Stops at the first problem. Each error is `Category::Parse` and its message has the form `<problem>: byte <offset>, location <path>`; only the depth error carries the limit property
  `max-depth`.
- A duplicate member name is found when its object closes, so a later problem in the same object is reported first.
  The location is that of the second member. Names compare after decoding escapes.
- The problem texts are `pub(super)` constants (`DUPLICATE_KEY`, `LONE_SURROGATE`, and others) that the tests match
  with `starts_with`.
- Lone surrogate escapes fail. A high surrogate must be followed directly by a low surrogate escape (PRS-023).

## `xtask` (workspace member, not published)

| Path | Responsibility |
|---|---|
| `xtask/src/lib.rs` | `Archive::open` (verifies sha256 before decompressing, requires one top directory), `Archive::file`, `Archive::files`, `Archive::version`, `pinned_archive(root)`, `mismatches`, constants `RECORD`, `DATA_DIR`, `VENDORED`. |
| `xtask/src/requirements.rs` | The test scanner, the two citation forms, the list parser, the derivation of the statuses, and the record writer. |
| `xtask/src/requirements/tests.rs` | The unit tests and the archive-backed tests of the derivation. |
| `xtask/src/surface.rs` | The reader of the `cargo public-api` listing, the coverage rules of CRL-001 to CRL-004, and the surface check. |
| `xtask/src/surface/tests.rs` | The unit tests of the surface check. |
| `xtask/src/headers.rs` | The license header text, the path classes, `render`, `check`, `fix`, `classify`, and `run`. |
| `xtask/src/headers/tests.rs` | The unit tests and the seeded SplitMix64 property tests of the header module. |
| `xtask/src/main.rs` | `cargo xtask vendor`, `cargo xtask requirements`, `cargo xtask surface`, and `cargo xtask headers [--fix]`. Exit code 2 for usage errors, 1 for failures. |
| `xtask/tests/cli.rs` | Runs the binary and checks usage text, exit codes and error messages. |
| `xtask/tests/record.rs` | Runs the binding checker of the pinned archive over the working tree. |
| `xtask/tests/headers.rs` | Builds temporary Git repositories, and checks the header check, the fix mode, and a copy of the repository. |

The root package uses `xtask` as a dev-dependency, so the library tests and `cargo xtask vendor` share one archive
reader.

## Integration tests (`tests/`)

- `tests/pin.rs`: `SPEC_VERSION` equals the archive `VERSION`, `OSCAL_RELEASE` matches it, and each file in `data/` is
  byte-identical to the archive file.
- `tests/error_model.rs`: the public paths of the error model compile, `Error` is `Send + Sync + 'static`, and `Error`
  is one pointer wide.

## Fuzz crate (`fuzz/`)

Own workspace, `publish = false`. Target `read_json` calls `oscal_bindings::fuzzing::read_json`. `mise run fuzz` seeds
the corpus from the valid and invalid documents of the pinned archive.

## Contract and process files

| Path | Role |
|---|---|
| `openspec/traceability.json` | The pin, the public operations with their requirement ids, a status for each requirement, the badge text. |
| `openspec/spec-ids.yaml` | Identifier ledger for binding-local specs. Both `prefixes` and `retired` are empty. |
| `openspec/specs/` | Binding-local specs. Empty (`.gitkeep`). |
| `openspec/config.yaml` | OpenSpec config: preset from `cairn-proofs/openspec`, store reference of the pinned archive, spec rules. |
| `openspec/changes/archive/` | Archived changes: `create-the-crate`, `define-error-model`, `4-read-json-tree`. |
| `docs/limits.md` | Table of documented limits. A limit not in the table does not exist. `max-depth` is the only row. |
| `docs/conformance.md` | Generated status report. Do not edit. |
| `deny.toml` | cargo-deny: allowed licences, unknown registries and git sources denied. |
