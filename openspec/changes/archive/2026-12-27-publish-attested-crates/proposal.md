# Proposal

## Why

A consumer must be able to check that nobody changed a published crate, and to read the repository
and the commit that built it. A developer machine must never publish. crates.io has no package
signatures, so the binding publishes a provenance statement for each `.crate` file ([SRF-022],
issue [#28]).

The crate `oscal-bindings` has one version on crates.io, `0.0.0`. A developer machine published it,
so the binding does not conform to SRF-022.01 for that version. The repository has no release
workflow, and the record gives SRF-022 the status `not-implemented`.

## What Changes

1. A new workflow `.github/workflows/release.yml` runs on a push of a tag `v<version>`. It checks
   the tag, runs the test suite of the workspace on the tagged commit, and requires a full run of
   the pinned corpus. Then it publishes the crate to crates.io with trusted publishing (OpenID
   Connect), so the repository stores no registry token.
2. The workflow attests the published `.crate` file with a GitHub artifact attestation of build
   provenance. It compares the checksum that the crates.io API gives with the attested digest.
3. The same workflow runs on a push to `main` as a dry run, with `cargo publish --dry-run`.
4. Two new `cargo xtask` subcommands check the tag against the package version and check the
   results file of the corpus run. Their tests cite SRF-022, so the status of SRF-022 becomes
   `implemented`, and the badge and `docs/conformance.md` change.
5. A new `docs/provenance.md` gives the command that a consumer runs on a downloaded `.crate`
   file, and what its output shows. It states that `0.0.0` is a placeholder with no provenance
   statement. The README links to it and no longer states that the crate is not on crates.io.
6. The package version in `Cargo.toml` becomes `0.1.0-rc.1` for the test release of issue [#28].
   After the test release passes, a second pull request sets `0.1.0`, and a tag `v0.1.0` releases
   it from CI.
7. After the release of `0.1.0`, the maintainer machine yanks `0.0.0` with `cargo yank`. A yank
   uploads no artifact. `docs/provenance.md` then states that `0.0.0` is yanked.
8. A new binding-local capability `release-pipeline` with the prefix `REL` states the mechanism.

Decisions from issue [#28], and their sources:

1. The workflow calls no code of profile resolution, and the gate reads the result of the corpus
   run, whatever the share of implemented requirements is. Source: the issue states no dependency
   on issue #27.
2. A case that the binding records in `conformance/expected-failures.txt` does not block a
   release. This includes each `not run:` line. Source: the issue follows the statuses of SRF-016
   and the badge of SRF-017. The `release-pipeline` spec does not state this tolerance as a
   requirement, because the issue rules that out. A request for clarification of SRF-022 is
   cairn-proofs/oscal-bindings-specs#342. If the answer is that a mandatory case must run against
   an implementation, a later change of this binding makes the gate strict.
3. The workflow file is `release.yml`, because the trusted publisher on crates.io names that
   file. Source: the issue.
4. The publish job uses the GitHub environment `release`. Source: the issue says to use the
   environment that the trusted publisher states, and `release` is the only environment of the
   repository (`gh api repos/cairn-proofs/oscal-bindings-rust/environments`).
5. The test release uses a pre-release version, `0.1.0-rc.1`, because crates.io does not delete a
   version. Source: the issue.
6. The capability is binding-local and adds no contract behavior (SRF-002). Source: the issue.
7. This change also releases `0.1.0` and yanks `0.0.0`, so that decision 4 of the issue is
   complete when the change ends. The yank runs on the maintainer machine with `cargo yank`, and
   each publication runs from CI. Source: the maintainer chose this scope for the change.

Done when, in addition to the two items of issue [#28]:

1. A release run of the tag `v0.1.0` passes, and the check of `docs/provenance.md` passes on the
   published `0.1.0` file.
2. The crates.io API gives `"yanked": true` for `0.0.0`.

## Capabilities

### New Capabilities

- `release-pipeline`: the tag form, the release workflow, the corpus gate, trusted publishing, the
  attestation of each published `.crate` file, the dry run, and the documented consumer check.

### Modified Capabilities

None.

## Impact

1. New files: `.github/workflows/release.yml`, `xtask/src/release.rs`,
   `xtask/src/release/tests.rs`, `docs/provenance.md`.
2. Changed files: `xtask/src/lib.rs`, `xtask/src/main.rs`, `Cargo.toml` (version), `Cargo.lock`,
   `README.md`, `DEVELOPING.md`, `AGENTS.md` (the binding notes, outside the contract store
   block), `.agents/summary/workflows.md`, `openspec/traceability.json`, `docs/conformance.md`.
   The prefix `REL` goes into `openspec/spec-ids.yaml` in the commit that archives the change, as
   for the prefixes `CRL` and `LHD`.
3. No public operation changes, so `operations` of the record and `docs/limits.md` do not change.
4. External systems: crates.io (trusted publishing, the version API and the yank of `0.0.0`), and
   the GitHub artifact attestation service. The versions `0.1.0-rc.1` and `0.1.0` stay on crates.io
   for good, because crates.io does not delete a version.

[SRF-022]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#requirement-srf-022-a-binding-publishes-only-artifacts-that-its-own-release-pipeline-built-and-checked
[#28]: https://github.com/cairn-proofs/oscal-bindings-rust/issues/28
