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

//! The canonical JSON form of RFC 8785 for the JSON tree.
//!
//! [`canonical_form`] applies the datetime normalization of
//! `docs/canonical-json.md` of the pinned archive, then writes the tree with
//! the JSON Canonicalization Scheme. The caller parses the input with
//! [`read`](super::read) first. The function does not copy the tree, and it
//! returns text that is UTF-8 by construction.

use std::fmt::{self, Write as _};

use super::{Location, Step, Value};

/// The object member names whose string values are datetimes.
///
/// The order is the order of the list in `docs/canonical-json.md` of the
/// pinned archive. A value is a datetime only when it is a string and the
/// member has one of these names.
pub(crate) const DATETIME_KEYS: [&str; 8] = [
    "collected",
    "date",
    "deadline",
    "end",
    "expires",
    "last-modified",
    "published",
    "start",
];

/// A failure to write the canonical form of a JSON tree.
///
/// This error is crate-private because no contract requirement defines a
/// public canonicalization operation. A later caller maps the failure to the
/// error category of its own operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CanonicalError {
    /// A number has no finite IEEE 754 double value.
    Number {
        /// The RFC 9535 Normalized Path of the number.
        location: String,
        /// The number text as the tree holds it.
        text: String,
    },
    /// An object has two members with the same name.
    DuplicateKey {
        /// The RFC 9535 Normalized Path of the second member in document order.
        location: String,
    },
}

impl fmt::Display for CanonicalError {
    /// Writes the failure with its number or location.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanonicalError::Number { location, text } => write!(
                formatter,
                "the number {text} at {location} has no finite IEEE 754 double value"
            ),
            CanonicalError::DuplicateKey { location } => write!(
                formatter,
                "the member at {location} has the same name as another member of its object"
            ),
        }
    }
}

/// Writes the canonical form of `value`.
///
/// Object members are sorted by their names as unsigned UTF-16 code units. The
/// sort is stable, so a duplicate name is reported at the later member in
/// document order. Array items keep their order. The function recursively
/// walks the tree, and the depth limit of the reader bounds that recursion.
///
/// The function returns [`CanonicalError::Number`] when a number text does not
/// give a finite IEEE 754 double, and [`CanonicalError::DuplicateKey`] when a
/// tree built in code has two members with the same name.
pub(crate) fn canonical_form(value: &Value) -> Result<String, CanonicalError> {
    let mut output = String::new();
    let mut location = Location::root();
    write_value(&mut output, value, &mut location, false)?;
    Ok(output)
}

/// Writes one value, or the value of a datetime member when `datetime` is true.
///
/// The `datetime` flag has an effect only for a string. Array items and object
/// member names are never datetimes.
fn write_value<'a>(
    output: &mut String,
    value: &'a Value,
    location: &mut Location<'a>,
    datetime: bool,
) -> Result<(), CanonicalError> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(true) => output.push_str("true"),
        Value::Bool(false) => output.push_str("false"),
        Value::Number(text) => {
            let number = text.parse::<f64>().ok().filter(|number| number.is_finite());
            let Some(number) = number else {
                return Err(CanonicalError::Number {
                    location: location.to_string(),
                    text: text.clone(),
                });
            };
            output.push_str(ryu_js::Buffer::new().format_finite(number));
        }
        Value::String(text) => {
            if datetime {
                if let Some(normalized) = normalize_datetime(text) {
                    write_escaped(output, &normalized);
                    return Ok(());
                }
            }
            write_escaped(output, text);
        }
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                location.push(Step::Index(index));
                write_value(output, item, location, false)?;
                let _ = location.pop();
            }
            output.push(']');
        }
        Value::Object(members) => {
            // The stable sort keeps two equal names in document order, so the
            // second neighbor is the member that carries the error location.
            let mut sorted: Vec<_> = members.iter().collect();
            sorted.sort_by(|first, second| first.0.encode_utf16().cmp(second.0.encode_utf16()));
            for pair in sorted.windows(2) {
                if pair[0].0 == pair[1].0 {
                    location.push(Step::Name(&pair[1].0));
                    let error = CanonicalError::DuplicateKey {
                        location: location.to_string(),
                    };
                    let _ = location.pop();
                    return Err(error);
                }
            }

            output.push('{');
            for (index, (name, member)) in sorted.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                location.push(Step::Name(name));
                write_escaped(output, name);
                output.push(':');
                write_value(
                    output,
                    member,
                    location,
                    DATETIME_KEYS.contains(&name.as_str()),
                )?;
                let _ = location.pop();
            }
            output.push('}');
        }
    }
    Ok(())
}

