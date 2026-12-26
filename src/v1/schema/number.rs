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

//! The number keywords of the OSCAL schema.
//!
//! JSON numbers keep their input text, so the integer test and the comparison
//! of a value with a schema minimum read that text without a floating-point
//! conversion. Both functions accept only text that matches the JSON number
//! grammar.

use std::cmp::Ordering;

/// One JSON number in a normalized decimal form.
///
/// `digits` holds the significant digits without leading or trailing zeros,
/// most significant first, and is empty for zero. The value is
/// `digits * 10^exponent` with the sign of `negative`. The sign of zero has no
/// meaning, so every zero compares equal.
struct Normalized {
    /// Whether the number has a minus sign and is not zero.
    negative: bool,
    /// The significant digits in byte order, without leading or trailing zeros.
    digits: Vec<u8>,
    /// The power of ten that applies to `digits`.
    exponent: i128,
}

impl Normalized {
    /// Returns the position after the most significant digit.
    ///
    /// The function returns `None` for zero. A larger position means a larger
    /// magnitude when the signs are equal.
    fn order(&self) -> Option<i128> {
        if self.digits.is_empty() {
            None
        } else {
            Some(self.digits.len() as i128 + self.exponent)
        }
    }
}

/// Splits a JSON number into its sign, integer digits, fraction digits, and
/// decimal exponent.
///
/// The input grammar allows `e` or `E` and an optional sign on the exponent.
/// The function returns the byte ranges of the integer and fraction digits,
/// without the decimal point, and the exponent with saturating arithmetic.
fn split(text: &str) -> (bool, &str, &str, i64) {
    let bytes = text.as_bytes();
    let mut start = 0;
    let negative = bytes.first() == Some(&b'-');
    if negative {
        start = 1;
    }

    let exponent_at = bytes[start..]
        .iter()
        .position(|byte| matches!(byte, b'e' | b'E'))
        .map(|offset| start + offset);
    let mantissa_end = exponent_at.unwrap_or(bytes.len());
    let mut exponent = 0i64;
    if let Some(at) = exponent_at {
        let mut index = at + 1;
        let mut exponent_negative = false;
        if matches!(bytes.get(index), Some(b'+') | Some(b'-')) {
            exponent_negative = bytes[index] == b'-';
            index += 1;
        }
        for digit in &bytes[index..] {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i64::from(digit - b'0'));
        }
        if exponent_negative {
            exponent = exponent.saturating_neg();
        }
    }

    let dot_at = bytes[start..mantissa_end]
        .iter()
        .position(|byte| *byte == b'.')
        .map(|offset| start + offset);
    let integer_end = dot_at.unwrap_or(mantissa_end);
    let fraction_start = dot_at.map_or(mantissa_end, |at| at + 1);
    (
        negative,
        &text[start..integer_end],
        &text[fraction_start..mantissa_end],
        exponent,
    )
}

/// Normalizes the JSON number `text`.
///
/// The fraction length moves into the exponent. Trailing zeros then move out
/// of the digits into the exponent, so a digit test needs no leading zero
/// case. The exponent keeps the saturated value of the input.
fn normalize(text: &str) -> Normalized {
    let (negative, integer, fraction, exponent) = split(text);
    let mut digits = Vec::with_capacity(integer.len() + fraction.len());
    digits.extend_from_slice(integer.as_bytes());
    digits.extend_from_slice(fraction.as_bytes());

    let leading = digits
        .iter()
        .position(|digit| *digit != b'0')
        .unwrap_or(digits.len());
    digits.drain(..leading);
    let trailing = digits
        .iter()
        .rev()
        .take_while(|digit| **digit == b'0')
        .count();
    digits.truncate(digits.len() - trailing);

    Normalized {
        negative: negative && !digits.is_empty(),
        digits,
        exponent: i128::from(exponent) - fraction.len() as i128 + trailing as i128,
    }
}

/// Tells whether the JSON number `text` has a zero fractional part.
///
/// Draft-07 section 6.1.1 gives this meaning to the `integer` type, so `1.0`,
/// `1e2` and `15e-1` give true and false respectively. Zero is an integer in
/// each form. The caller must pass valid JSON number text.
pub(crate) fn is_integer(text: &str) -> bool {
    let number = normalize(text);
    number.digits.is_empty() || number.exponent >= 0
}

