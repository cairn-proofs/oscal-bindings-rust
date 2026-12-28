# Design

## Context

`release.yml` has the jobs `gate`, `package` and `publish`. The job `package` attests the `.crate`
file and uploads it as the artifact `crate`. The job `publish` uploads the file to crates.io and
checks it. See `proposal.md` for the reason for the change.

## Goals / Non-Goals

**Goals:**

1. A tag run ends with a release page that holds the attested file.
2. A write permission for repository contents goes to one small job, and no other job gets it.

**Non-Goals:**

1. Release notes that a person writes, or notes that a tool generates from commits.
2. A release page for a version that crates.io had before this change.

## Decisions

1. **A separate job after `publish`.** The job needs the permission `contents: write`. The jobs
   that run the repository code keep `contents: read`. A job that has the permission and does not
   check out the repository runs no repository code with it. The alternative was a step in
   `publish`. That step would give the write permission to a job that runs the test tools.
2. **The attested file, from the artifact `crate`.** The job `publish` compares the digest of that
   file with crates.io before it ends. The page therefore holds the file that crates.io has.
   The alternative was to download the file from crates.io. That adds a network step and gives
   the same bytes.
3. **Skip when the page exists.** A run of "Re-run failed jobs" repeats the job. `gh release view`
   finds the page, and the job ends without a change. This follows the rule of `publish` for a
   version that crates.io has.
4. **Pre-release from the version.** A version with a `-` suffix gets `--prerelease`. The
   alternative was a setting for each run. That setting can disagree with the version.
5. **Fixed notes.** The notes give the crates.io link, the sha256 and the link to
   `docs/provenance.md` at the tag. The notes need no input from a person.

## Risks / Trade-offs

1. The page is a second copy of the crate, outside the provenance check. → The notes state the
   sha256, and `docs/provenance.md` stays the only consumer check.
2. A failure of the job leaves a published crate without a page. → Run "Re-run failed jobs". The
   job is safe to repeat.
3. The job has a write permission. → The job has no checkout and runs only `gh` and `sha256sum`.
