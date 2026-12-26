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

//! The behavior tests and the archive tests of the pattern module.
//!
//! The behavior tests use literal patterns and need no archive. The archive
//! tests read the pinned archive through `xtask::pinned_archive`, which
//! verifies it against `pin.sha256`. A missing archive is a failure, never a
//! skip. The tests do not cite PRS-007 or its scenarios: PRS-007 stays
//! `not-implemented` until the parse and serialize operations exist.

use super::{Cache, Dialect, Pattern, PatternError, SIZE_LIMIT};

/// Opens the pinned archive, or stops the test with the reader message.
pub(crate) fn pinned_archive() -> xtask::Archive {
    xtask::pinned_archive(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|message| panic!("{message}"))
}

/// Reads and parses `path` of the archive.
pub(crate) fn archive_value(archive: &xtask::Archive, path: &str) -> crate::v1::json::Value {
    let bytes = archive
        .file(path)
        .unwrap_or_else(|| panic!("the archive has no {path}"));
    crate::v1::json::read(bytes).unwrap_or_else(|error| panic!("{path} is not JSON: {error}"))
}

/// Returns the value of the member `name` of an object.
pub(crate) fn member<'a>(
    value: &'a crate::v1::json::Value,
    name: &str,
) -> Option<&'a crate::v1::json::Value> {
    match value {
        crate::v1::json::Value::Object(members) => members
            .iter()
            .find(|(member, _)| member == name)
            .map(|(_, value)| value),
        _ => None,
    }
}

/// Returns the pattern of `datatype` in the schema.
///
/// The pattern is the direct `pattern` member of the definition, or the first
/// `pattern` member of an item of its `allOf`. The function panics when the
/// definition or the pattern is absent.
pub(crate) fn datatype_pattern(schema: &crate::v1::json::Value, datatype: &str) -> String {
    use crate::v1::json::Value;

    let Some(Value::Object(definitions)) = member(schema, "definitions") else {
        panic!("the schema has no object definitions");
    };
    let Some(definition) = definitions
        .iter()
        .find(|(name, _)| name == datatype)
        .map(|(_, value)| value)
    else {
        panic!("the schema has no definition {datatype}");
    };
    if let Some(Value::String(pattern)) = member(definition, "pattern") {
        return pattern.clone();
    }
    if let Some(Value::Array(items)) = member(definition, "allOf") {
        for item in items {
            if let Some(Value::String(pattern)) = member(item, "pattern") {
                return pattern.clone();
            }
        }
    }
    panic!("the definition {datatype} has no pattern");
}

/// Collects the string `pattern` members of one definition, including the
/// items of its `allOf`.
fn collect_patterns(value: &crate::v1::json::Value, patterns: &mut Vec<String>) {
    use crate::v1::json::Value;

    let Value::Object(members) = value else {
        return;
    };
    for (name, member) in members {
        match (name.as_str(), member) {
            ("pattern", Value::String(pattern)) => patterns.push(pattern.clone()),
            ("allOf", Value::Array(items)) => {
                for item in items {
                    collect_patterns(item, patterns);
                }
            }
            _ => {}
        }
    }
}

/// Returns each string `pattern` member of the schema definitions.
fn schema_patterns(schema: &crate::v1::json::Value) -> Vec<String> {
    use crate::v1::json::Value;

    let mut patterns = Vec::new();
    let Some(Value::Object(definitions)) = member(schema, "definitions") else {
        panic!("the schema has no object definitions");
    };
    for (_, definition) in definitions {
        collect_patterns(definition, &mut patterns);
    }
    patterns
}

/// Reads four hexadecimal digits at `start` of a `\u` escape.
fn hex4(bytes: &[u8], start: usize, text: &str) -> u32 {
    let mut value = 0u32;
    for offset in start..start + 4 {
        let digit = match bytes.get(offset) {
            Some(b'0'..=b'9') => u32::from(bytes[offset] - b'0'),
            Some(b'a'..=b'f') => u32::from(bytes[offset] - b'a' + 10),
            Some(b'A'..=b'F') => u32::from(bytes[offset] - b'A' + 10),
            _ => panic!("invalid \\u escape in {text}"),
        };
        value = value * 16 + digit;
    }
    value
}

/// Appends the character of `code` to `value`, or panics when it is not a
/// Unicode scalar value.
fn push_code(value: &mut Vec<u8>, code: u32, text: &str) {
    let character = char::from_u32(code).unwrap_or_else(|| panic!("invalid character in {text}"));
    let mut buffer = [0; 4];
    value.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
}

