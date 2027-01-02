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

//! The checks of the OSCAL datatypes whose rules go beyond a schema pattern.
//!
//! One function, [`check`], decides whether a value of [`Datatype`] is valid.
//! The function applies the vendored pattern, the additional grammar or
//! encoding rule, and the correction that the contract defines for the two
//! date datatypes. A fault names each rule that rejects the value. The module
//! is crate-private because no contract requirement defines a public datatype
//! operation.

use std::fmt;
use std::sync::LazyLock;

use crate::v1::pattern::{Dialect, Pattern};

pub(crate) mod base64;
pub(crate) mod datetime;
pub(crate) mod uri;

#[cfg(test)]
mod tests;

pub(crate) use datetime::DateTime;

/// A datatype whose validity needs more than its schema pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Datatype {
    /// `DateDatatype`: a date with an optional offset.
    Date,
    /// `DateTimeWithTimezoneDatatype`: a date-time with a required offset.
    DateTimeWithTimezone,
    /// `URIDatatype`: an absolute URI of RFC 3986.
    Uri,
    /// `URIReferenceDatatype`: a URI or a relative reference of RFC 3986.
    UriReference,
    /// `EmailAddressDatatype`: an email address with no ASCII control
    /// character.
    EmailAddress,
    /// `Base64Datatype`: a base64 encoding with padding and zero pad bits.
    Base64,
}

impl Datatype {
    /// The six datatypes in the order in which a fault reports them.
    pub(crate) const ALL: [Datatype; 6] = [
        Datatype::Date,
        Datatype::DateTimeWithTimezone,
        Datatype::Uri,
        Datatype::UriReference,
        Datatype::EmailAddress,
        Datatype::Base64,
    ];

    /// Returns the name of the schema definition of this datatype.
    pub(crate) fn definition(self) -> &'static str {
        match self {
            Datatype::Date => "DateDatatype",
            Datatype::DateTimeWithTimezone => "DateTimeWithTimezoneDatatype",
            Datatype::Uri => "URIDatatype",
            Datatype::UriReference => "URIReferenceDatatype",
            Datatype::EmailAddress => "EmailAddressDatatype",
            Datatype::Base64 => "Base64Datatype",
        }
    }

    /// Returns the datatype whose schema definition has the name `name`.
    ///
    /// Each other name gives `None`.
    pub(crate) fn from_definition(name: &str) -> Option<Datatype> {
        Datatype::ALL
            .into_iter()
            .find(|datatype| datatype.definition() == name)
    }
}

/// One rule that can reject a value of a datatype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    /// The pattern of the vendored schema rejects the value.
    VendoredPattern,
    /// The date pattern with the correction rejects the value.
    CorrectedDatePattern,
    /// The production `date-time` of RFC 3339 rejects the value.
    DateTimeGrammar,
    /// The grammar of RFC 3986 rejects the value.
    UriGrammar,
    /// The value holds an ASCII control character.
    EmailControl,
    /// The value is not a base64 encoding with padding and zero pad bits.
    Base64Encoding,
}

impl Rule {
    /// The six rules in the order of their bits in a [`Fault`].
    pub(crate) const ALL: [Rule; 6] = [
        Rule::VendoredPattern,
        Rule::CorrectedDatePattern,
        Rule::DateTimeGrammar,
        Rule::UriGrammar,
        Rule::EmailControl,
        Rule::Base64Encoding,
    ];

    /// Returns the contract requirement that adds this rule, when a contract
    /// requirement adds it.
    pub(crate) fn requirement(self) -> Option<&'static str> {
        match self {
            Rule::VendoredPattern => None,
            Rule::CorrectedDatePattern => Some("PRS-028"),
            Rule::DateTimeGrammar => Some("PRS-019"),
            Rule::UriGrammar => Some("PRS-017"),
            Rule::EmailControl => Some("PRS-018"),
            Rule::Base64Encoding => Some("PRS-033"),
        }
    }

    /// Returns the reason text that a [`Fault`] writes for this rule.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Rule::VendoredPattern => "it does not match the pattern of the vendored schema",
            Rule::CorrectedDatePattern => {
                "it does not match the date pattern with the correction of PRS-028"
            }
            Rule::DateTimeGrammar => "it does not match the production date-time of RFC 3339",
            Rule::UriGrammar => "it does not match the grammar of RFC 3986",
            Rule::EmailControl => "it holds an ASCII control character",
            Rule::Base64Encoding => {
                "it is not a base64 encoding of RFC 4648 with padding and zero pad bits"
            }
        }
    }

    /// Returns the bit of this rule in the `rules` field of a [`Fault`].
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The rules that reject one value of one datatype.
///
/// Bit `n` of `rules` is set when [`Rule::ALL`]`[n]` rejects the value. A
/// fault has at least one bit set. The type is immutable after the check
/// builds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fault {
    /// The datatype of the rejected value.
    datatype: Datatype,
    /// The bits of the rules that reject the value.
    rules: u8,
}

