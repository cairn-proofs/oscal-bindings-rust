# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the shell
has `OSCAL_SPECS_ARCHIVE` and `node`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers refer to `design.md` of this change.

## 1. Setup

- [x] 1.1 In `xtask/Cargo.toml`, change the `serde_json` line to
  `serde_json = { version = "1.0.157", features = ["preserve_order"] }` (decision 7). Run
  `cargo build -p xtask`. Verify that `grep -c 'name = "indexmap"' Cargo.lock` prints 1, that
  `cargo deny check` exits 0, and that `cargo tree -p oscal-bindings -e normal` lists only
  `oscal-bindings` and `ryu-js`.
- [x] 1.2 Add `Archive::files` to `xtask/src/lib.rs`: an iterator over the path and the bytes of
  each regular file, in path order (decision 1 item 4). Add the unit test
  `files_lists_each_regular_file` to the tests of `xtask/src/lib.rs`. Verify that
  `cargo test -p xtask --lib --locked files_lists_each_regular_file` passes.

## 2. The derivation of the statuses

- [x] 2.1 Write `conformance/not-offered.txt` with the header comment and the 22 lines of decision 4
  item 3, in index order. Verify that `grep -vcE '^(#|$)' conformance/not-offered.txt` prints 22,
  that `grep -cE '^CLI-00[1-8] ' conformance/not-offered.txt` prints 8, that
  `grep -cE '^YML-0(0[2-9]|1[02]) ' conformance/not-offered.txt` prints 10, and that
  `grep -cE '^(REF-012|SRF-020|SRF-023|SRF-024) ' conformance/not-offered.txt` prints 4.
- [x] 2.2 Write `xtask/src/requirements.rs` with a module doc comment: the test scanner of decision
  2, the two citation forms of decision 3, the parser of the list file, the derivation of decision
  5, the failures of decision 6, and the record writer of decision 7 items 3 and 4. Add
  `pub mod requirements;` to `xtask/src/lib.rs`. Write `xtask/src/requirements/tests.rs` with the
  seven unit tests of decision 8. Verify that
  `cargo test -p xtask --lib --locked requirements::tests` passes with seven tests, and that
  `cargo clippy -p xtask --all-targets --locked -- -D warnings` exits 0.
- [x] 2.3 Add the subcommand `requirements` to `xtask/src/main.rs` (decision 7 items 1, 2, 5 and 6),
  the usage text of decision 15, and the test
  `requirements_with_an_argument_prints_usage_and_exits_2` to `xtask/tests/cli.rs`. Update the
  module doc comment of `xtask/src/main.rs`, which states that `vendor` is the only subcommand.
  Verify that `cargo test -p xtask --test cli --locked` passes, and that
  `cargo xtask requirements extra` exits with code 2 and prints `usage: cargo xtask vendor`. Do not
  run `cargo xtask requirements` without an argument in this task: task 4.4 runs it.
