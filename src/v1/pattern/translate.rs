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

//! The translator of XML Schema patterns and I-Regexps to `regex` patterns.
//!
//! [`translate`] reads a pattern of one dialect once, character by character,
//! and writes the pattern of the `regex` crate that gives the same match
//! result. It does not recurse. The caller owns the source text and the
//! returned text. A source outside the grammar of its dialect gives
//! [`PatternError::Syntax`] with the byte offset of the problem, and the
//! caller gets no translated text.

use super::{Dialect, PatternError};

/// The reason of a `)` that has no open group.
pub(super) const UNBALANCED_PARENTHESIS: &str = "unbalanced parenthesis";
/// The reason of an end of the source inside a group.
pub(super) const UNCLOSED_GROUP: &str = "unclosed group";
/// The reason of a quantifier that follows no atom.
pub(super) const QUANTIFIER_WITHOUT_ATOM: &str = "quantifier without an atom";
/// The reason of a malformed range quantifier.
pub(super) const INVALID_QUANTIFIER: &str = "invalid range quantifier";
/// The reason of an unescaped `]`, `{`, `}`, or of a `[` in a class.
pub(super) const UNESCAPED_METACHARACTER: &str = "unescaped metacharacter";
/// The reason of an escape that the dialect does not define.
pub(super) const INVALID_ESCAPE: &str = "invalid escape";
/// The reason of a category escape with no name of RFC 9485.
pub(super) const INVALID_CATEGORY: &str = "invalid category escape";
/// The reason of an end of the source inside a class.
pub(super) const UNCLOSED_CLASS: &str = "unclosed character class";
/// The reason of a class that holds no item.
pub(super) const EMPTY_CLASS: &str = "empty character class";
/// The reason of a `-` that is not a literal or a range operator.
pub(super) const MISPLACED_HYPHEN: &str = "misplaced hyphen in a character class";
/// The reason of a range whose ends are not literals in ascending order.
pub(super) const INVALID_RANGE: &str = "invalid range in a character class";

/// The class of `.`: each character except LF and CR.
const DOT_CLASS: &str = "[^\\x{A}\\x{D}]";
/// The class of `\s` in the schema dialect: TAB, LF, CR and SPACE.
const SPACE_CLASS: &str = "[\\x{9}\\x{A}\\x{D}\\x{20}]";
/// The class of `\S` in the schema dialect: each character but TAB, LF, CR and
/// SPACE.
const NOT_SPACE_CLASS: &str = "[^\\x{9}\\x{A}\\x{D}\\x{20}]";

/// Builds a syntax error with `reason` at the byte `offset` of the source.
fn syntax(offset: usize, reason: &'static str) -> PatternError {
    PatternError::Syntax { offset, reason }
}

/// Appends the literal `character` to `output`.
///
/// An ASCII letter or digit stands for itself. Each other character uses the
/// `\x{H}` form, so the `regex` crate cannot read it as a metacharacter. This
/// also keeps `&&`, `--` and `~~` in a class as literals.
fn push_literal(output: &mut String, character: char) {
    if character.is_ascii_alphanumeric() {
        output.push(character);
    } else {
        // The write cannot fail: a String grows, and fmt writes its text.
        use std::fmt::Write;
        write!(output, "\\x{{{:X}}}", u32::from(character))
            .expect("writing to a String cannot fail");
    }
}

/// Tells whether `name` is a category of RFC 9485 `IsCategory`.
fn is_category(name: &str) -> bool {
    matches!(
        name,
        "L" | "Lu"
            | "Ll"
            | "Lt"
            | "Lm"
            | "Lo"
            | "M"
            | "Mn"
            | "Mc"
            | "Me"
            | "N"
            | "Nd"
            | "Nl"
            | "No"
            | "P"
            | "Pc"
            | "Pd"
            | "Ps"
            | "Pe"
            | "Pi"
            | "Pf"
            | "Po"
            | "Z"
            | "Zs"
            | "Zl"
            | "Zp"
            | "S"
            | "Sm"
            | "Sc"
            | "Sk"
            | "So"
            | "C"
            | "Cc"
            | "Cf"
            | "Cn"
            | "Co"
    )
}

/// Returns the text of `chars[start..=end]`.
fn text(chars: &[(usize, char)], start: usize, end: usize) -> String {
    chars[start..=end]
        .iter()
        .map(|&(_, character)| character)
        .collect()
}