/// Reads one RFC 9535 string literal at `start` and returns its decoded text
/// and the index after it.
///
/// The function decodes the short escapes, `\/`, `\\`, the escaped quote
/// and `\uXXXX` with surrogate pairs. Any other escape is a panic.
fn rfc9535_string(text: &str, start: usize) -> (String, usize) {
    let bytes = text.as_bytes();
    let quote = *bytes
        .get(start)
        .unwrap_or_else(|| panic!("missing string literal in {text}"));
    assert!(
        matches!(quote, b'\'' | b'"'),
        "expected a string literal in {text}"
    );
    let mut index = start + 1;
    let mut value = Vec::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == quote {
            let string = String::from_utf8(value).expect("the literal is UTF-8");
            return (string, index + 1);
        }
        if byte != b'\\' {
            let character = text[index..].chars().next().expect("a character");
            let mut buffer = [0; 4];
            value.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            index += character.len_utf8();
            continue;
        }
        index += 1;
        let escape = *bytes
            .get(index)
            .unwrap_or_else(|| panic!("unfinished escape in {text}"));
        match escape {
            b'b' => value.push(0x08),
            b'f' => value.push(0x0c),
            b'n' => value.push(b'\n'),
            b'r' => value.push(b'\r'),
            b't' => value.push(b'\t'),
            b'/' => value.push(b'/'),
            b'\\' => value.push(b'\\'),
            b'\'' => value.push(b'\''),
            b'"' => value.push(b'"'),
            b'u' => {
                let first = hex4(bytes, index + 1, text);
                if (0xd800..=0xdbff).contains(&first) {
                    assert_eq!(
                        bytes.get(index + 5),
                        Some(&b'\\'),
                        "missing low surrogate in {text}"
                    );
                    assert_eq!(
                        bytes.get(index + 6),
                        Some(&b'u'),
                        "missing low surrogate in {text}"
                    );
                    let second = hex4(bytes, index + 7, text);
                    assert!(
                        (0xdc00..=0xdfff).contains(&second),
                        "invalid low surrogate in {text}"
                    );
                    let code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                    push_code(&mut value, code, text);
                    index += 10;
                } else {
                    assert!(
                        !(0xdc00..=0xdfff).contains(&first),
                        "lone low surrogate in {text}"
                    );
                    push_code(&mut value, first, text);
                    index += 4;
                }
            }
            _ => panic!("unsupported escape in {text}"),
        }
        index += 1;
    }
    panic!("unclosed string literal in {text}");
}

/// Returns the second argument of each `match(` call in `text`.
///
/// The helper skips the first argument up to the comma outside brackets,
/// parentheses and string literals. Then it skips blanks and reads one RFC
/// 9535 string literal. It panics on a malformed call.
fn match_arguments(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut arguments = Vec::new();
    let mut search_start = 0;
    while let Some(found) = text[search_start..].find("match(") {
        let open = search_start + found + "match(".len() - 1;
        let mut index = open + 1;
        let mut depth = 0usize;
        let mut quote = None;
        while index < bytes.len() {
            let byte = bytes[index];
            if let Some(delimiter) = quote {
                if byte == b'\\' {
                    index += 2;
                    continue;
                }
                if byte == delimiter {
                    quote = None;
                }
                index += 1;
                continue;
            }
            match byte {
                b'\'' | b'"' => {
                    quote = Some(byte);
                    index += 1;
                }
                b'[' | b'(' => {
                    depth += 1;
                    index += 1;
                }
                b']' | b')' => {
                    depth = depth.checked_sub(1).expect("unbalanced query");
                    index += 1;
                }
                b',' if depth == 0 => break,
                _ => index += 1,
            }
        }
        assert!(
            index < bytes.len(),
            "match( has no second argument in {text}"
        );
        index += 1;
        while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\n' | b'\r') {
            index += 1;
        }
        let (argument, next) = rfc9535_string(text, index);
        arguments.push(argument);
        search_start = next;
    }
    arguments
}

/// The token pattern keeps the Unicode categories of its first character and
/// of each following character.
#[test]
fn token_pattern_keeps_the_unicode_categories() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, "schemas/1.2.3/oscal_complete_schema.json");
    let pattern =
        Pattern::new(Dialect::Schema, &datatype_pattern(&schema, "TokenDatatype")).unwrap();
    for value in ["é", "中文", "_x", "a٣", "x.y-z_1"] {
        assert!(pattern.is_match(value), "{value:?}");
    }
    for value in ["1a", "٣a", "-a", "a b", "", "a\n"] {
        assert!(!pattern.is_match(value), "{value:?}");
    }
}

