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

//! The scenario-vector tests and the archive tests of the datatype checks.
//!
//! The behavior tests use literal values and need no archive. The archive
//! tests compare the vendored pattern constants with the pinned schema, and
//! check that no checked definition holds an additional validation keyword.
//! The tests do not cite the requirements of the scenarios: the scenarios
//! describe operations that this crate does not have yet.

use super::{
    BASE64_PATTERN, DATE_PATTERN, DATE_TIME_PATTERN, Datatype, EMAIL_PATTERN, Fault, Rule,
    STRING_PATTERN, URI_PATTERN, check, parse_date_time,
};
use crate::v1::json::Value;
use crate::v1::pattern::tests::{archive_value, datatype_pattern, member, pinned_archive};

/// The schema path in the pinned archive.
const SCHEMA_PATH: &str = "schemas/1.2.3/oscal_complete_schema.json";

/// Reads the `definitions` object of the schema.
fn definitions(schema: &Value) -> &[(String, Value)] {
    match member(schema, "definitions") {
        Some(Value::Object(definitions)) => definitions,
        _ => panic!("the schema has no object definitions"),
    }
}

/// Finds one definition of the schema.
fn definition<'a>(schema: &'a Value, name: &str) -> &'a Value {
    definitions(schema)
        .iter()
        .find(|(candidate, _)| candidate == name)
        .map(|(_, definition)| definition)
        .unwrap_or_else(|| panic!("the schema has no definition {name}"))
}

/// Returns the rules of a fault as a vector, in their reporting order.
fn rejected_rules(fault: &Fault) -> Vec<Rule> {
    fault.rules().collect()
}

/// A datetime keeps seven significant fraction digits, its offset and its
/// instant.
#[test]
fn datetime_keeps_seven_fraction_digits() {
    let value = parse_date_time("2024-01-02T03:04:05.1234567Z").unwrap();
    assert_eq!(value.year(), 2024);
    assert_eq!(value.month(), 1);
    assert_eq!(value.day(), 2);
    assert_eq!(value.hour(), 3);
    assert_eq!(value.minute(), 4);
    assert_eq!(value.second(), 5);
    assert_eq!(value.fraction(), "1234567");
    assert_eq!(value.offset_minutes(), 0);
    assert_eq!(value.unix_seconds(), 1_704_164_645);
}

/// The two email patterns accept a short address.
#[test]
fn short_email_address_is_accepted() {
    assert_eq!(check(Datatype::EmailAddress, "a@b"), Ok(()));
}

/// Each invalid reference gets a fault whose only rule is the URI grammar.
#[test]
fn invalid_references_are_rejected() {
    for value in [
        "a b",
        "%zz",
        "http://[x",
        "#a ",
        "java\tscript:alert(1)",
        "http://é.example/",
        "/a\\b",
        "#a\n",
    ] {
        let fault = check(Datatype::UriReference, value).unwrap_err();
        assert_eq!(rejected_rules(&fault), [Rule::UriGrammar], "{value:?}");
    }
}

/// An invalid absolute URI fails the URI grammar, while `http:` fails only the
/// vendored pattern because RFC 3986 accepts an empty path after a scheme.
#[test]
fn invalid_uris_are_rejected() {
    let fault = check(Datatype::Uri, "http://exa mple.org").unwrap_err();
    assert_eq!(rejected_rules(&fault), [Rule::UriGrammar]);

    let fault = check(Datatype::Uri, "http:").unwrap_err();
    assert_eq!(rejected_rules(&fault), [Rule::VendoredPattern]);
}

/// The valid references and absolute URIs pass both of their rules.
#[test]
fn valid_references_and_uris_are_accepted() {
    for value in [
        "#a",
        "../x",
        "a%20b",
        "./a:b",
        "//h/p",
        "?q",
        "https://example.org/a",
        "ftp://u:pw@h:21/x",
        "http://[::1]/",
        "",
    ] {
        assert_eq!(check(Datatype::UriReference, value), Ok(()), "{value:?}");
    }
    for value in ["https://example.org/ns", "urn:example:ns"] {
        assert_eq!(check(Datatype::Uri, value), Ok(()), "{value:?}");
    }
}

/// Each ASCII control character rejects an email address through the email
/// control rule, and through no other rule.
#[test]
fn email_addresses_with_a_control_character_are_rejected() {
    for value in ["a@b\u{1}.org", "a@b\u{7f}.org"] {
        let fault = check(Datatype::EmailAddress, value).unwrap_err();
        assert_eq!(rejected_rules(&fault), [Rule::EmailControl], "{value:?}");
    }
}

/// The email check adds no rule against a non-ASCII address.
#[test]
fn international_email_address_is_accepted() {
    assert_eq!(check(Datatype::EmailAddress, "用户@例子.广告"), Ok(()));
}