/// Writes `text` as a JSON string with the escapes of RFC 8785, Section
/// 3.2.2.2.
///
/// Control characters use the short JSON escapes where one exists and
/// lowercase `\u00xx` elsewhere. Each other character, including a slash,
/// U+007F and U+2028, is written as itself.
pub(crate) fn write_escaped(output: &mut String, text: &str) {
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{0009}' => output.push_str("\\t"),
            '\u{000A}' => output.push_str("\\n"),
            '\u{000C}' => output.push_str("\\f"),
            '\u{000D}' => output.push_str("\\r"),
            character if (character as u32) < 0x20 => {
                write!(output, "\\u00{:02x}", character as u32)
                    .expect("writing to a String cannot fail");
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

/// Normalizes a datetime text when it has the form of the contract.
///
/// The accepted form is `DDDD-DD-DDTDD:DD:DD`, an optional fraction with one
/// or more digits, and an optional `Z`, `+DD:DD` or `-DD:DD` offset. Field
/// values are not checked, and an offset is not converted to UTC. A text that
/// does not have the form returns `None` and stays unchanged. A zero offset
/// becomes `Z`, and trailing zeros of the fraction are removed.
pub(crate) fn normalize_datetime(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    for index in [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18] {
        if !bytes[index].is_ascii_digit() {
            return None;
        }
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }

    let mut cursor = 19;
    let mut fraction = None;
    if bytes.get(cursor) == Some(&b'.') {
        let start = cursor;
        cursor += 1;
        let digits_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == digits_start {
            return None;
        }
        fraction = Some((start, cursor));
    }

    let offset_start = cursor;
    match &bytes[cursor..] {
        [] | [b'Z'] => {}
        [b'+' | b'-', hour1, hour2, b':', minute1, minute2]
            if hour1.is_ascii_digit()
                && hour2.is_ascii_digit()
                && minute1.is_ascii_digit()
                && minute2.is_ascii_digit() => {}
        _ => return None,
    }

    let mut normalized = String::with_capacity(text.len());
    normalized.push_str(&text[..19]);
    if let Some((start, end)) = fraction {
        let significant = text[start..end].trim_end_matches('0');
        if significant != "." {
            normalized.push_str(significant);
        }
    }
    match &text[offset_start..] {
        "" => {}
        "+00:00" | "-00:00" => normalized.push('Z'),
        offset => normalized.push_str(offset),
    }
    Some(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The finite samples of RFC 8785, Appendix B, as IEEE 754 bits and their
    /// required JSON representation.
    const RFC8785_NUMBERS: [(u64, &str); 24] = [
        (0x0000000000000000, "0"),
        (0x8000000000000000, "0"),
        (0x0000000000000001, "5e-324"),
        (0x8000000000000001, "-5e-324"),
        (0x7fefffffffffffff, "1.7976931348623157e+308"),
        (0xffefffffffffffff, "-1.7976931348623157e+308"),
        (0x4340000000000000, "9007199254740992"),
        (0xc340000000000000, "-9007199254740992"),
        (0x4430000000000000, "295147905179352830000"),
        (0x44b52d02c7e14af5, "9.999999999999997e+22"),
        (0x44b52d02c7e14af6, "1e+23"),
        (0x44b52d02c7e14af7, "1.0000000000000001e+23"),
        (0x444b1ae4d6e2ef4e, "999999999999999700000"),
        (0x444b1ae4d6e2ef4f, "999999999999999900000"),
        (0x444b1ae4d6e2ef50, "1e+21"),
        (0x3eb0c6f7a0b5ed8c, "9.999999999999997e-7"),
        (0x3eb0c6f7a0b5ed8d, "0.000001"),
        (0x41b3de4355555553, "333333333.3333332"),
        (0x41b3de4355555554, "333333333.33333325"),
        (0x41b3de4355555555, "333333333.3333333"),
        (0x41b3de4355555556, "333333333.3333334"),
        (0x41b3de4355555557, "333333333.33333343"),
        (0xbecbf647612f3696, "-0.0000033333333333333333"),
        (0x43143ff3c1cb0959, "1424953923781206.2"),
    ];

    /// The bytes of the canonical sample of RFC 8785, Section 3.2.4.
    const RFC8785_SAMPLE_HEX: &str = concat!(
        "7b 22 6c 69 74 65 72 61 6c 73 22 3a 5b 6e 75 6c 6c 2c 74 72 ",
        "75 65 2c 66 61 6c 73 65 5d 2c 22 6e 75 6d 62 65 72 73 22 3a ",
        "5b 33 33 33 33 33 33 33 33 33 2e 33 33 33 33 33 33 33 2c 31 ",
        "65 2b 33 30 2c 34 2e 35 2c 30 2e 30 30 32 2c 31 65 2d 32 37 ",
        "5d 2c 22 73 74 72 69 6e 67 22 3a 22 e2 82 ac 24 5c 75 30 30 ",
        "30 66 5c 6e 41 27 42 5c 22 5c 5c 5c 5c 5c 22 2f 22 7d"
    );

    /// Decodes whitespace-separated hexadecimal bytes.
    fn decode_hex(text: &str) -> Vec<u8> {
        let digits: Vec<u8> = text
            .bytes()
            .filter(|byte| !byte.is_ascii_whitespace())
            .collect();
        assert_eq!(digits.len() % 2, 0, "the hex text has complete bytes");
        digits
            .chunks_exact(2)
            .map(|pair| {
                let digit = |byte: u8| {
                    (byte as char)
                        .to_digit(16)
                        .unwrap_or_else(|| panic!("invalid hex digit {byte:?}"))
                        as u8
                };
                digit(pair[0]) * 16 + digit(pair[1])
            })
            .collect()
    }

    /// Returns the canonical form of one JSON input.
    fn canonical_of(input: &[u8]) -> Result<String, CanonicalError> {
        let value = super::super::read(input).expect("the test input reads");
        canonical_form(&value)
    }

    /// Each finite Appendix B sample gives its RFC 8785 representation.
    #[test]
    fn rfc8785_number_samples() {
        for (bits, expected) in RFC8785_NUMBERS {
            let text = format!("{:e}", f64::from_bits(bits));
            let value = Value::Number(text);
            assert_eq!(
                canonical_form(&value).expect("the sample is finite"),
                expected,
                "IEEE 754 bits {bits:016x}"
            );
        }
    }

    /// A number outside the finite double range gives its location and text.
    #[test]
    fn number_without_finite_double_fails() {
        let cases = [
            (&b"[1e400]"[..], "$[0]", "1e400"),
            (&b"{\"a\":-1e400}"[..], "$['a']", "-1e400"),
        ];
        for (index, (input, location, text)) in cases.into_iter().enumerate() {
            let error = canonical_of(input).expect_err("the number has no finite double");
            assert_eq!(
                error,
                CanonicalError::Number {
                    location: location.to_string(),
                    text: text.to_string(),
                }
            );
            if index == 0 {
                assert_eq!(
                    error.to_string(),
                    "the number 1e400 at $[0] has no finite IEEE 754 double value"
                );
            }
        }
    }

    /// The sample of RFC 8785, Section 3.2.2, gives the bytes of Section 3.2.4.
    #[test]
    fn rfc8785_sample_gives_its_bytes() {
        let input = br#"{"numbers":[333333333.33333329,1E30,4.50,2e-3,0.000000000000000000000000001],"string":"\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/","literals":[null,true,false]}"#;
        let canonical = canonical_of(input).expect("the sample has a canonical form");
        assert_eq!(canonical.len(), 118);
        assert_eq!(canonical.as_bytes(), decode_hex(RFC8785_SAMPLE_HEX));
    }

    /// RFC 8785, Section 3.2.3, sorts names by unsigned UTF-16 code units.
    #[test]
    fn rfc8785_sort_sample_gives_its_order() {
        let input = br#"{"\u20ac":"Euro Sign","\r":"Carriage Return","\ufb33":"Hebrew Letter Dalet With Dagesh","1":"One","\ud83d\ude00":"Emoji: Grinning Face","\u0080":"Control","\u00f6":"Latin Small Letter O With Diaeresis"}"#;
        let canonical = canonical_of(input).expect("the sample has a canonical form");
        assert_eq!(
            canonical,
            concat!(
                "{\"\\r\":\"Carriage Return\",\"1\":\"One\",",
                "\"\u{0080}\":\"Control\",\"ö\":\"Latin Small Letter O With Diaeresis\",",
                "\"€\":\"Euro Sign\",\"😀\":\"Emoji: Grinning Face\",",
                "\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
            )
        );
    }

    /// Every control character, the quote, the reverse solidus, the slash,
    /// U+007F, U+2028 and a non-ASCII character use the JCS escapes.
    #[test]
    fn strings_use_the_jcs_escapes() {
        let value = Value::String(
            concat!(
                "\u{0}\u{1}\u{2}\u{3}\u{4}\u{5}\u{6}\u{7}",
                "\u{8}\u{9}\u{a}\u{b}\u{c}\u{d}\u{e}\u{f}",
                "\u{10}\u{11}\u{12}\u{13}\u{14}\u{15}\u{16}\u{17}",
                "\u{18}\u{19}\u{1a}\u{1b}\u{1c}\u{1d}\u{1e}\u{1f}",
                "\"\\/\u{7f}\u{2028}€"
            )
            .to_string(),
        );
        assert_eq!(
            canonical_form(&value).expect("a string always has a canonical form"),
            concat!(
                "\"\\u0000\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007",
                "\\b\\t\\n\\u000b\\f\\r\\u000e\\u000f",
                "\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017",
                "\\u0018\\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f",
                "\\\"\\\\/\u{7f}\u{2028}€\""
            )
        );
    }

    /// A string value of each datetime member loses its trailing zeros and
    /// writes a zero offset as `Z`.
    #[test]
    fn datetime_members_normalize() {
        for name in DATETIME_KEYS {
            let value = Value::Object(vec![(
                name.to_string(),
                Value::String("2024-01-02T03:04:05.120000+00:00".to_string()),
            )]);
            assert_eq!(
                canonical_form(&value).expect("the datetime has a canonical form"),
                format!(r#"{{"{name}":"2024-01-02T03:04:05.12Z"}}"#)
            );
        }
    }

    /// A value of another member, a non-string value, a malformed datetime and
    /// an array item stay as they are.
    #[test]
    fn other_values_stay_as_they_are() {
        let cases = [
            ("title", Value::String("2024-01-02T03:04:05.0Z".to_string())),
            ("start", Value::Number("5".to_string())),
            ("date", Value::String("2024-01-02".to_string())),
            ("date", Value::String("2024-01-02t03:04:05z".to_string())),
        ];
        for (name, member) in cases {
            let expected = match &member {
                Value::String(text) => format!(r#"{{"{name}":"{text}"}}"#),
                Value::Number(text) => format!(r#"{{"{name}":{text}}}"#),
                _ => unreachable!("the cases hold strings and numbers"),
            };
            let value = Value::Object(vec![(name.to_string(), member)]);
            assert_eq!(
                canonical_form(&value).expect("the value has a canonical form"),
                expected
            );
        }

        let value = Value::Object(vec![(
            "date".to_string(),
            Value::Array(vec![Value::String("2024-01-02T03:04:05.0Z".to_string())]),
        )]);
        assert_eq!(
            canonical_form(&value).expect("the array has a canonical form"),
            r#"{"date":["2024-01-02T03:04:05.0Z"]}"#
        );
    }

    /// Offsets other than zero stay, a zero offset writes `Z`, and fraction
    /// zeros are removed only at the end.
    #[test]
    fn datetime_offsets_and_fractions() {
        let cases = [
            ("2024-01-02T03:04:05-00:00", "2024-01-02T03:04:05Z"),
            ("2024-01-02T03:04:05+14:00", "2024-01-02T03:04:05+14:00"),
            ("2024-01-02T03:04:05-05:00", "2024-01-02T03:04:05-05:00"),
            ("2024-01-02T03:04:05.500", "2024-01-02T03:04:05.5"),
            ("2024-01-02T03:04:05.0Z", "2024-01-02T03:04:05Z"),
            (
                "2024-01-02T03:04:05.1234567Z",
                "2024-01-02T03:04:05.1234567Z",
            ),
        ];
        for (input, expected) in cases {
            let value = Value::Object(vec![("date".to_string(), Value::String(input.to_string()))]);
            assert_eq!(
                canonical_form(&value).expect("the datetime has a canonical form"),
                format!(r#"{{"date":"{expected}"}}"#)
            );
        }
    }

    /// Object members sort at each level, and array items keep their order.
    #[test]
    fn objects_sort_and_arrays_keep_order() {
        let canonical = canonical_of(br#"{"b":[3,1,2],"a":{"d":true,"c":null},"n":0.50}"#)
            .expect("the object has a canonical form");
        assert_eq!(
            canonical,
            r#"{"a":{"c":null,"d":true},"b":[3,1,2],"n":0.5}"#
        );
    }

    /// A tree built in code with a duplicate member gives the location of the
    /// second member in document order.
    #[test]
    fn duplicate_member_fails() {
        let value = Value::Object(vec![(
            "x".to_string(),
            Value::Object(vec![
                ("a".to_string(), Value::Number("1".to_string())),
                ("a".to_string(), Value::Number("2".to_string())),
            ]),
        )]);
        let error = canonical_form(&value).expect_err("the tree has a duplicate member");
        assert_eq!(
            error,
            CanonicalError::DuplicateKey {
                location: "$['x']['a']".to_string(),
            }
        );
        assert_eq!(
            error.to_string(),
            "the member at $['x']['a'] has the same name as another member of its object"
        );
    }

    /// Number text that `f64` rejects, or that gives NaN or an infinity, fails.
    #[test]
    fn number_text_that_is_not_a_finite_double_fails() {
        for text in ["not-a-number", "NaN", "inf", "-inf"] {
            let error = canonical_form(&Value::Number(text.to_string()))
                .expect_err("the number has no finite double");
            assert_eq!(
                error,
                CanonicalError::Number {
                    location: "$".to_string(),
                    text: text.to_string(),
                }
            );
        }
    }

    /// A number below the double range writes the ECMAScript value zero.
    #[test]
    fn underflowed_numbers_write_zero() {
        let canonical = canonical_of(b"[1E-400,-1E-400]").expect("underflowed numbers are finite");
        assert_eq!(canonical, "[0,0]");
    }

    /// A string of a datetime member that does not have the form stays as it
    /// is.
    #[test]
    fn malformed_datetimes_stay_as_they_are() {
        let cases = [
            "2024-0a-02T03:04:05Z",
            "2024-01-02T03:04:05.Z",
            "2024-01-02T03:04:05+0000",
            "2024-01-02T03:04:05+0a:00",
        ];
        for text in cases {
            let value = Value::Object(vec![("date".to_string(), Value::String(text.to_string()))]);
            assert_eq!(
                canonical_form(&value).expect("the string has a canonical form"),
                format!(r#"{{"date":"{text}"}}"#)
            );
        }
    }

    /// An empty array and an empty object write their two brackets.
    #[test]
    fn empty_containers_write_their_brackets() {
        assert_eq!(
            canonical_form(&Value::Array(Vec::new())).expect("an empty array has a form"),
            "[]"
        );
        assert_eq!(
            canonical_form(&Value::Object(Vec::new())).expect("an empty object has a form"),
            "{}"
        );
        let value = Value::Object(vec![
            ("a".to_string(), Value::Array(Vec::new())),
            ("b".to_string(), Value::Object(Vec::new())),
        ]);
        assert_eq!(
            canonical_form(&value).expect("the object has a canonical form"),
            r#"{"a":[],"b":{}}"#
        );
    }
}
