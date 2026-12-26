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

//! The license header of the owned source files of this repository.
//!
//! The header is the 14-line Apache-2.0 notice of [`COPYRIGHT_LINE`], rendered as `//` line
//! comments for Rust files and as `#` line comments for TOML and shell files. [`classify`] gives
//! each tracked path one class, [`check`] decides whether an owned file starts with its header,
//! and [`fix`] inserts a missing header without touching a file that already carries a header
//! marker.
//!
//! [`run`] reads the tracked paths from `git ls-files` and applies the check or the fix to the
//! regular files below the repository root. It reads no archive and makes no network call. The
//! functions work on bytes, so a file that is not UTF-8 can still be checked and fixed.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::Command;

/// The first line of the license header.
pub const COPYRIGHT_LINE: &str = "Copyright 2026 Always August, LLC";

/// The 14 lines of the header, without the comment marker.
///
/// An empty string is an empty comment line. [`render`] adds the marker and one line feed to
/// each line.
const HEADER_TEXT: [&str; 14] = [
    COPYRIGHT_LINE,
    "SPDX-License-Identifier: Apache-2.0",
    "",
    "Licensed under the Apache License, Version 2.0 (the \"License\");",
    "you may not use this file except in compliance with the License.",
    "You may obtain a copy of the License at",
    "",
    "    http://www.apache.org/licenses/LICENSE-2.0",
    "",
    "Unless required by applicable law or agreed to in writing, software",
    "distributed under the License is distributed on an \"AS IS\" BASIS,",
    "WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.",
    "See the License for the specific language governing permissions and",
    "limitations under the License.",
];

/// The number of leading bytes that [`has_marker`] searches.
const MARKER_WINDOW: usize = 1000;

/// The path prefixes of the NIST-derived third-party files.
pub const THIRD_PARTY: [&str; 2] = ["data/schemas/", "data/manifest/"];

/// The path prefixes of the directories whose files are not owned by this repository.
pub const EXCLUDED_PREFIXES: [&str; 5] = [".claude/", ".kiro/", ".agents/", ".mise/", ".cache/"];

/// The lock files that are not owned by this repository.
pub const EXCLUDED_FILES: [&str; 2] = ["Cargo.lock", "fuzz/Cargo.lock"];

/// The comment style of an owned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// `//` line comments, for Rust files.
    Slash,
    /// `#` line comments, for TOML and shell files.
    Hash,
}

impl Style {
    /// Returns the comment marker of the style.
    fn marker(self) -> &'static str {
        match self {
            Style::Slash => "//",
            Style::Hash => "#",
        }
    }
}

/// The class of one tracked path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// A NIST-derived file below `data/schemas/` or `data/manifest/`.
    ThirdParty,
    /// A file below an excluded directory, or a lock file.
    Excluded,
    /// A source file that this repository owns, with its comment style.
    Owned(Style),
    /// A file that carries no header, such as Markdown, JSON or YAML.
    OutOfScope,
}

/// The result of [`fix`] for one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The file already starts with its header.
    Unchanged,
    /// The file had no header marker, and the returned bytes hold the header.
    Inserted,
    /// The file has a header marker but does not start with the expected header.
    Altered,
}

/// Renders the header of `style`.
///
/// Each line starts with the comment marker, followed by one space and the line when the line is
/// not empty. Each rendered line ends with one line feed.
pub fn render(style: Style) -> String {
    let marker = style.marker();
    let mut text = String::new();
    for line in HEADER_TEXT {
        text.push_str(marker);
        if !line.is_empty() {
            text.push(' ');
            text.push_str(line);
        }
        text.push('\n');
    }
    text
}

/// Splits an interpreter line from the rest of `content`.
///
/// An interpreter line starts with `#!` and has no `[` as its third byte, so a Rust inner
/// attribute such as `#![forbid(unsafe_code)]` stays in the rest. The returned interpreter line
/// includes its line feed. A first line without a line feed is the whole content. When there is
/// no interpreter line, the first slice is empty and the second slice is `content`.
pub fn split_shebang(content: &[u8]) -> (&[u8], &[u8]) {
    let interpreter = content.starts_with(b"#!") && content.get(2) != Some(&b'[');
    if !interpreter {
        return (&[], content);
    }
    match content.iter().position(|&byte| byte == b'\n') {
        Some(end) => content.split_at(end + 1),
        None => (content, &[]),
    }
}

