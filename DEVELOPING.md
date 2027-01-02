# Developing

## Tools

Install the tools of `mise.toml` with `mise install`. This installs Node.js for the binding checker, OpenSpec and
Rust.

## The crate

The Cargo workspace has two members. The root package `oscal-bindings` is the library crate `oscal_bindings`. The
member `xtask` is not published, and `cargo xtask` runs its commands.

```text
Cargo.toml            workspace root and the package oscal-bindings
Cargo.lock            committed
.cargo/config.toml    alias: cargo xtask = cargo run --package xtask --
src/lib.rs            #![forbid(unsafe_code)], pub mod v1
src/v1.rs             OSCAL_RELEASE, SPEC_VERSION, public operations and error model
src/v1/facade.rs      DocumentFacade, DocumentBody and AssessmentPeriod
src/v1/facade/tests.rs  the scenario and synthetic-document tests of the facade
src/v1/parse.rs       parse, is_valid, parse_file and the eight typed parsers
src/v1/parse/tests.rs  the scenario-vector tests, the corpus tests and the 50 MiB test of parsing
src/v1/parse/report.rs  Report and the ten report forms of PRS-031
src/v1/parse/report/tests.rs  the scenario tests of the report forms
src/v1/serialize.rs   the Document trait and the text and byte serialization operations
src/v1/serialize/tests.rs  the canonical-form, key, null and output-path tests
src/v1/element.rs    element_types, validate_element, ElementValidation and the element pipeline
src/v1/element/tests.rs  the scenario tests of the element-type list and element validation
src/v1/builder.rs      HashBuilder, RlinkBuilder, ResourceBuilder and DocumentIdInput
src/v1/builder/tests.rs  the scenario tests and synthetic-element tests of the builders
src/v1/resolve.rs      resolve_import, the import reference resolution and its unit tests
src/v1/resolve/tests.rs  the scenario tests and the digest tests of import reference resolution
src/v1/error.rs       Category, Error, Entry, Version and their unit tests
src/v1/json.rs        the JSON tree, the depth limit, Value and Value::visit
src/v1/json/canonical.rs  the canonical JSON form and its unit tests
src/v1/json/location.rs  Step, Location, the RFC 9535 Normalized Path rendering and the order of locations
src/v1/json/read.rs   the JSON reader and its unit tests
src/v1/json/tests.rs  the archive tests, the canonical form tests, the small-stack tests and the benchmark
src/v1/model.rs       the module, the declarations and the re-exports of the generated model
src/v1/model/types.rs  the 244 manifest types, generated
src/v1/model/scalar.rs  the 15 constrained scalar types, generated
src/v1/model/codec.rs  the decoder and the encoder of each model type, generated
src/v1/model/keys.rs   the OSCAL key of each field, generated, for the tests only
src/v1/model/tests.rs  the tests of the generated model
src/v1/codec.rs        the decode and encode traits, the helpers, the writer and the entry functions
src/v1/codec/tests.rs  the scenario-vector tests and the corpus round trip of the codec
src/v1/pattern.rs     the pattern translator, the compiled pattern and the cache
src/v1/pattern/translate.rs  the translator of the two pattern dialects and its unit tests
src/v1/pattern/tests.rs  the behavior tests and the archive tests of the patterns
src/v1/query.rs       the RFC 9535 query engine: the compiled query, the nodes, the union and the queries on one node
src/v1/query/parse.rs  the parser of the supported RFC 9535 syntax and its unit tests
src/v1/query/eval.rs  the evaluation of a compiled query on a JSON tree
src/v1/query/tests.rs  the RFC 9535 cases, the archive tests and the benchmark of the queries
src/v1/constraint.rs  the constraint check: the manifest, the entries, the input and the failures
src/v1/constraint/load.rs  the load of the manifest and its errors
src/v1/constraint/nodes.rs  the context nodes and the target nodes of an entry
src/v1/constraint/key.rs  the keys of the key fields
src/v1/constraint/kinds.rs  the seven constraint kinds
src/v1/constraint/tests.rs  the scenario tests, the corpus tests and the benchmark of the check
src/v1/datatype.rs  the datatype checks, the RFC 3339 datetime type and the RFC 3986 parser
src/v1/datatype/datetime.rs  the RFC 3339 datetime type and its unit tests
src/v1/datatype/uri.rs  the RFC 3986 URI-reference parser, reference resolution and its unit tests
src/v1/datatype/base64.rs  the base64 check and decoder of RFC 4648 and their unit tests
src/v1/datatype/tests.rs  the scenario-vector tests and the archive tests of the datatype checks
src/v1/schema.rs      the schema check, the vendored data and the required flags
src/v1/schema/compile.rs  the compiler of the schema and of names.json, and its unit tests
src/v1/schema/check.rs  the walk of the tree, the faults and their entries
src/v1/schema/departure.rs  the departure index and its unit tests
src/v1/schema/number.rs  the integer test and the exact comparison of JSON numbers, and their unit tests
src/v1/schema/version.rs  the declared version, its major number and the rule of PRS-026
src/v1/schema/tests.rs  the scenario tests, the archive tests, the small-stack test and the benchmark
src/v1/corpus.rs     the corpus runner: selection, expected failures and the results file
src/v1/corpus/input.rs  the shared readers of case inputs and expected values
src/v1/corpus/round_trip.rs  the adapter of the round-trip operation
src/v1/corpus/parse.rs  the adapter of the parse operation
src/v1/corpus/parse_typed.rs  the adapter of the parse-typed operation
src/v1/corpus/parse_file.rs  the adapter of the parse-file operation
src/v1/corpus/parse_report.rs  the adapter of the parse-report operation
src/v1/corpus/parse_report_file.rs  the adapter of the parse-report-file operation
src/v1/corpus/parse_report_typed.rs  the adapter of the parse-report-typed operation
src/v1/corpus/assessment_period.rs  the adapter of the assessment-period operation
src/v1/corpus/facade.rs  the adapter of the facade operation
src/v1/corpus/resolve_import.rs  the adapter of the resolve-import operation
src/v1/corpus/validate_element.rs  the adapter of the validate-element operation
src/v1/corpus/element_types.rs  the adapter of the element-types operation
src/v1/corpus/build_resource.rs  the adapter of the build-resource operation
src/v1/corpus/build_hash.rs  the adapter of the build-hash operation
src/v1/corpus/build_rlink.rs  the adapter of the build-rlink operation
src/v1/corpus/tests.rs  the unit tests of the runner and the archive-backed corpus run
src/v1/uuid.rs        UUID versions 4 and 5 and the two namespace constants
src/v1/uuid/sha1.rs   SHA-1 for UUID version 5 and its unit tests
src/fuzzing.rs        the entry points of the fuzz targets, in a --cfg fuzzing build
conformance/expected-failures.txt  the expected failures of this binding (VER-007)
conformance/not-offered.txt  the conditional requirements that this binding does not offer
docs/limits.md        the limits of the binding and their operations
docs/regex.md         the mapping of the two pattern dialects and the size limit
fuzz/Cargo.toml       the fuzz crate, its own workspace, not a member of the root
fuzz/Cargo.lock       committed
fuzz/.gitignore       target, corpus, artifacts and coverage
fuzz/fuzz_targets/read_json.rs  the libFuzzer target of the reader
fuzz/fuzz_targets/parse_uri.rs  the libFuzzer target of the URI parser
data/                 the vendored files of the pinned archive, byte for byte
tests/pin.rs          the tests that compare the crate with the pinned archive
xtask/src/lib.rs      archive reader, VENDORED list, mismatch check
xtask/src/alloc.rs    the counting allocator of the benchmarks
xtask/src/requirements.rs  the test scanner, the derivation of the statuses and the record writer
xtask/src/requirements/tests.rs  the unit tests and the archive-backed tests of the derivation
xtask/src/surface.rs    the reader of the public-api listing and the surface check
xtask/src/surface/tests.rs  the unit tests of the surface check
xtask/src/generate.rs   the generator of the typed model
xtask/src/generate/tests.rs  the unit tests and the archive tests of the generator
xtask/src/headers.rs   the license header text, the path classes, the check and the fix mode
xtask/src/headers/tests.rs  the unit tests and property tests of the header module
xtask/src/main.rs     cargo xtask vendor, cargo xtask requirements, cargo xtask gen, cargo xtask surface,
                      cargo xtask headers, cargo xtask release-tag, cargo xtask release-results
xtask/src/release.rs  the tag and corpus-result checks of the release gate
xtask/src/release/tests.rs  the unit tests of the release checks
xtask/tests/record.rs  the test that runs the binding checker of the pinned archive
xtask/tests/headers.rs  the integration tests of the header check
.github/workflows/release.yml  the tag release and the dry run on main
```