/// Reads the category escape whose `p` or `P` is at `start`.
///
/// `start` points after the reverse solidus. The function returns the text of
/// the whole escape and the index after it. A missing `{` or `}`, or a name
/// that is not an RFC 9485 category, gives [`INVALID_CATEGORY`] at the reverse
/// solidus.
fn category(chars: &[(usize, char)], start: usize) -> Result<(String, usize), PatternError> {
    let backslash = chars[start - 1].0;
    let mut index = start + 1;
    if chars.get(index).map(|&(_, character)| character) != Some('{') {
        return Err(syntax(backslash, INVALID_CATEGORY));
    }
    index += 1;
    let name_start = index;
    while index < chars.len() && chars[index].1 != '}' {
        index += 1;
    }
    if index >= chars.len() {
        return Err(syntax(backslash, INVALID_CATEGORY));
    }
    let name = text(chars, name_start, index - 1);
    if !is_category(&name) {
        return Err(syntax(backslash, INVALID_CATEGORY));
    }
    let mut output = String::new();
    output.push('\\');
    output.push(chars[start].1);
    output.push('{');
    output.push_str(&name);
    output.push('}');
    Ok((output, index + 1))
}

/// Reads the escape that starts at `index`, appends its output, and returns the
/// index after it.
///
/// The escape is a literal, a category or, in the schema dialect, `\s` or
/// `\S`. An escape outside the grammar gives [`INVALID_ESCAPE`] at the
/// reverse solidus, or [`INVALID_CATEGORY`] for a bad category.
fn escape(
    dialect: Dialect,
    chars: &[(usize, char)],
    index: usize,
    output: &mut String,
) -> Result<usize, PatternError> {
    let offset = chars[index].0;
    let Some(&(_, escaped)) = chars.get(index + 1) else {
        return Err(syntax(offset, INVALID_ESCAPE));
    };
    match escaped {
        'n' => push_literal(output, '\n'),
        'r' => push_literal(output, '\r'),
        't' => push_literal(output, '\t'),
        's' if dialect == Dialect::Schema => output.push_str(SPACE_CLASS),
        'S' if dialect == Dialect::Schema => output.push_str(NOT_SPACE_CLASS),
        'p' | 'P' => {
            let (text, next) = category(chars, index + 1)?;
            output.push_str(&text);
            return Ok(next);
        }
        '(' | ')' | '*' | '+' | '-' | '.' | '?' | '[' | '\\' | ']' | '^' | '{' | '|' | '}' => {
            push_literal(output, escaped);
        }
        _ => return Err(syntax(offset, INVALID_ESCAPE)),
    }
    Ok(index + 2)
}

/// Reads the decimal number in `chars[start..end]`, or returns `None` on an
/// overflow of `u32`.
fn decimal(chars: &[(usize, char)], start: usize, end: usize) -> Option<u32> {
    let mut value = 0u32;
    for &(_, character) in &chars[start..end] {
        value = value
            .checked_mul(10)?
            .checked_add(character.to_digit(10)?)?;
    }
    Some(value)
}

/// Reads the range quantifier that starts at the `{` of `start`.
///
/// The caller has already established that an atom precedes the quantifier.
/// The result holds the source text of the quantifier and the index after it.
/// A malformed quantifier, a number above `u32`, and a first bound above the
/// second give [`INVALID_QUANTIFIER`] at the `{`.
fn quantifier(chars: &[(usize, char)], start: usize) -> Result<(String, usize), PatternError> {
    let offset = chars[start].0;
    let invalid = || syntax(offset, INVALID_QUANTIFIER);
    let mut index = start + 1;
    let first_start = index;
    while index < chars.len() && chars[index].1.is_ascii_digit() {
        index += 1;
    }
    if index == first_start {
        return Err(invalid());
    }
    let first = decimal(chars, first_start, index).ok_or_else(invalid)?;
    if index < chars.len() && chars[index].1 == '}' {
        return Ok((text(chars, start, index), index + 1));
    }
    if index >= chars.len() || chars[index].1 != ',' {
        return Err(invalid());
    }
    index += 1;
    let second_start = index;
    while index < chars.len() && chars[index].1.is_ascii_digit() {
        index += 1;
    }
    if index == second_start {
        if index < chars.len() && chars[index].1 == '}' {
            return Ok((text(chars, start, index), index + 1));
        }
        return Err(invalid());
    }
    let second = decimal(chars, second_start, index).ok_or_else(invalid)?;
    if index >= chars.len() || chars[index].1 != '}' || first > second {
        return Err(invalid());
    }
    Ok((text(chars, start, index), index + 1))
}

