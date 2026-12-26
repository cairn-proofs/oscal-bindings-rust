# Interfaces

## Public API of `oscal_bindings::v1`

| Item | Kind | Notes |
|---|---|---|
| `OSCAL_RELEASE` | `&str` const | The OSCAL release of the binding (`1.2.3`). |
| `SPEC_VERSION` | `&str` const | The pinned spec artifact version. A test compares it with `VERSION` of the archive. |
| `Category` | `#[non_exhaustive]` enum | Eleven categories: `Parse`, `DocumentTypeMismatch`, `NotFound`, `Access`, `UnknownElementType`, `LimitExceeded`, `Read`, `Builder`, `Reference`, `Integrity`, `Resolution`. |
| `Error` | `#[non_exhaustive]` struct | Accessors: `category`, `is`, `message`, `path`, `limit`, `version`, `entries`, `entries_incomplete`. Implements `Display` (writes `message`) and `std::error::Error`. |
| `Entry` | `#[non_exhaustive]` struct | Accessors: `location`, `message`, `id`, `departure`. |
| `Version` | `#[non_exhaustive]` struct | Accessors: `declared`, `active`. |

`Error::is(category)` is true for the error's own category and each ancestor. `DocumentTypeMismatch` has `Parse` as its
parent. No other category has a parent.

Operations in the traceability record: `OSCAL_RELEASE` (VER-002), `SPEC_VERSION` (VER-009), `Category` (ERR-001,
ERR-009), `Entry` (ERR-017), `Error` (ERR-001, ERR-009, ERR-010), `Version` (ERR-010). Each public operation needs a
record entry (SRF-003).

## Crate-private interfaces (`pub(crate)`)

```mermaid
classDiagram
    class Value {
        <<enum>>
        Null
        Bool(bool)
        Number(String)
        String(String)
        Array(Vec~Value~)
        Object(Vec~(String, Value)~)
        +visit(f)
    }
    class Location {
        +root()
        +push(Step)
        +pop() Option~Step~
        +Display
    }
    class Step {
        <<enum>>
        Name(&str)
        Index(usize)
    }
    Value ..> Location : visit gives
    Location o-- Step
```

- `read(input: &[u8]) -> Result<Value, Error>` in `src/v1/json/read.rs`.
- `Value::visit(&self, f: &mut dyn FnMut(&Location<'_>, &Value))`: document order, parent before children, root is `$`.
- `MAX_DEPTH = 128`, `MAX_DEPTH_LIMIT = "max-depth"`.
- Error constructors: `Error::new`, `with_path`, `with_limit`, `with_version`, `with_entries`,
  `with_incomplete_entries`; `Version::new`; `Entry::new`, `with_id`, `with_departure`.
  - `with_entries` clears the limit when it replaces an incomplete list.
  - `with_departure` panics unless the value is `D-` and three ASCII digits.

## Command-line interfaces

| Command | Effect |
|---|---|
| `cargo xtask vendor` | Writes `data/**` from the pinned archive. Needs `OSCAL_SPECS_ARCHIVE`. |
| `cargo xtask requirements` | Derives `requirements` from the test citations and `conformance/not-offered.txt`, and writes it. Needs the archive. |
| `cargo xtask headers [--fix]` | Checks the license header of each owned tracked file. `--fix` inserts a missing header. Reads no archive and makes no network call. |
| `mise run headers` | Runs `cargo xtask headers` in the mise environment. |
| `mise run surface` | Lists the public API with `cargo public-api` on the pinned nightly, then checks it against `operations`. |
| `mise run archive` | Downloads `pin.archive`, checks the sha256, writes `.cache/oscal-bindings-specs.tar.gz`. |
| `mise run check-binding [--write]` | Runs the binding checker from the archive on the working tree. `--write` refreshes `badge` and `docs/conformance.md`. |
| `mise run fuzz` | 300-second libFuzzer run of `read_json`. Needs nightly Rust and `cargo-fuzz`. |

## Environment

- `OSCAL_SPECS_ARCHIVE`: absolute path of the pinned archive file. `mise.toml` sets it to
  `<repo>/.cache/oscal-bindings-specs.tar.gz`. A shell that does not load mise must set it. The hook and the tests have
  no default path and fail when it is missing.
- `OSCAL_SPECS_RECORD`: optional, overrides the record path in the pre-commit hook.
- `cfg(fuzzing)`: set by `cargo fuzz`, enables `oscal_bindings::fuzzing`.

## Integration with the contract store

- Release archive at `pin.archive`, verified by `pin.sha256`. No clone and no `main` branch read.
- Install script `templates/binding/bin/install.sh` and checker `templates/binding/bin/check-binding.mjs` come from the
  archive.
- Scheduled workflow `pin-move-check.yml` calls a reusable workflow in the store, pinned by commit sha, and opens an
  issue when a newer release exists.
