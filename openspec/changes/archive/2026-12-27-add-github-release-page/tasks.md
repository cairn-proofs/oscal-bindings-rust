# Tasks

## 1. The job

- [x] 1.1 Add the job `release-page` to `.github/workflows/release.yml` as in `design.md`.
  Verify that the file parses as YAML and that the job has only the permission `contents: write`.
- [x] 1.2 Run the shell step with a stub `gh` for the tags `v0.1.0` and `v0.2.0-rc.1`. Verify
  that the command has `--prerelease` for the second tag only.

## 2. The text

- [x] 2.1 Describe the job in `DEVELOPING.md` and `.agents/summary/workflows.md`. Verify that both
  files name the job `release-page` and its order after `publish`.

## 3. The specs

- [x] 3.1 Add REL-007 and its scenarios to `release-pipeline` with identifiers from `spec-ids`.
  Verify that `openspec validate --all --strict` passes.