/// One parsed item of a class.
struct ClassItem {
    /// The text that the `regex` pattern gets.
    text: String,
    /// The literal value, when the item is one literal.
    literal: Option<char>,
    /// Whether the item can be the first end of a range.
    range_start: bool,
}

/// Builds a literal class item.
fn literal_item(character: char, range_start: bool) -> ClassItem {
    let mut text = String::new();
    push_literal(&mut text, character);
    ClassItem {
        text,
        literal: Some(character),
        range_start,
    }
}

/// Builds a class item that is not one literal.
fn set_item(text: String) -> ClassItem {
    ClassItem {
        text,
        literal: None,
        range_start: false,
    }
}

/// Reads the escape of a class item at `index`.
///
/// The escape is a literal, a category or, in the schema dialect, the union
/// of `\s` or the nested class of `\S`. Other escapes give the errors of
/// [`escape`].
fn class_escape(
    dialect: Dialect,
    chars: &[(usize, char)],
    index: usize,
) -> Result<(ClassItem, usize), PatternError> {
    let offset = chars[index].0;
    let Some(&(_, escaped)) = chars.get(index + 1) else {
        return Err(syntax(offset, INVALID_ESCAPE));
    };
    let item = match escaped {
        'n' => literal_item('\n', true),
        'r' => literal_item('\r', true),
        't' => literal_item('\t', true),
        's' if dialect == Dialect::Schema => set_item("\\x{9}\\x{A}\\x{D}\\x{20}".to_string()),
        'S' if dialect == Dialect::Schema => set_item(NOT_SPACE_CLASS.to_string()),
        'p' | 'P' => {
            let (text, next) = category(chars, index + 1)?;
            return Ok((set_item(text), next));
        }
        '(' | ')' | '*' | '+' | '-' | '.' | '?' | '[' | '\\' | ']' | '^' | '{' | '|' | '}' => {
            literal_item(escaped, true)
        }
        _ => return Err(syntax(offset, INVALID_ESCAPE)),
    };
    Ok((item, index + 2))
}

/// Reads the class item that starts at `index`.
///
/// `first` marks the first item after `[` and an optional `^`. A raw `-` is a
/// literal only as the first item or directly before `]`. A `[` gives
/// [`UNESCAPED_METACHARACTER`], and a `-` in another position gives
/// [`MISPLACED_HYPHEN`].
fn class_item(
    dialect: Dialect,
    chars: &[(usize, char)],
    index: usize,
    first: bool,
) -> Result<(ClassItem, usize), PatternError> {
    let (offset, character) = chars[index];
    match character {
        '[' => Err(syntax(offset, UNESCAPED_METACHARACTER)),
        '\\' => class_escape(dialect, chars, index),
        '-' => {
            let last_before_close = chars.get(index + 1).map(|&(_, next)| next) == Some(']');
            if first || last_before_close {
                Ok((literal_item('-', false), index + 1))
            } else {
                Err(syntax(offset, MISPLACED_HYPHEN))
            }
        }
        _ => Ok((literal_item(character, true), index + 1)),
    }
}