/// The first character of `StringDatatype` is not XML Schema white space, so
/// U+00A0, U+FEFF, U+3000 and U+000B pass.
#[test]
fn leading_character_that_is_not_xml_schema_white_space() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, "schemas/1.2.3/oscal_complete_schema.json");
    let pattern = Pattern::new(
        Dialect::Schema,
        &datatype_pattern(&schema, "StringDatatype"),
    )
    .unwrap();
    for value in ["\u{00A0}a", "\u{FEFF}a", "\u{3000}a", "\u{000B}a"] {
        assert!(pattern.is_match(value), "{value:?}");
    }
    for value in ["\ta", "\na", "\ra", " a"] {
        assert!(!pattern.is_match(value), "{value:?}");
    }
}

/// A line separator is not LF or CR, so `.` matches it inside a value.
#[test]
fn line_separator_inside_a_value() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, "schemas/1.2.3/oscal_complete_schema.json");
    let string = Pattern::new(
        Dialect::Schema,
        &datatype_pattern(&schema, "StringDatatype"),
    )
    .unwrap();
    let email = Pattern::new(
        Dialect::Schema,
        &datatype_pattern(&schema, "EmailAddressDatatype"),
    )
    .unwrap();
    assert!(string.is_match("a\u{2028}b"));
    assert!(string.is_match("a\u{2028}b@example.org"));
    assert!(email.is_match("a\u{2028}b@example.org"));
}

/// A carriage return is excluded from `.` and from `\S`, so the pattern of
/// `StringDatatype` rejects it inside a value.
#[test]
fn carriage_return_inside_a_value() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, "schemas/1.2.3/oscal_complete_schema.json");
    let pattern = Pattern::new(
        Dialect::Schema,
        &datatype_pattern(&schema, "StringDatatype"),
    )
    .unwrap();
    assert!(!pattern.is_match("a\u{000D}b"));
}

/// Each `pattern` keyword of the schema and each `matches` pattern of the
/// manifest compiles.
#[test]
fn schema_and_manifest_patterns_compile() {
    use crate::v1::json::Value;

    let archive = pinned_archive();
    let schema = archive_value(&archive, "schemas/1.2.3/oscal_complete_schema.json");
    let patterns = schema_patterns(&schema);
    assert!(!patterns.is_empty());
    for pattern in &patterns {
        Pattern::new(Dialect::Schema, pattern)
            .unwrap_or_else(|error| panic!("{pattern:?}: {error}"));
    }

    let manifest = archive_value(&archive, "manifest/1.2.3/constraints.json");
    let Some(Value::Array(entries)) = member(&manifest, "entries") else {
        panic!("the manifest has no array entries");
    };
    let mut cache = Cache::default();
    let mut count = 0;
    for entry in entries {
        if !matches!(member(entry, "kind"), Some(Value::String(kind)) if kind == "matches") {
            continue;
        }
        let Some(Value::String(pattern)) = member(entry, "pattern") else {
            panic!("a matches entry has no string pattern");
        };
        cache
            .get(Dialect::IRegexp, pattern)
            .unwrap_or_else(|error| panic!("{pattern:?}: {error}"));
        count += 1;
    }
    assert!(count > 0);
}

/// Each second argument of a `match()` call in the manifest is an I-Regexp.
#[test]
fn manifest_match_patterns_are_i_regexps() {
    use crate::v1::json::Value;

    let archive = pinned_archive();
    let manifest = archive_value(&archive, "manifest/1.2.3/constraints.json");
    let mut occurrences = 0;
    let mut arguments = 0;
    manifest.visit(&mut |_, value| {
        let Value::String(text) = value else {
            return;
        };
        let count = text.matches("match(").count();
        if count == 0 {
            return;
        }
        let found = match_arguments(text);
        assert_eq!(found.len(), count, "{text}");
        for argument in found {
            Pattern::new(Dialect::IRegexp, &argument)
                .unwrap_or_else(|error| panic!("{argument:?}: {error}"));
            arguments += 1;
        }
        occurrences += count;
    });
    assert!(occurrences > 0);
    assert_eq!(arguments, occurrences);
}

