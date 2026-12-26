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

//! The unit tests of the license header module.
//!
//! The property tests use a seeded SplitMix64 generator and no external crate. Each assertion
//! message holds the seed and the case number, so a failing case can be generated again.

use super::*;

/// The seed of each property test.
const SEED: u64 = 0x4c48_4433_3400_0001;

/// The number of generated cases of each property test.
const CASES: usize = 200;

/// The characters of a generated body.
const BODY_ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ #/*\n";

/// A SplitMix64 pseudo-random number generator.
///
/// The generator is local to the tests because the workspace has no random number crate. A fixed
/// seed gives the same cases in each run.
struct SplitMix64(u64);

impl SplitMix64 {
    /// Returns the next 64-bit value and advances the state.
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    /// Returns a value below `upper`, which must not be zero.
    fn below(&mut self, upper: usize) -> usize {
        (self.next_u64() % upper as u64) as usize
    }
}

/// Returns `rest` after the rendered header of `style`.
fn with_header(style: Style, rest: &[u8]) -> Vec<u8> {
    let mut content = render(style).into_bytes();
    content.extend_from_slice(rest);
    content
}

/// Returns a generated body that is empty or ends with a line feed.
///
/// A body that holds a header marker is drawn again, so [`fix`] inserts the header. The alphabet
/// has no `!`, so a body never starts with an interpreter line.
fn body(rng: &mut SplitMix64) -> Vec<u8> {
    loop {
        let len = rng.below(81);
        let mut body = Vec::with_capacity(len + 1);
        for _ in 0..len {
            body.push(BODY_ALPHABET[rng.below(BODY_ALPHABET.len())]);
        }
        if !body.is_empty() && !body.ends_with(b"\n") {
            body.push(b'\n');
        }
        if !has_marker(&body) {
            return body;
        }
    }
}

/// Returns generated text of `min` to `max` characters from the body alphabet without a line feed.
fn line_text(rng: &mut SplitMix64, min: usize, max: usize) -> String {
    let len = min + rng.below(max - min + 1);
    (0..len)
        .map(|_| {
            let index = rng.below(BODY_ALPHABET.len() - 1);
            BODY_ALPHABET[index] as char
        })
        .collect()
}

/// Returns a mutated header of `style` that keeps a header marker.
///
/// The mutation replaces, deletes or inserts one line, or changes, inserts or deletes one
/// character in a line. A mutation that starts with the expected header, or that has no marker,
/// is drawn again so that [`check`] fails and [`fix`] reports [`Status::Altered`].
fn mutated_header(rng: &mut SplitMix64, style: Style) -> String {
    let header = render(style);
    loop {
        let mut lines: Vec<String> = header.split_terminator('\n').map(str::to_string).collect();
        match rng.below(6) {
            0 => {
                let index = rng.below(lines.len());
                lines[index] = line_text(rng, 1, 80);
            }
            1 => {
                let index = rng.below(lines.len());
                lines.remove(index);
            }
            2 => {
                let index = rng.below(lines.len() + 1);
                lines.insert(index, line_text(rng, 1, 80));
            }
            3 => {
                let index = rng.below(lines.len());
                if lines[index].is_empty() {
                    continue;
                }
                let position = rng.below(lines[index].len());
                lines[index].replace_range(position..position + 1, &line_text(rng, 1, 1));
            }
            4 => {
                let index = rng.below(lines.len());
                let position = rng.below(lines[index].len() + 1);
                lines[index].insert_str(position, &line_text(rng, 1, 1));
            }
            _ => {
                let index = rng.below(lines.len());
                if lines[index].is_empty() {
                    continue;
                }
                let position = rng.below(lines[index].len());
                lines[index].remove(position);
            }
        }
        let mutation = format!("{}\n", lines.join("\n"));
        if !mutation.starts_with(&header) && has_marker(mutation.as_bytes()) {
            return mutation;
        }
    }
}

