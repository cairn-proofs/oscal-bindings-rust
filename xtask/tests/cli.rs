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

//! Integration tests of the `cargo xtask` binary.
//!
//! The tests run the real binary with a controlled environment. They never call
//! a successful `vendor`: that command writes the committed `data/` files, and
//! a test must not change the working tree. Each test uses its own temporary
//! file, so the tests are safe in parallel.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use xtask::{DATA_DIR, VENDORED};

/// Returns a command for the `xtask` binary that Cargo builds.
fn xtask() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
}

/// Returns the standard error of a finished command.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Returns the standard output of a finished command.
fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Returns a path below the temporary directory, unique to this test.
fn temp_path(name: &str) -> PathBuf {
    env::temp_dir().join(format!(
        "oscal-bindings-xtask-cli-{}-{name}",
        std::process::id()
    ))
}

/// Writes a temporary file with `contents` and returns its path.
fn temp_file(name: &str, contents: &[u8]) -> PathBuf {
    let path = temp_path(name);
    let _ = fs::remove_file(&path);
    fs::write(&path, contents).expect("the temporary file is written");
    path
}

/// The repository root, which holds `data/`.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
}

/// The version of the `oscal-bindings` package in `Cargo.lock`.
///
/// The lock file is an independent source from `Cargo.toml`, which the binary
/// reads, so the test fails when the two files disagree.
fn locked_version() -> String {
    let lock = fs::read_to_string(repo_root().join("Cargo.lock")).expect("Cargo.lock is read");
    let mut in_package = false;
    for line in lock.lines() {
        if line == "[[package]]" {
            in_package = false;
        } else if line == r#"name = "oscal-bindings""# {
            in_package = true;
        } else if in_package {
            if let Some(rest) = line.strip_prefix("version = \"") {
                let (version, _) = rest.split_once('"').expect("the version ends with a quote");
                return version.to_string();
            }
        }
    }
    panic!("Cargo.lock has no oscal-bindings package version");
}