/// `\p{L}` and `\p{N}` are the Unicode categories without a flag in the
/// pattern.
#[test]
fn unicode_categories_match_without_a_flag_in_the_pattern() {
    let letters = Pattern::new(Dialect::Schema, r"^\p{L}+$").unwrap();
    assert!(letters.is_match("Ωé中"));
    assert!(!letters.is_match("a1"));

    let numbers = Pattern::new(Dialect::Schema, r"^\p{N}+$").unwrap();
    assert!(numbers.is_match("٣"));
    assert!(numbers.is_match("Ⅻ"));
    assert!(!numbers.is_match("a"));
}

/// `$` matches the end of the string only, never the point before a final LF.
#[test]
fn dollar_does_not_match_before_a_final_line_feed() {
    let schema = Pattern::new(Dialect::Schema, "^a$").unwrap();
    assert!(schema.is_match("a"));
    assert!(!schema.is_match("a\n"));

    let i_regexp = Pattern::new(Dialect::IRegexp, "a").unwrap();
    assert!(i_regexp.is_match("a"));
    assert!(!i_regexp.is_match("a\n"));
}

/// `.` matches each character except LF and CR.
#[test]
fn dot_matches_each_character_except_line_feed_and_carriage_return() {
    let pattern = Pattern::new(Dialect::Schema, "^.$").unwrap();
    for value in ["\u{2028}", "\u{0085}", "\u{0000}", "é"] {
        assert!(pattern.is_match(value), "{value:?}");
    }
    for value in ["\n", "\r"] {
        assert!(!pattern.is_match(value), "{value:?}");
    }
}

/// A schema pattern searches the value, so its anchors decide the match.
#[test]
fn schema_pattern_searches_the_value() {
    assert!(Pattern::new(Dialect::Schema, "b").unwrap().is_match("abc"));
    assert!(!Pattern::new(Dialect::Schema, "^b").unwrap().is_match("abc"));
}

/// An I-Regexp matches the full value.
#[test]
fn i_regexp_matches_the_full_value() {
    let country = Pattern::new(Dialect::IRegexp, "[A-Z]{2}").unwrap();
    assert!(country.is_match("US"));
    assert!(!country.is_match("USA"));

    let reference = Pattern::new(Dialect::IRegexp, "#(.|\n|\r)*").unwrap();
    assert!(reference.is_match("#a\nb\r"));
    assert!(!reference.is_match("x#a"));
}

/// The set operators of the `regex` crate are literals in a class.
#[test]
fn class_set_operators_are_literals() {
    let pattern = Pattern::new(Dialect::IRegexp, "[&&~~a-]+").unwrap();
    assert!(pattern.is_match("&~a-"));
}

/// A compiled program above the size limit gives a compile error.
#[test]
fn size_limit_rejects_a_large_program() {
    assert_eq!(SIZE_LIMIT, 10 * (1 << 20));
    assert!(matches!(
        Pattern::new(Dialect::Schema, r"(\p{L}{100}){100}"),
        Err(PatternError::Compile { .. })
    ));
}

/// `Display` gives the reason and the byte offset of a syntax error.
#[test]
fn error_display_names_the_reason_and_the_offset() {
    let error = Pattern::new(Dialect::IRegexp, "a**").unwrap_err();
    assert_eq!(error.to_string(), "quantifier without an atom at byte 2");
}

/// A cache compiles each source of a dialect once and keeps no error.
#[test]
fn cache_compiles_each_source_once() {
    let mut cache = Cache::default();
    let first = cache.get(Dialect::IRegexp, "[A-Z]{2}").unwrap();
    let second = cache.get(Dialect::IRegexp, "[A-Z]{2}").unwrap();
    let schema = cache.get(Dialect::Schema, "[A-Z]{2}").unwrap();
    assert_eq!(cache.len(), 2);
    assert!(first.is_match("US"));
    assert!(second.is_match("US"));
    assert!(schema.is_match("US"));

    assert!(matches!(
        cache.get(Dialect::IRegexp, "a**"),
        Err(PatternError::Syntax { .. })
    ));
    assert_eq!(cache.len(), 2);
}

/// Each RFC 9485 category compiles in both dialects, with `\p` and `\P`,
/// outside a class and inside a class.
#[test]
fn all_rfc9485_category_escapes_compile() {
    let categories = [
        "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
        "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So",
        "C", "Cc", "Cf", "Cn", "Co",
    ];
    for name in categories {
        for prefix in ["p", "P"] {
            let escape = format!("\\{prefix}{{{name}}}");
            for dialect in [Dialect::Schema, Dialect::IRegexp] {
                Pattern::new(dialect, &escape)
                    .unwrap_or_else(|error| panic!("{dialect:?} {escape:?}: {error}"));
                let class = format!("[{escape}]");
                Pattern::new(dialect, &class)
                    .unwrap_or_else(|error| panic!("{dialect:?} {class:?}: {error}"));
            }
        }
    }
}

