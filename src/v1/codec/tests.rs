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
    let files: Vec<_> = archive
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
) -> (Value, &'static schema::DocumentType, OscalDocument) {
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
fn mapping() -> &'static str {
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
        decode::<MappingCollectionMappings>(&read_text(one)).expect("the mapping decodes");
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
    }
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
/// Every union branch follows its distinguishing property and round-trips.
#[test]
fn union_branches_follow_their_distinguishing_property() {
    fn check<T>(json: &str, branch: &str, selected: impl FnOnce(&T) -> bool)
    where
        T: Decode + Encode + PartialEq + core::fmt::Debug,
    {
        let tree = read_text(json);
        let decoded =
            decode::<T>(&tree).unwrap_or_else(|error| panic!("{branch} decodes: {error}"));
        assert!(selected(&decoded), "{branch} is selected");
        let encoded = encode_text(&decoded);
        let output = read_text(&encoded);
        assert_eq!(
            canonical_value(&output),
            canonical_value(&tree),
            "{branch} keeps its canonical form"
        );
        let decoded_again =
            decode::<T>(&output).unwrap_or_else(|error| panic!("{branch} decodes again: {error}"));
        assert_eq!(decoded_again, decoded, "{branch} keeps its branch");
    }

    check::<AssessmentSubject>(
        r#"{"include-all":{}}"#,
        "AssessmentSubject::IncludeAll",
        |value| matches!(value, AssessmentSubject::IncludeAll(_)),
    );
    check::<AssessmentSubject>(
        r#"{"include-subjects":[{"subject-uuid":"11111111-1111-4111-8111-111111111111","type":"component"}]}"#,
        "AssessmentSubject::IncludeSubjects",
        |value| matches!(value, AssessmentSubject::IncludeSubjects(_)),
    );

    check::<CatalogGroup>(
        r#"{"title":"T","controls":[{"id":"c","title":"C"}]}"#,
        "CatalogGroup::Controls",
        |value| matches!(value, CatalogGroup::Controls(_)),
    );
    check::<CatalogGroup>(
        r#"{"title":"T","groups":[{"title":"G"}]}"#,
        "CatalogGroup::Groups",
        |value| matches!(value, CatalogGroup::Groups(_)),
    );

    check::<ConfidenceScore>(
        r#"{"category":"high"}"#,
        "ConfidenceScore::Category",
        |value| matches!(value, ConfidenceScore::Category(_)),
    );
    check::<ConfidenceScore>(
        r#"{"percentage":0.5}"#,
        "ConfidenceScore::Percentage",
        |value| matches!(value, ConfidenceScore::Percentage(_)),
    );

    check::<ControlObjectiveSelection>(
        r#"{"include-all":{}}"#,
        "ControlObjectiveSelection::IncludeAll",
        |value| matches!(value, ControlObjectiveSelection::IncludeAll(_)),
    );
    check::<ControlObjectiveSelection>(
        r#"{"include-objectives":[{"objective-id":"obj"}]}"#,
        "ControlObjectiveSelection::IncludeObjectives",
        |value| matches!(value, ControlObjectiveSelection::IncludeObjectives(_)),
    );

    check::<ControlSelection>(
        r#"{"include-all":{}}"#,
        "ControlSelection::IncludeAll",
        |value| matches!(value, ControlSelection::IncludeAll(_)),
    );
    check::<ControlSelection>(
        r#"{"include-controls":[{"control-id":"ac-1"}]}"#,
        "ControlSelection::IncludeControls",
        |value| matches!(value, ControlSelection::IncludeControls(_)),
    );

    check::<Import>(r#"{"include-all":{}}"#, "Import::IncludeAll", |value| {
        matches!(value, Import::IncludeAll(_))
    });
    check::<Import>(
        r#"{"include-controls":[{}]}"#,
        "Import::IncludeControls",
        |value| matches!(value, Import::IncludeControls(_)),
    );

    check::<InsertControls>(
        r#"{"include-all":{}}"#,
        "InsertControls::IncludeAll",
        |value| matches!(value, InsertControls::IncludeAll(_)),
    );
    check::<InsertControls>(
        r#"{"include-controls":[{}]}"#,
        "InsertControls::IncludeControls",
        |value| matches!(value, InsertControls::IncludeControls(_)),
    );

    check::<Merge>(r#"{"as-is":true}"#, "Merge::AsIs", |value| {
        matches!(value, Merge::AsIs(_))
    });
    check::<Merge>(r#"{"custom":{}}"#, "Merge::Custom", |value| {
        matches!(value, Merge::Custom(_))
    });
    check::<Merge>(r#"{"flat":{}}"#, "Merge::Flat", |value| {
        matches!(value, Merge::Flat(_))
    });

    check::<MetadataParty>(
        r#"{"addresses":[{}]}"#,
        "MetadataParty::Addresses",
        |value| matches!(value, MetadataParty::Addresses(_)),
    );
    check::<MetadataParty>(
        r#"{"location-uuids":["11111111-1111-4111-8111-111111111111"]}"#,
        "MetadataParty::LocationUuids",
        |value| matches!(value, MetadataParty::LocationUuids(_)),
    );

    check::<ModifySetParameter>(
        r#"{"param-id":"p","select":{}}"#,
        "ModifySetParameter::Select",
        |value| matches!(value, ModifySetParameter::Select(_)),
    );
    check::<ModifySetParameter>(
        r#"{"param-id":"p","values":["v"]}"#,
        "ModifySetParameter::Values",
        |value| matches!(value, ModifySetParameter::Values(_)),
    );

    check::<Parameter>(r#"{"id":"p","select":{}}"#, "Parameter::Select", |value| {
        matches!(value, Parameter::Select(_))
    });
    check::<Parameter>(
        r#"{"id":"p","values":["v"]}"#,
        "Parameter::Values",
        |value| matches!(value, Parameter::Values(_)),
    );

    check::<ProfileGroup>(
        r#"{"title":"T","groups":[{"title":"G"}]}"#,
        "ProfileGroup::Groups",
        |value| matches!(value, ProfileGroup::Groups(_)),
    );
    check::<ProfileGroup>(
        r#"{"title":"T","insert-controls":[{"include-all":{}}]}"#,
        "ProfileGroup::InsertControls",
        |value| matches!(value, ProfileGroup::InsertControls(_)),
    );

    check::<TaskTiming>(
        r#"{"at-frequency":{"period":1,"unit":"days"}}"#,
        "TaskTiming::AtFrequency",
        |value| matches!(value, TaskTiming::AtFrequency(_)),
    );
    check::<TaskTiming>(
        r#"{"within-date-range":{"start":"2024-01-02T03:04:05Z","end":"2024-01-03T03:04:05Z"}}"#,
        "TaskTiming::WithinDateRange",
        |value| matches!(value, TaskTiming::WithinDateRange(_)),
    );
    check::<TaskTiming>(
        r#"{"on-date":{"date":"2024-01-02T03:04:05Z"}}"#,
        "TaskTiming::OnDate",
        |value| matches!(value, TaskTiming::OnDate(_)),
    );
}