- [x] 2.4 Document the derivation (decision 16): in `DEVELOPING.md`, the layout block rows for
  `xtask/src/requirements.rs`, `xtask/src/requirements/tests.rs` and `conformance/not-offered.txt`,
  the command `cargo xtask requirements` in "Build and checks", and the new section "The requirement
  statuses". In `AGENTS.md`, outside the markers, the table rows for `xtask/src/requirements.rs` and
  `conformance/not-offered.txt`, and the new rule on citations and `cargo xtask requirements`. In
  `.agents/summary/`, the derivation in `components.md`, `interfaces.md`, `data_models.md` and
  `codebase_info.md`, and `serde_json` with `preserve_order` in `dependencies.md`. Verify that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`, that
  `grep -l 'cargo xtask requirements' DEVELOPING.md AGENTS.md .agents/summary/interfaces.md` lists
  the three files, and that each path that the changed lines name exists in the working tree.

## 3. The surface check

- [x] 3.1 Write `xtask/src/surface.rs` with a module doc comment: the reader of `operations` and the
  line rules of decision 12. Add `pub mod surface;` to `xtask/src/lib.rs`. Write
  `xtask/src/surface/tests.rs` with the eleven unit tests of decision 13 items 1 to 8. Verify that
  `cargo test -p xtask --lib --locked surface::tests` passes with eleven tests, that
  `srf_003_04_new_function_without_an_entry_fails` is one of them, and that
  `cargo clippy -p xtask --all-targets --locked -- -D warnings` exits 0.
- [x] 3.2 Add the subcommand `surface <listing>` to `xtask/src/main.rs` (decision 11 item 2), and
  the tests `surface_without_a_listing_prints_usage_and_exits_2` and
  `surface_with_a_missing_listing_exits_1_and_names_the_path` to `xtask/tests/cli.rs` (decision 15).
  Verify that `cargo test -p xtask --test cli --locked` passes.
- [x] 3.3 Add the task `surface` to `mise.toml` (decision 11 item 1). Install the tools with
  `rustup toolchain install nightly-2025-11-22 --profile minimal` and
  `cargo +stable install cargo-public-api --locked --version 0.53.0`. Verify that
  `cargo public-api --version` prints `0.53.0`, and that `mise run surface` exits 0 and prints a
  line that starts with `surface check: ok (`. Fix the reader of task 3.1 when the real listing has
  a line form that it does not read, and add a unit test for that form.
- [x] 3.4 Show that the real check fails for a new public function: add `pub fn probe() {}` at the
  end of `src/v1.rs`, and verify that `mise run surface` exits with a code other than 0 and that its
  standard error names `oscal_bindings::v1::probe`. Remove the function again, and verify that
  `git diff --quiet src/v1.rs` exits 0 and that `mise run surface` exits 0.
- [x] 3.5 Add the job `surface` to `.github/workflows/ci.yml` (decision 14), and name it in the
  comment at the top of the file. Verify that
  `grep -c 'actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1' .github/workflows/ci.yml`
  prints 3, that
  `grep -c 'jdx/mise-action@c722c743dbd892aaee8cd40b27c07c71f159aa28' .github/workflows/ci.yml`
  prints 3, and that
  `node -e 'require("fs").readFileSync(".github/workflows/ci.yml","utf8").includes("mise run surface")||process.exit(1)'`
  exits 0. Task 5.3 proves the job in CI.
- [x] 3.6 Document the surface check (decision 16): in `DEVELOPING.md`, the layout block rows for
  `xtask/src/surface.rs` and `xtask/src/surface/tests.rs`, the command `mise run surface` in "Build
  and checks", and the new section "The public surface" with the two install commands of task 3.3.
  In `AGENTS.md`, outside the markers, the table row for `xtask/src/surface.rs` and the new text of
  rule 4. In `.agents/summary/`, the surface check in `components.md`, `interfaces.md`,
  `workflows.md` ("Adding a public operation"), `architecture.md` (the verification layers) and
  `dependencies.md` (the toolchain and `cargo-public-api`). Verify that the install commands in
  `DEVELOPING.md` are the commands of task 3.3, that `git diff AGENTS.md` changes no line between
  the markers, and that
  `grep -l 'mise run surface' DEVELOPING.md AGENTS.md .agents/summary/interfaces.md .agents/summary/workflows.md`
  lists the four files.

## 4. The citations, the record and the badge

- [x] 4.1 Rename the seven tests of decision 9 item 3. Add the `spec:` lines of decision 9 item 1.
  Verify that `grep -rnE 'fn (prs_0|bmb_0)' src tests xtask` prints nothing, that
  `grep -rn '/// spec:' src tests` prints six lines, and that
  `cargo test -p oscal-bindings --lib --locked -- v1::json::read v1::uuid v1::error` passes.
- [x] 4.2 Write `xtask/tests/record.rs` with the test `binding_checker_passes` of decision 10.
  Verify that `cargo test -p xtask --test record --locked` passes, and that
  `git status --short --ignored target/check-binding` shows the directory as ignored.
- [x] 4.3 Add the four archive-backed tests of decision 8 to `xtask/src/requirements/tests.rs`.
  Verify that `cargo test -p xtask --lib --locked requirements::tests` runs eleven tests, that the
  only failure is `requirements_match_the_record`, and that its message names exactly SRF-001,
  SRF-002, SRF-003, SRF-010, SRF-015, SRF-016, SRF-017 and YML-001, each with the record status
  `not-implemented` and the derived status `implemented`.
- [x] 4.4 Run `cargo xtask requirements`, and verify that it prints
  `wrote openspec/traceability.json: 19 implemented, 138 not-implemented, 22 not-offered` and that
  `git diff --numstat openspec/traceability.json` shows 8 lines added and 8 removed. Run
  `mise run check-binding --write`. Verify that `badge` is
  `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`, that
  `grep -n '^### ' docs/conformance.md` shows `### implemented (19)`, `### not-implemented (138)`
  and `### not-offered (22)`, and that
  `node -e 'const r=require("./openspec/traceability.json").requirements; console.log(Object.keys(r).filter(k=>r[k]==="implemented").join(" "))'`
  prints
  `ERR-001 ERR-009 ERR-010 ERR-017 SRF-001 SRF-002 SRF-003 SRF-010 SRF-015 SRF-016 SRF-017 SRF-018 SRF-019 VER-001 VER-002 VER-005 VER-007 VER-009 YML-001`.
  Run `cargo xtask requirements` again, and verify that `shasum openspec/traceability.json` prints
  the same hash before and after the second run. Verify that `cargo test -p xtask --locked` passes
  and that `mise run check-binding` exits 0.
- [x] 4.5 Document the pin move and binding-local operations (decision 16 item 1, sub-items 5 and
  6): in `DEVELOPING.md`, the section "Binding-local operations" and the SRF-005 step and the list
  file step in "The spec pin". In `.agents/summary/workflows.md`, steps 5 and 6 of "Moving the spec
  pin" name `conformance/not-offered.txt`, `cargo xtask requirements` and the SRF-005 step. Verify
  that `grep -c 'SRF-005' DEVELOPING.md` prints a number above 0. Run the steps of the section "The
  requirement statuses" of `DEVELOPING.md` as written, and verify that
  `shasum openspec/traceability.json docs/conformance.md` prints the same hashes before and after
  the steps.

## 5. Integration checks

- [ ] 5.1 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo deny check` each exit
  with code 0. Verify that `cargo +1.85 build --workspace --all-targets --locked` exits 0, which
  shows that the new code builds on the minimum supported Rust version. Verify that
  `openspec validate 7-derive-req-status --strict` reports the change as valid.
- [ ] 5.2 Commit the work of this change. Stage each changed and new file by path, and leave each
  path below `.kiro/` unstaged. Do not use `--no-verify`. Push the current branch to `origin`, and
  open a pull request against `main` with `gh pr create`, with the title of issue 7 and a body that
  starts with `Closes #7. Part of #1.` When the branch already has an open pull request, use it.
  Verify that `GH_PAGER=cat gh pr view --json number,state,headRefName < /dev/null` shows the state
  `OPEN` and the current branch.
- [ ] 5.3 Wait for the CI run of the pull request with `gh pr checks --watch`. Verify that the check
  `surface` passes. When a check of this change fails, fix the cause, commit, push, and wait again.
