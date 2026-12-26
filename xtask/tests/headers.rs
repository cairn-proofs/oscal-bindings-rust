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

/// Creates an empty temporary directory that is unique to `name`.
fn temp_dir(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!(
        "oscal-bindings-xtask-headers-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the temporary directory is created");
    dir
}

/// Creates an empty temporary Git repository that is unique to `name`.
fn temp_repo(name: &str) -> PathBuf {
    let root = temp_dir(name);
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
    content
        .splitn(16, |&byte| byte == b'\n')
        .nth(15)
        .expect("the content has fewer than 15 lines")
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
    let dir = temp_dir("not-git");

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

    let untouched = [
        ".kiro/tool.rs",
        "data/manifest/1.2.3/names.json",
        "README.md",
    ];
    let before: Vec<Vec<u8>> = untouched
        .iter()
        .map(|path| fs::read(repo.join(path)).expect("the fixture file is read"))
        .collect();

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

    for (path, contents) in untouched.into_iter().zip(before) {
        assert_eq!(
            fs::read(repo.join(path)).expect("the fixture file is read"),
            contents,
            "the fix run changed {path}"
        );
    }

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

/// A tracked file that cannot be read fails the check. An unreadable excluded file is not read
/// and gives no failure (LHD-006, design decision 3).
#[cfg(unix)]
#[test]
fn tracked_file_that_cannot_be_read_fails() {
    use std::os::unix::fs::PermissionsExt;

    let repo = temp_repo("unreadable");
    write(&repo, "src/a.rs", b"//! A.\n");
    write(&repo, "data/schemas/x.json", b"{}\n");
    write(&repo, "script", b"#!/bin/sh\necho hi\n");
    write(&repo, ".kiro/excluded.rs", b"//! excluded\n");
    write(&repo, "deleted.rs", b"//! deleted\n");
    add_all(&repo);
    fs::remove_file(repo.join("deleted.rs")).expect("the tracked file is removed");

    let locked = [
        "src/a.rs",
        "data/schemas/x.json",
        "script",
        ".kiro/excluded.rs",
    ];
    for path in locked {
        let mut permissions = fs::metadata(repo.join(path))
            .expect("the metadata is read")
            .permissions();
        permissions.set_mode(0o000);
        fs::set_permissions(repo.join(path), permissions).expect("the mode is set");
    }
    if fs::read(repo.join("src/a.rs")).is_ok() {
        // A privileged user can read a file with mode 000. The test needs a real read failure.
        for path in locked {
            let mut permissions = fs::metadata(repo.join(path))
                .expect("the metadata is read")
                .permissions();
            permissions.set_mode(0o644);
            fs::set_permissions(repo.join(path), permissions).expect("the mode is restored");
        }
        let _ = fs::remove_dir_all(&repo);
        return;
    }

    let error = headers::run(&repo, false).expect_err("the unreadable files fail");
    for path in ["src/a.rs", "data/schemas/x.json", "script", "deleted.rs"] {
        assert!(error.contains(path), "{path} is missing from: {error}");
    }
    assert!(error.contains("cannot read"), "{error}");
    assert!(!error.contains(".kiro/excluded.rs"), "{error}");
    assert!(error.contains(&render(Style::Slash)), "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// A file that the fix mode cannot write is named, and the fix exits 1 with the bytes unchanged
/// (design decision 3).
#[cfg(unix)]
#[test]
fn fix_write_failure_is_reported() {
    use std::os::unix::fs::PermissionsExt;

    let repo = temp_repo("write-failure");
    write(&repo, "src/a.rs", b"//! A.\n");
    add_all(&repo);
    let path = repo.join("src/a.rs");
    let mut permissions = fs::metadata(&path)
        .expect("the metadata is read")
        .permissions();
    permissions.set_mode(0o444);
    fs::set_permissions(&path, permissions).expect("the mode is set");
    if fs::OpenOptions::new().write(true).open(&path).is_ok() {
        // A privileged user can write a file with mode 444. The test needs a real write failure.
        let mut permissions = fs::metadata(&path)
            .expect("the metadata is read")
            .permissions();
        permissions.set_mode(0o644);
        fs::set_permissions(&path, permissions).expect("the mode is restored");
        let _ = fs::remove_dir_all(&repo);
        return;
    }

    let error = headers::run(&repo, true).expect_err("the write failure fails the fix run");
    assert!(error.contains("src/a.rs"), "{error}");
    assert!(error.contains("cannot write"), "{error}");
    assert_eq!(
        fs::read(&path).expect("the file is read"),
        b"//! A.\n",
        "the fix run changed a file that it cannot write"
    );

    let mut permissions = fs::metadata(&path)
        .expect("the metadata is read")
        .permissions();
    permissions.set_mode(0o644);
    fs::set_permissions(&path, permissions).expect("the mode is restored");
    let _ = fs::remove_dir_all(&repo);
}

/// A tracked path that is not UTF-8 fails the check (design decision 3).
#[cfg(unix)]
#[test]
fn non_utf8_tracked_path_fails() {
    use std::ffi::OsString;
    use std::io::Write;
    use std::os::unix::ffi::OsStringExt;
    use std::process::Stdio;

    let repo = temp_repo("non-utf8-path");
    // APFS does not accept a file name that is not UTF-8, so the path goes into the index through
    // the Git plumbing. `git ls-files -z` then lists the path as its raw bytes.
    let mut child = Command::new("git")
        .args(["hash-object", "-w", "--stdin"])
        .current_dir(&repo)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git starts");
    child
        .stdin
        .take()
        .expect("git reads standard input")
        .write_all(b"//! No header.\n")
        .expect("the blob is written");
    let output = child.wait_with_output().expect("git finishes");
    assert!(
        output.status.success(),
        "git hash-object failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let blob = String::from_utf8(output.stdout)
        .expect("the object id is ASCII")
        .trim()
        .to_string();

    let mut entry = format!("100644,{blob},").into_bytes();
    entry.extend_from_slice(b"src/bad-\xff.rs");
    let status = Command::new("git")
        .arg("update-index")
        .arg("--add")
        .arg("--cacheinfo")
        .arg(OsString::from_vec(entry))
        .current_dir(&repo)
        .status()
        .expect("git starts");
    assert!(status.success(), "git update-index failed for {blob}");

    let error = headers::run(&repo, false).expect_err("the non-UTF-8 path fails");
    assert!(error.contains("the path is not UTF-8"), "{error}");
    assert!(error.contains("src/bad-"), "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// Non-UTF-8 file content is read as bytes: a header before it passes, and the fix mode keeps the
/// bytes (design decision 1).
#[test]
fn non_utf8_file_content_is_checked_and_fixed() {
    let repo = temp_repo("non-utf8-content");
    let body = b"\xff\xfe\x00binary\n";
    let mut content = render(Style::Slash).into_bytes();
    content.push(b'\n');
    content.extend_from_slice(body);
    write(&repo, "src/a.rs", &content);
    add_all(&repo);

    let summary = headers::run(&repo, false).expect("the non-UTF-8 content is read as bytes");
    assert!(
        summary.contains("license headers: ok (1 owned files)"),
        "{summary}"
    );

    write(&repo, "src/b.rs", body);
    add_all(&repo);
    let error = headers::run(&repo, false).expect_err("the missing header fails");
    assert!(error.contains("src/b.rs"), "{error}");

    let summary = headers::run(&repo, true).expect("the fix run succeeds");
    assert!(summary.contains("inserted src/b.rs"), "{summary}");
    let fixed = fs::read(repo.join("src/b.rs")).expect("the fixed file is read");
    let mut expected = render(Style::Slash).into_bytes();
    expected.push(b'\n');
    expected.extend_from_slice(body);
    assert_eq!(fixed, expected);

    let check = headers::run(&repo, false).expect("the fixed tree passes");
    assert!(
        check.contains("license headers: ok (2 owned files)"),
        "{check}"
    );
    let _ = fs::remove_dir_all(&repo);
}

/// A failing TOML file gives the hash header and not the slash header (LHD-006).
#[test]
fn hash_failure_prints_only_the_hash_header() {
    let repo = temp_repo("hash-header");
    write(&repo, "mise.toml", b"[tools]\n");
    add_all(&repo);

    let error = headers::run(&repo, false).expect_err("the missing header fails");
    assert!(error.contains("mise.toml"), "{error}");
    assert!(error.contains(&render(Style::Hash)), "{error}");
    assert!(!error.contains(&render(Style::Slash)), "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// Failing Rust and TOML files give both expected headers, slash before hash (LHD-006).
#[test]
fn both_failing_styles_print_both_headers_in_order() {
    let repo = temp_repo("both-headers");
    write(&repo, "src/a.rs", b"//! A.\n");
    write(&repo, "mise.toml", b"[tools]\n");
    add_all(&repo);

    let error = headers::run(&repo, false).expect_err("the missing headers fail");
    let slash = render(Style::Slash);
    let hash = render(Style::Hash);
    let slash_at = error
        .find(&slash)
        .expect("the slash header is in the error");
    let hash_at = error.find(&hash).expect("the hash header is in the error");
    assert!(slash_at < hash_at, "{error}");
    let _ = fs::remove_dir_all(&repo);
}

/// The failure lines name a missing header and a header with no empty line after it
/// (LHD-004.03, LHD-004.05, design decision 2).
#[test]
fn missing_and_misplaced_header_reasons_are_reported() {
    let repo = temp_repo("reasons");
    let mut misplaced = render(Style::Slash).into_bytes();
    misplaced.extend_from_slice(b"//! The crate.\n");
    write(&repo, "src/a.rs", &misplaced);
    write(&repo, "mise.toml", b"[package]\n");
    add_all(&repo);

    let error = headers::run(&repo, false).expect_err("the two files fail");
    assert!(
        error.contains("src/a.rs: the line after the license header must be empty"),
        "{error}"
    );
    assert!(
        error.contains("mise.toml: missing license header"),
        "{error}"
    );
    let _ = fs::remove_dir_all(&repo);
}

/// A fix run with an altered file still inserts the header into the other owned files, leaves the
/// altered file unchanged, and exits 1 (LHD-008.01, design decision 2).
#[test]
fn fix_with_an_altered_file_still_inserts_other_headers() {
    let repo = temp_repo("fix-partial");
    let mut altered = render(Style::Slash)
        .replacen("2026", "2025", 1)
        .into_bytes();
    altered.extend_from_slice(b"\n//! The crate.\n");
    write(&repo, "src/v1.rs", &altered);
    write(&repo, "mise.toml", b"[tools]\n");
    add_all(&repo);

    let error = headers::run(&repo, true).expect_err("the altered file fails the fix run");
    assert!(
        error.contains("src/v1.rs: license header differs from the expected header"),
        "{error}"
    );
    assert!(error.contains(&render(Style::Slash)), "{error}");
    assert_eq!(
        fs::read(repo.join("src/v1.rs")).expect("the altered file is read"),
        altered
    );

    let fixed = fs::read(repo.join("mise.toml")).expect("the fixed file is read");
    assert!(headers::check(&fixed, Style::Hash));
    assert!(fixed.starts_with(render(Style::Hash).as_bytes()));
    let _ = fs::remove_dir_all(&repo);
}

/// An ignored owned file without a header does not change the result (LHD-002).
#[test]
fn git_ignored_file_without_a_header_is_ignored() {
    let repo = temp_repo("ignored");
    write(&repo, ".gitignore", b"scratch.rs\n");
    let mut content = render(Style::Slash).into_bytes();
    content.extend_from_slice(b"\n//! The crate.\n");
    write(&repo, "src/v1.rs", &content);
    write(&repo, "src/scratch.rs", b"//! No header.\n");
    add_all(&repo);

    let summary = headers::run(&repo, false).expect("the ignored file is not tracked");
    assert!(
        summary.contains("license headers: ok (1 owned files)"),
        "{summary}"
    );
    let _ = fs::remove_dir_all(&repo);
}

/// The CI workflow runs the header check on pull requests and pushes to `main`, and the mise task
/// runs `cargo xtask headers` (LHD-010.01).
#[test]
fn ci_workflow_runs_the_header_check() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml"))
        .expect("the CI workflow is read");
    assert!(workflow.contains("pull_request:"), "{workflow}");
    assert!(workflow.contains("branches: [main]"), "{workflow}");
    assert!(workflow.contains("mise run headers"), "{workflow}");

    let mise = fs::read_to_string(repo_root().join("mise.toml")).expect("mise.toml is read");
    assert!(mise.contains("[tasks.headers]"), "{mise}");
    assert!(mise.contains("run = \"cargo xtask headers\""), "{mise}");
}
