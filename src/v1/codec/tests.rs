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

//! The tests of the crate-private codec.
//!
//! The archive tests read the pinned archive through
//! `crate::v1::pattern::tests::pinned_archive`, so they fail when
//! `OSCAL_SPECS_ARCHIVE` is missing. No test cites a parse or serialization
//! requirement: the public operations of issue #13 add those citations.

use super::*;
use crate::v1::Category;
use crate::v1::json::canonical::canonical_form;
use crate::v1::json::{Value, read};
use crate::v1::model::keys::KEYS;
use crate::v1::model::*;
use crate::v1::pattern::tests::pinned_archive;
use crate::v1::schema;

/// The default `last-modified` member of a test catalog.
const LAST_MODIFIED: &str = r#""last-modified":"2024-01-02T03:04:05Z""#;

/// Returns the JSON text of a minimal valid catalog.
///
/// `metadata_extra` replaces the default `last-modified` member when it is not
/// empty. `back_matter` is a complete `back-matter` object when it is not
/// empty. The result uses the property order of the generated model, so a
/// caller can compare an encoding with this text.
fn catalog(metadata_extra: &str, back_matter: &str) -> String {
    let mut text = String::from(
        r#"{"catalog":{"uuid":"11111111-1111-4111-8111-111111111111","metadata":{"title":"Test","#,
    );
    text.push_str(if metadata_extra.is_empty() {
        LAST_MODIFIED
    } else {
        metadata_extra
    });
    text.push_str(r#","version":"1","oscal-version":"1.2.3"}"#);
    if !back_matter.is_empty() {
        text.push_str(",\"back-matter\":");
        text.push_str(back_matter);
    }
    text.push_str("}}");
    text
}

/// Reads JSON text and panics when the text is not JSON.
fn read_text(text: &str) -> Value {
    read(text.as_bytes()).expect("the test JSON is valid")
}

/// Decodes and encodes a catalog with the supplied metadata member.
fn encoded_catalog(metadata_extra: &str) -> String {
    let text = catalog(metadata_extra, "");
    let tree = read_text(&text);
    let document = decode::<CatalogDocument>(&tree).expect("the catalog decodes");
    encode_text(&document)
}

/// Returns the canonical form of a JSON text.
fn canonical(text: &str) -> String {
    let tree = read_text(text);
    canonical_value(&tree)
}

/// Returns the canonical form of a JSON tree.
fn canonical_value(tree: &Value) -> String {
    canonical_form(tree).expect("the test JSON has a canonical form")
}

/// Returns the `(path, bytes)` of each `.json` file in one corpus directory.
fn corpus_files(directory: &str) -> Vec<(String, Vec<u8>)> {
    let archive = pinned_archive();
    let prefix = format!("corpus/1.2.3/documents/{directory}/");
    let files: Vec<(String, Vec<u8>)> = archive
        .files()
        .filter(|(path, _)| path.starts_with(&prefix) && path.ends_with(".json"))
        .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
        .collect();
    assert!(
        !files.is_empty(),
        "the archive has {directory} corpus documents"
    );
    files
}

/// Reads, checks and decodes one valid corpus document.
fn checked_document(
    path: &str,
    bytes: &[u8],
) -> (
    Value,
    &'static crate::v1::schema::DocumentType,
    OscalDocument,
) {
    let tree = read(bytes).unwrap_or_else(|error| panic!("{path} reads: {error}"));
    let document_type =
        schema::check(&tree).unwrap_or_else(|error| panic!("{path} conforms: {error}"));
    let document =
        decode::<OscalDocument>(&tree).unwrap_or_else(|error| panic!("{path} decodes: {error}"));
    (tree, document_type, document)
}

/// Asserts that `document` has the variant that `body_field` names.
fn assert_document_variant(document: &OscalDocument, body_field: &str, path: &str) {
    let matches = matches!(
        (body_field, document),
        ("assessment-plan", OscalDocument::AssessmentPlan(_))
            | ("assessment-results", OscalDocument::AssessmentResults(_))
            | ("catalog", OscalDocument::Catalog(_))
            | (
                "component-definition",
                OscalDocument::ComponentDefinition(_)
            )
            | ("mapping-collection", OscalDocument::MappingCollection(_))
            | (
                "plan-of-action-and-milestones",
                OscalDocument::PlanOfActionAndMilestones(_)
            )
            | ("profile", OscalDocument::Profile(_))
            | ("system-security-plan", OscalDocument::SystemSecurityPlan(_))
    );
    assert!(matches, "{path} decoded the variant for {body_field}");
}

/// Returns a back-matter object whose first hash uses `algorithm`.
fn back_matter(algorithm: &str) -> String {
    format!(
        r#"{{"resources":[{{"uuid":"33333333-3333-4333-8333-333333333333","rlinks":[{{"href":"https://example.org/resource","hashes":[{{"algorithm":"{algorithm}","value":"abc"}}]}}]}}]}}"#
    )
}

/// Returns one mapping object in the property order of the model.
fn mapping() -> String {
    concat!(
        r#"{"uuid":"44444444-4444-4444-8444-444444444444","#,
        r#""source-resource":{"type":"catalog","href":"https://example.org/source"},"#,
        r#""target-resource":{"type":"profile","href":"https://example.org/target"},"#,
        r#""maps":[{"#,
        r#""uuid":"55555555-5555-4555-8555-555555555555","relationship":"equivalent","#,
        r#""sources":[{"type":"control","id-ref":"ac-1"}],"#,
        r#""targets":[{"type":"control","id-ref":"ac-2"}]"#,
        r#"}]}"#
    )
    .to_string()
}

/// Asserts the category, prefix, reason and location of an internal decode
/// failure.
fn check_decode_error<T>(value: &Value, reason: &str, location: &str)
where
    T: Decode + core::fmt::Debug,
{
    let error = decode::<T>(value).expect_err("the value does not decode");
    assert_eq!(error.category(), Category::Parse, "{error}");
    assert!(error.message().starts_with(INTERNAL), "{error}");
    assert!(error.message().contains(reason), "{error}");
    assert!(
        error.message().ends_with(&format!("location {location}")),
        "{error}"
    );
}

/// The encoder writes each member under its OSCAL key.
#[test]
fn output_uses_the_oscal_keys() {
    let href =
        UriReferenceDatatype::new("https://example.org").expect("the URI reference is valid");
    let mut link = Link::new(href);
    link.media_type = Some(StringDatatype::new("text/html").expect("the string is valid"));
    assert_eq!(
        encode_text(&link),
        r#"{"href":"https://example.org","media-type":"text/html"}"#
    );

    let mut address = Address::new();
    address.r#type = Some(AddressType::Work);
    assert_eq!(encode_text(&address), r#"{"type":"work"}"#);
}

/// An absent optional member is omitted.
#[test]
fn absent_optional_members_are_omitted() {
    let href =
        UriReferenceDatatype::new("https://example.org").expect("the URI reference is valid");
    let link = Link::new(href);
    assert_eq!(encode_text(&link), r#"{"href":"https://example.org"}"#);
}

/// A datetime keeps its offset and its instant.
#[test]
fn datetime_keeps_its_offset() {
    let encoded = encoded_catalog(r#""last-modified":"2024-01-02T03:04:05-05:00""#);
    assert!(
        encoded.contains(r#""last-modified":"2024-01-02T03:04:05-05:00""#),
        "{encoded}"
    );
}

/// A zero offset and trailing fraction zeros stay equivalent in canonical
/// form.
#[test]
fn zero_offset_and_trailing_zeros_stay_equivalent() {
    let first = catalog(r#""last-modified":"2024-01-02T03:04:05.120+00:00""#, "");
    let second = catalog(r#""last-modified":"2024-01-02T03:04:05.12Z""#, "");
    let tree = read_text(&first);
    let document = decode::<CatalogDocument>(&tree).expect("the first catalog decodes");
    let encoded = encode_text(&document);
    assert!(
        encoded.contains(r#""last-modified":"2024-01-02T03:04:05.120+00:00""#),
        "{encoded}"
    );
    assert_eq!(canonical(&encoded), canonical(&second));
}

/// A datetime keeps every significant fraction digit.
#[test]
fn significant_fraction_digits_are_kept() {
    let encoded = encoded_catalog(r#""last-modified":"2024-01-02T03:04:05.1234567Z""#);
    assert!(
        encoded.contains(r#""last-modified":"2024-01-02T03:04:05.1234567Z""#),
        "{encoded}"
    );
}

/// An open enum keeps an unlisted value at any depth.
#[test]
fn open_enum_keeps_an_unlisted_value_at_depth() {
    let text = catalog("", &back_matter("MD5"));
    let tree = read_text(&text);
    let document = decode::<CatalogDocument>(&tree).expect("the catalog decodes");
    let algorithm = &document
        .catalog
        .back_matter
        .as_ref()
        .expect("the catalog has back matter")
        .resources[0]
        .rlinks[0]
        .hashes[0]
        .algorithm;
    assert!(matches!(algorithm, HashAlgorithm::Unlisted(_)));
    assert_eq!(algorithm.as_str(), "MD5");
    assert!(
        encode_text(&document).contains(r#""algorithm":"MD5""#),
        "the unlisted value is encoded"
    );

    let text = catalog("", &back_matter("SHA-256"));
    let tree = read_text(&text);
    let document = decode::<CatalogDocument>(&tree).expect("the catalog decodes");
    let algorithm = &document
        .catalog
        .back_matter
        .as_ref()
        .expect("the catalog has back matter")
        .resources[0]
        .rlinks[0]
        .hashes[0]
        .algorithm;
    assert!(matches!(algorithm, HashAlgorithm::Sha256));
}

/// A number keeps its text through a round trip.
#[test]
fn numbers_keep_their_text() {
    let integer =
        decode::<PositiveIntegerDatatype>(&read_text("1.0")).expect("the positive integer decodes");
    assert_eq!(encode_text(&integer), "1.0");

    let non_negative = decode::<NonNegativeIntegerDatatype>(&read_text("1e2"))
        .expect("the non-negative integer decodes");
    assert_eq!(encode_text(&non_negative), "1e2");

    let decimal = decode::<DecimalDatatype>(&read_text("0.50")).expect("the decimal decodes");
    assert_eq!(encode_text(&decimal), "0.50");

    let error = PositiveIntegerDatatype::new("0").expect_err("zero is not positive");
    assert_eq!(
        error.message(),
        "the value is not a valid PositiveIntegerDatatype: it is less than 1"
    );
    let error = NonNegativeIntegerDatatype::new("-1").expect_err("the integer is negative");
    assert_eq!(
        error.message(),
        "the value is not a valid NonNegativeIntegerDatatype: it is less than 0"
    );
    let error = IntegerDatatype::new("1.5").expect_err("the number is not an integer");
    assert_eq!(
        error.message(),
        "the value is not a valid IntegerDatatype: it is not an integer"
    );
}

/// A union branch follows its distinguishing property.
#[test]
fn union_branch_follows_the_distinguishing_property() {
    let values = r#"{"id":"p","values":["a"]}"#;
    let parameter = decode::<Parameter>(&read_text(values)).expect("the parameter decodes");
    assert!(matches!(parameter, Parameter::Values(_)));
    assert_eq!(encode_text(&parameter), values);

    let select = r#"{"id":"p"}"#;
    let parameter = decode::<Parameter>(&read_text(select)).expect("the parameter decodes");
    assert!(matches!(parameter, Parameter::Select(_)));
    assert_eq!(encode_text(&parameter), select);
}

/// The single-or-many form keeps its input form.
#[test]
fn single_or_many_keeps_its_form() {
    let one = mapping();
    let decoded =
        decode::<MappingCollectionMappings>(&read_text(&one)).expect("the mapping decodes");
    assert!(matches!(decoded, MappingCollectionMappings::One(_)));
    assert_eq!(encode_text(&decoded), one);

    let many = format!("[{one}]");
    let decoded =
        decode::<MappingCollectionMappings>(&read_text(&many)).expect("the mapping list decodes");
    assert!(matches!(decoded, MappingCollectionMappings::Many(_)));
    assert_eq!(encode_text(&decoded), many);
}

/// Each decode failure is an internal parse error with the location of the
/// failing value.
#[test]
fn decode_failures_are_internal_errors() {
    check_decode_error::<Link>(
        &Value::String("not an object".to_string()),
        "the value is not an object",
        "$",
    );
    check_decode_error::<Link>(
        &read_text(r#"{"unknown":1}"#),
        "the member is not in the model",
        "$['unknown']",
    );
    check_decode_error::<Link>(
        &read_text(r#"{"media-type":"text/html"}"#),
        "the required member `href` is absent",
        "$",
    );
    check_decode_error::<Link>(
        &Value::Object(vec![
            (
                "href".to_string(),
                Value::String("https://example.org".to_string()),
            ),
            (
                "href".to_string(),
                Value::String("https://example.org".to_string()),
            ),
        ]),
        "the member appears twice",
        "$['href']",
    );
    check_decode_error::<MappingItemType>(
        &Value::String("other".to_string()),
        "the value is not in the closed enum `MappingItemType`",
        "$",
    );
    check_decode_error::<TokenDatatype>(
        &Value::String("a b".to_string()),
        "the value is not a valid TokenDatatype",
        "$",
    );
    check_decode_error::<Link>(
        &read_text(r#"{"href":"https://example.org","media-type":null}"#),
        "the value is not a string",
        "$['media-type']",
    );
    check_decode_error::<ParameterWithValues>(
        &read_text(r#"{"values":"not an array"}"#),
        "the value is not an array",
        "$['values']",
    );
    check_decode_error::<OscalDocument>(
        &Value::Object(Vec::new()),
        "the value names no document type",
        "$",
    );
}

/// The string writer uses the RFC 8785 escapes and keeps U+2028 and an emoji
/// as their own characters.
#[test]
fn strings_use_the_json_escapes() {
    let mut writer = Writer::default();
    writer.string("\"\\\u{0008}\u{001f}\u{2028}\u{1f600}");
    let expected = concat!(
        "\"",
        "\\\"",
        "\\\\",
        "\\b",
        "\\u001f",
        "\u{2028}",
        "\u{1f600}",
        "\""
    );
    assert_eq!(writer.output, expected);
}

/// The text and byte entry functions use the same writer.
#[test]
fn text_and_bytes_come_from_one_writer() {
    for (path, bytes) in corpus_files("valid") {
        let (_, _, document) = checked_document(&path, &bytes);
        assert_eq!(
            encode_bytes(&document),
            encode_text(&document).into_bytes(),
            "{path}"
        );
    }
}

/// The output of a valid document holds no JSON null.
#[test]
fn output_holds_no_null() {
    for (path, bytes) in corpus_files("valid") {
        let (_, _, document) = checked_document(&path, &bytes);
        let encoded = encode_text(&document);
        let output =
            read(encoded.as_bytes()).unwrap_or_else(|error| panic!("{path} output reads: {error}"));
        let mut holds_null = false;
        output.visit(&mut |_, value| {
            if matches!(value, Value::Null) {
                holds_null = true;
            }
        });
        assert!(!holds_null, "{path} output holds null");
    }
}

/// Each invalid corpus document that the reader accepts decodes without a
/// panic, even without the schema check that a valid caller would run.
#[test]
fn invalid_corpus_documents_decode_without_a_panic() {
    let mut readable = 0;
    let mut decoded = 0;
    for (_, bytes) in corpus_files("invalid") {
        let Ok(tree) = read(&bytes) else {
            continue;
        };
        readable += 1;
        if decode::<OscalDocument>(&tree).is_ok() {
            decoded += 1;
        }
    }
    assert!(
        readable > 0,
        "the reader accepted at least one invalid file"
    );
    assert!(decoded > 0, "at least one invalid file decoded");
}

/// Each valid corpus document round-trips to the same canonical form, with
/// only OSCAL keys.
#[test]
fn valid_corpus_documents_round_trip() {
    let files = corpus_files("valid");
    assert_eq!(files.len(), 39, "the valid corpus has 39 JSON documents");
    let keys: std::collections::BTreeSet<&str> = KEYS
        .iter()
        .flat_map(|(_, fields)| fields.iter().map(|(_, key)| *key))
        .collect();
    let mut seen = 0;
    for (path, bytes) in files {
        let (tree, document_type, document) = checked_document(&path, &bytes);
        assert_document_variant(&document, document_type.body_field(), &path);
        let encoded = encode_text(&document);
        let output =
            read(encoded.as_bytes()).unwrap_or_else(|error| panic!("{path} output reads: {error}"));
        let output_type = schema::check(&output)
            .unwrap_or_else(|error| panic!("{path} output conforms: {error}"));
        assert_eq!(
            output_type.body_field(),
            document_type.body_field(),
            "{path} output document type"
        );
        assert_eq!(
            canonical_value(&output),
            canonical_value(&tree),
            "{path} canonical form"
        );
        output.visit(&mut |_, value| {
            if let Value::Object(members) = value {
                for (name, _) in members {
                    assert!(
                        keys.contains(name.as_str()),
                        "{path} output member {name:?} is not an OSCAL key"
                    );
                }
            }
        });
        seen += 1;
    }
    assert_eq!(seen, 39, "the test saw every valid corpus document");
}

/// A catalog with 62 nested part levels round-trips on a 1 MiB stack.
#[test]
fn deepest_catalog_round_trips_on_a_small_stack() {
    let mut part = String::from(r#"{"name":"p"}"#);
    for _ in 1..62 {
        part = format!(r#"{{"name":"p","parts":[{part}]}}"#);
    }
    let tree = format!(
        r#"{{"catalog":{{"uuid":"11111111-1111-4111-8111-111111111111","metadata":{{"title":"T","last-modified":"2024-01-02T03:04:05Z","version":"1","oscal-version":"1.2.3"}},"controls":[{{"id":"c","title":"C","parts":[{part}]}}]}}}}"#
    );
    let result = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(move || {
            let tree = read(tree.as_bytes()).expect("the deep tree reads");
            let document = decode::<CatalogDocument>(&tree).expect("the deep catalog decodes");
            let encoded = encode_text(&document);
            let output = read(encoded.as_bytes()).expect("the deep output reads");
            assert_eq!(
                canonical_value(&output),
                canonical_value(&tree),
                "the deep catalog keeps its canonical form"
            );
        })
        .expect("the small-stack thread starts")
        .join();
    assert!(result.is_ok(), "the small-stack thread failed: {result:?}");
}