/// A two-digit year fails the corrected date pattern and the RFC 3339 grammar,
/// but the vendored pattern accepts it.
#[test]
fn two_digit_year_datetime_is_rejected() {
    let fault = check(Datatype::DateTimeWithTimezone, "19-02-29T00:00:00Z").unwrap_err();
    assert_eq!(
        rejected_rules(&fault),
        [Rule::CorrectedDatePattern, Rule::DateTimeGrammar]
    );
}

/// The corrected date patterns accept the leap days and offsets of the
/// scenario vectors, and reject each value that no correction accepts.
#[test]
fn corrected_date_patterns_decide_the_vectors() {
    let cases = [
        (Datatype::DateTimeWithTimezone, "1996-02-29T00:00:00Z", true),
        (Datatype::Date, "1996-02-29", true),
        (
            Datatype::DateTimeWithTimezone,
            "1997-02-29T00:00:00Z",
            false,
        ),
        (Datatype::Date, "19-02-29", false),
        (Datatype::Date, "1904-02-29", true),
        (Datatype::Date, "1997-02-29", false),
        (Datatype::Date, "1900-02-29", false),
        (
            Datatype::DateTimeWithTimezone,
            "2100-02-29T00:00:00Z",
            false,
        ),
        (
            Datatype::DateTimeWithTimezone,
            "2026-07-01T12:00:00-02:30",
            true,
        ),
        (Datatype::Date, "2026-07-01+13:45", true),
        (
            Datatype::DateTimeWithTimezone,
            "2026-07-01T12:00:00-14:00",
            true,
        ),
        (
            Datatype::DateTimeWithTimezone,
            "2026-07-01T12:00:00+14:30",
            false,
        ),
        (
            Datatype::DateTimeWithTimezone,
            "1996-02-29T00:00:00-02:30",
            true,
        ),
    ];
    for (datatype, value, valid) in cases {
        assert_eq!(check(datatype, value).is_ok(), valid, "{value:?}");
    }
}

/// The correction rejects only the two named two-digit-year values. A date
/// with an offset keeps the result of the vendored pattern or of the
/// correction.
#[test]
fn two_digit_year_date_with_an_offset_keeps_the_vendored_result() {
    for value in [
        "19-02-29Z",
        "19-02-29+05:00",
        "19-02-29+13:45",
        "19-02-29-14:00",
    ] {
        assert_eq!(check(Datatype::Date, value), Ok(()), "{value:?}");
    }
}

/// RFC 3339 accepts a lower-case offset letter, while the vendored pattern
/// does not.
#[test]
fn lowercase_offset_letter_is_rejected() {
    let fault = check(Datatype::DateTimeWithTimezone, "2026-01-01T00:00:00z").unwrap_err();
    assert_eq!(
        rejected_rules(&fault),
        [Rule::VendoredPattern, Rule::CorrectedDatePattern]
    );
}

/// The base64 rule rejects a missing padding and non-zero pad bits, and accepts
/// a valid encoding.
#[test]
fn base64_vectors() {
    for value in ["QQ", "QR=="] {
        let fault = check(Datatype::Base64, value).unwrap_err();
        assert_eq!(rejected_rules(&fault), [Rule::Base64Encoding], "{value:?}");
    }
    assert_eq!(check(Datatype::Base64, "QQ=="), Ok(()));
}

/// A fault names its definition and each rejected rule in reporting order.
#[test]
fn fault_names_the_definition_and_the_rules() {
    let base64 = check(Datatype::Base64, "QQ").unwrap_err();
    assert_eq!(
        base64.to_string(),
        "the value is not a valid Base64Datatype: it is not a base64 encoding of RFC 4648 with padding and zero pad bits"
    );
    assert_eq!(base64.datatype(), Datatype::Base64);

    let datetime = check(Datatype::DateTimeWithTimezone, "19-02-29T00:00:00Z").unwrap_err();
    assert_eq!(
        datetime.to_string(),
        "the value is not a valid DateTimeWithTimezoneDatatype: it does not match the date pattern with the correction of PRS-028, and it does not match the production date-time of RFC 3339"
    );

    let expected_requirements = [
        None,
        Some("PRS-028"),
        Some("PRS-019"),
        Some("PRS-017"),
        Some("PRS-018"),
        Some("PRS-033"),
    ];
    for (rule, expected) in Rule::ALL.into_iter().zip(expected_requirements) {
        assert_eq!(rule.requirement(), expected);
    }
}

/// The definition names map to their datatypes and to no other datatype.
#[test]
fn definition_names_map_to_datatypes() {
    for datatype in Datatype::ALL {
        assert_eq!(
            Datatype::from_definition(datatype.definition()),
            Some(datatype)
        );
    }
    assert_eq!(Datatype::from_definition("StringDatatype"), None);
    assert_eq!(Datatype::from_definition("MarkupLineDatatype"), None);
}