/// Reports whether the first [`MARKER_WINDOW`] bytes of `content` hold a header marker.
///
/// The markers are `copyright` and `spdx-license-identifier`, matched without regard to the case
/// of ASCII letters. The function compares bytes, so it does not require UTF-8.
pub fn has_marker(content: &[u8]) -> bool {
    let window = &content[..content.len().min(MARKER_WINDOW)];
    let lower = window.to_ascii_lowercase();
    contains(&lower, b"copyright") || contains(&lower, b"spdx-license-identifier")
}

/// Reports whether `content` starts with the header of `style`.
///
/// An interpreter line comes first where one exists. The header must be followed by the end of
/// the file or by an empty line. An empty owned file has no header and fails.
pub fn check(content: &[u8], style: Style) -> bool {
    let (_, rest) = split_shebang(content);
    let header = render(style);
    let Some(after) = rest.strip_prefix(header.as_bytes()) else {
        return false;
    };
    after.is_empty() || after.starts_with(b"\n")
}

/// Inserts the header of `style` into `content` when no header marker exists.
///
/// The returned bytes hold the interpreter line where one exists, the header, one empty line and
/// then the original rest of the file. A file with nothing after the interpreter line gets no
/// empty line. A file that passes [`check`] returns its bytes with [`Status::Unchanged`]. A file
/// that has a header marker but fails [`check`] returns its bytes with [`Status::Altered`], so a
/// changed header is never overwritten.
pub fn fix(content: &[u8], style: Style) -> (Vec<u8>, Status) {
    if check(content, style) {
        return (content.to_vec(), Status::Unchanged);
    }
    if has_marker(content) {
        return (content.to_vec(), Status::Altered);
    }
    let (shebang, rest) = split_shebang(content);
    let header = render(style);
    let mut fixed = Vec::with_capacity(shebang.len() + header.len() + rest.len() + 2);
    fixed.extend_from_slice(shebang);
    if !shebang.is_empty() && !shebang.ends_with(b"\n") {
        fixed.push(b'\n');
    }
    fixed.extend_from_slice(header.as_bytes());
    if !rest.is_empty() {
        fixed.push(b'\n');
        fixed.extend_from_slice(rest);
    }
    (fixed, Status::Inserted)
}

/// Gives `path` its class.
///
/// The classes apply in this order: third-party, excluded, owned in the slash style, owned in the
/// hash style, and out of scope. `content` is read only for a path with no extension, because only
/// such a path needs its first line to decide the class. `Path::extension` gives `.gitignore` no
/// extension, so that file is out of scope when it does not start with `#!`.
pub fn classify(path: &str, content: &[u8]) -> Class {
    if THIRD_PARTY.iter().any(|prefix| path.starts_with(prefix)) {
        return Class::ThirdParty;
    }
    if EXCLUDED_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || EXCLUDED_FILES.contains(&path)
    {
        return Class::Excluded;
    }
    match Path::new(path).extension().and_then(OsStr::to_str) {
        Some("rs") => Class::Owned(Style::Slash),
        Some("toml" | "sh") => Class::Owned(Style::Hash),
        None if content.starts_with(b"#!") => Class::Owned(Style::Hash),
        _ => Class::OutOfScope,
    }
}