/// The valid corpus exercises all eight branches of the document union.
#[test]
fn valid_corpus_exercises_each_document_union_branch() {
    let mut seen = std::collections::BTreeSet::new();
    for (path, bytes) in corpus_files("valid") {
        let (_, document_type, document) = checked_document(&path, &bytes);
        assert_document_variant(&document, document_type.body_field(), &path);
        seen.insert(document_type.body_field());
    }
    let expected = std::collections::BTreeSet::from([
        "assessment-plan",
        "assessment-results",
        "catalog",
        "component-definition",
        "mapping-collection",
        "plan-of-action-and-milestones",
        "profile",
        "system-security-plan",
    ]);
    assert_eq!(seen, expected);
}

/// Each generated scalar decoder preserves its checked text.
#[test]
fn all_scalar_decoders_preserve_their_text() {
    macro_rules! string_scalar {
        ($type:ty, $text:literal) => {{
            let expected = format!("\"{}\"", $text);
            let decoded = decode::<$type>(&read_text(&expected))
                .unwrap_or_else(|error| panic!("{} decodes: {error}", stringify!($type)));
            assert_eq!(encode_text(&decoded), expected, "{}", stringify!($type));
        }};
    }
    macro_rules! number_scalar {
        ($type:ty, $text:literal) => {{
            let decoded = decode::<$type>(&read_text($text))
                .unwrap_or_else(|error| panic!("{} decodes: {error}", stringify!($type)));
            assert_eq!(encode_text(&decoded), $text, "{}", stringify!($type));
        }};
    }

    string_scalar!(Base64Datatype, "QQ==");
    string_scalar!(DateDatatype, "2024-01-02");
    string_scalar!(DateTimeWithTimezoneDatatype, "2024-01-02T03:04:05Z");
    string_scalar!(EmailAddressDatatype, "a@example.org");
    string_scalar!(MarkupLineDatatype, "line");
    string_scalar!(MarkupMultilineDatatype, "line");
    string_scalar!(StringDatatype, "text");
    string_scalar!(TokenDatatype, "token");
    string_scalar!(UriDatatype, "https://example.org");
    string_scalar!(UriReferenceDatatype, "../a");
    string_scalar!(UuidDatatype, "11111111-1111-4111-8111-111111111111");

    number_scalar!(DecimalDatatype, "0.50");
    number_scalar!(IntegerDatatype, "-1");
    number_scalar!(NonNegativeIntegerDatatype, "0");
    number_scalar!(PositiveIntegerDatatype, "1");
}

