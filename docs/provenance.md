# Provenance

A release run of [`.github/workflows/release.yml`](../.github/workflows/release.yml) publishes a crate only
after it checks that the tag matches the package version, that the tagged commit is on `main`, and that the full
workspace test suite and the full pinned corpus pass. The run also runs the binding checker. It builds the `.crate`
file with `cargo package`, creates a GitHub artifact attestation of build provenance for that file, uploads the same
file to crates.io through trusted publishing, and compares the crates.io checksum with the attested sha256. A push
to `main` runs the checks and `cargo publish --dry-run`, but creates no attestation and uploads nothing.

The commands below use `<version>` as a placeholder. Replace each occurrence with the released version, for
example `0.1.0-rc.1`.

## Download the crate

```sh
curl -fsSL -o oscal-bindings-<version>.crate \
  https://static.crates.io/crates/oscal-bindings/oscal-bindings-<version>.crate
```

## Check the attestation

The check needs the GitHub CLI and a GitHub login. Run `gh auth login` first when `gh` has no login.

```sh
gh attestation verify oscal-bindings-<version>.crate \
  --repo cairn-proofs/oscal-bindings-rust \
  --signer-workflow cairn-proofs/oscal-bindings-rust/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

A passing check states that the file has an attestation from this repository, that `release.yml` signed it, and
that the source ref is the version tag. With `--format json`, the result names the repository in
`sourceRepositoryURI`, the workflow and tag in `githubWorkflowRef`, and the commit in
`sourceRepositoryDigest`. This command prints those three fields:

```sh
gh attestation verify oscal-bindings-<version>.crate \
  --repo cairn-proofs/oscal-bindings-rust \
  --signer-workflow cairn-proofs/oscal-bindings-rust/.github/workflows/release.yml \
  --source-ref refs/tags/v<version> \
  --format json \
  --jq '.[].verificationResult.signature.certificate | {sourceRepositoryURI, githubWorkflowRef, sourceRepositoryDigest}'
```

For `0.1.0-rc.1`, the command prints:

```json
{
  "sourceRepositoryURI": "https://github.com/cairn-proofs/oscal-bindings-rust",
  "githubWorkflowRef": "refs/tags/v0.1.0-rc.1",
  "sourceRepositoryDigest": "6c77767f48220ca164c6653bf4784f5d351c0623"
}
```

The commit must be the commit that the version tag names. A copy with one changed byte has another digest, so
the check finds no attestation for it and exits with a non-zero code.

## The placeholder version

Version `0.0.0` is a placeholder that a developer machine published before the release workflow existed. It has
no provenance statement and no attestation, and it is yanked. Do not use it as evidence of a CI-built release.