/// Runs the check or the fix mode below `root`.
///
/// The paths come from `git -C <root> ls-files -z`. A path that is not a regular file is ignored.
/// The function reads no excluded file, and reads an out-of-scope file only when the path has no
/// extension. In check mode a success holds `license headers: ok (<n> owned files)`. In fix mode
/// the success starts with one `inserted <path>` line for each written file and ends with
/// `license headers: ok (<n> owned files, <k> inserted)`. Fix mode writes each file that it can
/// fix even when another file fails.
///
/// The error holds one `<path>: <reason>` line for each failure and then the expected header of
/// each style that a failing owned file uses. A failure of `git ls-files` stops the run and holds
/// the message of git. A path that is not UTF-8, a file that cannot be read, and a file that
/// cannot be written are failures, so a check that cannot run never passes.
pub fn run(root: &Path, fix_mode: bool) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("git ls-files failed in {}: {e}", root.display()))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "git ls-files failed in {}: {}",
            root.display(),
            message.trim_end()
        ));
    }

    let mut failures: Vec<String> = Vec::new();
    let mut failed_styles = [false, false];
    let mut inserted_lines: Vec<String> = Vec::new();
    let mut owned = 0;
    let mut inserted = 0;

    for raw in output.stdout.split(|&byte| byte == 0) {
        if raw.is_empty() {
            continue;
        }
        let path = match std::str::from_utf8(raw) {
            Ok(path) => path,
            Err(_) => {
                let lossy = String::from_utf8_lossy(raw);
                failures.push(format!("{lossy}: the path is not UTF-8"));
                continue;
            }
        };
        let full = root.join(path);
        let metadata = match fs::symlink_metadata(&full) {
            Ok(metadata) => metadata,
            Err(e) => {
                failures.push(format!("{path}: cannot read: {e}"));
                continue;
            }
        };
        if !metadata.file_type().is_file() {
            continue;
        }

        let mut class = classify(path, &[]);
        if class == Class::OutOfScope && Path::new(path).extension().is_none() {
            let Some(content) = read_file(&full, path, &mut failures) else {
                continue;
            };
            class = classify(path, &content);
        }

        match class {
            Class::Excluded | Class::OutOfScope => {}
            Class::ThirdParty => {
                let Some(content) = read_file(&full, path, &mut failures) else {
                    continue;
                };
                if contains(&content, COPYRIGHT_LINE.as_bytes()) {
                    failures.push(format!(
                        "{path}: third-party file contains \"{COPYRIGHT_LINE}\""
                    ));
                }
            }
            Class::Owned(style) => {
                owned += 1;
                let Some(content) = read_file(&full, path, &mut failures) else {
                    record_style(style, &mut failed_styles);
                    continue;
                };
                if fix_mode {
                    let (fixed, status) = fix(&content, style);
                    match status {
                        Status::Unchanged => {}
                        Status::Inserted => {
                            if let Err(e) = fs::write(&full, &fixed) {
                                record_style(style, &mut failed_styles);
                                failures.push(format!("{path}: cannot write: {e}"));
                            } else {
                                inserted += 1;
                                inserted_lines.push(format!("inserted {path}"));
                            }
                        }
                        Status::Altered => {
                            record_style(style, &mut failed_styles);
                            failures.push(format!(
                                "{path}: license header differs from the expected header, or is \
                                 not at the top of the file"
                            ));
                        }
                    }
                } else if !check(&content, style) {
                    record_style(style, &mut failed_styles);
                    failures.push(format!("{path}: {}", failure_reason(&content, style)));
                }
            }
        }
    }

    if !failures.is_empty() {
        let mut message = failures.join("\n");
        for (used, style) in [
            (failed_styles[0], Style::Slash),
            (failed_styles[1], Style::Hash),
        ] {
            if used {
                message.push_str(&format!(
                    "\n\nExpected header for {} comments, followed by an empty line:\n\n{}",
                    style.marker(),
                    render(style)
                ));
            }
        }
        return Err(message);
    }

    if fix_mode {
        let summary = format!("license headers: ok ({owned} owned files, {inserted} inserted)");
        if inserted_lines.is_empty() {
            Ok(summary)
        } else {
            Ok(format!("{}\n{summary}", inserted_lines.join("\n")))
        }
    } else {
        Ok(format!("license headers: ok ({owned} owned files)"))
    }
}

/// Reads an owned or third-party file and records a failure when it cannot be read.
fn read_file(path: &Path, display: &str, failures: &mut Vec<String>) -> Option<Vec<u8>> {
    match fs::read(path) {
        Ok(content) => Some(content),
        Err(e) => {
            failures.push(format!("{display}: cannot read: {e}"));
            None
        }
    }
}

/// Records the style of a failing owned file for the expected header in the error.
fn record_style(style: Style, failed_styles: &mut [bool; 2]) {
    match style {
        Style::Slash => failed_styles[0] = true,
        Style::Hash => failed_styles[1] = true,
    }
}

/// Returns the reason that an owned file fails the check.
fn failure_reason(content: &[u8], style: Style) -> &'static str {
    if !has_marker(content) {
        return "missing license header";
    }
    let (_, rest) = split_shebang(content);
    if rest.starts_with(render(style).as_bytes()) {
        "the line after the license header must be empty"
    } else {
        "license header differs from the expected header, or is not at the top of the file"
    }
}

/// Reports whether `haystack` holds `needle`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[cfg(test)]
mod tests;
