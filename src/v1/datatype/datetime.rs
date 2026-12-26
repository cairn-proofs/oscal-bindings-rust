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

//! The RFC 3339 datetime type and its grammar.
//!
//! A [`DateTime`] keeps the significant fraction digits of the written text,
//! the offset in minutes, and the civil fields of the local time. The type
//! compares instants without floating point. It keeps the fields that
//! PRS-008 requires, so two values with the same instant and different offsets
//! are not equal. The type has no text form here: serialization owns that
//! contract.

use std::borrow::Cow;
use std::cmp::Ordering;

/// One date-time of RFC 3339 with its significant fraction digits and offset.
///
/// The fields are private. A value outside this module comes from
/// [`super::parse_date_time`], which accepts only a text that the three
/// datetime rules accept. The `fraction` field holds the digits after the
/// decimal point up to the last non-zero digit, and is empty when the text has
/// no fraction or only zero fraction digits. The `offset` is in minutes east
/// of UTC, so `Z`, `+00:00` and `-00:00` give zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DateTime {
    /// The four-digit year of the local date.
    year: u16,
    /// The month, from 1 to 12.
    month: u8,
    /// The day of the month, from 1 to 31.
    day: u8,
    /// The hour of the local time, from 0 to 23.
    hour: u8,
    /// The minute of the local time, from 0 to 59.
    minute: u8,
    /// The second of the local time, from 0 to 60. A leap second is 60.
    second: u8,
    /// The significant fraction digits, with no trailing zero.
    fraction: String,
    /// The offset from UTC in minutes, east positive.
    offset: i16,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the datetime tests inspect the parsed fields")
)]
impl DateTime {
    /// Returns the four-digit year of the local date.
    pub(crate) fn year(&self) -> u16 {
        self.year
    }

    /// Returns the month, from 1 to 12.
    pub(crate) fn month(&self) -> u8 {
        self.month
    }

    /// Returns the day of the month, from 1 to 31.
    pub(crate) fn day(&self) -> u8 {
        self.day
    }

    /// Returns the hour of the local time, from 0 to 23.
    pub(crate) fn hour(&self) -> u8 {
        self.hour
    }

    /// Returns the minute of the local time, from 0 to 59.
    pub(crate) fn minute(&self) -> u8 {
        self.minute
    }

    /// Returns the second of the local time, from 0 to 60.
    pub(crate) fn second(&self) -> u8 {
        self.second
    }

    /// Returns the significant fraction digits.
    ///
    /// The text is empty when the value has no fraction or only zero fraction
    /// digits. The text has no trailing zero.
    pub(crate) fn fraction(&self) -> &str {
        &self.fraction
    }

    /// Returns the offset from UTC in minutes, east positive.
    pub(crate) fn offset_minutes(&self) -> i16 {
        self.offset
    }
}

impl DateTime {
    /// Returns the seconds from 1970-01-01T00:00:00Z to the instant.
    ///
    /// The calculation uses integer arithmetic only. A leap second with
    /// `second` 60 counts as the second after second 59, so it advances the
    /// instant by one second beyond the start of its minute.
    pub(crate) fn unix_seconds(&self) -> i64 {
        let days = days_from_civil(i64::from(self.year), self.month, self.day);
        days * 86_400
            + i64::from(self.hour) * 3_600
            + i64::from(self.minute) * 60
            + i64::from(self.second)
            - i64::from(self.offset) * 60
    }

    /// Compares the instants of two values, then their fraction digits.
    ///
    /// The fraction texts have no trailing zero, so their byte order is their
    /// numeric order. No floating point is used. Two values can compare equal
    /// here while `==` is false, because `==` also compares the local fields
    /// and the offset.
    pub(crate) fn instant_cmp(&self, other: &DateTime) -> Ordering {
        self.unix_seconds()
            .cmp(&other.unix_seconds())
            .then_with(|| self.fraction.cmp(&other.fraction))
    }
}

