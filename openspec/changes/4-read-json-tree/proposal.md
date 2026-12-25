# Proposal

## Why

Schema validation and the constraint evaluator run on one tree, and the typed decoder runs last.
The tree must keep what the contract compares: member order, the text of numbers and the location
of each node. `serde_json::Value` cannot do this. It keeps one of two equal keys (PRS-020), and it
does not keep the text of a number
([#4](https://github.com/cairn-proofs/oscal-bindings-rust/issues/4), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). Issues #2 and #3 are done:
the crate and the error model exist.

## What Changes

1. Add a JSON reader of the crate, with no `serde_json` in the parse path. The library keeps no
   `[dependencies]`. The reader gives a tree of null, boolean, number (as its text), string, array
   and object values. An object keeps its members in document order.
2. Add a location for each node, as a list of steps. A step is a member name or an array index.
   The location renders as an RFC 9535 Normalized Path (CNS-024), with the escape rules of
   RFC 9535.
3. Report bytes that are not valid UTF-8 as a parse error, with no lower-level error. Reject input
   that is not valid JSON, data after the JSON value, and a number outside the JSON number grammar.
4. Reject an object with two members that have the same key. Two keys are the same when their
   text is the same after the JSON escapes are decoded (PRS-020).
5. Reject a lone surrogate escape. Accept a surrogate pair as one character (PRS-023).
6. Add the depth limit `max-depth` with the value 128. An input over the limit is a parse error
   that carries the limit property. The reader uses a stack of its own, not the call stack, so the
   reader itself has no recursion. The limit bounds the recursion of each later phase and of the
   `Drop` of a tree. The reader adds no size limit (PRS-010.04).
7. Add `docs/limits.md`. It gives the name, the value, the measure and the operations of each
   limit. A unit test holds the file and the constants of the code together.
8. Add unit tests for each rule above. One test reads deep input and drops a tree of the maximum
   depth on a thread with a 256 KiB stack. Other tests read the corpus documents of the pinned
   archive that each rule needs.
9. Add the fuzz target `read_json` in `fuzz/` for `cargo fuzz`, outside the default test run. The
   mise task `fuzz` runs it for 300 seconds. The crate exposes the target's entry point only in a
   build with `--cfg fuzzing`.
10. Add a benchmark as an ignored unit test. It reads generated inputs of 10, 25 and 50 MiB: an array of
    corpus documents, and one object with many members. It fails when the time for each byte at 50 MiB is two times
    the time at 10 MiB or more.
11. Add the new files and commands to `DEVELOPING.md`.

## Capabilities

### New Capabilities

None. The reader and the tree are crate-private. No contract requirement defines a public reader,
so the change adds no public operation and no binding-local requirement (SRF-001, SRF-002). For
this reason the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: `src/v1/json.rs`, `src/v1/json/location.rs`, `src/v1/json/read.rs`,
   `src/v1/json/tests.rs`, `src/fuzzing.rs`, `docs/limits.md`, `fuzz/Cargo.toml`,
   `fuzz/Cargo.lock`, `fuzz/.gitignore` and `fuzz/fuzz_targets/read_json.rs`.
2. Changed files: `src/v1.rs`, `src/lib.rs`, `Cargo.toml` (the `[lints]` table), `mise.toml` (the
   task `fuzz`) and `DEVELOPING.md`.
3. Public API: none in a normal build. A build with `--cfg fuzzing` adds the hidden module
   `oscal_bindings::fuzzing`.
4. Dependencies: none for the library. The fuzz crate `fuzz/` is its own workspace, not a member
   of the root workspace, and depends on `libfuzzer-sys`.
5. The traceability record and `docs/conformance.md` do not change. PRS-010, PRS-020, PRS-023 and
   CNS-024 stay `not-implemented`: each applies to a parse operation or a constraint check, and no
   such operation exists yet.
