# license-headers Specification

## Purpose

Defines the license header that each owned source file of this repository starts with, which
tracked files are owned, and the header check and its fix mode that keep the files in that state.

## Requirements

### Requirement: LHD-001 The header text and its two comment styles

The header text SHALL be the 14 lines of
[the header text](#scenario-lhd-00101-header-text), in that order. The slash style SHALL write each
line as `//`, one space and the line, and each empty line as `//` alone. The hash style SHALL do
the same with `#`. Each rendered line SHALL end with one line feed. The copyright line is the first
line of the header text, `Copyright 2026 Always August, LLC`.

#### Scenario: LHD-001.01 Header text

- **WHEN** the header is rendered in the hash style
- **THEN** the rendered header is these 14 lines, each followed by one line feed:

  ```text
  # Copyright 2026 Always August, LLC
  # SPDX-License-Identifier: Apache-2.0
  #
  # Licensed under the Apache License, Version 2.0 (the "License");
  # you may not use this file except in compliance with the License.
  # You may obtain a copy of the License at
  #
  #     http://www.apache.org/licenses/LICENSE-2.0
  #
  # Unless required by applicable law or agreed to in writing, software
  # distributed under the License is distributed on an "AS IS" BASIS,
  # WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
  # See the License for the specific language governing permissions and
  # limitations under the License.
  ```

#### Scenario: LHD-001.02 Slash style

- **WHEN** the header is rendered in the slash style
- **THEN** its first line is `// Copyright 2026 Always August, LLC`, its third line is `//`, and
  its eighth line is `//     http://www.apache.org/licenses/LICENSE-2.0`

### Requirement: LHD-002 Only tracked regular files count

The header check SHALL read the paths that `git ls-files` lists for the repository, and no other
path. It SHALL ignore a listed path that is not a regular file, such as a symbolic link. An
untracked file or a git-ignored file SHALL NOT change the result of the check.

#### Scenario: LHD-002.01 Untracked file without a header

- **WHEN** the working tree holds an untracked file `src/scratch.rs` that has no header, and each
  tracked owned file has the header
- **THEN** the header check passes

#### Scenario: LHD-002.02 Tracked symbolic link

- **WHEN** a tracked path is a symbolic link whose name ends in `.rs`
- **THEN** the header check reports no failure for that path

### Requirement: LHD-003 Each tracked file has one class

The header check SHALL give each tracked path the first class that applies:

1. Third-party: below `data/schemas/` or `data/manifest/`.
2. Excluded: below `.claude/`, `.kiro/`, `.agents/`, `.mise/` or `.cache/`, or the path
   `Cargo.lock` or `fuzz/Cargo.lock`.
3. Owned in the slash style: a `.rs` file.
4. Owned in the hash style: a `.toml` or `.sh` file, or a file with no extension that starts with
   `#!`.
5. Out of scope: every other path.

#### Scenario: LHD-003.01 Owned files

- **WHEN** the header check classifies `src/v1.rs`, `mise.toml`, `fuzz/Cargo.toml` and
  `.githooks/pre-commit`, whose first line is `#!/bin/sh`
- **THEN** `src/v1.rs` is owned in the slash style, and the other three are owned in the hash style

#### Scenario: LHD-003.02 Files that carry no header

- **WHEN** the header check classifies `docs/limits.md`, `openspec/traceability.json`,
  `.github/workflows/ci.yml`, `LICENSE` and `.gitignore`
- **THEN** each of them is out of scope

#### Scenario: LHD-003.03 Excluded and third-party paths

- **WHEN** the header check classifies `.kiro/tool.rs`, `.cache/x.sh`, `Cargo.lock` and
  `data/schemas/1.2.3/oscal_complete_schema.json`
- **THEN** the first three are excluded, and the last one is third-party

### Requirement: LHD-004 An owned file starts with its header

An interpreter line is a first line that starts with `#!` and has no `[` as its third character.
The header check SHALL pass for an owned file when the file starts with the rendered header of
its style, directly after an interpreter line where one exists, and the header is followed by the
end of the file or by an empty line. The check SHALL fail and name each other owned file.

#### Scenario: LHD-004.01 Header before a doc comment

- **WHEN** an owned `.rs` file holds the slash header, one empty line and then `//! The crate.`
- **THEN** the header check passes for that file

#### Scenario: LHD-004.02 Header after an interpreter line

- **WHEN** an owned shell file holds `#!/bin/sh`, the hash header, one empty line and a command
- **THEN** the header check passes for that file

#### Scenario: LHD-004.03 No empty line after the header

- **WHEN** an owned `.rs` file holds the slash header and then `//! The crate.` on the next line
- **THEN** the header check fails and names that file

#### Scenario: LHD-004.04 Inner attribute before the header

- **WHEN** an owned `.rs` file starts with `#![forbid(unsafe_code)]` and the slash header follows
  on the next line
- **THEN** the header check fails and names that file

#### Scenario: LHD-004.05 Missing header

- **WHEN** an owned `.toml` file starts with `[package]`
- **THEN** the header check fails and names that file

#### Scenario: LHD-004.06 Changed header

- **WHEN** an owned `.rs` file starts with the slash header, but its first line holds the year
  `2025`
- **THEN** the header check fails and names that file

### Requirement: LHD-005 A third-party file holds no copyright line

The header check SHALL fail and name each third-party file whose content holds the copyright line
of [LHD-001]. It SHALL NOT require a header in a third-party file.

#### Scenario: LHD-005.01 Copyright line in a schema

- **WHEN** a tracked file below `data/schemas/` holds the text `Copyright 2026 Always August, LLC`
- **THEN** the header check fails and names that file

### Requirement: LHD-006 The result of the header check

The header check SHALL exit with code 0 when it finds no failure. Otherwise it SHALL exit with
code 1 and write one line for each failure to standard error, and each line SHALL name the path.
After the lines, it SHALL write the rendered header of each style that a failing owned file uses.
The check SHALL write no file. It SHALL fail when `git ls-files` fails or a tracked file cannot be
read.

#### Scenario: LHD-006.01 Expected header in the output

- **WHEN** the owned file `src/v1.rs` has no header, and each other owned file has the header
- **THEN** the header check exits with code 1, its standard error names `src/v1.rs`, and the
  standard error holds the slash header and not the hash header

#### Scenario: LHD-006.02 Directory that is not a git checkout

- **WHEN** the header check runs on a directory where `git ls-files` fails
- **THEN** the header check exits with code 1, and its standard error holds the message of git

### Requirement: LHD-007 The fix mode inserts a missing header

A header marker SHALL be the text `copyright` or `spdx-license-identifier`, matched without regard
to the case of ASCII letters, in the first 1000 bytes of a file. The fix mode SHALL write into each
owned file that has no header marker: the interpreter line where one exists, the rendered header,
one empty line, and then the rest of the file byte for byte. A file that holds nothing after the
interpreter line SHALL get no empty line.

#### Scenario: LHD-007.01 Insert before a doc comment

- **WHEN** the fix mode runs on an owned `.rs` file that starts with `//! The crate.`
- **THEN** the file holds the slash header, one empty line and then the original content, and the
  header check passes for the file

#### Scenario: LHD-007.02 Insert after an interpreter line

- **WHEN** the fix mode runs on an owned shell file that holds `#!/bin/sh` and a command, and no
  header
- **THEN** the file holds `#!/bin/sh`, the hash header, one empty line and the command

#### Scenario: LHD-007.03 Empty owned file

- **WHEN** the fix mode runs on an empty owned `.toml` file
- **THEN** the file holds the hash header and nothing else

### Requirement: LHD-008 The fix mode changes no other file

The fix mode SHALL leave each file unchanged that is not owned, that passes the header check, or
that has a header marker. It SHALL name each owned file that has a header marker and fails the
header check, and it SHALL then exit with code 1. A second run of the fix mode SHALL change no file.

#### Scenario: LHD-008.01 Changed header is left alone

- **WHEN** the fix mode runs on an owned `.rs` file whose header holds the year `2025`
- **THEN** the file does not change, and the fix mode exits with code 1 and names the file

#### Scenario: LHD-008.02 Second run

- **WHEN** the fix mode runs twice on the same tree
- **THEN** the second run changes no file

#### Scenario: LHD-008.03 Files that are not owned

- **WHEN** the fix mode runs on a tree with an excluded `.kiro/tool.rs`, a third-party
  `data/manifest/1.2.3/names.json` and an out-of-scope `README.md`, none of them with a header
- **THEN** none of the three files changes

### Requirement: LHD-009 The command line of the header check

`cargo xtask headers` SHALL run the header check, and `cargo xtask headers --fix` SHALL run the fix
mode. Each other argument list SHALL print the usage lines and exit with code 2. The header check
and the fix mode SHALL complete without network access.

#### Scenario: LHD-009.01 Unknown flag

- **WHEN** `cargo xtask headers --check` runs
- **THEN** it prints the usage lines and exits with code 2

### Requirement: LHD-010 CI runs the header check

CI SHALL run the header check on each pull request and on each push to `main`. The CI run SHALL
fail when the header check fails.

#### Scenario: LHD-010.01 Owned file without a header on a pull request

- **WHEN** a pull request adds an owned `.rs` file that has no header
- **THEN** the CI run of the pull request fails