The paths below `data/` repeat the paths below the top directory of the pinned archive. `cargo xtask vendor` writes
them, and `tests/pin.rs` compares them with the archive.

## Build and checks

Run each command in the repository root, in a shell that loads the mise environment:

```sh
mise run archive
cargo build --workspace
cargo test --workspace
cargo test -p oscal-bindings --lib v1::corpus
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
mise run check-binding
mise run check-binding --write
cargo xtask requirements
cargo xtask vendor
cargo xtask gen
cargo xtask gen --check
mise run headers
cargo xtask headers --fix
cargo xtask release-tag v<version>
cargo xtask release-results
mise run surface
cargo test --release -p oscal-bindings --lib -- --ignored read_time_grows_linearly --nocapture
cargo test --release -p oscal-bindings --lib -- --ignored check_time_and_memory_grow_linearly --nocapture --test-threads=1
cargo test --release -p oscal-bindings --lib -- --ignored select_time_grows_linearly --nocapture
cargo test --release -p oscal-bindings --lib -- --ignored check_time_grows_linearly --nocapture
mise run fuzz
mise run fuzz-uri
```

`mise run archive` downloads the pinned archive and verifies its sha256. `cargo test --workspace` verifies the
crate and the vendored copies against the archive, so it needs `OSCAL_SPECS_ARCHIVE`. `mise run check-binding`
verifies the archive and runs its binding checker on the working tree. With `--write`, the checker refreshes `badge`
and `docs/conformance.md`. `cargo xtask vendor` copies the files of the archive into `data/`.
`cargo xtask requirements` writes `requirements` of `openspec/traceability.json` and no other member; run
`mise run check-binding --write` after it to refresh `badge` and `docs/conformance.md`.
`cargo xtask gen` writes the generated model, and `cargo xtask gen --check` compares it with the committed files.

