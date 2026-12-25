# Design

## Context

The repository holds no Rust code. It holds the contract store scaffolding: `openspec/`, the
pre-commit hook in `.githooks/`, the workflow `.github/workflows/pin-move-check.yml`, `mise.toml`
and `docs/conformance.md`. See `proposal.md` for the motivation and
[#2](https://github.com/cairn-proofs/oscal-bindings-rust/issues/2) for the scope.

These facts constrain the design:

1. `pin.sha256` of `openspec/traceability.json` is the only place that holds the pin. The pinned
   archive is `oscal-bindings-specs-0.14.0+oscal.1.2.3.tar.gz` (805127 bytes). It holds one top
   directory, `oscal-bindings-specs-0.14.0+oscal.1.2.3/`.
2. `VERSION` of the archive holds `0.14.0+oscal.1.2.3` and one line end (19 bytes).
3. The three files to copy have these sizes in the archive:
   `schemas/1.2.3/oscal_complete_schema.json` 267764 bytes, `manifest/1.2.3/names.json` 51388 bytes
   and `manifest/1.2.3/constraints.json` 577309 bytes.
4. `mise.toml` sets `OSCAL_SPECS_ARCHIVE` to `<repository root>/.cache/oscal-bindings-specs.tar.gz`.
   The task `archive` downloads the archive and writes the file only when its sha256 is the pin.
5. The record has 179 statuses: 22 `not-offered` and 157 `not-implemented`. `badge` is
   `0.14.0+oscal.1.2.3 | 0% implemented`.
6. The binding checker is `templates/binding/bin/check-binding.mjs` of the archive. It runs with
   `--contract-store <extracted archive> --record openspec/traceability.json` in the repository
   root. With `--write`, it refreshes `badge` and writes `docs/conformance.md`. It passes on the
   current tree.
7. `pin-move-check.yml` pins its reusable workflow by a full commit SHA.
8. A mise task appends the arguments of `mise run <task> <args>` to the last line of its script.

## Goals / Non-Goals

**Goals:**

1. A crate layout and a test that later changes extend with no new structure.
2. One code path that opens and verifies the archive, for the tests and for the vendor command.

**Non-Goals:**

1. Publishing to crates.io, signatures and provenance (SRF-022).
2. Code that reads the vendored files at runtime. Later issues add it.
3. The corpus run and the expected failures (VER-007).

## Decisions

### 1. Workspace layout

The root `Cargo.toml` is the workspace root and also the package `oscal-bindings`. The second member
is `xtask/`.

```text
Cargo.toml            workspace root and the package oscal-bindings
Cargo.lock            committed
.cargo/config.toml    alias: cargo xtask = cargo run --package xtask --
src/lib.rs            #![forbid(unsafe_code)], pub mod v1
src/v1.rs             OSCAL_RELEASE, SPEC_VERSION
data/schemas/1.2.3/oscal_complete_schema.json
data/manifest/1.2.3/names.json
data/manifest/1.2.3/constraints.json
tests/pin.rs          the tests that compare the crate with the pinned archive
xtask/Cargo.toml      publish = false
xtask/src/lib.rs      archive reader, VENDORED list, mismatch check
xtask/src/main.rs     cargo xtask vendor
deny.toml
.gitattributes
.github/workflows/ci.yml
```

Reason: a root package keeps `LICENSE`, `NOTICE` and `README.md` inside the package directory, so
the package includes them with no copy step. A package in `crates/oscal-bindings/` cannot include a
file outside its directory except `readme` and `license-file`, and `NOTICE` is neither.

The `data/` paths repeat the archive paths below the top directory. Reason: the copy test then maps
each copy to its archive file with no lookup table.

### 2. Manifest values

1. `[workspace]`: `members = ["xtask"]`, `resolver = "3"`.
2. `[workspace.package]`: `edition = "2024"`, `rust-version = "1.85"`, `license = "Apache-2.0"`,
   `repository = "https://github.com/cairn-proofs/oscal-bindings-rust"`. Both packages inherit them.
3. `[package]`: `name = "oscal-bindings"`, `version = "0.1.0"`,
   `description = "Rust binding of the OSCAL bindings contract"`, `readme = "README.md"`,
   `include = ["/src/", "/data/", "/LICENSE", "/NOTICE", "/README.md"]`. Cargo adds `Cargo.toml`
   itself.
4. The library name is `oscal_bindings`. Cargo derives it from the package name, so the manifest has
   no `[lib]` section.
5. `[dev-dependencies]`: `xtask = { path = "xtask" }`. The library has no `[dependencies]`.
6. `xtask/Cargo.toml`: `name = "xtask"`, `version = "0.0.0"`, `publish = false`. Its dependencies
   are `flate2`, `tar`, `sha2` and `serde_json`. Add them with `cargo add`, which picks the newest
   versions that `rust-version` allows.

Decision reasons, one line each:

1. `rust-version = "1.85"`: edition 2024 needs Rust 1.85 or later, and the library has no
   dependency that needs a later release. The lowest version gives the most consumers.
2. `resolver = "3"`: it selects dependency versions that `rust-version` allows, so the committed
   `Cargo.lock` builds on 1.85 and on stable.
3. `license = "Apache-2.0"`: `LICENSE` of the repository is the Apache License 2.0.
4. `version = "0.1.0"`: no rule sets the crate version, and this change publishes nothing.
5. `include`: the package then holds the three copies and the license files, and no file of
   `openspec/`, `.github/` or `tests/`.
6. The path-only dev-dependency on `xtask`: `cargo publish` removes a dev-dependency that has no
   version, so the published package does not need `xtask`.

### 3. The public API

`src/lib.rs` holds `#![forbid(unsafe_code)]`, a crate doc comment and `pub mod v1;`. The crate root
exports nothing else. `src/v1.rs` holds:

```rust
/// The OSCAL release that this binding was generated from.
pub const OSCAL_RELEASE: &str = "1.2.3";

/// The version of the OSCAL bindings spec artifact that this binding pins.
pub const SPEC_VERSION: &str = "0.14.0+oscal.1.2.3";
```

Reason: VER-009 requires the same module and the same form as the OSCAL release. Two `&str`
constants in `v1` meet VER-009.02 with no import, lookup or resource read. The module name `v1`
holds the OSCAL major version only (VER-001). A re-export at the crate root would give a second
place for each value, so the root has none.

The code holds no archive hash, as the issue states. The record holds the hash.

### 4. The archive reader in `xtask`

`xtask/src/lib.rs` is the one place that reads the archive. The tests and the vendor command call
it. Its public items:

1. `pub const RECORD: &str = "openspec/traceability.json"`.
2. `pub const DATA_DIR: &str = "data"`.
3. `pub const VENDORED: [&str; 3]`: the three archive paths, below the top directory.
4. `pub struct Archive`: the regular files of the archive, keyed by the path below the top
   directory.
5. `pub fn Archive::open(bytes: &[u8], sha256: &str) -> Result<Archive, String>`: it computes the
   sha256 of `bytes` and compares the lowercase hex text with `sha256`. Only on a match does it
   decompress and read the entries.
6. `pub fn Archive::file(&self, path: &str) -> Option<&[u8]>`.
7. `pub fn Archive::version(&self) -> Result<&str, String>`: the text of `VERSION` without its
   line end (`\n` or `\r\n`).
8. `pub fn pinned_archive(root: &Path) -> Result<Archive, String>`: it reads `pin.sha256` from
   `root/RECORD`, reads the file that `OSCAL_SPECS_ARCHIVE` names, and calls `Archive::open`.
9. `pub fn mismatches(archive: &Archive, read: impl Fn(&str) -> io::Result<Vec<u8>>) -> Vec<String>`:
   one message for each path of `VENDORED` whose copy differs from the archive file. `read` gets
   the path of the copy, for example `data/manifest/1.2.3/names.json`.

Reason for `xtask` as the owner: the issue requires an `xtask` member, and the tests and the vendor
command need the same reader. A second copy of the reader in `tests/` would let the two drift.

Reason for `Result<T, String>`: `xtask` is not published, and each caller only prints the message.
No caller acts on the kind of the failure.

Reason for the `read` closure in `mismatches`: the unit tests give bytes from memory, and the
integration test gives `std::fs::read` below the repository root. No test needs a temporary
directory.

The reader reads each entry into memory. The archive is 805127 bytes compressed. The reader writes
no file from an archive path, so a path in the archive cannot write outside the repository.

### 5. Errors of the archive reader

Each failure is fatal for the caller. The caller receives `Err` with one message. The reader logs
nothing. The test panics with the message, and `cargo xtask vendor` writes it to stderr and exits
with code 1.

| Operation | Failure condition | Message holds |
|---|---|---|
| `pinned_archive` | `OSCAL_SPECS_ARCHIVE` is not set or is empty | the variable name, and the instruction to run `mise run archive` |
| `pinned_archive` | the record cannot be read, is not JSON, or has no string `pin.sha256` | the record path and the cause |
| `pinned_archive` | the archive file cannot be read | the file path, the I/O error, and `mise run archive` |
| `Archive::open` | the sha256 is not the pin | the file sha256, the pin, and `mise run archive` |
| `Archive::open` | the bytes are not gzip or not tar | the decoder error |
| `Archive::open` | the archive has no top directory or more than one | the number of top directories |
| `Archive::version` | there is no `VERSION`, it is not UTF-8, or it is empty | the cause |

`mismatches` does not fail. It returns one message for each of these conditions:

1. The archive has no file at the path: `<path> is not in the pinned archive`.
2. `read` fails for the copy: `data/<path> cannot be read: <error>`.
3. The bytes differ: `data/<path> differs from <path> of the pinned archive`.

The validation rules for the external inputs:

1. `OSCAL_SPECS_ARCHIVE`: required, a path to a file. An empty value is the same as no value.
2. `pin.sha256`: required, a string. The reader compares it as text with the lowercase hex
   sha256. The binding checker enforces the 64-hex form (SRF-015), so the reader does not repeat
   that rule.
3. The archive: required, a gzip tar file with one top directory.

### 6. The tests

`tests/pin.rs` holds three integration tests. Each test calls
`xtask::pinned_archive(Path::new(env!("CARGO_MANIFEST_DIR")))` and panics with the message on `Err`.

1. `spec_version_is_the_pinned_version`: `SPEC_VERSION` equals `Archive::version()` (VER-009.01,
   VER-009.03).
2. `oscal_release_is_the_release_of_the_pinned_version`: `Archive::version()` ends with
   `+oscal.` and `OSCAL_RELEASE`. Reason: VER-002 requires the exact release, and `VERSION` of the
   pinned archive names it.
3. `vendored_copies_are_the_archive_files`: `mismatches` with `std::fs::read` below
   `CARGO_MANIFEST_DIR` is empty. On failure, the panic message lists each message, one per line.

A test with no `OSCAL_SPECS_ARCHIVE` fails. It does not skip. Reason: a skipped check lets
`cargo test` pass in CI with no check of the pin or the copies.

`xtask/src/lib.rs` holds unit tests that build a small `.tar.gz` in memory with `tar::Builder` and
`flate2::write::GzEncoder`:

1. `Archive::open` accepts the matching sha256, and `version()` has no line end.
2. `Archive::open` rejects another sha256, and the message holds both hashes.
3. `Archive::open` rejects an archive with two top directories.
4. `mismatches` is empty for equal bytes.
5. `mismatches` names the copy when one byte of it differs. This test proves the first item of
   "Done when" of the issue with no change to a committed file.
6. `mismatches` names the copy when `read` fails, and names the path when the archive lacks it.

### 7. The vendor command

`cargo xtask vendor` calls `pinned_archive` and writes each `VENDORED` file to `data/<path>` below
the repository root. It creates the directories. The repository root is the parent directory of
`env!("CARGO_MANIFEST_DIR")` of `xtask`. With no argument or another argument, it writes a usage
line to stderr and exits with code 2.

Reason: the issue requires byte copies and an `xtask` member. This command makes the copies with
the same reader that the test uses, so a pin move repeats the copy with one command.

### 8. The record

1. `operations` gets two entries:
   `{"name": "oscal_bindings::v1::OSCAL_RELEASE", "requirements": ["VER-002"]}` and
   `{"name": "oscal_bindings::v1::SPEC_VERSION", "requirements": ["VER-009"]}`.
2. VER-001, VER-002, VER-005 and VER-009 get the status `implemented`. Reason: the issue names
   these four as its contract. SRF-016 requires `implemented` for each cited identifier.
3. VER-001 and VER-005 get no operation entry. Reason: a module and a pin are not public operations
   under SRF-003, which records functions, types and members.
4. `mise run check-binding --write` refreshes `badge` and `docs/conformance.md`. The expected badge
   is `0.14.0+oscal.1.2.3 | 2% implemented`: 4 of 157 statuses that are not `not-offered`, rounded
   down (SRF-017).

### 9. `mise.toml`

1. Add the tool `cargo-deny = "0.22"`. Reason: the issue requires `cargo deny` in CI, and mise is
   the tool source of this repository. The mise registry resolves it to
   `aqua:EmbarkStudios/cargo-deny`, and 0.22.3 is the newest release.
2. Add the task `check-binding`. It verifies the sha256 of `$OSCAL_SPECS_ARCHIVE` against
   `pin.sha256` with `shasum -a 256`, as the task `archive` does. Then it extracts the archive to a
   temporary directory and runs the checker over the working tree. The `node` command is the last
   line of the script, so `mise run check-binding --write` passes `--write` to the checker. Reason:
   CI and `DEVELOPING.md` use one command, and VER-005 requires the hash check before use.

### 10. `deny.toml`

1. `[licenses]`: `allow` holds only licenses from this set that the dependency graph uses:
   Apache-2.0, Apache-2.0 WITH LLVM-exception, MIT, MIT-0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib,
   0BSD, Unicode-3.0, BSL-1.0, Unlicense, CC0-1.0. Reason: each one permits distribution with an
   Apache-2.0 crate. A dependency with another license is replaced with another crate. It is not
   allowed.
2. `[advisories]`: the defaults, so a known vulnerability fails the check.
3. `[bans]`: `multiple-versions = "warn"`.
4. `[sources]`: `unknown-registry = "deny"` and `unknown-git = "deny"`. Reason: all dependencies
   come from crates.io.

### 11. CI

`.github/workflows/ci.yml` runs on `push` to `main` and on `pull_request`, with
`permissions: contents: read`. Each action is pinned by a full commit SHA with the tag in a comment.
Reason: `pin-move-check.yml` pins by SHA, so this workflow follows it. Each job sets
`MISE_TRUSTED_CONFIG_PATHS: ${{ github.workspace }}` and runs `jdx/mise-action` after
`actions/checkout`.

Job `test`, with the matrix `os: [ubuntu-latest, macos-latest]` and `rust: [stable, msrv]`:

1. Set `OSCAL_SPECS_ARCHIVE` to `${{ github.workspace }}/.cache/oscal-bindings-specs.tar.gz`, the
   path that `mise.toml` sets.
2. Resolve the toolchain: `stable`, or for `msrv` the `rust-version` of `Cargo.toml`. Write it to
   `RUST_TOOLCHAIN` in `$GITHUB_ENV`, and run
   `rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal`.
3. `mise run archive`.
4. `cargo "+$RUST_TOOLCHAIN" build --workspace --locked`.
5. `cargo "+$RUST_TOOLCHAIN" test --workspace --locked`.
6. `mise run check-binding`.

Reason for reading `msrv` from `Cargo.toml`: the value then has one place.

Job `lint`, on `ubuntu-latest` with stable:

1. `rustup toolchain install stable --profile minimal --component rustfmt,clippy`.
2. `cargo +stable fmt --all --check`.
3. `cargo +stable clippy --workspace --all-targets --locked -- -D warnings`.
4. `cargo deny check`.
5. `cargo +stable package --list --locked --allow-dirty -p oscal-bindings`, and a check that the
   list holds each of the three `data/` paths. Reason: the issue requires the copies in the
   package, and this step fails when `include` drops one.

### 12. Line ends of the copies

`.gitattributes` holds `/data/** -text`. Reason: Git then never converts the line ends of a copy,
so the checkout keeps the bytes of the archive.

### 13. Documentation

1. `DEVELOPING.md` gets a section on the layout of decision 1 and a section with these commands:
   `mise run archive`, `cargo build --workspace`, `cargo test --workspace`,
   `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo deny check`, `mise run check-binding` with and without `--write`, and
   `cargo xtask vendor`. The pin move section gets one step: run `cargo xtask vendor`, and set
   `SPEC_VERSION`, and on a new OSCAL release also `OSCAL_RELEASE` and `VENDORED`.
2. The sentence "This installs Node.js 24" of `DEVELOPING.md` becomes "This installs Node.js".
   Reason: `mise.toml` pins `node = "26"`, so the number is wrong, and `mise.toml` is the source.
3. `README.md` loses the sentence "No requirement is implemented yet." Reason: the change makes it
   false. The next sentence already points to `docs/conformance.md`.

## Risks / Trade-offs

1. [A dependency of `xtask` needs a Rust release later than 1.85] → `resolver = "3"` selects older
   versions. The `msrv` leg of CI fails when no such version exists.
2. [`cargo test` fails in a shell that does not load the mise environment] → The failure message
   names `OSCAL_SPECS_ARCHIVE` and `mise run archive`. `DEVELOPING.md` already states the rule.
3. [mise in CI does not use the toolchain of `rustup toolchain install`] → Each `cargo` command
   names the toolchain with `+`, which has precedence over each other rustup setting.
4. [Each of the three tests decompresses the archive again] → The archive is 805127 bytes, and the
   cost does not grow with the code. Share the archive between tests only when a measurement shows a
   need.
