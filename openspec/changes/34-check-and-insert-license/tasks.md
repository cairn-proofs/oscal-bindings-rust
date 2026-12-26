# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the shell
has `OSCAL_SPECS_ARCHIVE` and `node`. Decision numbers refer to `design.md` of this change. Each new
`.rs` file starts with the slash header of LHD-001, one empty line, and then its `//!` doc comment.

## 1. Setup

- [x] 1.1 Run `mise run archive`, because the pre-commit hook of task 5.2 needs the archive. Verify
  that `test -f "$OSCAL_SPECS_ARCHIVE"` exits 0.

## 2. The header module

- [x] 2.1 Write `xtask/src/headers.rs` with a module doc comment and the constants, types and pure
  functions of decision 1 (`render`, `split_shebang`, `has_marker`, `check`, `fix` and `classify`).
  Add `pub mod headers;` to `xtask/src/lib.rs`. Use no `let` chains, because the MSRV is 1.85.
  Verify that `cargo build -p xtask --locked` exits 0.
- [x] 2.2 Write `xtask/src/headers/tests.rs`, below `#[cfg(test)] mod tests;` in `headers.rs`, with
  the unit tests of decision 6 items 1 to 5 and the three property tests of decision 6 item 6 with
  the SplitMix64 generator, 200 cases each and the seed and case number in each assertion message.
  Each test cites its scenario in its doc comment. Verify that
  `cargo test -p xtask --lib --locked headers::tests` passes, and that its output lists the tests
  `fix_round_trip`, `fix_is_idempotent` and `altered_header_is_rejected`.
- [x] 2.3 Add `run` to `xtask/src/headers.rs` with the steps, failure lines and summaries of
  decision 2 and the error handling of decision 3. Write `xtask/tests/headers.rs` with the seven
  integration tests of decision 6. Verify that `cargo test -p xtask --test headers --locked`
  passes except for the repository test, which fails because the existing owned files have no
  header yet, and that its failure message names `src/v1.rs`.

## 3. The command line

- [x] 3.1 Add the subcommand `headers` and `headers --fix` to `xtask/src/main.rs`, with the usage
  line and the doc comment of decision 4. Add the two tests of decision 6 to `xtask/tests/cli.rs`.
  Verify that `cargo xtask headers --check` exits with code 2 and prints
  `usage: cargo xtask vendor`, and that `cargo test -p xtask --test cli --locked` passes except for
  the test that runs `cargo xtask headers` on the repository.

## 4. The headers in the repository and the wiring

- [x] 4.1 Stage the three new files with
  `git add xtask/src/headers.rs xtask/src/headers/tests.rs xtask/tests/headers.rs xtask/src/lib.rs xtask/src/main.rs xtask/tests/cli.rs`
  (the three existing files hold the edits of tasks 2.1, 3.1 and 2.3, so the staging keeps those
  edits out of the diff of the fix). Verify that
  `cargo xtask headers` exits with code 1 and names 39 files. Run `cargo xtask headers --fix`, and
  verify that it prints 39 `inserted` lines and `license headers: ok (43 owned files, 39 inserted)`.
  Verify that the unstaged `git diff --numstat` shows 15 added lines and 0 removed lines for each of the 39
  files, that `git diff --quiet .githooks/pre-commit data/` exits 0, and that
  `cargo xtask headers` prints `license headers: ok (43 owned files)`. Run
  `cargo xtask headers --fix` again, and verify that `git diff --stat` does not change.
- [x] 4.2 Verify that `cargo test -p xtask --test headers --test cli --locked` passes, and that
  `cargo test -p xtask --lib --locked headers::tests` passes.
- [x] 4.3 Add the task `headers` to `mise.toml` and the step `- run: mise run headers` to the job
  `lint` of `.github/workflows/ci.yml` (decision 7 items 1 and 2), and name the header check in the
  comment at the top of `ci.yml`. Do not edit `.githooks/pre-commit` (decision 7 item 4). Verify
  that `mise run headers` exits 0 and prints `license headers: ok (43 owned files)`, and that
  `grep -c 'mise run headers' .github/workflows/ci.yml` prints 1.
- [x] 4.4 Document the check (decision 9) in `DEVELOPING.md`, in the table "Where code lives" of
  `AGENTS.md` outside the markers, and in `components.md`, `interfaces.md` and `workflows.md` of
  `.agents/summary/`. Verify that `git diff AGENTS.md` changes no line between
  `<!-- BEGIN oscal-bindings-specs -->` and `<!-- END oscal-bindings-specs -->`, that
  `grep -l 'cargo xtask headers' DEVELOPING.md .agents/summary/interfaces.md` lists both files,
  that `grep -c 'mise run headers' DEVELOPING.md .agents/summary/workflows.md` prints a number above
  0 for each file, and that each path that the changed lines name exists in the working tree.

## 5. Integration checks

- [ ] 5.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo deny check` each exit
  0, and that `cargo +1.85 build --workspace --all-targets --locked` exits 0. Run
  `cargo xtask requirements`, and verify that `git diff --quiet openspec/traceability.json` exits 0
  (decision 10). Verify that `mise run check-binding` exits 0 and that
  `openspec validate 34-check-and-insert-license --strict` reports the change as valid.
- [x] 5.2 Commit the work of this change. Stage each changed and new file by path, and leave each
  path below `.kiro/` unstaged. Do not use `--no-verify`. Push the current branch to `origin`, and
  open a pull request against `main` with `gh pr create`, with the title of issue 34 and a body that
  starts with `Closes #34.` When the branch already has an open pull request, use it. Verify that
  `GH_PAGER=cat gh pr view --json number,state,headRefName < /dev/null` shows the state `OPEN` and
  the current branch.
- [x] 5.3 Wait for the CI run of the pull request with `gh pr checks --watch`. Verify that each
  check passes, and that the log of the job `lint` holds `license headers: ok (43 owned files)`
  (`gh run view <run id> --log` piped into `grep 'license headers: ok'`). When a check of this
  change fails, fix the cause, commit, push, and wait again.
