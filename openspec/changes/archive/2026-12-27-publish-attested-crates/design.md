# Design

## Context

See [proposal.md, Why](proposal.md#why) for the motivation and issue [#28] for the decisions.

1. `.github/workflows/ci.yml` builds and tests the workspace on pull requests and on `main`. The
   repository has no tag and no release workflow (`git tag` prints nothing).
2. crates.io has one version of `oscal-bindings`, `0.0.0`, with the checksum
   `e06a9c63c11b1b29a4f7f32a4072e00da2a19383b101bc71080787ec9d2d597a` and no trusted-publishing
   data. The user `dfkunstler` published it.
3. `Cargo.toml` gives the version `0.1.0`. No version `0.1.0` is on crates.io.
4. The repository has one GitHub environment, `release`, with no protection rule and no branch
   policy.
5. The test `v1::corpus::tests::corpus_matches_the_record` runs each case of the pinned corpus. It
   panics for a case that fails with no line in `conformance/expected-failures.txt`, for a case
   that is not run with no line, and for a `corpus` member of the record that differs from the run.
   Only a run with no `OSCAL_CORPUS_CASES` filter and no problem writes
   `target/corpus-results.json`, as `{"expected":[...],"failed":[...]}`. All 271 lines of
   `conformance/expected-failures.txt` are `not run:` lines.
6. `cargo xtask` has the subcommands `vendor`, `requirements`, `surface`, `gen` and `headers`. Each
   has its logic in a module of `xtask/src/lib.rs` and a thin entry in `xtask/src/main.rs`.
7. `cargo xtask requirements` scans `src/`, `tests/`, `xtask/src/` and `xtask/tests/`. A test cites
   a contract identifier by its name or by a `/// spec:` line. A binding-local identifier such as
   `CRL-001.03` goes in the doc text of the test, in parentheses, as in
   `xtask/src/surface/tests.rs`.
8. The TypeScript and Go bindings of the same contract start a release only for a commit on `main`,
   and check that the tag is `v` and the package version.

## Goals / Non-Goals

**Goals:**

1. Meet the six requirements of the `release-pipeline` spec delta.
2. Give SRF-022 the status `implemented` through tests that cite it.
3. Run the test release `0.1.0-rc.1` and the negative run of issue [#28], "Done when".
4. Release `0.1.0` from CI, then yank `0.0.0` (decision 8).

**Non-Goals:**

1. A strict gate that also requires each mandatory case to run against an implementation.
   cairn-proofs/oscal-bindings-specs#342 asks for that clarification.
2. A GitHub release page or release notes. The issue does not ask for them.
3. A test of `release.yml` itself. The tests cover the logic of the xtask subcommands. The runs of
   the workflow prove the workflow. The comparison of decision 5 is shell, so REL-004.02 is covered
   by reading the step, not by a run, and REL-003.01 by the secret list of task 6.1.

## Decisions

### 1. Technology

The workflow uses GitHub Actions, with the actions that `ci.yml` already pins
(`actions/checkout` v7.0.1, `jdx/mise-action` v5.7.0) and four new actions, each pinned by the full
commit SHA of its latest release tag, with the tag in a comment, as `ci.yml` does:

| Action | Tag | Commit |
|---|---|---|
| `rust-lang/crates-io-auth-action` | v1.0.6 | `3268eb413133e2960fa4ae0e963ca76380c54cd9` |
| `actions/attest-build-provenance` | v4.2.2 | `4d101475d8b20a2381f78447822ac1eab6504dd8` |
| `actions/upload-artifact` | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `actions/download-artifact` | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |

The checks of the tag and of the results file are Rust code in `xtask`, with `serde_json`, which
`xtask` already depends on. The workflow adds no Rust dependency, so `cargo deny check` does not
change. Shell steps use `curl`, `jq`, `sha256sum` and `gh`, which the `ubuntu-latest` runner has.
Reason: the xtask code can have unit tests that cite SRF-022, and shell steps cannot.

### 2. Triggers and jobs of release.yml

`release.yml` runs on `push` with `tags: ['v*']` and `branches: [main]`. The top-level
`permissions` is `contents: read`, and the top-level `env` copies `MISE_TRUSTED_CONFIG_PATHS` and
`OSCAL_SPECS_ARCHIVE` from `ci.yml`. A `concurrency` group `release-${{ github.ref }}` with
`cancel-in-progress: false` keeps two runs of one ref in order. No job uses `actions/cache`,
because a cache that another workflow wrote can change what a release builds. Each checkout sets
`persist-credentials: false`. No step puts an expression in its script text: each value goes
through `env`, so a tag name cannot inject shell code. Each job runs on `ubuntu-latest` with the
stable toolchain, installed as in `ci.yml`.

The jobs run in this order. Each job `needs` the job before it, so a failure stops every later job:

1. `gate` (all runs):
   1. For a tag run, `cargo xtask release-tag "$GITHUB_REF_NAME"` (decision 3). It fails before the
      first test for a tag that does not match the version.
   2. `mise run archive`, then `cargo +stable test --workspace --locked`, with
      `OSCAL_CORPUS_CASES` set to the empty string in the step `env`. The runner treats an empty
      value as no filter, so a variable of the runner or of the repository cannot select a subset.
   3. `cargo xtask release-results` (decision 4).
   4. `mise run check-binding`.
2. `package` (all runs, `permissions: contents: read, id-token: write, attestations: write`):
   1. For a tag run, check out with `fetch-depth: 0` and run
      `git merge-base --is-ancestor "$GITHUB_SHA" origin/main`. On failure, print
      `the tagged commit $GITHUB_SHA is not on main` and exit 1. This runs before any attestation.
   2. `cargo +stable package --locked -p oscal-bindings` writes
      `target/package/oscal-bindings-<version>.crate`. The step prints its `sha256sum`.
   3. For a tag run, `actions/attest-build-provenance` with `subject-path` set to that file. Then
      `actions/upload-artifact` uploads the file under the name `crate`. A dry run does neither.
3. `publish` (all runs, `environment: release` on tag runs only,
   `permissions: contents: read, id-token: write`):
   1. For a tag run, `actions/download-artifact` gets `crate`. `cargo +stable package --locked
      -p oscal-bindings` runs again, and the step fails before any upload when the new file has
      another sha256 than the attested file. The message gives both values.
   2. For a tag run, the step asks the crates.io API for the version (decision 5). When crates.io
      has it, the step prints `crates.io has oscal-bindings <version>; nothing to upload` and
      skips the upload, so a re-run of the job does not fail. Otherwise
      `rust-lang/crates-io-auth-action` gives the token, and `cargo +stable publish --locked
      -p oscal-bindings` reads it from `CARGO_REGISTRY_TOKEN` in the step `env`.
   3. For a tag run, the comparison of decision 5, then the consumer check of decision 6 on the
      file that the step downloads from crates.io, with `GH_TOKEN` set to `github.token`.
   4. For a push to `main`, the only step after the checkout and the toolchain is
      `cargo +stable publish --locked -p oscal-bindings --dry-run`, with no token step.

Reason for the check of `main` at the start of `package` and not in `gate`: a tag on a commit
outside `main` then still runs the corpus gate, so the negative run of task 5.1 fails in `gate` on
the forced case failure. The check precedes the attestation, so a commit outside `main` gets no
attestation and no artifact, and `publish` does not run. Task 5.3 verifies this path with a tag on
a commit outside `main` that passes the gate. If the check were broken, that run would publish its
version, and the maintainer would yank it. That is the cost of testing REL-001.03.

Reason for `environment: release`: the issue says to use the environment that the trusted
publisher states. `release` is the only environment of the repository, so it is the only name that
the publisher can state. crates.io also accepts a run with an environment when the publisher
states none.

Reason for the attestation before the upload: `cargo package` writes the same bytes for the same
commit. Cargo gives each file of the archive one fixed modification time, so the checkout time of
a runner does not change the file. A check of a scratch crate with cargo 1.100.1 gave the same
sha256 for two `cargo package` runs, for a `cargo publish --dry-run`, and after `touch` of each
source file. Step 3.1 checks this again before each upload, so a difference stops the run before
crates.io has the version. An attestation after the upload leaves a window in which a published
version has no provenance statement.

### 3. The tag check: `cargo xtask release-tag <tag>`

`xtask::release::check_tag(tag, manifest)` takes the tag and the text of the root `Cargo.toml`. It
reads the `version` key of the `[package]` table: the first line that starts with `version = "`
after the line `[package]` and before the next line that starts with `[`. It returns
`Ok(version)` when the tag is `v` followed by that version. Errors, each fatal, with exit code 1
and the message on stderr:

1. The tag does not start with `v`: `the tag <tag> does not start with v`.
2. The `[package]` table has no `version = "<text>"` line: `Cargo.toml has no package version`.
3. The tag is not `v<version>`: `the tag <tag> is not v<version>, the version of Cargo.toml`.

`main.rs` reads `Cargo.toml` from the repository root. A read error is fatal and names the path.
The subcommand takes exactly one argument. Any other count prints the usage and exits with code 2.
The check does not parse SemVer, because cargo rejects an invalid version before the tag check
matters, and equality with the manifest is the rule.

Reason for text parsing over a TOML crate or `cargo metadata`: the root manifest has one
`[package]` table with a literal `version`. A new dependency costs a `cargo deny` review, and
`cargo metadata` needs a subprocess that a unit test cannot feed.

### 4. The results check: `cargo xtask release-results`

`xtask::release::check_results(text: Option<&str>)` takes the text of `target/corpus-results.json`,
or `None` when the file does not exist. Errors, each fatal, with exit code 1:

1. `None`: `target/corpus-results.json is missing; the corpus run did not cover the corpus`.
2. The text is not a JSON object with the array members `expected` and `failed` of strings:
   `target/corpus-results.json is not a corpus result: <detail>`.
3. `failed` is not empty: `the corpus run failed <n> cases: <ids>`.

On success it returns `corpus: <n> expected failures, no failed case`. `main.rs` maps
`io::ErrorKind::NotFound` to `None`, and any other read error is fatal and names the path. The
subcommand takes no argument.

The `gate` job runs on a fresh runner with no cache, so `target/` has no file of an earlier run.
Error 3 cannot occur after a passing test suite, because the corpus test panics before it writes
a file with a failed case. The check stays as a second guard, because it costs one comparison.

The tests in `xtask/src/release/tests.rs` cite SRF-022.02 and SRF-022.05 in `/// spec:` lines, and
REL-001.01, REL-001.02, REL-002.01, REL-002.02 and REL-002.03 in the doc text. Then
`cargo xtask requirements` gives SRF-022 the status `implemented`.

### 5. The registry comparison

The `publish` job reads `https://crates.io/api/v1/crates/oscal-bindings/<version>`, member
`.version.checksum`, with the header
`User-Agent: oscal-bindings-rust release workflow (https://github.com/cairn-proofs/oscal-bindings-rust)`,
because the crates.io API rejects a request with no user agent. Before the upload, HTTP 200 means
that crates.io has the version, and HTTP 404 means that it does not. Any other status is fatal and
the step prints it. After the upload, a new version can take some seconds to show in the API, so
the step tries up to 10 times, 15 seconds apart. Outcomes:

1. The checksum equals the sha256 of the attested file: the step prints both and passes.
2. The values differ: the step prints
   `crates.io has <checksum> for <version>, the attested file has <digest>` and exits 1.
3. No checksum after 10 tries: the step prints the last HTTP status and exits 1.

The comparison runs after the upload, because crates.io gives no checksum before it. On outcome 2
or 3 the version is public and has no matching attestation, and a re-run skips the upload (step 3.2
of decision 2) and fails again. The remedy is to yank that version and release the next version.
`DEVELOPING.md` states this in "Releases".

### 6. docs/provenance.md and the README

`docs/provenance.md` states, with `<version>` as a placeholder in each command:

1. What a release run checks before publication, with a link to `release.yml`.
2. The download: `curl -fsSL -o oscal-bindings-<version>.crate
   https://static.crates.io/crates/oscal-bindings/oscal-bindings-<version>.crate`.
3. The check: `gh attestation verify oscal-bindings-<version>.crate --repo
   cairn-proofs/oscal-bindings-rust --signer-workflow
   cairn-proofs/oscal-bindings-rust/.github/workflows/release.yml --source-ref
   refs/tags/v<version>`. It needs a GitHub login (`gh auth login`).
4. The fields of the output that name the repository and the workflow at the tag, and the
   command that prints the commit. The pull request of `0.1.0` adds the output of the check of
   `0.1.0-rc.1` as an example. The command that prints the commit is:
   `--format json --jq '.[].verificationResult.signature.certificate.sourceRepositoryDigest'`.
5. That a copy with one changed byte has another digest, so the check finds no attestation and
   exits with a non-zero code.
6. That `0.0.0` is a placeholder that a developer machine published, with no provenance statement.
   The pull request of `0.1.0` adds that `0.0.0` is yanked.

The README changes:

1. The notice no longer states that the crate is not on crates.io.
2. "Installation" gives `oscal-bindings = "<version>"` with the version of `Cargo.toml`
   (`"0.1.0-rc.1"`, then `"0.1"` in the pull request of `0.1.0`), and keeps the git dependency
   for unreleased code.
3. A line lists the capabilities of the contract that the release does not offer yet: back-matter
   builders, element validation, profile resolution and reference resolution. These are the
   capabilities with no `implemented` requirement in `docs/conformance.md` (prefixes BMB, ELV,
   PRR, REF), apart from the command-line validator and YAML, which `conformance/not-offered.txt`
   lists.
4. "Documentation" links to `docs/provenance.md`.

### 7. Version and documentation of the repository

1. `Cargo.toml` gets `version = "0.1.0-rc.1"`, and `cargo update -p oscal-bindings --offline`
   (or a `cargo build`) refreshes `Cargo.lock`, so the `--locked` commands of CI pass.
2. `DEVELOPING.md` adds `xtask/src/release.rs`, `xtask/src/release/tests.rs` and
   `.github/workflows/release.yml` to the file list, the two subcommands to the command list, and a
   section "Releases" with the steps: set the version, merge to `main`, push the tag
   `v<version>`, and check the run.
3. `AGENTS.md` adds rows for `xtask/src/release.rs` and `docs/provenance.md` to "Where code lives",
   outside the contract store block.
4. `.agents/summary/workflows.md` adds a section for `release.yml` after the section of `ci.yml`.

### 8. The release sequence

The release run publishes only a tag on a commit of `main`, so the sequence goes through two pull
requests. Each is merged with a merge commit, and each tag names the merge commit on `main`:

1. Pull request 1 holds the whole change with the version `0.1.0-rc.1`. After the merge, the dry
   run of `release.yml` on `main` passes.
2. The negative run: a branch `release-negative-check` from `main` sets the version
   `0.1.0-negative.1`, and makes the adapter of `src/v1/corpus/round_trip.rs` return
   `Err("forced failure for the release check")` for each case. The tag
   `v0.1.0-negative.1` names its commit. The branch is not `main`, so neither `ci.yml` nor the
   dry run starts for it. The `gate` job fails and names a `round-trip/` case, `package` and
   `publish` do not run, and the crates.io API gives HTTP 404 for `0.1.0-negative.1`. Then the
   tag and the branch are deleted from the remote, because they exist only for this check.
   A second run covers REL-001.03: a branch `release-offmain-check` with the version
   `0.1.0-offmain.1` and no code change, and the tag `v0.1.0-offmain.1`. `gate` passes, the check of
   `main` in `package` fails, and `publish` does not run. The branch and the tag are then deleted.
3. The tag `v0.1.0-rc.1` on the merge commit of pull request 1 releases the test version.
4. Pull request 2 sets `0.1.0` in `Cargo.toml` and `Cargo.lock`, the README version, and in
   `docs/provenance.md` the example output of the `0.1.0-rc.1` check and the yank sentence. After the merge, the dry run on `main` passes.
5. The tag `v0.1.0` on the merge commit of pull request 2 releases `0.1.0`.
6. `cargo yank --version 0.0.0 oscal-bindings` on the maintainer machine, with the crates.io
   credentials that it already holds. Reason for a yank from that machine: a yank uploads no
   artifact, so SRF-022 does not apply to it, and a CI yank needs a token or a second trusted
   publisher scope that the issue does not set up.

Reason for the adapter change in the negative run: it gives a case that runs and fails with no
line in `conformance/expected-failures.txt`, which is SRF-022.02. A removed `not run:` line tests
another problem of the reconciliation.

## Risks / Trade-offs

1. [A later cargo version packages two runs of one commit with different bytes] → Step 3.1 of
   decision 2 fails before the upload, and crates.io has no new version.
2. [The trusted publisher on crates.io states another environment or workflow file] → The token
   step fails and nothing is published. The test release with a pre-release version finds it.
3. [The upload passes, and a later step of `publish` fails] → "Re-run failed jobs" runs `publish`
   again. Step 3.2 skips the upload, and the comparison and the consumer check run again.
   `DEVELOPING.md` states this recovery.
4. [The gate tolerates each `not run:` case] → This follows issue [#28]. The clarification request
   cairn-proofs/oscal-bindings-specs#342 decides whether a later change makes the gate strict.
5. [`cargo publish --dry-run` on `main` after a release of the same version] → cargo reports the
   existing version as a warning in a dry run, and the dry run passes. A dry run of a scratch crate
   `oscal-bindings` `0.0.0` with cargo 1.100.1 printed
   `warning: crate oscal-bindings@0.0.0 already exists on crates.io index` and exited with 0.

[#28]: https://github.com/cairn-proofs/oscal-bindings-rust/issues/28
