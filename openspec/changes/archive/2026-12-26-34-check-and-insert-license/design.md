# Design

## Context

See [the proposal](proposal.md#why) for the motivation. The requirements are in
[the spec of `license-headers`](specs/license-headers/spec.md).

1. `xtask` holds the repository tooling. `xtask/src/main.rs` parses the subcommands `vendor`,
   `requirements` and `surface`. Each subcommand returns `Result<String, String>`: `main` prints the
   summary and exits 0, or prints the message and exits 1. A wrong argument list prints `USAGE` and
   exits 2. The library `xtask/src/lib.rs` holds the logic, and `xtask/src/surface.rs` with
   `xtask/src/surface/tests.rs` is the module layout of the newest subcommand.
2. `git ls-files` lists 40 owned files today: 33 `.rs` files, 6 `.toml` files and
   `.githooks/pre-commit`. Only `.githooks/pre-commit` holds the header. The install script of the
   pinned spec artifact writes that hook from `templates/binding/hooks/pre-commit`, and the
   template holds the header. The 33 `.rs` files all start with `//!`.
3. The third-party files are the three JSON files below `data/schemas/` and `data/manifest/`. None
   of them holds the copyright line.
4. The 26 symbolic links that `git ls-files` lists are below `.claude/skills/` and `.kiro/skills/`.
5. The workspace has `rust-version = "1.85"`, and CI builds and tests on that version. `let` chains
   need Rust 1.88, so the new code does not use them.
6. The other ports are `oscal-bindings-go` (`internal/headers`) and `oscal-bindings-typescript`
   (`scripts/headers.ts`). The license-headers spec of `cairn-commons`
   (`.kiro/specs/license-headers/`) defines the header text, the marker rule, the fix rule and the
   three properties. This design ports the Go package, because its structure is closest to a Rust
   module.

## Goals / Non-Goals

**Goals:**

1. One Rust module that renders, checks and inserts the header, with the behavior of the spec.
2. The header in each owned file of the repository, in the same change.
3. A check that CI runs, and that `cargo test --workspace` runs through the repository test.

**Non-Goals:**

1. A `.git-blame-ignore-revs` file, its line check (requirement 8 of the license-headers spec of
   `cairn-commons`) and its `DEVELOPING.md` command, and a separate pull request for the insertion.
   Issue #34 lists none of them, and its done-when list names one pull request. Requirement 8 asks
   for an ignore-revs file that holds the SHA of the insertion commit, which exists only after the
   merge. A follow-up change adds the file and the check, and this change adds neither.
2. Headers in Markdown, JSON or YAML files. Issue #34 names `.rs`, `.toml` and shell files, and
   the other repositories put no header in Markdown or JSON.
3. A change to `NOTICE` or `LICENSE`. Issue #34 does not ask for one.

## Decisions

### 1. The module and its API

`xtask/src/headers.rs` holds the logic, and `xtask/src/lib.rs` gets `pub mod headers;`. The items
are public, so that the unit tests, the integration tests and `main.rs` call them, and no
`dead_code` attribute is necessary.

```rust
pub const COPYRIGHT_LINE: &str = "Copyright 2026 Always August, LLC";
const HEADER_TEXT: [&str; 14] = [/* the 14 lines of LHD-001.01, "" for an empty line */];
const MARKER_WINDOW: usize = 1000;
pub const THIRD_PARTY: [&str; 2] = ["data/schemas/", "data/manifest/"];
pub const EXCLUDED_PREFIXES: [&str; 5] = [".claude/", ".kiro/", ".agents/", ".mise/", ".cache/"];
pub const EXCLUDED_FILES: [&str; 2] = ["Cargo.lock", "fuzz/Cargo.lock"];

pub enum Style { Slash, Hash }                  // derive Debug, Clone, Copy, PartialEq, Eq
pub enum Class { ThirdParty, Excluded, Owned(Style), OutOfScope }
pub enum Status { Unchanged, Inserted, Altered }

pub fn render(style: Style) -> String;
pub fn split_shebang(content: &[u8]) -> (&[u8], &[u8]);
pub fn has_marker(content: &[u8]) -> bool;
pub fn check(content: &[u8], style: Style) -> bool;
pub fn fix(content: &[u8], style: Style) -> (Vec<u8>, Status);
pub fn classify(path: &str, content: &[u8]) -> Class;
pub fn run(root: &Path, fix: bool) -> Result<String, String>;
```

1. `render` writes each line of `HEADER_TEXT` as the marker (`//` or `#`), then one space and the
   line when the line is not empty, then `\n`.
2. `split_shebang` returns the first line with its `\n`, and the rest, when the content starts with
   `#!` and its third byte is not `[`. A first line with no `\n` is the whole content. Otherwise the
   first part is empty. The `[` rule keeps a Rust inner attribute such as `#![forbid(unsafe_code)]`
   in the rest, because rustc reads `#![` as an attribute and not as an interpreter line.
3. `has_marker` lowercases the ASCII letters of the first 1000 bytes and looks for `copyright` or
   `spdx-license-identifier`. It works on bytes, so a cut inside a multi-byte character changes
   nothing.
4. `check` takes the rest after `split_shebang`. It passes when the rest starts with `render(style)`
   and the bytes after the header are empty or start with `\n`.
5. `fix` returns the content and `Unchanged` when `check` passes, and the content and `Altered`
   when `has_marker` is true. Otherwise it returns the interpreter line (with a `\n` added when it
   has none), the header, and then `\n` and the rest when the rest is not empty, with `Inserted`.
6. `classify` applies the five classes of LHD-003 in order. It reads `content` only for a file name
   with no extension. `Path::extension` gives the extension, so `.gitignore` has no extension and is
   out of scope because it does not start with `#!`.

The functions work on `&[u8]` and not on `&str`, because the check must not fail on a file that is
not UTF-8. The header is ASCII, so a byte comparison is exact.

### 2. The run over the repository

`run(root, fix)` lists the paths with `git -C <root> ls-files -z` through `std::process::Command`,
in the order that git prints them. For each path it does these steps:

1. It reads the metadata with `fs::symlink_metadata`. It skips a path that is not a regular file
   (LHD-002).
2. It calls `classify(path, &[])`. The class `ThirdParty`, `Excluded` or `Owned(_)` is final. For
   `OutOfScope`, the class depends on the content only when the file name has no extension
   (`Path::extension` is `None`). `run` skips each other `OutOfScope` path without a read. For an
   `OutOfScope` path with no extension, and for each `ThirdParty` and `Owned(_)` path, `run` reads
   the content with `fs::read`. It then calls `classify(path, &content)` again for the path with no
   extension. `run` never reads an `Excluded` path, so an unreadable excluded file gives no failure.
3. For a third-party path, it records a failure when the content holds `COPYRIGHT_LINE`.
4. For an owned path in check mode, it records a failure when `check` fails.
5. For an owned path in fix mode, it calls `fix`. On `Inserted` it writes the new content with
   `fs::write`, which keeps the mode of the existing file, and it adds the line `inserted <path>`
   to the summary. On `Altered` it records a failure.

A failure line is `<path>: <reason>`. The reasons are the reasons of the Go port:

1. `missing license header`: the file has no header marker.
2. `the line after the license header must be empty`: the file starts with the header, and a line
   that is not empty follows it.
3. `license header differs from the expected header, or is not at the top of the file`: the file
   has a header marker and fails `check`.
4. `third-party file contains "Copyright 2026 Always August, LLC"`.
5. `cannot read: <error>` and, in fix mode, `cannot write: <error>`.

With no failure, `run` returns the summary. In check mode the summary is
`license headers: ok (<n> owned files)`. In fix mode it is the `inserted <path>` lines and then
`license headers: ok (<n> owned files, <k> inserted)`. With failures, `run` returns the failure lines
and then, for each style that a failing owned file uses, in the order slash and then hash, an empty
line, the line `Expected header for <marker> comments, followed by an empty line:`, an empty line
and `render(style)`. A fix run with failures still writes the files that it can fix.

### 3. Error handling

| Operation | Failure | Recoverable | Result | Output |
| --- | --- | --- | --- | --- |
| `git ls-files` | git is not on the PATH, the directory is not a git checkout, or git exits with a code other than 0 | No, the run stops | `Err("git ls-files failed in <root>: <io error or the standard error of git>")`, exit 1 | standard error |
| `git ls-files` output | a path is not UTF-8 | Yes, the run goes on | failure line `<lossy path>: the path is not UTF-8`, exit 1 | standard error |
| `fs::symlink_metadata`, `fs::read` | the file is missing or cannot be read | Yes, the run goes on | failure line `cannot read`, exit 1 | standard error |
| `fs::write` in fix mode | the file cannot be written | Yes, the run goes on | failure line `cannot write`, exit 1 | standard error |
| argument list | an argument list other than none or `--fix` | No | usage lines, exit 2 | standard error |

A check that cannot run never passes: each failure gives exit code 1. The command has no log other
than its standard output and standard error. The only external input is the argument list, and
`main.rs` accepts exactly `headers` or `headers --fix`.

### 4. The command line

`xtask/src/main.rs` gets the arms `(Some("headers"), [])` and `(Some("headers"), [flag])` for a
`flag` equal to `--fix`. Both call `xtask::headers::run` with the repository root, which is the
parent directory of `CARGO_MANIFEST_DIR`, as in the other subcommands. `USAGE` gets the line
`       cargo xtask headers [--fix]`, and the module doc comment names the subcommand. The first usage
line stays `usage: cargo xtask vendor`, so the existing tests in `xtask/tests/cli.rs` keep passing.

### 5. The classes

1. Third-party: `data/schemas/` and `data/manifest/`, from issue #34.
2. Excluded: the five directory prefixes and the two lock files, from issue #34. The lock files
   would be out of scope by their extension, but issue #34 names `Cargo.lock` as excluded, so the
   class says so.
3. `openspec/` and `docs/` are not excluded. Their tracked files today are Markdown, JSON, YAML and
   `.gitkeep` files, which are out of scope by their extension. A future `.rs`, `.toml` or shell
   file there is code that Always August owns, so it carries the header. Reason: issue #34 states
   that Markdown and JSON carry no header in the other repositories, and none of the other
   repositories excludes its `openspec/` or `docs/` directory.
4. `.toml` files use the hash style, and `.sh` files and extension-less files that start with `#!`
   use the hash style. Reason: issue #34 names these comment styles.

### 6. The tests

The unit tests are in `xtask/src/headers/tests.rs`, below `#[cfg(test)] mod tests;` in
`headers.rs`, as in `surface.rs`. They need no git and no file system:

1. The rendering of each style (LHD-001.01, LHD-001.02).
2. The classes of the paths of LHD-003.01, LHD-003.02 and LHD-003.03.
3. `check` for LHD-004.01 to LHD-004.06.
4. `fix` for LHD-007.01, LHD-007.02, LHD-007.03 and LHD-008.01, and for a file that holds only an
   interpreter line with no `\n`.
5. `has_marker` for a marker in upper case, a marker that ends at byte 1000, and a marker that
   starts at byte 1000.
6. The three properties, with 200 cases each:
   1. Round trip: for each style, interpreter line (none or `#!/bin/sh\n`) and body, with
      `x = shebang + body` and `y = fix(x)`, `check(y)` passes. When `body` is empty, `y` is
      `shebang + render(style)`. Otherwise `y` is `shebang + render(style) + "\n" + body`.
   2. Idempotence: `fix(fix(x))` is `fix(x)`.
   3. Altered header: for each style, body and mutation `m` of `render(style)`, with
      `z = m + "\n" + body`, `check(z)` fails and `fix(z)` returns `z` with `Altered`.

The bodies use the alphabet of letters, space, `#`, `/`, `*` and `\n`. A body is empty or ends in
`\n`, and a body that has a header marker is drawn again. The alphabet has no `!`, so a body never
starts with an interpreter line. A mutation replaces one line with generated text, deletes one line,
inserts one generated line of 1 to 80 characters at any position, or changes, inserts or deletes one
character in a line. A mutation that starts with `render(style)` or that has no header marker is
drawn again. A unit test covers a header with a line that is not empty after it, so the first
discard rule loses no case.

The generator is a SplitMix64 generator in the test module, with a fixed seed. Each assertion
message holds the seed and the case number. Reason: the workspace has no random number crate and no
property test crate, the Go port uses its standard library for the same reason, and a fixed seed
gives the same cases in each CI run.

The integration tests are in `xtask/tests/headers.rs`. They make temporary git repositories with
`git init -q` and `git add -A` below `env::temp_dir()`, with names that hold the process id and the
test name, as in `xtask/tests/cli.rs`:

1. The repository test copies each tracked regular file of the repository into a temporary
   repository. `run` passes on the copy. Then the test removes the header and the empty line after
   it from `src/v1.rs` in the copy. `run` then fails, the message names `src/v1.rs`, holds the slash
   header and does not hold the hash header (LHD-006.01). This test is the proof that the check
   passes on this repository and fails on a copy with one header removed.
2. An untracked file with no header does not change the result (LHD-002.01).
3. A tracked symbolic link named `link.rs` gives no failure (LHD-002.02). The test is
   `#[cfg(unix)]`, and CI runs on Linux and macOS.
4. A third-party file that holds the copyright line fails (LHD-005.01).
5. `run` on a temporary directory that is not in a git checkout fails, and the message holds
   `git ls-files failed` (LHD-006.02).
6. A fix run on a fixture repository inserts the headers. A check run then passes, and a second fix
   run changes no file and inserts nothing. The excluded, third-party and out-of-scope files keep
   their bytes (LHD-008.02, LHD-008.03).
7. A fix run on a file with a changed year fails, names the file, and leaves the file unchanged
   (LHD-008.01).

`xtask/tests/cli.rs` gets two tests of the binary:

1. `cargo xtask headers --check` prints the usage lines and exits 2 (LHD-009.01).
2. `cargo xtask headers` on the repository exits 0 and prints `license headers: ok (`.

Each test cites its scenario in its doc comment, as the tests of `crate-layout` do, for example
`/// A missing header fails the check (LHD-004.05).` The requirement scanner of
`cargo xtask requirements` counts only prefixes of the pinned index, so the `LHD` citations do not
change `openspec/traceability.json`. No test uses a `/// spec:` line, because each identifier on
such a line must resolve in the pinned archive.

### 7. Where the check runs

1. `mise.toml` gets the task `headers`, with the description
   `Check that each owned source file starts with the license header` and the command
   `cargo xtask headers`.
2. The CI job `lint` gets the step `- run: mise run headers`, after `cargo deny check`. The job
   needs no archive, because the check reads no archive. The comment at the top of `ci.yml` names
   the header check.
3. The CI job `test` runs the repository test of decision 6 through `cargo test --workspace`.
4. `.githooks/pre-commit` does not run the check, and this change does not edit the hook. Reason:
   requirement 7.3 of the license-headers spec of `cairn-commons` states that the check runs
   outside git hooks, and the install script writes the hook again from the template of the spec
   artifact at each pin move. A local commit without a header is therefore not blocked. CI and
   `cargo test` catch it.

### 8. The insertion into the existing files

The three new `.rs` files start with the slash header when they are written. After they are staged
with `git add`, `cargo xtask headers --fix` inserts the header into the 39 owned files that have
none, and prints 39 `inserted` lines. The check then counts 43 owned files: 36 `.rs` files, 6
`.toml` files and `.githooks/pre-commit`. The fix adds 15 lines to the top of each of the 39 files
and changes no other line.

### 9. Documentation

1. `DEVELOPING.md`: the layout rows for `xtask/src/headers.rs`, `xtask/src/headers/tests.rs` and
   `xtask/tests/headers.rs`, the subcommand in the row of `xtask/src/main.rs`, the commands
   `mise run headers` and `cargo xtask headers --fix` in "Build and checks", and a new section
   "License headers" with the classes of decision 5 and the two commands.
2. `AGENTS.md`, outside the markers of the contract store block: a row for `xtask/src/headers.rs`
   in "Where code lives".
3. `.agents/summary/`: the module in `components.md`, the command in `interfaces.md`, and the check
   in "Local checks before a commit" and in the CI diagram of `workflows.md`.

### 10. No change to the record

The change adds no public item of `oscal_bindings`, so `operations`, `mise run surface` and
`docs/limits.md` do not change. The tests cite no requirement of the pinned index, so
`cargo xtask requirements` writes the same `requirements`, and the badge stays
`0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`.

## Risks / Trade-offs

1. [Risk] The install script writes `.githooks/pre-commit` again at each pin move. → The template
   holds the header, and the check fails in CI if a future template has none.
2. [Risk] A tool such as `mise use` writes `mise.toml` again and drops the header. → The check fails
   in CI and in `cargo test`, and `cargo xtask headers --fix` inserts the header again.
3. [Trade-off] The repository test copies the tracked files into a temporary directory. The copy
   holds 880 KiB of JSON in `data/`. → The copy takes well below one second, and it proves the check on
   the real file set.
4. [Trade-off] A hand-written generator has no shrinking. → The inputs are short, and the message
   holds the seed and the case number, so a failing case can be printed again.

## Migration Plan

The change lands in one pull request. A contributor with a branch that adds an owned file runs
`cargo xtask headers --fix` after a rebase. To roll back, revert the pull request.
