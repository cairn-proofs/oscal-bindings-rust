# Dependencies

## Library crate

`[dependencies]` of `oscal-bindings` holds `getrandom` 0.4.4 for the fresh UUID version 4 of BMB-003.01,
`ryu-js` 1.0.4 for the ECMAScript number format of RFC 8785 and `regex` 1.13.2 for the patterns of
PRS-007 and CNS-010 (`docs/regex.md`). `sha2` 0.11 and `sha3` 0.12 give the eight hash algorithms of
REF-008 with no default features.
The standard library writes the RFC 8785 sample `43143ff3c1cb0959` as
`1424953923781206.3`. RFC 8785 requires `1424953923781206.2`, which `ryu-js` gives. Keep the dependency set
unchanged unless a requirement demands otherwise. `include` in `Cargo.toml` limits the published package to `src/`,
`data/`, `LICENSE`, `NOTICE` and `README.md`. CI checks that the package list holds the schema and both manifest files.

## `xtask` (not published)

| Crate | Use |
|---|---|
| `flate2` | gzip decoding of the archive |
| `tar` | tar reading of the archive |
| `sha2` | sha256 of the archive bytes |
| `serde_json` | reading `pin.sha256` from the traceability record, and writing `requirements` with the feature `preserve_order`, which keeps the other members in order |

The root package uses `xtask` as a dev-dependency (tests share `pinned_archive`).

## Fuzz crate

`libfuzzer-sys` and the root crate by path. Needs nightly Rust and `cargo-fuzz` (the version is in `DEVELOPING.md`).

## Tools (`mise.toml`)

| Tool | Why |
|---|---|
| Node.js | Runs the binding checker and the install script from the pinned archive, and reads the record in mise tasks |
| `@fission-ai/openspec` | Spec workflow and `openspec validate` in the hook |
| Rust | Toolchain (`rust = "1"`, stable) |
| `cargo-deny` | Licence and source policy from `deny.toml` |
| `nightly-2025-11-22` | Toolchain of `cargo public-api` for `mise run surface` |
| `cargo-public-api` 0.53.0 | Public API listing of `mise run surface` |

Allowed licences in `deny.toml`: Apache-2.0 (also with LLVM-exception), MIT, Zlib, 0BSD, Unlicense. Another licence
means replacing the dependency.

## External contract

- The pinned release archive of `cairn-proofs/oscal-bindings-specs`. Build, tests and checks read only this archive.
- The reusable workflow `pin-move-check.yml` of the store, pinned by commit sha.
- The OpenSpec preset `cairn-spec-driven` from `cairn-proofs/openspec`, pinned by sha in `openspec/config.yaml`.

## Version policy hints

`Cargo.lock` and `fuzz/Cargo.lock` are committed. CI builds and tests with `--locked`.
