# Tasks

Work on the branch `28-publish-only-crates-that-ci-built-tested-and-attested-srf-022`. The working
tree has changes to `.gitignore` and to the first two lines of `AGENTS.md` that are not part of
this change. Do not stage them.

## 1. The release checks of xtask

- [x] 1.1 In `Cargo.toml`, set `version = "0.1.0-rc.1"` in `[package]`, and run
  `cargo update -p oscal-bindings --offline`. Verify that `git diff Cargo.lock` shows only the
  version of `oscal-bindings`, and that `cargo build --workspace --locked` passes.
- [x] 1.2 Add `xtask/src/release.rs` with `check_tag` and `check_results`, as design decisions 3
  and 4 state, with the license header, and add `pub mod release;` to `xtask/src/lib.rs`. Verify
  with `cargo xtask headers` and `cargo build -p xtask --locked`.
- [x] 1.3 Add `xtask/src/release/tests.rs`. Cover the success and each error message of
  `check_tag` and `check_results`. The tests of a failed case and of a missing results file have
  the lines `/// spec: SRF-022.02` and `/// spec: SRF-022.05`, and the doc text cites REL-001.01,
  REL-001.02, REL-002.01, REL-002.02 and REL-002.03 in parentheses. No test name holds a `rel_`
  token with digits. Verify that `cargo test -p xtask --lib release` passes.
- [x] 1.4 Add the subcommands `release-tag <tag>` and `release-results` to `xtask/src/main.rs` and
  to `USAGE`, with the exit codes of design decisions 3 and 4. Verify that
  `cargo xtask release-tag v0.1.0-rc.1` exits 0, that `cargo xtask release-tag v0.1.0` exits 1
  and names both values, and that `cargo xtask release-tag` exits 2.
- [x] 1.5 Run `cargo xtask requirements`, then `mise run check-binding --write`. Verify that
  `openspec/traceability.json` gives SRF-022 the status `implemented`, that
  `docs/conformance.md` lists SRF-022 under `implemented (78)` and shows `not-implemented (79)`,
  and that `mise run check-binding` prints `binding check: ok`.
- [ ] 1.6 Verify that `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.

## 2. The release workflow

- [x] 2.1 Add `.github/workflows/release.yml` with the triggers, the jobs `gate`, `package` and
  `publish`, the permissions, the environment and the pinned actions of design decisions 1, 2 and
  5. Add a header comment that states the job order and the safety rule, as `ci.yml` does. Verify
  that `actionlint .github/workflows/release.yml` and `zizmor .github/workflows/release.yml`
  report no finding.

## 3. The documentation

- [x] 3.1 Add `docs/provenance.md` with items 1 to 6 of design decision 6. Verify that it holds
  the download command, the `gh attestation verify` command with `--repo`, `--signer-workflow`
  and `--source-ref`, the statement about a changed byte, and the statement that `0.0.0` is a
  placeholder with no provenance statement.
- [x] 3.2 Change `README.md` as design decision 6 states: the notice, "Installation" with
  `oscal-bindings = "0.1.0-rc.1"`, the line of the capabilities that the release does not offer,
  and the link to `docs/provenance.md`. Verify that `grep -n "not on crates.io\|not published"
  README.md` prints nothing.
- [x] 3.3 Change `DEVELOPING.md`, the binding notes of `AGENTS.md` outside the contract store
  block, and `.agents/summary/workflows.md` as design decision 7 states. The section "Releases"
  of `DEVELOPING.md` gives the recovery of risk 3 and the remedy of a digest mismatch after the
  upload: yank the version and release the next one. Verify that
  `grep -n "release.yml" DEVELOPING.md AGENTS.md .agents/summary/workflows.md` finds each file,
  and that `git diff AGENTS.md` changes no line between the two marker lines.

## 4. Pull request 1 and the dry run

- [x] 4.1 Commit the files of groups 1 to 3 and `openspec/changes/publish-attested-crates/`.
  Stage only the hunks of this change in `AGENTS.md`, and do not stage `.gitignore`. The
  pre-commit hook must pass. Push the branch and open a pull request with
  `gh pr create --base main`, with the body `Part of #28. Part of #1.` and a summary of the
  change. Verify that `gh pr view --json url` prints its URL.
- [x] 4.2 Wait with `gh pr checks --watch` until each check of `ci.yml` (the four `test` jobs,
  `lint` and `surface`) passes. Fix each failure on the branch and push again.
