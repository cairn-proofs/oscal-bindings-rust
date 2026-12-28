# Workflows

## First-time setup in a clone or worktree

1. `mise install`
2. `mise run archive` (again after switching to a branch with another pin)
3. Run commands in a shell that loads the mise environment, or export `OSCAL_SPECS_ARCHIVE` yourself.

## Local checks before a commit

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
mise run headers
mise run check-binding
mise run surface
```

The pre-commit hook (active when `core.hooksPath` is `.githooks`, set per clone, see `review_notes.md`) then verifies the archive hash and runs the binding checker on the staged files. When
`openspec/spec-ids.yaml` is staged, it also runs `openspec validate --all --strict`. Do not use `--no-verify`.

## Commit flow

```mermaid
sequenceDiagram
    participant Dev
    participant Hook as .githooks/pre-commit
    participant Arch as OSCAL_SPECS_ARCHIVE
    participant Chk as check-binding.mjs
    Dev->>Hook: git commit
    Hook->>Hook: read pin.sha256 from the staged record
    Hook->>Arch: compute sha256
    Arch-->>Hook: must equal the pin
    Hook->>Chk: run on staged files
    Chk-->>Hook: ok or rule-named failure
    Hook->>Hook: openspec validate (if ledger staged)
    Hook-->>Dev: commit or stop
```

## Moving the spec pin

1. Edit `pin.sha256` in `openspec/traceability.json`.
2. Extract the new archive to a temporary directory and run its `templates/binding/bin/install.sh` in the repository
   root with `--archive <file>` and no `--sha256`. Run it without `--openspec` (this binding registers no store with the
   script).
3. Set the `references` id in `openspec/config.yaml` by hand to `oscal-bindings-specs-` plus the new `VERSION`, with each
   run of other characters written as `-`. Run `openspec store register` for the new store.
4. `cargo xtask vendor`, then set `SPEC_VERSION` in `src/v1.rs`. On a new OSCAL release, set `OSCAL_RELEASE` and
   `VENDORED` too.
5. Give a status to each new requirement. Give a line of `conformance/not-offered.txt` to each conditional
   requirement of a feature that this binding does not offer, and remove the line of each feature that it now offers.
   For each `operations` entry with `binding-local`, apply SRF-005: when the new index defines the operation, make it
   conform and cite the contract requirement, or mark it `#[deprecated]` in the same release.
6. Run `cargo xtask requirements`, then `mise run check-binding --write`, and commit the record and
   `docs/conformance.md` together.

## Refreshing the corpus result

1. Run `cargo test -p oscal-bindings --lib v1::corpus`.
2. Fix each problem. Copy the missing lines of the message into `conformance/expected-failures.txt`. Remove the line
   of each case that passes, and replace the line of each case that runs and fails as an accepted defect with the
   reason for the failure.
3. When the only failure is the out-of-date `corpus`, run
   `mise run check-binding --write --results target/corpus-results.json`.
4. Run the test again, and commit the record, `docs/conformance.md` and `conformance/expected-failures.txt`.

## Adding a public operation

1. A contract requirement must define it (SRF-001). Otherwise it is binding-local and needs a spec in
   `openspec/specs/` with a prefix of this binding.
2. Add an entry to `operations` in `openspec/traceability.json` and set the requirement status.
3. Remove the `expect(dead_code)` and `expect(unused_imports)` attributes that the new use makes unfulfilled.
4. Add the operation to the `Operations` column of each applicable row in `docs/limits.md`.
5. Add the adapter of the operation below `src/v1/corpus/` and its entry in `ADAPTERS`. Remove the `not run:` line of
   each case that the adapter runs and that passes, and replace the line of each case that runs and fails as an
   accepted defect with the reason for the failure. The first adapter also removes the `expect(dead_code)` attribute
   of `Case::value`.
6. Run `mise run check-binding --write`.
7. Run `mise run surface`. It lists the public API with `cargo public-api` and fails for a public item that no
   `operations` entry covers.

## Reader benchmark and fuzzing

- Benchmark: `cargo test --release -p oscal-bindings --lib -- --ignored read_time_grows_linearly --nocapture`. It reads
  generated inputs built from corpus documents and prints time and MiB per second.
- Fuzz: `mise run fuzz` (nightly toolchain and `cargo-fuzz` installed). Keep slow adversarial tests out of the default
  test run.

## CI (`.github/workflows/ci.yml`)

```mermaid
graph LR
    Trigger["push to main, pull_request"] --> Test
    Trigger --> Lint
    Trigger --> Surface
    Test["test: ubuntu + macos, stable + msrv"] --> T1["mise run archive"] --> T2["build --locked"] --> T3["test --locked"] --> T4["mise run check-binding"]
    Lint["lint: ubuntu"] --> L1["fmt, clippy -D warnings, cargo deny"] --> L2["mise run headers"] --> L3["package contents include the three data files"]
    Surface["surface: ubuntu"] --> S1["install nightly-2025-11-22 and cargo-public-api 0.53.0"] --> S2["mise run surface"]
```

The `msrv` toolchain is read from `rust-version` in `Cargo.toml`. Actions are pinned by commit sha. A daily
`pin-move-check` run opens an issue when the store has a newer release.

## Release (`.github/workflows/release.yml`)

```mermaid
graph LR
    Trigger["push to main, push tag v*"] --> Gate
    Gate["gate: tag, full tests, corpus result, binding checker"] --> Package
    Package["package: main ancestry, cargo package, attest, artifact"] --> Publish
    Publish["publish: rebuild, trusted publishing, checksum, consumer check"] --> ReleasePage
    ReleasePage["release-page: GitHub release page with the attested crate"]
```

A push to `main` runs the gate and `cargo publish --dry-run` only. A tag run checks that the tag matches
`Cargo.toml` and that the tagged commit is on `main`, attests the `.crate` file, and publishes it with crates.io
trusted publishing, and then creates the GitHub release page. The jobs run in order, and a failure stops the later jobs. `docs/provenance.md` gives the
consumer check. A failed step after the upload is safe to re-run, because the publish job skips an upload when
crates.io already has the version.

## Change process (OpenSpec)

Changes live in `openspec/changes/<name>/` (`proposal.md`, `design.md`, `tasks.md`, optional delta specs) and move to
`openspec/changes/archive/` when done. A change that adds no public operation and no binding-local requirement sets
`skip_specs`, so the main specs stay empty. Validate with `openspec validate --all --strict`.