impl Fault {
    /// Returns the datatype of the rejected value.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the datatype tests inspect the rejected datatype")
    )]
    pub(crate) fn datatype(&self) -> Datatype {
        self.datatype
    }

    /// Tells whether `rule` rejects the value.
    pub(crate) fn rejects(&self, rule: Rule) -> bool {
        self.rules & rule.bit() != 0
    }

    /// Returns each rule that rejects the value, in [`Rule::ALL`] order.
    pub(crate) fn rules(&self) -> impl Iterator<Item = Rule> + '_ {
        Rule::ALL.into_iter().filter(|rule| self.rejects(*rule))
    }
}

impl fmt::Display for Fault {
    /// Writes the definition name and each reason in [`Rule::ALL`] order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the value is not a valid {}: ",
            self.datatype.definition()
        )?;
        let mut first = true;
        for rule in self.rules() {
            if !first {
                formatter.write_str(", and ")?;
            }
            first = false;
            formatter.write_str(rule.reason())?;
        }
        Ok(())
    }
}

/// Tells whether `value` is valid for `datatype`.
///
/// The function evaluates each rule of the datatype, so the fault names every
/// rule that rejects the value. It changes no input and reads no `format` or
/// `contentEncoding` keyword. A value that fails only the vendored pattern can
/// still be valid when a correction or an additional rule accepts it.
pub(crate) fn check(datatype: Datatype, value: &str) -> Result<(), Fault> {
    if datatype == Datatype::DateTimeWithTimezone {
        return parse_date_time(value).map(|_| ());
    }

    let mut rules = 0u8;
    let valid;
    match datatype {
        Datatype::Date => {
            let vendored = DATE_PATTERN_COMPILED.is_match(value);
            if !vendored {
                rules |= Rule::VendoredPattern.bit();
            }
            let corrected = value != "19-02-29"
                && (vendored || DATE_PATTERN_COMPILED.is_match(&datetime::correct(value)));
            if !corrected {
                rules |= Rule::CorrectedDatePattern.bit();
            }
            valid = corrected;
        }
        Datatype::Uri => {
            let vendored = URI_PATTERN_COMPILED.is_match(value);
            if !vendored {
                rules |= Rule::VendoredPattern.bit();
            }
            let grammar = uri::parse_uri(value).is_ok();
            if !grammar {
                rules |= Rule::UriGrammar.bit();
            }
            valid = vendored && grammar;
        }
        Datatype::UriReference => {
            valid = uri::parse_reference(value).is_ok();
            if !valid {
                rules |= Rule::UriGrammar.bit();
            }
        }
        Datatype::EmailAddress => {
            let vendored =
                STRING_PATTERN_COMPILED.is_match(value) && EMAIL_PATTERN_COMPILED.is_match(value);
            if !vendored {
                rules |= Rule::VendoredPattern.bit();
            }
            let no_control = !has_ascii_control(value);
            if !no_control {
                rules |= Rule::EmailControl.bit();
            }
            valid = vendored && no_control;
        }
        Datatype::Base64 => {
            let vendored = BASE64_PATTERN_COMPILED.is_match(value);
            if !vendored {
                rules |= Rule::VendoredPattern.bit();
            }
            let encoding = base64::is_valid(value);
            if !encoding {
                rules |= Rule::Base64Encoding.bit();
            }
            valid = vendored && encoding;
        }
        Datatype::DateTimeWithTimezone => unreachable!("the datetime branch returned above"),
    }

    if valid {
        Ok(())
    } else {
        Err(Fault { datatype, rules })
    }
}