`mise run headers` checks the license header of each owned source file, and `cargo xtask headers --fix`
inserts a missing header. `read_time_grows_linearly` is the benchmark of the JSON reader. It is an ignored test, so the default test run does
not run it. It reads generated inputs of 10, 25 and 50 MiB, built from the corpus documents, and it prints the time
and the MiB per second of each input. `select_time_grows_linearly` is the benchmark of the query engine. It is an
ignored test. It evaluates the document context queries of each manifest entry on the same generated inputs, and
it prints the time and the MiB per second of each input. `check_time_grows_linearly` is the benchmark of the
constraint check. It is an ignored test. It checks the same generated inputs against the vendored manifest, and
it prints the time, the MiB per second and the number of failures of each input. `mise run fuzz` runs the fuzz target `read_json` for 300 seconds, with the
corpus documents as seeds. `mise run fuzz-uri` runs the fuzz target `parse_uri` for 300 seconds, with URI vectors
as seeds, and needs the same tools. The task `fuzz` needs the nightly toolchain
(`rustup toolchain install nightly --profile minimal`) and `cargo-fuzz`
(`cargo install cargo-fuzz --locked --version 0.13.2`).

`check_time_and_memory_grow_linearly` is the benchmark of the schema check. It checks generated catalogs of 10, 25
and 50 MiB with one invalid field, and prints the time and the peak memory of each check. It needs
`--test-threads=1`, because the counting allocator counts the allocations of each thread.

## Releases

`.github/workflows/release.yml` runs on a push to `main` and on a push of a tag that starts with `v`. Its jobs run
in the order `gate`, `package`, `publish`, `release-page`, and a failure stops each later job. A push to `main` runs the checks
and `cargo publish --dry-run`, and uploads nothing. A tag run publishes the crate only after these checks:

1. `cargo xtask release-tag` compares the tag with the package version of `Cargo.toml`.
2. `cargo test --workspace --locked` runs the full test suite with `OSCAL_CORPUS_CASES` empty, so the corpus run
   covers every case, and `cargo xtask release-results` requires `target/corpus-results.json` with no failed case.
3. `mise run check-binding` accepts the record and the report.
4. The `package` job checks that the tagged commit is on `main`, builds the `.crate` with `cargo package`, and
   creates a GitHub artifact attestation before it uploads the file as a workflow artifact. A dry run creates no
   attestation and no artifact.
5. The `publish` job rebuilds the crate and compares its sha256 with the attested file before any upload. It then
   gets a short-lived token from crates.io trusted publishing, uploads the crate, compares the checksum that
   crates.io reports with the attested digest, and runs the consumer check of `docs/provenance.md` on the
   downloaded file. The repository stores no crates.io token.
6. The `release-page` job creates the GitHub release page for the tag with the attested `.crate` file. It marks a
   version with a pre-release suffix as a pre-release, and it does nothing when the page exists. It has write
   access to repository contents and runs no repository code.