/// Reads the class that starts at the `[` of `start` and returns its text and
/// the index after it.
///
/// The caller has not read the `[`. The function reads the optional `^`, at
/// least one item, and the closing `]`. A `-` after an item starts a range only
/// when the item is a literal that can start one, and the end is a literal at
/// or above the start. A class with no item gives [`EMPTY_CLASS`].
fn class(
    dialect: Dialect,
    chars: &[(usize, char)],
    start: usize,
) -> Result<(String, usize), PatternError> {
    let mut output = String::from("[");
    let mut index = start + 1;
    if index < chars.len() && chars[index].1 == '^' {
        output.push('^');
        index += 1;
    }
    if index < chars.len() && chars[index].1 == ']' {
        return Err(syntax(chars[index].0, EMPTY_CLASS));
    }
    let mut first = true;
    loop {
        if index >= chars.len() {
            return Err(syntax(
                chars
                    .last()
                    .map_or(0, |&(offset, character)| offset + character.len_utf8()),
                UNCLOSED_CLASS,
            ));
        }
        if chars[index].1 == ']' {
            output.push(']');
            return Ok((output, index + 1));
        }
        let (item, next) = class_item(dialect, chars, index, first)?;
        index = next;
        if index < chars.len() && chars[index].1 == '-' {
            let hyphen = chars[index].0;
            match chars.get(index + 1).map(|&(_, character)| character) {
                None | Some(']') => {
                    output.push_str(&item.text);
                    push_literal(&mut output, '-');
                    index += 1;
                    first = false;
                    continue;
                }
                Some(_) => {
                    if !item.range_start {
                        return Err(syntax(hyphen, MISPLACED_HYPHEN));
                    }
                    let (end_item, after_end) = class_item(dialect, chars, index + 1, false)?;
                    let (Some(start_character), Some(end_character)) =
                        (item.literal, end_item.literal)
                    else {
                        return Err(syntax(hyphen, INVALID_RANGE));
                    };
                    if start_character > end_character {
                        return Err(syntax(hyphen, INVALID_RANGE));
                    }
                    output.push_str(&item.text);
                    output.push('-');
                    output.push_str(&end_item.text);
                    index = after_end;
                    first = false;
                    continue;
                }
            }
        }
        output.push_str(&item.text);
        first = false;
    }
}