/// Each vendored pattern constant equals the pattern of its definition in the
/// pinned schema.
#[test]
fn vendored_pattern_constants_are_the_schema_patterns() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, SCHEMA_PATH);

    assert_eq!(datatype_pattern(&schema, "DateDatatype"), DATE_PATTERN);
    assert_eq!(
        datatype_pattern(&schema, "DateTimeWithTimezoneDatatype"),
        DATE_TIME_PATTERN
    );
    assert_eq!(datatype_pattern(&schema, "URIDatatype"), URI_PATTERN);
    assert_eq!(datatype_pattern(&schema, "StringDatatype"), STRING_PATTERN);
    assert_eq!(
        datatype_pattern(&schema, "EmailAddressDatatype"),
        EMAIL_PATTERN
    );
    assert_eq!(datatype_pattern(&schema, "Base64Datatype"), BASE64_PATTERN);

    let reference = definition(&schema, "URIReferenceDatatype");
    assert!(member(reference, "pattern").is_none());
    assert!(member(reference, "allOf").is_none());
}

/// The only schema definitions with a `format` keyword are the four checked
/// datatypes that have one.
#[test]
fn format_keywords_belong_to_checked_datatypes() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, SCHEMA_PATH);
    let mut actual = Vec::new();

    for (name, value) in definitions(&schema) {
        let direct = member(value, "format").is_some();
        let in_all_of = match member(value, "allOf") {
            Some(Value::Array(items)) => items.iter().any(|item| member(item, "format").is_some()),
            _ => false,
        };
        if direct || in_all_of {
            actual.push(name.clone());
        }
    }
    actual.sort();

    assert_eq!(
        actual,
        [
            "DateTimeWithTimezoneDatatype",
            "EmailAddressDatatype",
            "URIDatatype",
            "URIReferenceDatatype",
        ]
    );
    for name in actual {
        assert!(Datatype::from_definition(&name).is_some(), "{name}");
    }
}

/// The checked definitions hold no validation keyword that the check does not
/// apply.
#[test]
fn checked_definitions_hold_no_other_rule() {
    let archive = pinned_archive();
    let schema = archive_value(&archive, SCHEMA_PATH);
    let allowed = [
        "description",
        "type",
        "pattern",
        "format",
        "contentEncoding",
        "allOf",
    ];

    for datatype in Datatype::ALL {
        let value = definition(&schema, datatype.definition());
        let Value::Object(members) = value else {
            panic!("{} is not an object", datatype.definition());
        };
        for (name, _) in members {
            assert!(
                allowed.contains(&name.as_str()),
                "{} has member {name}",
                datatype.definition()
            );
        }
        if let Some(type_value) = member(value, "type") {
            assert_eq!(
                type_value,
                &Value::String("string".to_string()),
                "{}",
                datatype.definition()
            );
        }

        if let Some(Value::Array(items)) = member(value, "allOf") {
            for item in items {
                let Value::Object(item_members) = item else {
                    panic!(
                        "an allOf item of {} is not an object",
                        datatype.definition()
                    );
                };
                let is_string_reference = item_members.len() == 1
                    && member(item, "$ref")
                        == Some(&Value::String("#/definitions/StringDatatype".to_string()));
                if is_string_reference {
                    continue;
                }
                for (name, _) in item_members {
                    assert!(
                        ["type", "pattern", "format"].contains(&name.as_str()),
                        "{} has an allOf member {name}",
                        datatype.definition()
                    );
                }
                if let Some(type_value) = member(item, "type") {
                    assert_eq!(
                        type_value,
                        &Value::String("string".to_string()),
                        "{}",
                        datatype.definition()
                    );
                }
            }
        }
    }
}

/// An IPv4 tail with a trailing dot fails the URI grammar of both URI
/// datatypes, while the vendored URI pattern accepts the text.
#[test]
fn trailing_dot_ipv4_tail_is_rejected_by_both_uri_checks() {
    for datatype in [Datatype::Uri, Datatype::UriReference] {
        let fault = check(datatype, "http://[::1.2.3.4.]").unwrap_err();
        assert_eq!(rejected_rules(&fault), [Rule::UriGrammar], "{datatype:?}");
    }
}

/// The empty base64 encoding of RFC 4648 fails the vendored pattern of
/// `Base64Datatype`.
#[test]
fn empty_base64_needs_the_vendored_pattern() {
    let fault = check(Datatype::Base64, "").unwrap_err();
    assert_eq!(rejected_rules(&fault), [Rule::VendoredPattern]);
}

/// An email address that the schema patterns reject fails only the vendored
/// pattern rule.
#[test]
fn email_address_needs_the_vendored_patterns() {
    let fault = check(Datatype::EmailAddress, "not an address").unwrap_err();
    assert_eq!(rejected_rules(&fault), [Rule::VendoredPattern]);
}

/// The two-digit year `19-02-29` is accepted by the vendored date pattern and
/// rejected only by the correction.
#[test]
fn two_digit_year_date_is_rejected() {
    let fault = check(Datatype::Date, "19-02-29").unwrap_err();
    assert_eq!(rejected_rules(&fault), [Rule::CorrectedDatePattern]);
}