Release a version in these steps:

1. Set `version` in `Cargo.toml`, run `cargo update -p oscal-bindings --offline`, and update the version in
   "Installation" of `README.md`. Commit the change and merge it to `main`.
2. Push the tag `v<version>` on the merge commit on `main`.
3. Check the run of `release.yml` for the tag. Each job must pass, and `docs/provenance.md` describes the check
   of the published file.

When the upload succeeds but a later step fails, use "Re-run failed jobs". The publish job finds that crates.io
already has the version, skips the upload, and repeats the checksum comparison and the consumer check. When the
checksum differs from the attested digest, the published bytes cannot be replaced: yank that version and release
the next version. A yank removes the version from new resolutions, but a consumer that already has it can still
download and check it.

## The typed model

`cargo xtask gen` writes `src/v1/model/types.rs`, `src/v1/model/scalar.rs`, `src/v1/model/keys.rs` and
`src/v1/model/codec.rs` from `data/manifest/1.2.3/names.json` and
`data/schemas/1.2.3/oscal_complete_schema.json`. It writes 259 types: the 244 types of the manifest and 15
constrained scalar types. The command writes no file until the whole manifest and schema pass its checks.
`cargo xtask gen --check` writes no file and fails when a committed file differs from the output. CI runs it in the
`lint` job.

The generated files are committed. `#[rustfmt::skip]` keeps `cargo fmt` away from them, because the generator and
the formatter must not both write one file.

The compile time is the `real` time of `cargo build -p oscal-bindings --locked` after
`cargo clean -p oscal-bindings`, and of the `--release` build after `cargo clean -p oscal-bindings --release`.
The machine was an Apple M4 Max, and `rustc --version` was `rustc 1.100.1 (20ddd0171 2026-11-25)`.

| Profile | Before the model | With the model |
|---|---|---|
| debug | 0.18 s | 0.54 s |
| release | 0.21 s | 0.58 s |

## License headers

Each owned source file starts with the 14-line Apache-2.0 header, followed by one empty line. The
header is a `//` comment block in `.rs` files and a `#` comment block in `.toml` files and shell
files. It comes before a `//!` doc comment and after an optional `#!` interpreter line. The owner
line is `Copyright 2026 Always August, LLC`, and the header carries
`SPDX-License-Identifier: Apache-2.0`.

`cargo xtask headers` checks the header of each tracked owned file, and `mise run headers` runs the
same check. `cargo xtask headers --fix` inserts a missing header. The fix mode finds an existing
header by `copyright` or `spdx-license-identifier` in the first 1000 bytes, so a second run changes
nothing, and a header with a changed line is reported and left alone.

The check reads `git ls-files` and no other path. A tracked path has one class:

1. Third-party: below `data/schemas/` or `data/manifest/`. The check fails when such a file holds
   the copyright line.
2. Excluded: below `.claude/`, `.kiro/`, `.agents/`, `.mise/` or `.cache/`, or the lock file
   `Cargo.lock` or `fuzz/Cargo.lock`.
3. Owned in the slash style: a `.rs` file.
4. Owned in the hash style: a `.toml` or `.sh` file, or a file with no extension that starts with
   `#!`.
5. Out of scope: every other file, such as Markdown, JSON and YAML.

`cargo xtask headers` exits 1 and names each failing file. It writes no file. The CI job `lint` runs
`mise run headers`, and the integration test `xtask/tests/headers.rs` runs the check on a copy of
the repository and on a copy with one header removed.

## The corpus result

The test `v1::corpus` runs each case of `corpus/<release>/cases.json` from the pinned archive. It reads the file of
expected failures, `conformance/expected-failures.txt`, and reconciles it with the run. A full run writes
`target/corpus-results.json`, and the test compares the `corpus` member of `openspec/traceability.json` with the run.
Git ignores `target/`, and the path does not follow `CARGO_TARGET_DIR`.

Refresh the result after a pin move and after a change of the expected failures:

1. Run `cargo test -p oscal-bindings --lib v1::corpus`.
2. Fix each problem. Copy the missing lines of the message into `conformance/expected-failures.txt`. Remove the line
   of each case that passes. Replace the line of each case that runs and fails as an accepted defect with the reason
   for the failure.
3. When the only failure is the out-of-date `corpus`, run
   `mise run check-binding --write --results target/corpus-results.json`.
4. Run the test again, and commit `openspec/traceability.json`, `docs/conformance.md` and
   `conformance/expected-failures.txt` together.

## The requirement statuses