/// Translates `source` of `dialect` to a pattern of the `regex` crate.
///
/// The two dialects share the grammar of RFC 9485. The schema dialect adds
/// `\s`, `\S`, and the anchors `^` and `$`. An I-Regexp gets `\A(?:` and
/// `)\z` around its body, so it matches the full value. A schema pattern
/// stays a search, and its own anchors give it the same result. The function
/// reads the source once and does not recurse. On success the caller owns the
/// returned text. On failure the error holds the byte offset of the problem
/// in the source.
pub(super) fn translate(dialect: Dialect, source: &str) -> Result<String, PatternError> {
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let mut output = String::new();
    let mut groups = 0usize;
    let mut atom = false;
    let mut index = 0usize;
    while index < chars.len() {
        let (offset, character) = chars[index];
        match character {
            '(' => {
                output.push_str("(?:");
                groups += 1;
                atom = false;
                index += 1;
            }
            ')' => {
                if groups == 0 {
                    return Err(syntax(offset, UNBALANCED_PARENTHESIS));
                }
                groups -= 1;
                output.push(')');
                atom = true;
                index += 1;
            }
            '|' => {
                output.push('|');
                atom = false;
                index += 1;
            }
            '*' | '+' | '?' => {
                if !atom {
                    return Err(syntax(offset, QUANTIFIER_WITHOUT_ATOM));
                }
                output.push(character);
                atom = false;
                index += 1;
            }
            '{' => {
                if !atom {
                    return Err(syntax(offset, QUANTIFIER_WITHOUT_ATOM));
                }
                let (text, next) = quantifier(&chars, index)?;
                output.push_str(&text);
                atom = false;
                index = next;
            }
            '.' => {
                output.push_str(DOT_CLASS);
                atom = true;
                index += 1;
            }
            '[' => {
                let (text, next) = class(dialect, &chars, index)?;
                output.push_str(&text);
                atom = true;
                index = next;
            }
            '\\' => {
                index = escape(dialect, &chars, index, &mut output)?;
                atom = true;
            }
            '^' => {
                if dialect == Dialect::Schema {
                    output.push_str("\\A");
                    atom = false;
                } else {
                    push_literal(&mut output, '^');
                    atom = true;
                }
                index += 1;
            }
            '$' => {
                if dialect == Dialect::Schema {
                    output.push_str("\\z");
                    atom = false;
                } else {
                    push_literal(&mut output, '$');
                    atom = true;
                }
                index += 1;
            }
            ']' | '}' => return Err(syntax(offset, UNESCAPED_METACHARACTER)),
            _ => {
                push_literal(&mut output, character);
                atom = true;
                index += 1;
            }
        }
    }
    if groups > 0 {
        return Err(syntax(source.len(), UNCLOSED_GROUP));
    }
    if dialect == Dialect::IRegexp {
        Ok(format!("\\A(?:{output})\\z"))
    } else {
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schema escapes of `\s`, `\S` and `.` become explicit classes.
    #[test]
    fn schema_escapes_map_to_explicit_classes() {
        assert_eq!(
            translate(Dialect::Schema, r"^\s\S.$").unwrap(),
            r"\A[\x{9}\x{A}\x{D}\x{20}][^\x{9}\x{A}\x{D}\x{20}][^\x{A}\x{D}]\z"
        );
    }

    /// An I-Regexp matches the full value, and its anchors are literals.
    #[test]
    fn i_regexp_matches_the_full_value_and_keeps_anchors_as_literals() {
        assert_eq!(
            translate(Dialect::IRegexp, "^a$").unwrap(),
            r"\A(?:\x{5E}a\x{24})\z"
        );
    }

    /// Each group is a non-capturing group of the `regex` crate.
    #[test]
    fn groups_do_not_capture() {
        assert_eq!(
            translate(Dialect::IRegexp, "(a|b)+").unwrap(),
            r"\A(?:(?:a|b)+)\z"
        );
    }

    /// The items of a class keep their meaning and their order.
    #[test]
    fn class_items_are_escaped() {
        assert_eq!(
            translate(Dialect::Schema, r"[&\s\S\p{L}a-z-]").unwrap(),
            r"[\x{26}\x{9}\x{A}\x{D}\x{20}[^\x{9}\x{A}\x{D}\x{20}]\p{L}a-z\x{2D}]"
        );
    }

    /// A range quantifier keeps its bounds.
    #[test]
    fn range_quantifiers_are_kept() {
        assert_eq!(
            translate(Dialect::IRegexp, "a{2}b{1,}c{0,3}d?").unwrap(),
            r"\A(?:a{2}b{1,}c{0,3}d?)\z"
        );
    }

    /// Each malformed construct gives its reason and its byte offset.
    #[test]
    fn syntax_errors_give_the_offset_and_the_reason() {
        let cases = [
            (Dialect::IRegexp, "a**", 2, QUANTIFIER_WITHOUT_ATOM),
            (Dialect::IRegexp, "a*?", 2, QUANTIFIER_WITHOUT_ATOM),
            (Dialect::IRegexp, "(?:a)", 1, QUANTIFIER_WITHOUT_ATOM),
            (Dialect::IRegexp, "{2}", 0, QUANTIFIER_WITHOUT_ATOM),
            (Dialect::Schema, "^*", 1, QUANTIFIER_WITHOUT_ATOM),
            (Dialect::IRegexp, "(a", 2, UNCLOSED_GROUP),
            (Dialect::IRegexp, "a)", 1, UNBALANCED_PARENTHESIS),
            (Dialect::IRegexp, "a{3,1}", 1, INVALID_QUANTIFIER),
            (Dialect::IRegexp, "a{", 1, INVALID_QUANTIFIER),
            (Dialect::IRegexp, "a{,2}", 1, INVALID_QUANTIFIER),
            (Dialect::IRegexp, "a{99999999999}", 1, INVALID_QUANTIFIER),
            (Dialect::IRegexp, "a{1,99999999999}", 1, INVALID_QUANTIFIER),
            (Dialect::IRegexp, "a}", 1, UNESCAPED_METACHARACTER),
            (Dialect::IRegexp, "a]", 1, UNESCAPED_METACHARACTER),
            (Dialect::IRegexp, "[[a]]", 1, UNESCAPED_METACHARACTER),
            (Dialect::IRegexp, r"\s", 0, INVALID_ESCAPE),
            (Dialect::IRegexp, r"\S", 0, INVALID_ESCAPE),
            (Dialect::IRegexp, r"\d", 0, INVALID_ESCAPE),
            (Dialect::IRegexp, r"\w", 0, INVALID_ESCAPE),
            (Dialect::Schema, r"\d", 0, INVALID_ESCAPE),
            (Dialect::Schema, r"\w", 0, INVALID_ESCAPE),
            (Dialect::IRegexp, r"\b", 0, INVALID_ESCAPE),
            (Dialect::IRegexp, "a\\", 1, INVALID_ESCAPE),
            (Dialect::IRegexp, r"\p{Xx}", 0, INVALID_CATEGORY),
            (Dialect::Schema, r"\p{IsBasicLatin}", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, r"\p{L", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, r"\p", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, r"\pL", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, r"\p{}", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, r"\P{L", 0, INVALID_CATEGORY),
            (Dialect::IRegexp, "[a", 2, UNCLOSED_CLASS),
            (Dialect::IRegexp, "[a-", 3, UNCLOSED_CLASS),
            (Dialect::IRegexp, "[a\\", 2, INVALID_ESCAPE),
            (Dialect::IRegexp, r"[\d]", 1, INVALID_ESCAPE),
            (Dialect::IRegexp, "[]", 1, EMPTY_CLASS),
            (Dialect::IRegexp, "[^]", 2, EMPTY_CLASS),
            (Dialect::IRegexp, "[a-b-c]", 4, MISPLACED_HYPHEN),
            (Dialect::IRegexp, "[--a]", 2, MISPLACED_HYPHEN),
            (Dialect::Schema, "[a-z-[aeiou]]", 4, MISPLACED_HYPHEN),
            (Dialect::IRegexp, r"[\p{L}-a]", 6, MISPLACED_HYPHEN),
            (Dialect::IRegexp, "[b-a]", 2, INVALID_RANGE),
            (Dialect::IRegexp, r"[a-\p{L}]", 2, INVALID_RANGE),
        ];
        for (dialect, source, offset, reason) in cases {
            assert_eq!(
                translate(dialect, source),
                Err(PatternError::Syntax { offset, reason }),
                "{dialect:?} {source:?}"
            );
        }
    }

    /// Each literal escape keeps its character in both dialects and in both
    /// positions.
    #[test]
    fn literal_escapes_map_to_literals() {
        let cases = [
            ("n", "A"),
            ("r", "D"),
            ("t", "9"),
            ("(", "28"),
            (")", "29"),
            ("*", "2A"),
            ("+", "2B"),
            ("-", "2D"),
            (".", "2E"),
            ("?", "3F"),
            ("[", "5B"),
            ("\\", "5C"),
            ("]", "5D"),
            ("^", "5E"),
            ("{", "7B"),
            ("|", "7C"),
            ("}", "7D"),
        ];
        for (escaped, hex) in cases {
            let source = format!("\\{escaped}");
            let literal = format!("\\x{{{hex}}}");
            assert_eq!(
                translate(Dialect::Schema, &source).unwrap(),
                literal,
                "{source:?}"
            );
            assert_eq!(
                translate(Dialect::IRegexp, &source).unwrap(),
                format!("\\A(?:{literal})\\z"),
                "{source:?}"
            );

            let class_source = format!("[{source}]");
            let class = format!("[{literal}]");
            assert_eq!(
                translate(Dialect::Schema, &class_source).unwrap(),
                class,
                "{class_source:?}"
            );
            assert_eq!(
                translate(Dialect::IRegexp, &class_source).unwrap(),
                format!("\\A(?:{class})\\z"),
                "{class_source:?}"
            );
        }
    }

    /// A literal outside ASCII letters and digits uses its code point.
    #[test]
    fn non_ascii_literals_use_code_point_escapes() {
        assert_eq!(
            translate(Dialect::Schema, "é中").unwrap(),
            r"\x{E9}\x{4E2D}"
        );
        assert_eq!(
            translate(Dialect::IRegexp, "é中").unwrap(),
            r"\A(?:\x{E9}\x{4E2D})\z"
        );
        assert_eq!(
            translate(Dialect::Schema, "[é中]").unwrap(),
            r"[\x{E9}\x{4E2D}]"
        );
        assert_eq!(
            translate(Dialect::IRegexp, "[é中]").unwrap(),
            r"\A(?:[\x{E9}\x{4E2D}])\z"
        );
    }

    /// The character `&` is a literal only without an escape.
    #[test]
    fn unsupported_ampersand_escape_is_rejected() {
        for dialect in [Dialect::Schema, Dialect::IRegexp] {
            assert_eq!(
                translate(dialect, r"\&"),
                Err(PatternError::Syntax {
                    offset: 0,
                    reason: INVALID_ESCAPE,
                })
            );
            assert_eq!(
                translate(dialect, r"[\&]"),
                Err(PatternError::Syntax {
                    offset: 1,
                    reason: INVALID_ESCAPE,
                })
            );
        }
    }
}