/// Parses the production `date-time` of RFC 3339, Section 5.6.
///
/// The parser reads ASCII bytes. It accepts `T` and `Z` in either case, a
/// fraction with one or more digits, and an offset from `-23:59` to `+23:59`.
/// It validates the day against the Gregorian month and leap-year rules, and
/// accepts second 60 for a leap second. A missing part, a byte after the
/// offset, or any other deviation gives `None`.
pub(crate) fn parse_rfc3339(text: &str) -> Option<DateTime> {
    let bytes = text.as_bytes();

    let year = number(bytes, 0, 4)?;
    expect(bytes, 4, b'-')?;
    let month = u8::try_from(number(bytes, 5, 2)?).ok()?;
    expect(bytes, 7, b'-')?;
    let day = u8::try_from(number(bytes, 8, 2)?).ok()?;
    if !matches!(bytes.get(10), Some(b'T' | b't')) {
        return None;
    }

    let hour = u8::try_from(number(bytes, 11, 2)?).ok()?;
    expect(bytes, 13, b':')?;
    let minute = u8::try_from(number(bytes, 14, 2)?).ok()?;
    expect(bytes, 16, b':')?;
    let second = u8::try_from(number(bytes, 17, 2)?).ok()?;

    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let mut index = 19;
    let fraction = if bytes.get(index) == Some(&b'.') {
        index += 1;
        let start = index;
        while matches!(bytes.get(index), Some(b'0'..=b'9')) {
            index += 1;
        }
        if index == start {
            return None;
        }
        text[start..index].trim_end_matches('0').to_string()
    } else {
        String::new()
    };

    let offset = match bytes.get(index) {
        Some(b'Z' | b'z') => {
            index += 1;
            0
        }
        Some(sign @ (b'+' | b'-')) => {
            let offset_hour = u8::try_from(number(bytes, index + 1, 2)?).ok()?;
            expect(bytes, index + 3, b':')?;
            let offset_minute = u8::try_from(number(bytes, index + 4, 2)?).ok()?;
            if offset_hour > 23 || offset_minute > 59 {
                return None;
            }
            index += 6;
            let minutes = i16::from(offset_hour) * 60 + i16::from(offset_minute);
            if *sign == b'-' { -minutes } else { minutes }
        }
        _ => return None,
    };

    if index != bytes.len() {
        return None;
    }

    Some(DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        fraction,
        offset,
    })
}

/// Applies the two replacements of the date-pattern correction.
///
/// A leap day of a year from 1904 to 1996 that 4 divides becomes day 28. An
/// offset from `-14:00` to `+14:00`, with minutes from 00 to 59, or the offset
/// `+14:00` or `-14:00`, becomes `Z`. The last six bytes must form that
/// offset. The function returns the input unchanged when no replacement
/// applies, and otherwise one new string.
pub(super) fn correct(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();

    let leap_day = bytes.get(4..10) == Some(&b"-02-29"[..])
        && number(bytes, 0, 4).is_some_and(|year| (1904..=1996).contains(&year) && year % 4 == 0);

    let offset_start = bytes.len().checked_sub(6);
    let offset = offset_start.is_some_and(|start| {
        matches!(bytes[start], b'+' | b'-')
            && bytes[start + 3] == b':'
            && matches!(
                (number(bytes, start + 1, 2), number(bytes, start + 4, 2)),
                (Some(hour), Some(minute))
                    if ((hour <= 13) && minute <= 59) || (hour == 14 && minute == 0)
            )
    });

    if !leap_day && !offset {
        return Cow::Borrowed(text);
    }

    let mut corrected = bytes.to_vec();
    if leap_day {
        corrected[8] = b'2';
        corrected[9] = b'8';
    }
    if let (true, Some(start)) = (offset, offset_start) {
        corrected.truncate(start);
        corrected.push(b'Z');
    }
    Cow::Owned(String::from_utf8(corrected).expect("ASCII replacements keep UTF-8"))
}

/// Reads `count` ASCII digits at `start` as an unsigned integer.
fn number(bytes: &[u8], start: usize, count: usize) -> Option<u16> {
    let mut value = 0u16;
    for offset in start..start.checked_add(count)? {
        let digit = bytes.get(offset)?;
        if !digit.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u16::from(digit - b'0');
    }
    Some(value)
}

/// Checks one fixed ASCII byte.
fn expect(bytes: &[u8], index: usize, expected: u8) -> Option<()> {
    (bytes.get(index) == Some(&expected)).then_some(())
}

