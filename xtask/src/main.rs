// Copyright 2026 Always August, LLC
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The `cargo xtask` command of the repository.
//!
//! The subcommand `vendor` writes the files of [`xtask::VENDORED`] from the
//! pinned archive to `data/`. The subcommand `requirements` derives the
//! requirement statuses from the tests and writes `requirements` of the
//! traceability record. The subcommand `surface <listing>` compares a
//! `cargo public-api` listing with the operation entries of the record. The
//! subcommand `gen` writes the generated model, and `gen --check` compares it
//! with the committed files. The subcommand `headers` checks the license header
//! of each owned source file, and `headers --fix` inserts a missing header.
//! The subcommand `release-tag <tag>` compares a tag with the package version,
//! and `release-results` checks the result of a full corpus run. Each command
//! uses the archive reader or the record, so a copy, a status and a surface
//! check agree with the pinned archive and the committed record. The header
//! check reads only `git ls-files` and the tracked files. The release checks
//! read only the root manifest and the corpus results file.

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use xtask::{DATA_DIR, RECORD, VENDORED, pinned_archive};

/// The usage lines for a call with no subcommand, an unknown subcommand, or a
/// wrong number of arguments.
const USAGE: &str = "usage: cargo xtask vendor\n       cargo xtask requirements\n       cargo xtask surface <listing>\n       cargo xtask gen\n       cargo xtask gen --check\n       cargo xtask headers [--fix]\n       cargo xtask release-tag <tag>\n       cargo xtask release-results";

/// Runs the subcommand named by the first argument.
///
/// A missing subcommand, an unknown subcommand, or a wrong number of arguments
/// prints the usage lines and exits with code 2. A failure of a subcommand
/// prints its message and exits with code 1.
fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let command = args.next();
    let rest: Vec<String> = args.collect();
    let result = match (command.as_deref(), rest.as_slice()) {
        (Some("vendor"), []) => vendor().map(|()| String::new()),
        (Some("requirements"), []) => requirements(),
        (Some("surface"), [listing]) => surface(listing),
        (Some("gen"), []) => write_model(),
        (Some("gen"), [flag]) if flag == "--check" => check_model(),
        (Some("headers"), []) => headers(false),
        (Some("headers"), [flag]) if flag == "--fix" => headers(true),
        (Some("release-tag"), [tag]) => release_tag(tag),
        (Some("release-results"), []) => release_results(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(summary) => {
            if !summary.is_empty() {
                println!("{summary}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Returns the repository root: the parent of the `xtask` manifest directory.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
}

/// Derives the requirement statuses and writes the record.
///
/// The repository root is the parent directory of the manifest directory of
/// `xtask`. The function returns the summary line of the command. On a failure
/// it writes nothing and returns every failure.
fn requirements() -> Result<String, String> {
    let root = repository_root();
    xtask::requirements::write_record(root)
}

/// Checks a `cargo public-api` listing against the operation entries.
///
/// `listing` is the path of the listing file. The function reads it and the
/// record below the repository root. It returns the summary line on success.
/// A listing or record that cannot be read, an invalid `operations` member,
/// and each surface failure are errors with code 1.
fn surface(listing: &str) -> Result<String, String> {
    let root = repository_root();
    let listing_text =
        fs::read_to_string(listing).map_err(|e| format!("{listing} cannot be read: {e}"))?;
    let record_path = root.join(RECORD);
    let record = fs::read_to_string(&record_path)
        .map_err(|e| format!("{} cannot be read: {e}", record_path.display()))?;
    match xtask::surface::check(&listing_text, &record) {
        Ok(report) => Ok(format!(
            "surface check: ok ({} items, {} entries)",
            report.items, report.entries
        )),
        Err(failures) => Err(failures.join("\n")),
    }
}

/// Writes the generated model below the repository root.
///
/// The repository root is the parent directory of the manifest directory of
/// `xtask`. The function returns the summary line of the command.
fn write_model() -> Result<String, String> {
    let root = repository_root();
    xtask::generate::write(root)
}

/// Compares the committed model with a fresh generation.
///
/// The repository root is the parent directory of the manifest directory of
/// `xtask`. The function returns the summary line of the command.
fn check_model() -> Result<String, String> {
    let root = repository_root();
    xtask::generate::check(root)
}

/// Checks the license header of each owned source file.
///
/// `fix` selects the fix mode, which inserts a missing header. The repository
/// root is the parent directory of the manifest directory of `xtask`. The
/// function returns the summary of the run. A failure of `git ls-files`, a file
/// that cannot be read or written, and each header failure are errors with
/// code 1.
fn headers(fix: bool) -> Result<String, String> {
    let root = repository_root();
    xtask::headers::run(root, fix)
}

/// Checks a release tag against the version of the root manifest.
///
/// `tag` is the tag name without `refs/tags/`. The function reads `Cargo.toml`
/// below the repository root. A read failure, a tag without `v`, a manifest
/// without a literal package version, and a tag that differs from the version
/// are errors with code 1. On success it returns a summary that names the tag
/// and the version.
fn release_tag(tag: &str) -> Result<String, String> {
    let manifest_path = repository_root().join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{} cannot be read: {e}", manifest_path.display()))?;
    let version = xtask::release::check_tag(tag, &manifest)?;
    Ok(format!(
        "the tag {tag} matches the version {version} of Cargo.toml"
    ))
}

/// Checks that the full corpus run left a result with no failed case.
///
/// The function reads `target/corpus-results.json` below the repository root.
/// A missing file is a failed check, not a read error, because a filtered or
/// interrupted corpus run writes no file. Any other read failure is an error
/// that names the path. The function returns the summary of the corpus result
/// on success, and every failure has exit code 1.
fn release_results() -> Result<String, String> {
    let results_path = repository_root().join("target/corpus-results.json");
    let text = match fs::read_to_string(&results_path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{} cannot be read: {e}", results_path.display())),
    };
    xtask::release::check_results(text.as_deref())
}

/// Writes each file of `VENDORED` from the verified archive to `data/`.
///
/// The repository root is the parent directory of the manifest directory of
/// `xtask`. The function creates the directories of each copy. It writes no
/// file until the archive passes the pin check, and it stops at the first
/// failure with the message of the reader or of the write.
fn vendor() -> Result<(), String> {
    let root = repository_root();
    let archive = pinned_archive(root)?;
    for path in VENDORED {
        let bytes = archive
            .file(path)
            .ok_or_else(|| format!("{path} is not in the pinned archive"))?;
        let target = root.join(DATA_DIR).join(path);
        let parent = target
            .parent()
            .expect("a path below the repository root has a parent");
        fs::create_dir_all(parent)
            .map_err(|e| format!("{} cannot be created: {e}", parent.display()))?;
        fs::write(&target, bytes)
            .map_err(|e| format!("{} cannot be written: {e}", target.display()))?;
    }
    Ok(())
}
