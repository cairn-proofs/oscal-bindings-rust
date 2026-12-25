# Architecture

## Place in the system

The contract store owns the language-neutral contract: requirements, the vendored NIST JSON Schema, the naming
manifest, the conformance corpus and the binding templates. This repository implements that contract in Rust and
depends on the store only through one release archive that it pins by sha256. Dependencies never run back to the
store.

```mermaid
graph LR
    Store["oscal-bindings-specs release archive"] -- "pin.sha256 / pin.archive" --> Rec["openspec/traceability.json"]
    Store -- "mise run archive" --> Cache[".cache/oscal-bindings-specs.tar.gz"]
    Cache -- "cargo xtask vendor" --> Data["data/"]
    Cache -- "xtask::pinned_archive" --> Tests["pin tests, corpus tests"]
    Cache -- "check-binding.mjs" --> Check["binding checker, pre-commit hook, CI"]
    Rec --> Check
    Check -- "--write" --> Conf["docs/conformance.md and badge"]
```

## Library layers

```mermaid
graph TD
    Lib["lib.rs: forbid(unsafe_code), pub mod v1"]
    Lib --> V1["v1.rs"]
    V1 --> Consts["OSCAL_RELEASE, SPEC_VERSION"]
    V1 --> Err["error.rs: Category, Error, Entry, Version (public)"]
    V1 --> Json["json (pub(crate)): Value, read, Location, Step, MAX_DEPTH"]
    Json --> Read["read.rs: heap-stack reader"]
    Json --> Loc["location.rs: RFC 9535 Normalized Path"]
    Lib -. "cfg(fuzzing)" .-> Fz["fuzzing.rs: read_json"]
    Json -. "errors" .-> Err
```

- One module per OSCAL major version: `v1` is the only one. A future major version gets a sibling module.
- The public surface is exactly `OSCAL_RELEASE`, `SPEC_VERSION` and the four error types. The JSON tree and reader are
  `pub(crate)` because no contract requirement defines a public reader or tree (SRF-001).
- The reader depends on the error model. The error model does not depend on the reader.

## Design patterns that differ from Rust defaults

- **No recursion in the reader.** `read` keeps open arrays and objects in a `Vec<Frame>` on the heap, so input depth does
  not use the call stack. `MAX_DEPTH` (128) still bounds the later recursive phases (`Value::visit` and the drop of a
  tree), because a Rust stack overflow aborts the process. Tests build the deepest tree on a small stack to prove this.
- **Numbers stay text.** `Value::Number` holds the input text, so no digit is lost. The contract compares number text.
- **Object order is kept.** `Value::Object` is `Vec<(String, Value)>` in document order, not a map.
- **Locations are not stored in nodes.** `Value::visit` gives each node's `Location` while it walks. Names in a
  `Location` borrow from the tree.
- **Error is one pointer wide.** `Error` boxes its `Inner`, so `Result<_, Error>` stays small. `tests/error_model.rs`
  asserts the size.
- **Only crate code builds errors.** The public types expose accessors only. Constructors are `pub(crate)` and the
  types are `#[non_exhaustive]`.
- **No wildcard arms on `Category`.** `Category::parent` names every variant, so a new category fails to compile until
  its parent is stated.
- **Dead-code gates that must be removed.** Code that no public operation uses yet carries
  `#[cfg_attr(not(test), expect(dead_code, ...))]`, and the `read` re-export carries an `expect(unused_imports, ...)`.
  `expect` warns when the lint no longer fires. Under `-D warnings` in CI, the first public operation that calls the
  reader or an error constructor must remove the matching attribute.
- **Fail on a missing archive.** Tests that need the pinned archive panic when it is absent. They never skip.

## Verification layers

1. Unit tests next to the code (`error.rs`, `location.rs`, `read.rs`).
2. Archive-backed tests (`tests/pin.rs`, `src/v1/json/tests.rs`) that compare the crate and `data/` with the pinned
   archive and read the corpus documents.
3. The corpus runner (`src/v1/corpus.rs`, `src/v1/corpus/tests.rs`) that selects each case of the pinned corpus, runs
   the adapters, and reconciles the run with `conformance/expected-failures.txt` and the `corpus` member of the record.
4. An ignored benchmark, `read_time_grows_linearly`, that checks linear read time on generated inputs.
5. A 300-second libFuzzer run, `mise run fuzz`.
6. The binding checker over `openspec/traceability.json`, in CI and in the pre-commit hook.
7. `mise run surface`, which lists the public API on the pinned nightly and checks it against `operations` of the
   record. The CI job `surface` runs it.
