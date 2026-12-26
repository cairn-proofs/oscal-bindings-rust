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

//! Integration tests of the license header check.
//!
//! Each test builds a temporary Git repository below the temporary directory, with a name that
//! holds the process id and the test name. The tests run in parallel, and each one owns its
//! repository. No test writes into the working tree of this repository.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::headers::{self, Style, render};

/// The repository root, which holds `src/` and `xtask/`.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
}

/// Creates an empty temporary Git repository that is unique to `name`.
fn temp_repo(name: &str) -> PathBuf {
    let root = env::temp_dir().join(format!(
        "oscal-bindings-xtask-headers-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("the temporary repository directory is created");
    let status = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .expect("git starts");
    assert!(status.success(), "git init failed for {name}");
    root
}

/// Writes `contents` below `root`, and creates the parent directories.
fn write(root: &Path, path: &str, contents: &[u8]) {
    let target = root.join(path);
    let parent = target.parent().expect("a file below the root has a parent");
    fs::create_dir_all(parent).expect("the parent directory is created");
    fs::write(target, contents).expect("the fixture file is written");
}

/// Stages every file of `root`.
fn add_all(root: &Path) {
    let status = Command::new("git")
        .args(["add", "-A"])
        .current_dir(root)
        .status()
        .expect("git starts");
    assert!(status.success(), "git add failed in {}", root.display());
}

/// Copies each tracked regular file of `source` to the same path below `destination`.
fn copy_tracked(source: &Path, destination: &Path) {
    let output = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(["ls-files", "-z"])
        .output()
        .expect("git starts");
    assert!(
        output.status.success(),
        "git ls-files failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    for raw in output.stdout.split(|&byte| byte == 0) {
        if raw.is_empty() {
            continue;
        }
        let path = std::str::from_utf8(raw).expect("the tracked path is UTF-8");
        let from = source.join(path);
        let Ok(metadata) = fs::symlink_metadata(&from) else {
            continue;
        };
        if !metadata.file_type().is_file() {
            continue;
        }
        let contents = fs::read(&from).expect("the tracked file is read");
        write(destination, path, &contents);
    }
}

/// Returns `content` without the 14 header lines and the empty line after them.
fn strip_header(content: &[u8]) -> &[u8] {
    let mut lines = 0;
    for (index, byte) in content.iter().enumerate() {
        if *byte == b'\n' {
            lines += 1;
            if lines == 15 {
                return &content[index + 1..];
            }
        }
    }
    panic!("the content has fewer than 15 lines");
}

/// The check passes on a copy of this repository and fails after one header is removed
/// (LHD-006.01).
#[test]
fn repository_copy_passes_and_a_removed_header_fails() {
    let repo = temp_repo("repository");
    copy_tracked(repo_root(), &repo);
    add_all(&repo);

    let summary = headers::run(&repo, false).expect("the repository copy passes");
    assert!(summary.contains("license headers: ok ("), "{summary}");

    let path = repo.join("src/v1.rs");
    let content = fs::read(&path).expect("src/v1.rs is read");
    fs::write(&path, strip_header(&content)).expect("src/v1.rs is written");

    let error = headers::run(&repo, false).expect_err("the removed header fails");
    assert!(error.contains("src/v1.rs"), "{error}");
    assert!(error.contains(&render(Style::Slash)), "{error}");
    assert!(!error.contains(&render(Style::Hash)), "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// An untracked owned file without a header does not change the result (LHD-002.01).
#[test]
fn untracked_file_without_a_header_is_ignored() {
    let repo = temp_repo("untracked");
    let mut content = render(Style::Slash).into_bytes();
    content.extend_from_slice(b"\n//! The crate.\n");
    write(&repo, "src/v1.rs", &content);
    add_all(&repo);
    write(&repo, "src/scratch.rs", b"//! no header\n");

    let summary = headers::run(&repo, false).expect("the untracked file is ignored");
    assert!(
        summary.contains("license headers: ok (1 owned files)"),
        "{summary}"
    );
    let _ = fs::remove_dir_all(&repo);
}

/// A tracked symbolic link whose name ends in `.rs` is not a regular file (LHD-002.02).
#[cfg(unix)]
#[test]
fn tracked_symbolic_link_is_ignored() {
    use std::os::unix::fs::symlink;

    let repo = temp_repo("symlink");
    write(&repo, "target.txt", b"no header\n");
    symlink("target.txt", repo.join("link.rs")).expect("the symbolic link is created");
    add_all(&repo);

    let summary = headers::run(&repo, false).expect("the symbolic link is ignored");
    assert!(
        summary.contains("license headers: ok (0 owned files)"),
        "{summary}"
    );
    let _ = fs::remove_dir_all(&repo);
}

/// A third-party file with the copyright line fails the check (LHD-005.01).
#[test]
fn third_party_copyright_line_fails() {
    let repo = temp_repo("third-party");
    write(
        &repo,
        "data/schemas/1.2.3/oscal_complete_schema.json",
        b"{ \"text\": \"Copyright 2026 Always August, LLC\" }\n",
    );
    add_all(&repo);

    let error = headers::run(&repo, false).expect_err("the copyright line fails");
    assert!(
        error.contains("data/schemas/1.2.3/oscal_complete_schema.json"),
        "{error}"
    );
    assert!(error.contains("third-party file contains"), "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// A directory where `git ls-files` fails fails the check (LHD-006.02).
#[test]
fn not_a_git_checkout_fails() {
    let dir = env::temp_dir().join(format!(
        "oscal-bindings-xtask-headers-{}-not-git",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the temporary directory is created");

    let error = headers::run(&dir, false).expect_err("git ls-files fails");
    assert!(error.contains("git ls-files failed"), "{error}");
    let _ = fs::remove_dir_all(&dir);
}

/// The fix mode inserts the headers, leaves the other files alone, and changes nothing on a
/// second run (LHD-008.02, LHD-008.03).
#[test]
fn fix_inserts_headers_and_changes_nothing_else() {
    let repo = temp_repo("fix");
    write(&repo, "src/a.rs", b"//! A.\n");
    write(&repo, "mise.toml", b"[tools]\n");
    write(&repo, ".githooks/pre-commit", b"#!/bin/sh\necho hook\n");
    write(&repo, ".kiro/tool.rs", b"//! excluded\n");
    write(&repo, "data/manifest/1.2.3/names.json", b"{}\n");
    write(&repo, "README.md", b"# readme\n");
    add_all(&repo);

    let excluded = fs::read(repo.join(".kiro/tool.rs")).expect("the excluded file is read");
    let third_party = fs::read(repo.join("data/manifest/1.2.3/names.json"))
        .expect("the third-party file is read");
    let out_of_scope = fs::read(repo.join("README.md")).expect("the README is read");

    let summary = headers::run(&repo, true).expect("the fix run succeeds");
    assert!(summary.contains("inserted src/a.rs"), "{summary}");
    assert!(summary.contains("inserted mise.toml"), "{summary}");
    assert!(
        summary.contains("inserted .githooks/pre-commit"),
        "{summary}"
    );
    assert!(
        summary.contains("license headers: ok (3 owned files, 3 inserted)"),
        "{summary}"
    );

    let check = headers::run(&repo, false).expect("the fixed tree passes");
    assert!(
        check.contains("license headers: ok (3 owned files)"),
        "{check}"
    );

    let tracked: Vec<(String, Vec<u8>)> = [
        "src/a.rs",
        "mise.toml",
        ".githooks/pre-commit",
        ".kiro/tool.rs",
        "data/manifest/1.2.3/names.json",
        "README.md",
    ]
    .iter()
    .map(|path| {
        (
            (*path).to_string(),
            fs::read(repo.join(path)).expect("the fixture file is read"),
        )
    })
    .collect();

    let second = headers::run(&repo, true).expect("the second fix run succeeds");
    assert!(
        second.contains("license headers: ok (3 owned files, 0 inserted)"),
        "{second}"
    );
    for (path, contents) in tracked {
        assert_eq!(
            fs::read(repo.join(&path)).expect("the fixture file is read"),
            contents,
            "the second fix run changed {path}"
        );
    }
    assert_eq!(
        fs::read(repo.join(".kiro/tool.rs")).expect("the excluded file is read"),
        excluded
    );
    assert_eq!(
        fs::read(repo.join("data/manifest/1.2.3/names.json"))
            .expect("the third-party file is read"),
        third_party
    );
    assert_eq!(
        fs::read(repo.join("README.md")).expect("the README is read"),
        out_of_scope
    );
    let _ = fs::remove_dir_all(&repo);
}

/// A changed header is reported, and the fix mode leaves the file unchanged (LHD-008.01).
#[test]
fn altered_header_is_reported_and_left_alone() {
    let repo = temp_repo("altered");
    let altered = render(Style::Slash).replacen("2026", "2025", 1);
    let mut content = altered.into_bytes();
    content.extend_from_slice(b"\n//! The crate.\n");
    write(&repo, "src/v1.rs", &content);
    add_all(&repo);

    let error = headers::run(&repo, true).expect_err("the altered header fails");
    assert!(error.contains("src/v1.rs"), "{error}");
    assert!(
        error.contains("license header differs from the expected header"),
        "{error}"
    );
    assert_eq!(
        fs::read(repo.join("src/v1.rs")).expect("the altered file is read"),
        content
    );
    let _ = fs::remove_dir_all(&repo);
}
