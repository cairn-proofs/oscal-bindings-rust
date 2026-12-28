# Proposal

## Why

The release run of a tag publishes the crate to crates.io, but the repository shows no GitHub
release. A reader of the repository cannot find the released version, its `.crate` file, or its
sha256. Issue [#28](https://github.com/cairn-proofs/oscal-bindings-rust/issues/28) has no
requirement for a release page, and a person made the page of `v0.1.0` by hand.

## What Changes

1. `release.yml` gets a job `release-page`. It runs after the job `publish`, for a tag run only.
2. The job creates the GitHub release page of the tag with the attested `.crate` file. The job
   marks a version with a pre-release suffix as a pre-release. The job creates no second page.
3. `DEVELOPING.md` and `.agents/summary/workflows.md` describe the job.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-pipeline`: a new requirement, REL-007, for the release page.

## Impact

1. `.github/workflows/release.yml`: one new job with `contents: write`. The job does not check out
   the repository.
2. `DEVELOPING.md`, `.agents/summary/workflows.md`: text only.
3. `openspec/specs/release-pipeline/spec.md`: one new requirement after archive.