/// Tells whether `year` is a leap year of the proleptic Gregorian calendar.
fn is_leap_year(year: u16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Returns the number of days in `month` of `year`, or 0 for a month outside
/// 1 to 12.
fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Returns the days from 1970-01-01 to the civil date, in the proleptic
/// Gregorian calendar.
///
/// This is the `days_from_civil` algorithm of Howard Hinnant. It uses integer
/// arithmetic and works for each year that a four-digit field can hold.
fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let month = i64::from(month);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{correct, parse_rfc3339};

    /// The grammar accepts the RFC 3339 forms, including lower-case `t` and
    /// `z`, a leap second, and a leap day.
    #[test]
    fn grammar_accepts_the_rfc_3339_forms() {
        for text in [
            "2026-07-01T12:00:00Z",
            "2026-07-01t12:00:00z",
            "2026-07-01T12:00:00.5+05:30",
            "2026-07-01T23:59:60Z",
            "1996-02-29T00:00:00Z",
        ] {
            assert!(parse_rfc3339(text).is_some(), "{text:?} is RFC 3339");
        }
    }

    /// The grammar rejects each malformed date, time, fraction, offset, or
    /// trailing byte.
    #[test]
    fn grammar_rejects_other_forms() {
        for text in [
            "19-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "1997-02-29T00:00:00Z",
            "2026-07-01T24:00:00Z",
            "2026-07-01T12:00:00",
            "2026-07-01T12:00:00.Z",
            "2026-07-01T12:00:00+24:00",
            "2026-07-01 12:00:00Z",
            "2026-07-01T12:00:00Z ",
        ] {
            assert!(parse_rfc3339(text).is_none(), "{text:?} is not RFC 3339");
        }
    }

    /// The fraction keeps each significant digit and drops the trailing
    /// zeros.
    #[test]
    fn fraction_keeps_the_significant_digits() {
        let cases = [
            ("2026-07-01T12:00:00.1234567Z", "1234567"),
            ("2026-07-01T12:00:00.10Z", "1"),
            ("2026-07-01T12:00:00.000Z", ""),
            ("2026-07-01T12:00:00Z", ""),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_rfc3339(text).unwrap().fraction(), expected);
        }
    }

    /// The offset is in minutes east of UTC, and each zero-offset form gives
    /// zero.
    #[test]
    fn offset_is_kept_in_minutes() {
        let cases = [
            ("2026-07-01T12:00:00Z", 0),
            ("2026-07-01T12:00:00+00:00", 0),
            ("2026-07-01T12:00:00-00:00", 0),
            ("2026-07-01T12:00:00-02:30", -150),
            ("2026-07-01T12:00:00+14:00", 840),
        ];
        for (text, expected) in cases {
            assert_eq!(
                parse_rfc3339(text).unwrap().offset_minutes(),
                expected,
                "{text:?}"
            );
        }
    }

    /// The Unix second counts the instant, not the local civil fields.
    #[test]
    fn unix_seconds_of_the_instant() {
        let cases = [
            ("1970-01-01T00:00:00Z", 0),
            ("2024-01-02T03:04:05Z", 1_704_164_645),
            ("1970-01-01T00:00:00+01:00", -3_600),
            ("1900-01-01T00:00:00Z", -2_208_988_800),
        ];
        for (text, expected) in cases {
            assert_eq!(
                parse_rfc3339(text).unwrap().unix_seconds(),
                expected,
                "{text:?}"
            );
        }
    }

    /// Instants compare across offsets and fraction digits, while equality
    /// keeps the written offset and the significant fraction.
    #[test]
    fn instants_compare_across_offsets_and_fraction_digits() {
        let later = parse_rfc3339("2026-03-01T23:00:00-05:00").unwrap();
        let earlier = parse_rfc3339("2026-03-02T01:00:00Z").unwrap();
        assert_eq!(later.instant_cmp(&earlier), Ordering::Greater);

        let utc = parse_rfc3339("2026-03-01T12:00:00Z").unwrap();
        let offset = parse_rfc3339("2026-03-01T07:00:00-05:00").unwrap();
        assert_eq!(utc.instant_cmp(&offset), Ordering::Equal);
        assert_ne!(utc, offset);

        let short = parse_rfc3339("2026-03-01T05:00:00.1234567-05:00").unwrap();
        let long = parse_rfc3339("2026-03-01T10:00:00.1234568Z").unwrap();
        assert_eq!(short.instant_cmp(&long), Ordering::Less);

        let half = parse_rfc3339("2026-03-01T10:00:00.5Z").unwrap();
        let half_with_zero = parse_rfc3339("2026-03-01T10:00:00.50Z").unwrap();
        assert_eq!(half.instant_cmp(&half_with_zero), Ordering::Equal);
        assert_eq!(half, half_with_zero);
    }

    /// The correction replaces only the leap day of 1904 to 1996 and an
    /// offset in its accepted set.
    #[test]
    fn correction_replaces_the_leap_day_and_the_offset() {
        assert_eq!(correct("1904-02-29"), "1904-02-28");
        for text in ["1900-02-29", "2000-02-29", "1997-02-29"] {
            assert_eq!(correct(text), text);
        }

        assert_eq!(correct("1996-02-29T00:00:00-02:30"), "1996-02-28T00:00:00Z");
        assert_eq!(correct("2026-07-01+13:45"), "2026-07-01Z");
        assert_eq!(correct("2026-07-01T12:00:00+14:00"), "2026-07-01T12:00:00Z");

        for text in ["2026-07-01T12:00:00+14:30", "2026-07-01T12:00:00+13:60"] {
            assert_eq!(correct(text), text);
        }
    }

    /// The grammar rejects a month, day, minute, second, or offset minute
    /// outside its RFC 3339 range.
    #[test]
    fn grammar_rejects_out_of_range_fields() {
        for text in [
            "2026-00-01T00:00:00Z",
            "2026-07-00T00:00:00Z",
            "2026-07-01T12:60:00Z",
            "2026-07-01T12:00:61Z",
            "2026-07-01T12:00:00+23:60",
        ] {
            assert!(parse_rfc3339(text).is_none(), "{text:?} is not RFC 3339");
        }
    }

    /// A leap second counts as the second after second 59.
    #[test]
    fn leap_second_advances_the_instant() {
        let leap = parse_rfc3339("2026-07-01T23:59:60Z").unwrap();
        let next_day = parse_rfc3339("2026-07-02T00:00:00Z").unwrap();
        assert_eq!(leap.second(), 60);
        assert_eq!(leap.unix_seconds(), next_day.unix_seconds());
    }
}