- [ ] 4.3 Merge with `gh pr merge --merge`. Verify that the run of `release.yml` for the merge
  commit on `main` passes (`gh run list --workflow release.yml --branch main --limit 1`), that the
  log of `publish` holds `aborting upload due to dry run`, and that `package` uploaded no artifact.

## 5. The negative run

- [ ] 5.1 Do the negative run of design decision 8, item 2: create the branch
  `release-negative-check` from `origin/main`, set the version `0.1.0-negative.1` in `Cargo.toml`
  and `Cargo.lock`, run `cargo update -p oscal-bindings --offline`, and make the adapter of
  `src/v1/corpus/round_trip.rs` return the forced error. Commit through the pre-commit hook. Push
  the branch and the tag `v0.1.0-negative.1` on its commit. Verify that the `gate` job of the
  tag run fails and its log names a `round-trip/` case, that `package` and `publish` did not run,
  and that `curl -s -o /dev/null -w '%{http_code}'
  https://crates.io/api/v1/crates/oscal-bindings/0.1.0-negative.1` with a `User-Agent` header
  prints `404`.
- [ ] 5.2 Delete the tag and the branch from the remote and from the local repository
  (`git push origin :refs/tags/v0.1.0-negative.1 :refs/heads/release-negative-check`). Verify that
  `git ls-remote origin release-negative-check v0.1.0-negative.1` prints nothing.
- [ ] 5.3 Do the run of REL-001.03: create the branch `release-offmain-check` from `origin/main`,
  set the version `0.1.0-offmain.1` in `Cargo.toml` and `Cargo.lock`, and run
  `cargo update -p oscal-bindings --offline`. Commit through the pre-commit hook, and push the
  branch and the tag `v0.1.0-offmain.1`. Verify that `gate` passes, that the `package` log holds
  `the tagged commit <sha> is not on main`, that `package` made no attestation and no artifact
  (`gh attestation verify` on a local `cargo package` file finds none for the run), that `publish`
  did not run, and that the crates.io API gives `404` for `0.1.0-offmain.1`. A broken check would
  publish this version, and the maintainer would then yank it. Then delete the tag and the branch
  from the remote as in task 5.2.

## 6. The test release 0.1.0-rc.1

- [ ] 6.1 Push the tag `v0.1.0-rc.1` on the merge commit of pull request 1. Verify that each job of
  its `release.yml` run passes, and that the crates.io API gives the version `0.1.0-rc.1` with
  the checksum that the `package` job printed. Verify that
  `gh secret list --repo cairn-proofs/oscal-bindings-rust` lists no crates.io token (REL-003.01).
- [ ] 6.2 In an empty temporary directory, run the commands of `docs/provenance.md` for
  `0.1.0-rc.1`. Verify that the check passes and that its output gives
  `cairn-proofs/oscal-bindings-rust` and the commit of `v0.1.0-rc.1`. Change one byte of the file
  and run the check again. Verify that it exits with a non-zero code. Keep the output of the
  passing check for task 7.1.

## 7. Pull request 2 and the release of 0.1.0

- [ ] 7.1 On a new branch `28-release-0-1-0` from `origin/main`, set `version = "0.1.0"` in
  `Cargo.toml`, run `cargo update -p oscal-bindings --offline`, set `oscal-bindings = "0.1"` in
  "Installation" of `README.md`, add the output of task 6.2 to `docs/provenance.md` as the
  example, and add that `0.0.0` is yanked. Verify that `cargo xtask release-tag v0.1.0` exits 0.
- [ ] 7.2 Commit through the pre-commit hook, push the branch, and open a pull request with the body
  `Closes #28. Part of #1.` Wait with `gh pr checks --watch` until each check of `ci.yml` passes.
- [ ] 7.3 Merge with `gh pr merge --merge`. Verify that the dry run of `release.yml` for the merge
  commit on `main` passes.
- [ ] 7.4 Push the tag `v0.1.0` on the merge commit of pull request 2. Verify that each job of its
  `release.yml` run passes, and that the crates.io API gives `0.1.0` with the checksum that the
  `package` job printed.
- [ ] 7.5 Run the commands of `docs/provenance.md` for `0.1.0` in an empty temporary directory.
  Verify that the check passes and gives the repository and the commit of `v0.1.0`.

## 8. The yank of 0.0.0

- [ ] 8.1 Run `cargo yank --version 0.0.0 oscal-bindings` on the maintainer machine. Verify that
  `https://crates.io/api/v1/crates/oscal-bindings/0.0.0` gives `"yanked": true`, and that
  `0.1.0-rc.1` and `0.1.0` give `"yanked": false`.