`cargo xtask requirements` derives `requirements` of `openspec/traceability.json` from the tests. A requirement is
`implemented` when at least one test cites it or one of its scenarios. It is `not-offered` when
`conformance/not-offered.txt` holds it, and `not-implemented` otherwise.

A test cites an identifier in one of two forms:

1. The name of the test, in the Rust form `err_009_01_subcategory` of `ERR-009.01`. A token of two to five lowercase
   letters that is a prefix of the index, then three digits, cites the requirement. Two further digits cite the
   scenario.
2. A `spec:` line in the doc comment of the test, such as `/// spec: VER-009.01, VER-009.03`. Commas and spaces
   separate identifiers.

A citation of a scenario cites its requirement. Each identifier must resolve in the pinned archive. The scanner
ignores a test with an `#[ignore` attribute, because CI does not run it.

`conformance/not-offered.txt` holds one conditional requirement of the pinned index and a reason on each line. An
empty line and a line that starts with `#` are comments. The issue of a feature removes the lines of that feature.

Refresh the statuses and the report after a change of the tests, of the list, or of the pin:

1. Run `cargo xtask requirements`.
2. Run `mise run check-binding --write`.
3. Commit `openspec/traceability.json` and `docs/conformance.md`.

## The public surface

`mise run surface` lists the public API with `cargo public-api` on the pinned nightly toolchain and compares it with
`operations` of `openspec/traceability.json`. Each public item below `oscal_bindings::v1` needs one entry, except the
items of `oscal_bindings::v1::model`. The entry of a type covers its fields, variants, associated items and
implementations. A module needs no entry.

Install the toolchain and `cargo-public-api` once:

```sh
rustup toolchain install nightly-2025-11-22 --profile minimal
cargo +stable install cargo-public-api --locked --version 0.53.0
```

The task writes the listing to `target/public-api.txt`, which Git ignores. The CI job `surface` runs the check.

## Binding-local operations

A public operation is binding-local only when it meets all three conditions of SRF-002: it composes contract operations
with language-specific adaptation only, it makes no decision about accepted input, produced output or reported errors,
and it gives no alternative behavior for an operation that a contract requirement defines.

A binding-local requirement in `openspec/specs/` defines each binding-local operation. Its prefix comes from
`openspec/spec-ids.yaml` of this binding, never from the contract store (SRF-010). The `operations` entry uses
`binding-local` in place of a contract identifier.

## The spec pin

The pin is in `pin` of `openspec/traceability.json`: `sha256` fixes the archive, and `archive` is the URL of the release
asset. No other file holds the pin. The repository holds no copy of the archive.

The pre-commit hook reads the archive from the file that `OSCAL_SPECS_ARCHIVE` names. It has no default path.
`mise.toml` sets the variable to `.cache/oscal-bindings-specs.tar.gz` in the root of the repository, which Git
ignores.

1. Run `mise run archive` once in each clone and in each worktree, and again after a switch to a branch that has
   another pin. The task downloads the archive from `pin.archive` and writes the file only when the sha256 is the pin.
2. A shell that does not load the mise environment must set `OSCAL_SPECS_ARCHIVE` itself, to the absolute path of
   that file.

To move the pin, follow "A pin move" in the contract store block of `AGENTS.md`. Extract the new archive to a temporary
directory, and run its `templates/binding/bin/install.sh` in the root of the repository with no `--sha256`. Then run
`cargo xtask vendor`, `cargo xtask gen`, and set `SPEC_VERSION` in `src/v1.rs`. On a new OSCAL release, set
`OSCAL_RELEASE`, `VENDORED`, and the vendored file paths in `src/v1/schema.rs` as well. Do these steps as well:

1. For each `operations` entry with `binding-local`, read the index of the new release. When a contract requirement
   defines the operation, make the operation conform and replace `binding-local` with the contract identifiers
   (SRF-005.01), or mark the operation `#[deprecated]` in the same release (SRF-005.02).
2. Give a line of `conformance/not-offered.txt` to each new conditional requirement of a feature that the binding
   does not offer. Remove the lines of a feature that the binding now offers.
3. Run `cargo xtask requirements`, then `mise run check-binding --write`.

This binding registers no OpenSpec store with `--openspec`: the first install wrote `openspec/spec-ids.yaml` and
`openspec/config.yaml` by hand. The store id is in the `references` entry of `openspec/config.yaml`. Run the script
without `--openspec` on a pin move, and set that id by hand to `oscal-bindings-specs-` and the new `VERSION`, with
each run of other characters written as `-`. Register the new store with `openspec store register`.
