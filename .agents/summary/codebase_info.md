# Codebase info

## Identity

- Repository: `cairn-proofs/oscal-bindings-rust`. It is the Rust binding of the OSCAL bindings contract, which the
  repository `cairn-proofs/oscal-bindings-specs` (the contract store) defines.
- Package `oscal-bindings` (library crate `oscal_bindings`), licensed Apache-2.0. The crate has no runtime dependency.
- Pinned contract: spec artifact `0.14.0+oscal.1.2.3` (OSCAL release 1.2.3). `pin` in `openspec/traceability.json` is
  the only place that holds the pin.
- Status: early. The public surface is the version constants and the error model. A crate-private JSON reader exists
  and no public operation calls it yet.

## Languages and tools

| Area | Technology |
|---|---|
| Library, xtask, fuzz crate | Rust, edition 2024, `rust-version` in the root `Cargo.toml` is the minimum supported version |
| Tool management | `mise` (`mise.toml`): Node.js, OpenSpec, Rust, cargo-deny |
| Binding checker and hook | Node.js scripts from the pinned archive, run by `mise run check-binding` and `.githooks/pre-commit` |
| Specification workflow | OpenSpec (`openspec/`), skills in `.agents/skills`, linked from `.claude/skills` and `.kiro/skills` |
| CI | GitHub Actions in `.github/workflows/` |
| Fuzzing | `cargo-fuzz` (libFuzzer), nightly toolchain, crate in `fuzz/` |

## Structure

```mermaid
graph TD
    Root[repository root]
    Root --> Src["src/ — library crate oscal_bindings"]
    Root --> Xtask["xtask/ — archive reader, status derivation and cargo xtask"]
    Root --> Tests["tests/ — integration tests"]
    Root --> Fuzz["fuzz/ — separate workspace, libFuzzer target"]
    Root --> Data["data/ — vendored files of the pinned archive"]
    Root --> Conformance["conformance/ — expected failures and not-offered requirements"]
    Root --> Spec["openspec/ — traceability record, ledger, archived changes"]
    Root --> Docs["docs/ — conformance report, limits table"]
    Root --> Ci[".github/workflows and .githooks"]
    Src --> V1["v1.rs — constants, public error model, private json module"]
    V1 --> Err["v1/error.rs"]
    V1 --> Json["v1/json.rs, json/read.rs, json/location.rs, json/tests.rs"]
    V1 --> Corpus["src/v1/corpus.rs, src/v1/corpus/tests.rs — corpus runner, test builds only"]
    Src --> Fz["fuzzing.rs — only with --cfg fuzzing"]
```

`xtask` is a member of the root Cargo workspace. `fuzz/` declares its own `[workspace]`, so it is not a member.

## Files that a tool writes

- `data/**` comes from `cargo xtask vendor`, byte for byte from the pinned archive. `.gitattributes` marks it `-text`.
- `docs/conformance.md`, the `corpus` member and the `badge` field of `openspec/traceability.json` come from the binding
  checker with `--write`. Do not edit them by hand.
- The `requirements` member of `openspec/traceability.json` comes from `cargo xtask requirements`. Do not edit a
  status by hand.
- `target/corpus-results.json` comes from a full run of `v1::corpus`. The checker reads it with
  `--write --results target/corpus-results.json`. Git ignores `target/`.
- `.cache/oscal-bindings-specs.tar.gz` comes from `mise run archive`. Git ignores `.cache/`.
- The block between the `oscal-bindings-specs` marker lines of `AGENTS.md` comes from the install script of the pinned
  archive.

## Supported and unsupported

Only Rust is analysed. The vendored JSON files in `data/` and the pinned archive contents are data, not code, and this
summary does not describe them beyond their role.