#[test]
fn no_subcommand_prints_usage_and_exits_2() {
    let output = xtask().output().expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn unknown_subcommand_prints_usage_and_exits_2() {
    let output = xtask()
        .arg("unknown")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn extra_argument_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["vendor", "extra"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

/// An extra argument of `requirements` prints the usage and exits 2.
#[test]
fn requirements_with_an_argument_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["requirements", "extra"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

/// `surface` without a listing prints the usage and exits 2.
#[test]
fn surface_without_a_listing_prints_usage_and_exits_2() {
    let output = xtask()
        .arg("surface")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

/// `surface` with a missing listing exits 1 and names the path.
#[test]
fn surface_with_a_missing_listing_exits_1_and_names_the_path() {
    let missing = temp_path("missing-listing");
    let _ = fs::remove_file(&missing);
    let output = xtask()
        .arg("surface")
        .arg(&missing)
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains(&missing.display().to_string()), "{error}");
    assert!(error.contains("cannot be read"), "{error}");
}

/// `surface` with an extra argument prints the usage and exits 2.
#[test]
fn surface_with_an_extra_argument_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["surface", "one", "two"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn vendor_without_an_archive_env_exits_1_and_names_the_variable() {
    let output = xtask()
        .arg("vendor")
        .env_remove("OSCAL_SPECS_ARCHIVE")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(
        error.contains("OSCAL_SPECS_ARCHIVE is not set or is empty"),
        "{error}"
    );
    assert!(error.contains("mise run archive"), "{error}");
}

#[test]
fn vendor_with_an_empty_archive_env_exits_1_and_names_the_variable() {
    let output = xtask()
        .arg("vendor")
        .env("OSCAL_SPECS_ARCHIVE", "")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(
        error.contains("OSCAL_SPECS_ARCHIVE is not set or is empty"),
        "{error}"
    );
}

#[test]
fn vendor_with_an_unreadable_archive_exits_1_and_names_the_path() {
    let missing = temp_path("unreadable");
    let _ = fs::remove_file(&missing);
    let output = xtask()
        .arg("vendor")
        .env("OSCAL_SPECS_ARCHIVE", &missing)
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains(&missing.display().to_string()), "{error}");
    assert!(error.contains("cannot be read"), "{error}");
    assert!(error.contains("mise run archive"), "{error}");
}

#[test]
fn vendor_with_an_archive_of_the_wrong_hash_exits_1_and_writes_nothing() {
    let before: Vec<Vec<u8>> = VENDORED
        .iter()
        .map(|path| {
            fs::read(repo_root().join(DATA_DIR).join(path)).expect("the vendored copy is read")
        })
        .collect();
    let archive = temp_file("wrong-hash", b"not the pinned archive");
    let output = xtask()
        .arg("vendor")
        .env("OSCAL_SPECS_ARCHIVE", &archive)
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains("the archive sha256 is"), "{error}");
    assert!(error.contains("the pin is"), "{error}");
    assert!(error.contains("mise run archive"), "{error}");
    let after: Vec<Vec<u8>> = VENDORED
        .iter()
        .map(|path| {
            fs::read(repo_root().join(DATA_DIR).join(path)).expect("the vendored copy is read")
        })
        .collect();
    assert_eq!(before, after, "a failed pin check must write no copy");
    let _ = fs::remove_file(&archive);
}

/// A wrong argument list for `gen` prints the usage and exits 2.
#[test]
fn gen_with_wrong_arguments_prints_usage_and_exits_2() {
    for args in [vec!["gen", "--all"], vec!["gen", "--check", "extra"]] {
        let output = xtask().args(&args).output().expect("the xtask binary runs");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let error = stderr(&output);
        assert!(error.contains("cargo xtask gen --check"), "{error}");
    }
}

/// `gen --check` reads the committed model and writes nothing.
#[test]
fn gen_check_succeeds_for_the_committed_model() {
    let output = xtask()
        .args(["gen", "--check"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("gen --check: ok (4 files)"), "{stdout}");
}

/// `headers` with an unknown flag prints the usage and exits 2 (LHD-009.01).
#[test]
fn headers_with_an_unknown_flag_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["headers", "--check"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("usage: cargo xtask vendor"),
        "{}",
        stderr(&output)
    );
}

/// `headers` passes on this repository and prints the summary (LHD-006).
#[test]
fn headers_on_the_repository_passes() {
    let output = xtask()
        .arg("headers")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("license headers: ok ("),
        "{}",
        stdout(&output)
    );
}

/// A tag with the package version exits 0 and names both values (REL-001.01).
#[test]
fn release_tag_with_the_package_version_exits_0() {
    let version = locked_version();
    let output = xtask()
        .args(["release-tag", &format!("v{version}")])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains(&format!(
            "the tag v{version} matches the version {version} of Cargo.toml"
        )),
        "{}",
        stdout(&output)
    );
}

/// A tag without `v` exits 1 and names the tag (REL-001.02).
#[test]
fn release_tag_without_v_exits_1() {
    let output = xtask()
        .args(["release-tag", "0.1.0"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output).trim(),
        "the tag 0.1.0 does not start with v"
    );
}

/// A tag with another version exits 1 and names both values (REL-001.02).
#[test]
fn release_tag_with_another_version_exits_1_and_names_both_values() {
    let version = locked_version();
    let output = xtask()
        .args(["release-tag", "v0.0.0-not-the-version"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output).trim(),
        format!("the tag v0.0.0-not-the-version is not v{version}, the version of Cargo.toml")
    );
}

/// `release-tag` without a tag prints the usage and exits 2.
#[test]
fn release_tag_without_a_tag_prints_usage_and_exits_2() {
    let output = xtask()
        .arg("release-tag")
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cargo xtask release-tag <tag>"),
        "{}",
        stderr(&output)
    );
}

/// `release-tag` with an extra argument prints the usage and exits 2.
#[test]
fn release_tag_with_an_extra_argument_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["release-tag", "v0.1.0", "extra"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cargo xtask release-tag <tag>"),
        "{}",
        stderr(&output)
    );
}

/// `release-results` with an argument prints the usage and exits 2.
#[test]
fn release_results_with_an_argument_prints_usage_and_exits_2() {
    let output = xtask()
        .args(["release-results", "extra"])
        .output()
        .expect("the xtask binary runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("cargo xtask release-results"),
        "{}",
        stderr(&output)
    );
}