/// Parses a value of `DateTimeWithTimezoneDatatype`.
///
/// The function applies the vendored pattern, the corrected date pattern and
/// the RFC 3339 grammar. On success it returns the parsed [`DateTime`]. On
/// failure the fault holds each rule that rejects the value.
pub(crate) fn parse_date_time(value: &str) -> Result<DateTime, Fault> {
    let vendored = DATE_TIME_PATTERN_COMPILED.is_match(value);
    let corrected = value != "19-02-29T00:00:00Z"
        && (vendored || DATE_TIME_PATTERN_COMPILED.is_match(&datetime::correct(value)));
    let parsed = datetime::parse_rfc3339(value);

    let mut rules = 0u8;
    if !vendored {
        rules |= Rule::VendoredPattern.bit();
    }
    if !corrected {
        rules |= Rule::CorrectedDatePattern.bit();
    }
    if parsed.is_none() {
        rules |= Rule::DateTimeGrammar.bit();
    }

    match parsed {
        Some(parsed) if corrected => Ok(parsed),
        _ => Err(Fault {
            datatype: Datatype::DateTimeWithTimezone,
            rules,
        }),
    }
}

/// Tells whether `value` holds an ASCII control character.
///
/// The range is U+0000 to U+001F, and U+007F. The function applies no other
/// email rule.
fn has_ascii_control(value: &str) -> bool {
    value.bytes().any(|byte| byte.is_ascii_control())
}

/// The `pattern` of `DateDatatype` in the vendored schema.
const DATE_PATTERN: &str = r"^(((2000|2400|2800|(19|2[0-9](0[48]|[2468][048]|[13579][26])))-02-29)|(((19|2[0-9])[0-9]{2})-02-(0[1-9]|1[0-9]|2[0-8]))|(((19|2[0-9])[0-9]{2})-(0[13578]|10|12)-(0[1-9]|[12][0-9]|3[01]))|(((19|2[0-9])[0-9]{2})-(0[469]|11)-(0[1-9]|[12][0-9]|30)))(Z|(-((0[0-9]|1[0-2]):00|0[39]:30)|\+((0[0-9]|1[0-4]):00|(0[34569]|10):30|(0[58]|12):45)))?$";

/// The `pattern` of `DateTimeWithTimezoneDatatype` in the vendored schema.
const DATE_TIME_PATTERN: &str = r"^(((2000|2400|2800|(19|2[0-9](0[48]|[2468][048]|[13579][26])))-02-29)|(((19|2[0-9])[0-9]{2})-02-(0[1-9]|1[0-9]|2[0-8]))|(((19|2[0-9])[0-9]{2})-(0[13578]|10|12)-(0[1-9]|[12][0-9]|3[01]))|(((19|2[0-9])[0-9]{2})-(0[469]|11)-(0[1-9]|[12][0-9]|30)))T(2[0-3]|[01][0-9]):([0-5][0-9]):([0-5][0-9])(\.[0-9]+)?(Z|(-((0[0-9]|1[0-2]):00|0[39]:30)|\+((0[0-9]|1[0-4]):00|(0[34569]|10):30|(0[58]|12):45)))$";

/// The `pattern` of `URIDatatype` in the vendored schema.
const URI_PATTERN: &str = r"^[a-zA-Z][a-zA-Z0-9+\-.]+:.+$";

/// The `pattern` of `StringDatatype` in the vendored schema.
const STRING_PATTERN: &str = r"^\S(.*\S)?$";

/// The `pattern` of `EmailAddressDatatype` in the vendored schema.
const EMAIL_PATTERN: &str = r"^.+@.+$";

/// The `pattern` of `Base64Datatype` in the vendored schema.
const BASE64_PATTERN: &str = r"^[0-9A-Za-z+/]+={0,2}$";

/// The compiled [`DATE_PATTERN`].
static DATE_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(DATE_PATTERN));

/// The compiled [`DATE_TIME_PATTERN`].
static DATE_TIME_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(DATE_TIME_PATTERN));

/// The compiled [`URI_PATTERN`].
static URI_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(URI_PATTERN));

/// The compiled [`STRING_PATTERN`].
static STRING_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(STRING_PATTERN));

/// The compiled [`EMAIL_PATTERN`].
static EMAIL_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(EMAIL_PATTERN));

/// The compiled [`BASE64_PATTERN`].
static BASE64_PATTERN_COMPILED: LazyLock<Pattern> = LazyLock::new(|| compile(BASE64_PATTERN));

/// Compiles a vendored pattern of the schema dialect.
///
/// A failure is a defect of this binding, not an input failure, because the
/// six sources are constants that the archive tests compare with the pinned
/// schema.
fn compile(source: &str) -> Pattern {
    Pattern::new(Dialect::Schema, source).expect("a vendored pattern compiles")
}