/// The examples of `docs/regex.md` use the accepted grammar and give the
/// documented match results.
#[test]
fn documentation_examples_use_supported_syntax() {
    let space = Pattern::new(Dialect::Schema, r"^\s$").unwrap();
    for value in ["\t", "\n", "\r", " "] {
        assert!(space.is_match(value), "{value:?}");
    }
    for value in ["\u{00A0}", "\u{FEFF}", "\u{3000}", "\u{000B}", "a"] {
        assert!(!space.is_match(value), "{value:?}");
    }

    let not_space = Pattern::new(Dialect::Schema, r"^\S$").unwrap();
    for value in ["\u{00A0}", "\u{FEFF}", "\u{3000}", "\u{000B}", "a"] {
        assert!(not_space.is_match(value), "{value:?}");
    }
    for value in ["\t", "\n", "\r", " "] {
        assert!(!not_space.is_match(value), "{value:?}");
    }

    for (source, literal) in [(r"\+", "+"), (r"\.", "."), (r"\-", "-"), ("&", "&")] {
        for dialect in [Dialect::Schema, Dialect::IRegexp] {
            let pattern = Pattern::new(dialect, source).unwrap();
            assert!(pattern.is_match(literal), "{dialect:?} {source:?}");
            assert!(
                !pattern.is_match("not the literal"),
                "{dialect:?} {source:?}"
            );

            let class_source = format!("[{source}]");
            let class = Pattern::new(dialect, &class_source).unwrap();
            assert!(class.is_match(literal), "{dialect:?} {class_source:?}");
            assert!(
                !class.is_match("not the literal"),
                "{dialect:?} {class_source:?}"
            );
        }
    }
}

/// Negation, a hyphen at either end, and a nested class keep their meaning.
#[test]
fn class_negation_hyphens_and_nested_sets() {
    for dialect in [Dialect::Schema, Dialect::IRegexp] {
        let negated = Pattern::new(dialect, "[^a]").unwrap();
        assert!(negated.is_match("b"));
        assert!(!negated.is_match("a"));

        let leading = Pattern::new(dialect, "[-a]").unwrap();
        assert!(leading.is_match("-"));
        assert!(leading.is_match("a"));
        assert!(!leading.is_match("b"));

        let trailing = Pattern::new(dialect, "[a-]").unwrap();
        assert!(trailing.is_match("-"));
        assert!(trailing.is_match("a"));
        assert!(!trailing.is_match("b"));
    }

    let union = Pattern::new(Dialect::Schema, r"[a\S]").unwrap();
    assert!(union.is_match("a"));
    assert!(union.is_match("b"));
    assert!(!union.is_match("\t"));
    assert!(!union.is_match(" "));

    let negated_union = Pattern::new(Dialect::Schema, r"[^a\S]").unwrap();
    assert!(!negated_union.is_match("a"));
    assert!(!negated_union.is_match("b"));
    assert!(negated_union.is_match("\t"));
    assert!(negated_union.is_match(" "));
}

/// A range can use escaped literals as its two endpoints.
#[test]
fn escaped_endpoints_form_a_class_range() {
    for dialect in [Dialect::Schema, Dialect::IRegexp] {
        let pattern = Pattern::new(dialect, r"[\n-\r]").unwrap();
        for value in ["\n", "\u{000B}", "\u{000C}", "\r"] {
            assert!(pattern.is_match(value), "{dialect:?} {value:?}");
        }
        for value in ["\t", "a", ""] {
            assert!(!pattern.is_match(value), "{dialect:?} {value:?}");
        }
    }
}

/// `Display` of a compile error writes the message of the `regex` crate.
#[test]
fn compile_error_display_uses_regex_message() {
    let error = Pattern::new(Dialect::Schema, r"(\p{L}{100}){100}").unwrap_err();
    let PatternError::Compile { message } = &error else {
        panic!("expected a compile error, got {error:?}");
    };
    assert!(!message.is_empty());
    assert!(
        message.contains("Compiled regex exceeds size limit"),
        "{message}"
    );
    assert_eq!(error.to_string().as_str(), message.as_str());
}