/// The boolean and scalar helpers reject a value of the wrong JSON kind.
#[test]
fn bool_and_scalar_decoders_reject_wrong_json_kinds() {
    let value = decode::<bool>(&Value::Bool(true)).expect("true decodes");
    assert_eq!(encode_text(&value), "true");
    let value = decode::<bool>(&Value::Bool(false)).expect("false decodes");
    assert_eq!(encode_text(&value), "false");

    check_decode_error::<bool>(
        &Value::Number("1".to_string()),
        "the value is not a boolean",
        "$",
    );
    check_decode_error::<IntegerDatatype>(
        &Value::String("1".to_string()),
        "the value is not a number",
        "$",
    );
    check_decode_error::<StringDatatype>(
        &Value::Number("1".to_string()),
        "the value is not a string",
        "$",
    );
}

/// Array failures identify the member and the index of the failing item.
#[test]
fn array_decode_errors_keep_member_and_item_locations() {
    check_decode_error::<ParameterWithValues>(
        &read_text(r#"{"values":["ok",1]}"#),
        "the value is not a string",
        "$['values'][1]",
    );
    check_decode_error::<ParameterWithValues>(
        &Value::Object(vec![
            ("values".to_string(), Value::Array(Vec::new())),
            ("values".to_string(), Value::Array(Vec::new())),
        ]),
        "the member appears twice",
        "$['values']",
    );
}

/// Empty model arrays are omitted, but the explicit `Many` form stays an
/// array even when it has no item.
#[test]
fn empty_arrays_are_omitted_and_an_empty_many_stays_an_array() {
    let parameter = ParameterWithValues::new();
    assert_eq!(encode_text(&parameter), "{}");

    let mut parameter = ParameterWithValues::new();
    parameter
        .values
        .push(StringDatatype::new("a").expect("the string is valid"));
    assert_eq!(encode_text(&parameter), r#"{"values":["a"]}"#);

    let parameter = decode::<ParameterWithValues>(&read_text(r#"{"values":[]}"#))
        .expect("an empty array decodes");
    assert!(parameter.values.is_empty());
    assert_eq!(encode_text(&parameter), "{}");

    let many = MappingCollectionMappings::Many(Vec::new());
    assert_eq!(encode_text(&many), "[]");
    let decoded =
        decode::<MappingCollectionMappings>(&read_text("[]")).expect("an empty many form decodes");
    assert!(matches!(decoded, MappingCollectionMappings::Many(values) if values.is_empty()));
}

/// A struct with no fields encodes as an empty object and rejects any member.
#[test]
fn empty_struct_codecs_reject_members() {
    let include_all =
        decode::<IncludeAll>(&Value::Object(Vec::new())).expect("the empty object decodes");
    assert_eq!(encode_text(&include_all), "{}");
    check_decode_error::<IncludeAll>(
        &read_text(r#"{"extra":1}"#),
        "the member is not in the model",
        "$['extra']",
    );

    let flat = decode::<MergeFlat>(&Value::Object(Vec::new())).expect("the empty object decodes");
    assert_eq!(encode_text(&flat), "{}");
}

/// An unlisted open-enum value still goes through its checked base scalar.
#[test]
fn open_enum_rejects_an_invalid_unlisted_base() {
    check_decode_error::<HashAlgorithm>(
        &Value::String(" MD5".to_string()),
        "the value is not a valid StringDatatype",
        "$",
    );
}

/// The single-or-many decoder reports an invalid item and an invalid single
/// value as internal parse errors.
#[test]
fn single_or_many_reports_decode_errors() {
    check_decode_error::<MappingCollectionMappings>(
        &Value::String("not an object".to_string()),
        "the value is not an object",
        "$",
    );
    check_decode_error::<MappingCollectionMappings>(
        &read_text("[1]"),
        "the value is not an object",
        "$[0]",
    );
}

/// A union and the document union reject a non-object root.
#[test]
fn union_and_document_decoders_reject_non_objects() {
    check_decode_error::<Parameter>(&Value::Array(Vec::new()), "the value is not an object", "$");
    check_decode_error::<OscalDocument>(
        &Value::String("not an object".to_string()),
        "the value is not an object",
        "$",
    );
}
