# Proposal

## Why

The corpus of the pinned archive has 632 cases in 26 operations, and every binding runs the same
cases. This binding has no corpus runner yet, so no test shows the result of a case. This change
adds the runner before the operations. Then each operation issue adds the adapters of its
operations, turns on its own cases, and sees the effect in the same test run
([#6](https://github.com/cairn-proofs/oscal-bindings-rust/issues/6), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)). The issues that this change
needs are done: #2 (the crate), #3 (the error model) and #5 (the canonical form).

## What Changes

1. Add a corpus test. The test opens the archive that `OSCAL_SPECS_ARCHIVE` names through
   `xtask::pinned_archive`, which verifies the archive against `pin.sha256`. The test reads
   `corpus/1.2.3/cases.json` from the archive. The adapters read the case files through the
   `Archive` they receive. The repository holds no copy of
   the corpus. A missing archive fails the test. The test does not skip.
2. Add the rules that select the cases to run:
   1. A case with `yaml` `true` runs only when the binding offers YAML. A case with `yaml` `false`
      runs only when the binding offers no YAML. This binding offers no YAML: YML-002 to YML-010
      and YML-012 are `not-offered` in the record.
   2. The runner knows each operation, each `input-form` value and each field that starts with
      `expected` that `corpus/1.2.3/README.md` of the archive defines.
   3. A case with an operation, an `input-form` or an `expected` field that the runner does not
      know, or that the adapter of its operation does not support, is not run. The runner never
      reports such a case as passed.
3. Add one adapter module for each operation. This change adds the module structure and no
   adapter, because no public operation exists yet. A comparison of canonical forms uses the
   crate-private `canonical_form` of #5.
4. Add the file of expected failures of this binding (VER-007). Each line holds one case
   identifier and a reason. The test fails when a case in the file passes, so that the file stays
   correct.
   1. The file also holds one line for each case that the runner does not run, with the reason
      `not run: <cause>`. The test fails when a case that is not run has no such line. Reason: the
      record has only `failed` and `expected`, and the badge counts a case in neither array as a
      pass. A case that is not run must never count as a pass.
   2. With no adapter, the file has 632 `not run:` lines, and the badge states
      `100% pass (632 expected failures)`. The 40 cases that only a binding with YAML runs keep
      their lines while this binding offers no YAML.
5. Write a results file `{ "failed": [...], "expected": [...] }` after a run of all cases. The
   binding checker, run with `--write --results <file>`, writes `corpus` (`cases`, `failed`,
   `expected`), `badge` and `docs/conformance.md`. `corpus.cases` is the number of cases of the
   pinned corpus, and no case is in `failed` and in `expected` together (SRF-019).
6. Compare `corpus` of the record with the run in the test, so that `cargo test` fails when the
   record is out of date. A run of only some cases does not do the comparison.
7. Set VER-007, SRF-018 and SRF-019 to `implemented` in the record.
8. Document in `DEVELOPING.md` how to refresh `corpus` after a pin move and after a change of the
   expected failures.

## Capabilities

### New Capabilities

None. The runner is test code. It adds no public operation and no binding-local requirement
(SRF-001, SRF-002). For this reason the change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

1. New files: the corpus test module `src/v1/corpus.rs` and `src/v1/corpus/tests.rs`, and the
   file of expected failures `conformance/expected-failures.txt`. A full run writes the results
   file `target/corpus-results.json`, which Git ignores.
2. Changed files: `openspec/traceability.json` (`corpus`, three statuses, `badge`),
   `docs/conformance.md`, `DEVELOPING.md`, `AGENTS.md` and `.agents/summary/`.
3. Public API: none.
4. Dependencies: none for the library.