/// The hash style renders the 14 header lines of LHD-001.01.
#[test]
fn hash_style_renders_the_header_text() {
    let expected = concat!(
        "# Copyright 2026 Always August, LLC\n",
        "# SPDX-License-Identifier: Apache-2.0\n",
        "#\n",
        "# Licensed under the Apache License, Version 2.0 (the \"License\");\n",
        "# you may not use this file except in compliance with the License.\n",
        "# You may obtain a copy of the License at\n",
        "#\n",
        "#     http://www.apache.org/licenses/LICENSE-2.0\n",
        "#\n",
        "# Unless required by applicable law or agreed to in writing, software\n",
        "# distributed under the License is distributed on an \"AS IS\" BASIS,\n",
        "# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.\n",
        "# See the License for the specific language governing permissions and\n",
        "# limitations under the License.\n",
    );
    assert_eq!(render(Style::Hash), expected);
    assert_eq!(render(Style::Hash).lines().count(), 14);
}

/// The slash style uses `//` comments and keeps the indented license URL (LHD-001.02).
#[test]
fn slash_style_renders_the_header_text() {
    let rendered = render(Style::Slash);
    let lines: Vec<&str> = rendered.lines().collect();
    assert_eq!(lines.len(), 14);
    assert_eq!(lines[0], "// Copyright 2026 Always August, LLC");
    assert_eq!(lines[2], "//");
    assert_eq!(
        lines[7],
        "//     http://www.apache.org/licenses/LICENSE-2.0"
    );
    assert!(rendered.ends_with("\n"));
}

/// The owned classes cover Rust, TOML, shell and extension-less interpreter files (LHD-003.01).
#[test]
fn classifies_owned_files() {
    assert_eq!(classify("src/v1.rs", b""), Class::Owned(Style::Slash));
    assert_eq!(classify("mise.toml", b""), Class::Owned(Style::Hash));
    assert_eq!(classify("fuzz/Cargo.toml", b""), Class::Owned(Style::Hash));
    assert_eq!(
        classify(".githooks/pre-commit", b"#!/bin/sh\n"),
        Class::Owned(Style::Hash)
    );
}

/// The out-of-scope classes cover Markdown, JSON, YAML, the license and dotfiles (LHD-003.02).
#[test]
fn classifies_out_of_scope_files() {
    assert_eq!(classify("docs/limits.md", b""), Class::OutOfScope);
    assert_eq!(
        classify("openspec/traceability.json", b""),
        Class::OutOfScope
    );
    assert_eq!(classify(".github/workflows/ci.yml", b""), Class::OutOfScope);
    assert_eq!(classify("LICENSE", b""), Class::OutOfScope);
    assert_eq!(classify(".gitignore", b"# comment\n"), Class::OutOfScope);
}

/// The excluded and third-party classes apply before the owned classes (LHD-003.03).
#[test]
fn classifies_excluded_and_third_party_files() {
    assert_eq!(classify(".kiro/tool.rs", b""), Class::Excluded);
    assert_eq!(classify(".cache/x.sh", b""), Class::Excluded);
    assert_eq!(classify("Cargo.lock", b""), Class::Excluded);
    assert_eq!(
        classify("data/schemas/1.2.3/oscal_complete_schema.json", b""),
        Class::ThirdParty
    );
}

/// A header before a `//!` doc comment passes (LHD-004.01).
#[test]
fn check_accepts_a_header_before_a_doc_comment() {
    let content = with_header(Style::Slash, b"\n//! The crate.\n");
    assert!(check(&content, Style::Slash));
}

/// A header after an interpreter line passes (LHD-004.02).
#[test]
fn check_accepts_a_header_after_an_interpreter_line() {
    let mut content = b"#!/bin/sh\n".to_vec();
    content.extend_from_slice(render(Style::Hash).as_bytes());
    content.extend_from_slice(b"\necho hi\n");
    assert!(check(&content, Style::Hash));
}

/// A non-empty line directly after the header fails (LHD-004.03).
#[test]
fn check_rejects_a_header_without_an_empty_line() {
    let content = with_header(Style::Slash, b"//! The crate.\n");
    assert!(!check(&content, Style::Slash));
}

/// A Rust inner attribute before the header fails (LHD-004.04).
#[test]
fn check_rejects_an_inner_attribute_before_the_header() {
    let mut content = b"#![forbid(unsafe_code)]\n".to_vec();
    content.extend_from_slice(render(Style::Slash).as_bytes());
    assert!(!check(&content, Style::Slash));
}