/// Returns the non-negative `usize` value of the JSON number `text`.
///
/// The number must be an integer and fit in `usize`, or the result is `None`.
/// The schema compiler uses this for `minItems`, whose value is a non-negative
/// integer. The caller must pass valid JSON number text.
pub(super) fn to_usize(text: &str) -> Option<usize> {
    let number = normalize(text);
    if number.digits.is_empty() {
        return Some(0);
    }
    if number.negative {
        return None;
    }
    if number.exponent < 0 {
        return None;
    }
    let mut value = 0usize;
    for digit in &number.digits {
        value = value
            .checked_mul(10)?
            .checked_add(usize::from(digit - b'0'))?;
    }
    let exponent: usize = number.exponent.try_into().ok()?;
    for _ in 0..exponent {
        value = value.checked_mul(10)?;
    }
    Some(value)
}

/// Compares the magnitudes of two normalized numbers.
///
/// The caller handles zero and the signs. A larger order is a larger
/// magnitude. At equal order the digit bytes compare lexicographically, and
/// the longer digits are larger when they have the other digits as a prefix.
fn compare_magnitude(left: &Normalized, right: &Normalized) -> Ordering {
    left.order()
        .cmp(&right.order())
        .then_with(|| left.digits.cmp(&right.digits))
}

/// Compares two JSON number texts exactly.
///
/// The function uses decimal digits and exponents, and no floating-point
/// value. Each zero equals each other zero. A saturated exponent keeps the
/// order against a number with a small exponent, which is the comparison that
/// the schema needs for its minimum of 0 or 1. The caller must pass valid JSON
/// number text.
pub(crate) fn compare(left: &str, right: &str) -> Ordering {
    let left = normalize(left);
    let right = normalize(right);
    match (left.digits.is_empty(), right.digits.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => {
            return if right.negative {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        (false, true) => {
            return if left.negative {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        (false, false) => {}
    }

    match left.negative.cmp(&right.negative) {
        Ordering::Equal if left.negative => compare_magnitude(&right, &left),
        Ordering::Equal => compare_magnitude(&left, &right),
        ordering => ordering.reverse(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integer type follows the fractional digits after the exponent
    /// moves them.
    #[test]
    fn integer_test_follows_the_fraction_digits() {
        for text in [
            "0", "-0", "1", "1.0", "1e2", "1E2", "1e+2", "1.50e1", "100e-2", "0e+5",
        ] {
            assert!(is_integer(text), "{text}");
        }
        for text in ["1.5", "15e-1", "15E-1", "0.1", "1e-1"] {
            assert!(!is_integer(text), "{text}");
        }
    }

    /// The comparison is exact for integer, fraction, exponent, and sign
    /// forms.
    #[test]
    fn comparison_is_exact_for_each_number_form() {
        assert_eq!(compare("0", "-0"), Ordering::Equal);
        assert_eq!(compare("0", "0.0e5"), Ordering::Equal);
        assert_eq!(compare("1e1", "10"), Ordering::Equal);
        assert_eq!(compare("1E1", "10"), Ordering::Equal);
        assert_eq!(compare("0.99", "1"), Ordering::Less);
        assert_eq!(compare("-1", "0"), Ordering::Less);
        assert_eq!(compare("-2", "-1.5"), Ordering::Less);
        assert_eq!(compare("12", "12.0001"), Ordering::Less);
    }

    /// A huge exponent saturates without a panic and keeps the order against
    /// a number of ordinary size.
    #[test]
    fn huge_exponents_saturate_and_keep_the_order() {
        let large = "1e99999999999999999999";
        let small = "1e-99999999999999999999";
        assert_eq!(compare(large, "1"), Ordering::Greater);
        assert_eq!(compare(small, "1"), Ordering::Less);
        assert_eq!(compare(small, "0"), Ordering::Greater);
    }

    /// The conversion of a minItems value rejects fractions, negative values
    /// and values above usize.
    #[test]
    fn min_items_number_conversion_is_bounded() {
        for (text, expected) in [
            ("0", Some(0)),
            ("0e99999999999999999999", Some(0)),
            ("1.0", Some(1)),
            ("1e2", Some(100)),
            ("1.5", None),
            ("1e-1", None),
            ("-1", None),
            ("999999999999999999999999999999", None),
            ("1e99999999999999999999", None),
        ] {
            assert_eq!(to_usize(text), expected, "{text}");
        }
        assert_eq!(to_usize(&usize::MAX.to_string()), Some(usize::MAX));
    }
}
