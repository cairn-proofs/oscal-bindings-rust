# Review notes

## Consistency findings

1. **Stale line in `AGENTS.md`.** The old "Binding notes" item 1 said the code was not written yet and the repository
   held only scaffolding. The crate now holds the error model and a JSON reader. The consolidated `AGENTS.md` replaces
   that line in the Custom Instructions section.
2. **Hook activation is undocumented.** `.githooks/pre-commit` runs only when `core.hooksPath` is `.githooks`. This clone
   has that value set, but `DEVELOPING.md` and `README.md` do not say how to set it. A new clone has no hook until
   someone sets it.
3. **`DEVELOPING.md` file tree omits some files.** It does not list `tests/error_model.rs`, `xtask/tests/cli.rs`,
   `deny.toml`, the workflows or `.githooks/`. The omission does not contradict other text.
4. **`docs/limits.md` says no public operation uses the reader.** This matches the code (`json` is `pub(crate)` and
   gated by `expect(dead_code)`). The row must change with the first public parse operation.
5. **`openspec-issue-link` is missing.** The lifecycle step of the `4-read-json-tree` change could not link its issue
   because the command is not installed. This is a tool gap, not a repository defect.

## Completeness gaps

- `src/v1/json/read.rs` and `src/v1/error.rs` were read only in part. The tail of `read.rs` (string escape decoding,
  `parse_hex4`, and about 600 lines of tests) and the unit tests of `error.rs` are summarised from their doc comments
  and test names. A reader who changes escape handling should read the code.
- `xtask/src/lib.rs` was read to `pinned_archive`. The `mismatches` function and its tests are described from the
  overview and doc comments.
- The contract content (requirement text, corpus, evaluator) lives in the pinned archive and was not read. This summary
  names requirement ids only where code comments cite them.
- No document describes the OpenSpec skills under `.agents/skills/`. They come from the OpenSpec tool and need no
  repository-specific description.
- Binding-local specs: `openspec/specs/` is empty, so there is no local requirement text to summarise.

## Language support limits

Only Rust files are analysed deeply. JSON data under `data/` and the archive are treated as opaque. Mermaid diagrams
show structure that comes from reading the Rust source, not from a tool.

## Recommendations

1. Add a line to `DEVELOPING.md` that states how to enable the hook (`git config core.hooksPath .githooks`).
2. Update the `DEVELOPING.md` file tree to include the test files, `deny.toml`, `.githooks/` and the workflows, or point
   to `git ls-files`.
3. When the first public operation calls `read`, update `docs/limits.md`, remove the `expect` attributes in `v1.rs` and
   `json.rs`, and re-run `mise run check-binding --write`.