/// A TOML file without a header fails (LHD-004.05).
#[test]
fn check_rejects_a_missing_header() {
    assert!(!check(b"[package]\n", Style::Hash));
}

/// A header with a changed copyright year fails (LHD-004.06).
#[test]
fn check_rejects_a_changed_header() {
    let altered = render(Style::Slash).replacen("2026", "2025", 1);
    assert!(!check(altered.as_bytes(), Style::Slash));
}

/// The fix mode inserts the slash header before a doc comment (LHD-007.01).
#[test]
fn fix_inserts_before_a_doc_comment() {
    let (fixed, status) = fix(b"//! The crate.\n", Style::Slash);
    assert_eq!(status, Status::Inserted);
    assert_eq!(fixed, with_header(Style::Slash, b"\n//! The crate.\n"));
    assert!(check(&fixed, Style::Slash));
}

/// The fix mode inserts the hash header after an interpreter line (LHD-007.02).
#[test]
fn fix_inserts_after_an_interpreter_line() {
    let (fixed, status) = fix(b"#!/bin/sh\necho hi\n", Style::Hash);
    let mut expected = b"#!/bin/sh\n".to_vec();
    expected.extend_from_slice(render(Style::Hash).as_bytes());
    expected.extend_from_slice(b"\necho hi\n");
    assert_eq!(status, Status::Inserted);
    assert_eq!(fixed, expected);
}

/// An empty owned file gets the header and no empty line (LHD-007.03).
#[test]
fn fix_writes_only_the_header_into_an_empty_file() {
    let (fixed, status) = fix(b"", Style::Hash);
    assert_eq!(status, Status::Inserted);
    assert_eq!(fixed, render(Style::Hash).into_bytes());
}

/// An interpreter line without a line feed gets one before the header.
#[test]
fn fix_adds_a_line_feed_to_an_interpreter_line() {
    let (fixed, status) = fix(b"#!/bin/sh", Style::Hash);
    let mut expected = b"#!/bin/sh\n".to_vec();
    expected.extend_from_slice(render(Style::Hash).as_bytes());
    assert_eq!(status, Status::Inserted);
    assert_eq!(fixed, expected);
}

/// A changed header is left alone and reported (LHD-008.01).
#[test]
fn fix_leaves_an_altered_header_alone() {
    let altered = with_header(Style::Slash, b"\n//! The crate.\n");
    let altered = String::from_utf8(altered)
        .expect("the fixture is UTF-8")
        .replacen("2026", "2025", 1)
        .into_bytes();
    let (fixed, status) = fix(&altered, Style::Slash);
    assert_eq!(status, Status::Altered);
    assert_eq!(fixed, altered);
}

/// A file with the expected header is unchanged.
#[test]
fn fix_leaves_a_correct_header_alone() {
    let content = with_header(Style::Slash, b"\n//! The crate.\n");
    let (fixed, status) = fix(&content, Style::Slash);
    assert_eq!(status, Status::Unchanged);
    assert_eq!(fixed, content);
}

/// The marker search ignores ASCII case and stops after the first 1000 bytes.
#[test]
fn marker_ignores_case_and_stops_at_the_window() {
    assert!(has_marker(b"COPYRIGHT 2026"));
    assert!(has_marker(b"Spdx-License-Identifier: Apache-2.0"));
    assert!(!has_marker(b"no marker here"));

    let mut ending = vec![b'a'; MARKER_WINDOW - "copyright".len()];
    ending.extend_from_slice(b"copyright");
    assert_eq!(ending.len(), MARKER_WINDOW);
    assert!(has_marker(&ending));

    let mut starting = vec![b'a'; MARKER_WINDOW];
    starting.extend_from_slice(b"copyright");
    assert!(!has_marker(&starting));
}

