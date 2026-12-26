# Proposal

## Why

This repository has `LICENSE` and `NOTICE`, but only `.githooks/pre-commit` carries the Apache-2.0
license header, and no check finds a source file without it. The other public cairn-proofs
repositories check the header and insert it on request
([#34](https://github.com/cairn-proofs/oscal-bindings-rust/issues/34)). The change that issue #34
waits for, `4-read-json-tree`, is merged and archived, so the headers can go into its files now.

## What Changes

1. Add the subcommand `cargo xtask headers`, next to `vendor`, `requirements` and `surface`. It
   reads only the output of `git ls-files` and the contents of the files. It makes no network
   call.
   1. Check mode exits 1 and names each owned file that does not start with the header. It then
      prints the expected header of each comment style that a named file uses.
   2. `cargo xtask headers --fix` inserts the header into each owned file that has no header
      marker. A second run changes nothing.
2. The header is the 14-line Apache-2.0 header with an SPDX line and the owner
   `Copyright 2026 Always August, LLC`. It is written as `//` line comments in `.rs` files and as
   `#` line comments in `.toml` files and shell files. It comes before any `//!` doc comment, and
   after an optional `#!` interpreter line. An empty line follows it.
3. The subcommand gives each tracked path one class:
   1. Third-party: the NIST-derived files below `data/schemas/` and `data/manifest/`. The check
      fails for a third-party file that holds the copyright line.
   2. Excluded: the files below `.claude/`, `.kiro/`, `.agents/`, `.mise/` and `.cache/`, and the
      lock files `Cargo.lock` and `fuzz/Cargo.lock`.
   3. Owned: a `.rs`, `.toml` or `.sh` file, or a file with no extension whose first line is an
      interpreter line.
   4. Out of scope: each other file, for example each Markdown, JSON and YAML file.
4. Insert the header into the 39 owned files that have none today: 33 `.rs` files and 6 `.toml`
   files.
5. Run the check in a new mise task `headers`, in the CI job `lint`, and in `cargo test` through a
   test that runs the check on the repository and on a copy with one header removed.
   1. This departs from issue #34, which also names `.githooks/pre-commit`. The hook does not
      change, for two reasons. First, requirement 7.3 of the license-headers spec of `cairn-commons`
      states that the check runs outside git hooks, and the other bindings do not run it in their
      hooks. Second, the install script of the spec artifact writes `.githooks/pre-commit` again from
      its template at each pin move, so a line added here would be lost.
6. Document the subcommand in `DEVELOPING.md`, in the binding notes of `AGENTS.md` and in
   `.agents/summary/`.

## Capabilities

### New Capabilities

1. `license-headers`: the license header of the owned source files of this repository, the
   classes of the tracked files, the check, the fix mode and where the check runs.

### Modified Capabilities

None.

## Impact

1. New files: `xtask/src/headers.rs`, `xtask/src/headers/tests.rs` and `xtask/tests/headers.rs`.
2. Changed files: `xtask/src/lib.rs`, `xtask/src/main.rs`, `xtask/tests/cli.rs`, `mise.toml`,
   `.github/workflows/ci.yml`, `DEVELOPING.md`, `AGENTS.md` and `.agents/summary/`. The fix mode
   adds the header and one empty line at the top of each of the 39 owned files, and changes no
   other line of those files. The edits of `xtask/src/lib.rs`, `xtask/src/main.rs` and
   `xtask/tests/cli.rs` for the subcommand come in addition.
3. Public API of `oscal_bindings`: none. The traceability record, its badge and
   `docs/conformance.md` do not change.
4. Dependencies: none. The property tests use a seeded generator in the test code.
