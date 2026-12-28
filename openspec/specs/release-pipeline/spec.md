# release-pipeline Specification

## Purpose

Defines how the crate `oscal-bindings` reaches crates.io from CI only. It covers the release tag,
the checks before publication, and the provenance statement of each `.crate` file. It also covers
the dry run and the check that a consumer runs on a downloaded file.

## Requirements

### Requirement: REL-001 A release run starts from a version tag on main

The workflow `.github/workflows/release.yml` SHALL start a release run for a push of a tag that
starts with `v`. No other workflow and no developer machine SHALL upload the crate to crates.io
[SRF-022]. A release run SHALL publish nothing when:

1. The tag is not `v` followed by the version of the package `oscal-bindings` in `Cargo.toml` at
   the tagged commit.
2. The tagged commit is not on `main`.

#### Scenario: REL-001.01 Tag that matches the version

- **WHEN** a push of the tag `v0.1.0-rc.1` names a commit on `main`, and `Cargo.toml` at that
  commit gives the version `0.1.0-rc.1`
- **THEN** the release run continues to the checks of the tagged commit

#### Scenario: REL-001.02 Tag that does not match the version

- **WHEN** a push of the tag `v0.1.0` names a commit whose `Cargo.toml` gives the version
  `0.1.0-rc.1`
- **THEN** the release run fails before it runs a test, the message names the tag and the version,
  and the run publishes nothing

#### Scenario: REL-001.03 Tagged commit that is not on main

- **WHEN** a push of a tag that matches the version names a commit that is not on `main`
- **THEN** the release run fails, the message states that the commit is not on `main`, and the run
  publishes nothing

### Requirement: REL-002 A release run publishes only after a full corpus run passes

A release run SHALL run the test suite of the workspace on the tagged commit with no case filter.
The test suite holds the run of each case of the pinned corpus. A full run of the corpus writes the
results file `target/corpus-results.json`. The release run SHALL publish nothing when a test fails,
when the results file is missing, or when the file lists a failed case [SRF-022].

#### Scenario: REL-002.01 Case that fails and is not an expected failure

- **WHEN** a case of the pinned corpus fails, and `conformance/expected-failures.txt` has no line
  for it
- **THEN** the release run fails, the log names the case, and the run publishes nothing
  [SRF-022.02]

#### Scenario: REL-002.02 Run that did not cover the corpus

- **WHEN** the corpus run stops before it runs each case, or a case filter selects only some
  cases. The run writes no results file
- **THEN** the release run fails, the message names the missing results file, and the run publishes
  nothing [SRF-022.05]

#### Scenario: REL-002.03 Run that passes

- **WHEN** the test suite passes, and the results file lists no failed case
- **THEN** the release run continues to the publication

### Requirement: REL-003 A release run publishes with a token of crates.io trusted publishing

A release run SHALL upload the crate with a token that crates.io trusted publishing gives to that
run of `release.yml`. The repository SHALL hold no crates.io token, as a file or as a GitHub
secret, and no step SHALL write a token to the log.

#### Scenario: REL-003.01 Upload of a release

- **WHEN** a release run uploads the crate
- **THEN** the token comes from the OpenID Connect exchange with crates.io in that run, and the
  secrets of the repository hold no crates.io token

### Requirement: REL-004 Each published crate file has an attestation with the digest of the file

Before a release run uploads a `.crate` file, the run SHALL create a GitHub artifact attestation
of build provenance for that file. The run SHALL compare the attested sha256 with the crates.io API
checksum of the version, and SHALL fail when the two values differ [SRF-022.04].

#### Scenario: REL-004.01 Digest that matches the registry

- **WHEN** the attested sha256 is the same as the checksum of the crates.io API for the version
- **THEN** the release run passes

#### Scenario: REL-004.02 Digest that differs from the registry

- **WHEN** the attested sha256 differs from the checksum of the crates.io API for the version
- **THEN** the release run fails, and the message gives the two values

### Requirement: REL-005 A push to main runs the release workflow as a dry run

For a push to `main`, `release.yml` SHALL run the checks of [REL-002] and `cargo publish --dry-run`.
The dry run SHALL upload nothing, SHALL create no attestation, and SHALL not check a tag.

#### Scenario: REL-005.01 Push to main

- **WHEN** a push adds a commit to `main`, and the checks of [REL-002] pass
- **THEN** the dry run passes, and crates.io has no new version

### Requirement: REL-006 The provenance document gives the consumer check

`docs/provenance.md` SHALL give the commands that download a published `.crate` file from crates.io
and check its attestation. It SHALL state that the check shows the repository and the tagged
commit, and that it fails for a copy with one changed byte [SRF-022.03]. It SHALL state that the
version `0.0.0` is a placeholder with no provenance statement. The README SHALL link to it.

#### Scenario: REL-006.01 Check of a published file

- **WHEN** a consumer runs the commands of `docs/provenance.md` for a version that a release run
  published
- **THEN** the check passes, and its output gives `cairn-proofs/oscal-bindings-rust` and the commit
  of the tag

#### Scenario: REL-006.02 Check of a changed copy

- **WHEN** a consumer changes one byte of the downloaded `.crate` file and runs the check
- **THEN** the check fails

### Requirement: REL-007 A release run of a version tag creates its GitHub release page

After a release run publishes and checks the crate, the run SHALL create the GitHub release page of
the tag. The page SHALL hold the attested `.crate` file. The page SHALL be a pre-release when the
version has a pre-release suffix. The run SHALL create no page for a push to `main`, and no second
page for a tag that has one.

#### Scenario: REL-007.01 Tag run that publishes
- **WHEN** a release run of the tag `v1.2.3` publishes and checks the crate
- **THEN** the release page of `v1.2.3` holds the attested `.crate` file, and the page is not a
  pre-release

#### Scenario: REL-007.02 Tag run of a pre-release version
- **WHEN** a release run of the tag `v1.2.3-rc.1` publishes and checks the crate
- **THEN** the release page of `v1.2.3-rc.1` is a pre-release

#### Scenario: REL-007.03 Repeated run of a tag that has a page
- **WHEN** a release run repeats for a tag that has a release page
- **THEN** the run creates no second page

#### Scenario: REL-007.04 Push to main
- **WHEN** a push adds a commit to `main`
- **THEN** the run creates no release page

[SRF-022]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#requirement-srf-022-a-binding-publishes-only-artifacts-that-its-own-release-pipeline-built-and-checked
[SRF-022.02]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#scenario-srf-02202-conformance-run-with-an-unexpected-failure
[SRF-022.03]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#scenario-srf-02203-consumer-checks-a-published-artifact
[SRF-022.04]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#scenario-srf-02204-registry-without-signatures
[SRF-022.05]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#scenario-srf-02205-run-that-did-not-cover-the-corpus
[REL-002]: #requirement-rel-002-a-release-run-publishes-only-after-a-full-corpus-run-passes