/// Every fixed body passes the check and has the expected bytes.
#[test]
fn fix_round_trip() {
    let mut rng = SplitMix64(SEED);
    for case in 0..CASES {
        for style in [Style::Slash, Style::Hash] {
            for shebang in [b"".as_slice(), b"#!/bin/sh\n".as_slice()] {
                let body = body(&mut rng);
                let mut input = shebang.to_vec();
                input.extend_from_slice(&body);
                let (fixed, status) = fix(&input, style);
                assert_eq!(
                    status,
                    Status::Inserted,
                    "seed {SEED} case {case}: status of a body without a marker"
                );
                assert!(
                    check(&fixed, style),
                    "seed {SEED} case {case}: the fixed content fails the check"
                );
                let mut expected = shebang.to_vec();
                expected.extend_from_slice(render(style).as_bytes());
                if !body.is_empty() {
                    expected.push(b'\n');
                    expected.extend_from_slice(&body);
                }
                assert_eq!(
                    fixed, expected,
                    "seed {SEED} case {case}: the fixed content differs"
                );
            }
        }
    }
}

/// A second fix run changes no byte.
#[test]
fn fix_is_idempotent() {
    let mut rng = SplitMix64(SEED);
    for case in 0..CASES {
        for style in [Style::Slash, Style::Hash] {
            for shebang in [b"".as_slice(), b"#!/bin/sh\n".as_slice()] {
                let body = body(&mut rng);
                let mut input = shebang.to_vec();
                input.extend_from_slice(&body);
                let (once, _) = fix(&input, style);
                let (twice, status) = fix(&once, style);
                assert_eq!(
                    status,
                    Status::Unchanged,
                    "seed {SEED} case {case}: the second run reports a change"
                );
                assert_eq!(
                    twice, once,
                    "seed {SEED} case {case}: the second run changes the content"
                );
            }
        }
    }
}

/// A header with one mutated line fails the check and the fix mode leaves it alone.
#[test]
fn altered_header_is_rejected() {
    let mut rng = SplitMix64(SEED);
    for case in 0..CASES {
        for style in [Style::Slash, Style::Hash] {
            let body = body(&mut rng);
            let mutation = mutated_header(&mut rng, style);
            let mut content = mutation.into_bytes();
            content.push(b'\n');
            content.extend_from_slice(&body);
            assert!(
                !check(&content, style),
                "seed {SEED} case {case}: an altered header passes the check"
            );
            let (fixed, status) = fix(&content, style);
            assert_eq!(
                status,
                Status::Altered,
                "seed {SEED} case {case}: the altered header is not reported"
            );
            assert_eq!(
                fixed, content,
                "seed {SEED} case {case}: the fix mode changes an altered header"
            );
        }
    }
}

/// Shell files and extension-less interpreter files use the hash style, and an extension-less
/// file with no interpreter line is out of scope (LHD-003.01, LHD-003.02).
#[test]
fn classifies_shell_and_extensionless_files() {
    assert_eq!(classify("script.sh", b""), Class::Owned(Style::Hash));
    assert_eq!(
        classify("script", b"#!/bin/sh\n"),
        Class::Owned(Style::Hash)
    );
    assert_eq!(classify("Makefile", b"all:\n"), Class::OutOfScope);
}

/// An empty owned file has no header, and a file with only the header passes, because the header
/// is followed by the end of the file (LHD-004).
#[test]
fn check_handles_an_empty_file_and_a_header_at_end_of_file() {
    assert!(!check(b"", Style::Hash));
    assert!(check(render(Style::Hash).as_bytes(), Style::Hash));
    assert!(check(render(Style::Slash).as_bytes(), Style::Slash));
}

/// A file with a marker that is not the expected header is left alone (LHD-008.01).
#[test]
fn fix_leaves_a_file_with_a_non_header_marker_alone() {
    let content = b"//! The crate.\n\n// Copyright 2025 Someone else\n".to_vec();
    let (fixed, status) = fix(&content, Style::Slash);
    assert_eq!(status, Status::Altered);
    assert_eq!(fixed, content);
}

/// The byte functions accept content that is not UTF-8, and `fix` keeps the original bytes after
/// the header (design decision 1, LHD-007).
#[test]
fn check_and_fix_accept_non_utf8_content() {
    let body = b"\xff\xfe\x00binary\n";
    let mut content = render(Style::Slash).into_bytes();
    content.push(b'\n');
    content.extend_from_slice(body);
    assert!(check(&content, Style::Slash));

    let (fixed, status) = fix(body, Style::Slash);
    assert_eq!(status, Status::Inserted);
    assert!(check(&fixed, Style::Slash));
    assert!(fixed.ends_with(body));
}
