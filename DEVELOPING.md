# Developing

## Tools

Install the tools of `mise.toml` with `mise install`. This installs Node.js 24 for the binding checker, OpenSpec and
Rust.

## The spec pin

The pin is in `pin` of `openspec/traceability.json`: `sha256` fixes the archive, and `archive` is the URL of the release
asset. No other file holds the pin. The repository holds no copy of the archive.

The pre-commit hook reads the archive from the file that `OSCAL_SPECS_ARCHIVE` names. It has no default path.
`mise.toml` sets the variable to `.cache/oscal-bindings-specs.tar.gz` in the root of the repository, which Git
ignores.

1. Run `mise run archive` once in each clone and in each worktree, and again after a switch to a branch that has
   another pin. The task downloads the archive from `pin.archive` and writes the file only when the sha256 is the pin.
2. A shell that does not load the mise environment must set `OSCAL_SPECS_ARCHIVE` itself, to the absolute path of
   that file.

To move the pin, follow "A pin move" in the contract store block of `AGENTS.md`. Extract the new archive to a temporary
directory, and run its `templates/binding/bin/install.sh` in the root of the repository with no `--sha256`.

This binding registers no OpenSpec store with `--openspec`: the first install wrote `openspec/spec-ids.yaml` and
`openspec/config.yaml` by hand. The store id is in the `references` entry of `openspec/config.yaml`. Run the script
without `--openspec` on a pin move, and set that id by hand to `oscal-bindings-specs-` and the new `VERSION`, with
each run of other characters written as `-`. Register the new store with `openspec store register`.
