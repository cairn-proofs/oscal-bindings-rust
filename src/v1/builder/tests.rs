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

//! Tests of the back-matter builders and their validation errors.

use super::*;
use crate::v1::codec;
use crate::v1::model::{HashAlgorithm, StringDatatype, UuidDatatype};
use crate::v1::validate_element;

/// A 64-digit SHA-256 digest.
const H64: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
/// `H64` without its last digit.
const H63: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a0";

/// Returns a hash with the default algorithm.
fn hash() -> Hash {
    HashBuilder::new(H64).build().expect("the hash is valid")
}

/// Returns the one entry at `location`, or panics.
fn entry_at<'a>(error: &'a Error, location: &str) -> &'a Entry {
    error
        .entries()
        .iter()
        .find(|entry| entry.location() == location)
        .unwrap_or_else(|| panic!("no entry at {location}: {error}"))
}

/// BMB-001.01: an omitted algorithm gives SHA-256.
///
/// spec: BMB-001.01
#[test]
fn hash_with_the_default_algorithm() {
    let hash = hash();
    assert_eq!(hash.algorithm, HashAlgorithm::Sha256);
    assert_eq!(&*hash.value, H64);
}

/// BMB-001.02: an explicit algorithm string supplies the algorithm.
///
/// spec: BMB-001.02
#[test]
fn hash_with_an_algorithm_string() {
    let value = H64.repeat(2);
    let hash = HashBuilder::new(value.clone())
        .algorithm("SHA-512")
        .build()
        .expect("the SHA-512 hash is valid");
    assert_eq!(hash.algorithm, HashAlgorithm::Sha512);
    assert_eq!(&*hash.value, value);
}

/// BMB-001.03, ERR-013.01: an algorithm that the schema rejects gives a
/// builder error and not a parse error.
///
/// spec: BMB-001.03 ERR-013.01
#[test]
fn algorithm_that_the_schema_rejects() {
    let error = HashBuilder::new(H64)
        .algorithm(" SHA-256")
        .build()
        .expect_err("the leading space is invalid");
    assert_eq!(error.category(), Category::Builder);
    assert!(!error.is(Category::Parse));
    assert!(!error.entries().is_empty());
    assert!(
        error
            .entries()
            .iter()
            .all(|entry| entry.location().starts_with("$[0]['algorithm']"))
    );
}

/// BMB-001.04: an algorithm outside the listed names is accepted.
///
/// spec: BMB-001.04
#[test]
fn algorithm_that_is_not_listed() {
    let hash = HashBuilder::new(H64)
        .algorithm("SHA-999")
        .build()
        .expect("the schema accepts an unlisted algorithm");
    match hash.algorithm {
        HashAlgorithm::Unlisted(value) => assert_eq!(&*value, "SHA-999"),
        other => panic!("expected an unlisted algorithm, got {other:?}"),
    }
}

/// BMB-001.05: a digest of 63 digits fails the SHA-256 length constraint.
///
/// spec: BMB-001.05
#[test]
fn hash_value_with_the_wrong_length() {
    let error = HashBuilder::new(H63)
        .build()
        .expect_err("SHA-256 needs 64 digits");
    assert_eq!(error.category(), Category::Builder);
    let entry = entry_at(&error, "$[0]['value']");
    assert_eq!(entry.id(), Some("oscal-check-hash-length-SHA2-3-256"));
}

/// BMB-002.01: an rlink with only a reference omits the optional inputs.
///
/// spec: BMB-002.01
#[test]
fn rlink_with_only_a_reference() {
    let rlink = RlinkBuilder::new("https://example.org/a.pdf")
        .build()
        .expect("the rlink is valid");
    assert_eq!(&*rlink.href, "https://example.org/a.pdf");
    assert!(rlink.media_type.is_none());
    assert!(rlink.hashes.is_empty());
    assert_eq!(
        codec::encode_text(&rlink),
        r#"{"href":"https://example.org/a.pdf"}"#
    );
}

/// BMB-002.02: an rlink carries a media type and hashes.
///
/// spec: BMB-002.02
#[test]
fn rlink_with_a_media_type_and_hashes() {
    let rlink = RlinkBuilder::new("https://example.org/a.pdf")
        .media_type("application/pdf")
        .hashes([hash()])
        .build()
        .expect("the rlink is valid");
    assert_eq!(&*rlink.href, "https://example.org/a.pdf");
    assert_eq!(rlink.media_type.as_deref(), Some("application/pdf"));
    assert_eq!(rlink.hashes, vec![hash()]);
}

/// PRS-017.09: a reference with a space fails the URI-reference check.
///
/// spec: PRS-017.09
#[test]
fn rlink_reference_with_a_space() {
    let error = RlinkBuilder::new("a b")
        .build()
        .expect_err("a space is not a URI reference");
    assert_eq!(error.category(), Category::Builder);
    entry_at(&error, "$[0]['href']");
}

/// BMB-002: the complete rlink check covers each hash in its list position.
///
/// spec: BMB-002
#[test]
fn rlink_with_a_hash_of_the_wrong_length() {
    let value = StringDatatype::new(H63).expect("a string");
    let invalid = Hash::new(HashAlgorithm::Sha256, value);
    let error = RlinkBuilder::new("https://example.org/a.pdf")
        .hashes([invalid])
        .build()
        .expect_err("the hash length is invalid");
    assert_eq!(error.category(), Category::Builder);
    let entry = entry_at(&error, "$[0]['hashes'][0]['value']");
    assert_eq!(entry.id(), Some("oscal-check-hash-length-SHA2-3-256"));
}

/// BMB-003: each empty list is an error in the builder category.
///
/// spec: BMB-003
#[test]
fn empty_lists_are_errors() {
    let rlink = RlinkBuilder::new("https://example.org/a")
        .hashes(std::iter::empty::<Hash>())
        .build()
        .expect_err("an empty hash list is invalid");
    assert_eq!(rlink.category(), Category::Builder);
    entry_at(&rlink, "$[0]['hashes']");

    let resource_rlinks = ResourceBuilder::new()
        .rlinks(std::iter::empty::<BackMatterResourceRlink>())
        .build()
        .expect_err("an empty rlink list is invalid");
    assert_eq!(resource_rlinks.category(), Category::Builder);
    entry_at(&resource_rlinks, "$[0]['rlinks']");

    let document_ids = ResourceBuilder::new()
        .document_ids(std::iter::empty::<DocumentIdInput>())
        .build()
        .expect_err("an empty document identifier list is invalid");
    assert_eq!(document_ids.category(), Category::Builder);
    entry_at(&document_ids, "$[0]['document-ids']");
}

/// BMB-003.01: two builds without an identifier or key give two fresh UUID
/// version 4 values.
///
/// spec: BMB-003.01
#[test]
fn resource_gets_a_fresh_identifier() {
    let builder = ResourceBuilder::new().title("T");
    let first = builder.build().expect("the resource is valid");
    let second = builder.build().expect("the resource is valid");
    assert_ne!(first.uuid, second.uuid);
    for uuid in [&first.uuid, &second.uuid] {
        let text = &**uuid;
        UuidDatatype::new(text).expect("the generated identifier is a UUID");
        assert_eq!(text.as_bytes()[14], b'4');
        assert!(matches!(text.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }
}

/// BMB-003.02: omitted optional inputs are absent from the encoded resource.
///
/// spec: BMB-003.02
#[test]
fn omitted_inputs_are_absent() {
    let resource = ResourceBuilder::new()
        .identifier("0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c")
        .title("T")
        .build()
        .expect("the resource is valid");
    assert_eq!(
        codec::encode_text(&resource),
        r#"{"uuid":"0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c","title":"T"}"#
    );
}

/// BMB-003.03: an invalid document identifier reports a builder error at its
/// list position.
///
/// spec: BMB-003.03
#[test]
fn invalid_document_identifier() {
    let error = ResourceBuilder::new()
        .document_ids([DocumentIdInput::new("")])
        .build()
        .expect_err("the empty document identifier is invalid");
    assert_eq!(error.category(), Category::Builder);
    assert!(!error.is(Category::Parse));
    assert!(
        error
            .entries()
            .iter()
            .any(|entry| entry.location().starts_with("$[0]['document-ids'][0]"))
    );

    let resource = ResourceBuilder::new()
        .document_ids([DocumentIdInput::new("doc-1")])
        .build()
        .expect("the document identifier is valid");
    assert_eq!(resource.document_ids.len(), 1);
    assert_eq!(&*resource.document_ids[0].identifier, "doc-1");
}

/// BMB-003.04: two rlinks with one reference and no media type fail the
/// uniqueness constraint.
///
/// spec: BMB-003.04
#[test]
fn two_rlinks_with_one_reference() {
    let first = RlinkBuilder::new("https://example.com/a")
        .build()
        .expect("the rlink is valid");
    let second = RlinkBuilder::new("https://example.com/a")
        .build()
        .expect("the rlink is valid");
    let error = ResourceBuilder::new()
        .rlinks([first, second])
        .build()
        .expect_err("the duplicate rlink is invalid");
    assert_eq!(error.category(), Category::Builder);
    let entry = entry_at(&error, "$[0]['rlinks'][1]");
    assert_eq!(entry.id(), Some("oscal-unique-resource-rlink-href"));
}

/// BMB-004.01: a key gives the UUID version 5 in the contract namespace.
///
/// spec: BMB-004.01
#[test]
fn key_gives_the_identifier() {
    let resource = ResourceBuilder::new()
        .key("https://example.org/policies/access-control")
        .build()
        .expect("the resource is valid");
    assert_eq!(&*resource.uuid, "51beb3e9-30bb-535f-ba49-e68d4661aaa9");
}

/// BMB-004.02: the other inputs do not change the derived identifier.
///
/// spec: BMB-004.02
#[test]
fn other_inputs_do_not_change_the_identifier() {
    let key = "https://example.org/policies/access-control";
    let first = ResourceBuilder::new()
        .key(key)
        .title("A")
        .build()
        .expect("the resource is valid");
    let second = ResourceBuilder::new()
        .key(key)
        .title("B")
        .build()
        .expect("the resource is valid");
    assert_eq!(first.uuid, second.uuid);
}

/// BMB-004.03: the UTF-8 bytes of a key are the UUID name.
///
/// spec: BMB-004.03
#[test]
fn key_name_is_utf8() {
    let resource = ResourceBuilder::new()
        .key("https://example.org/policies/données")
        .build()
        .expect("the resource is valid");
    assert_eq!(&*resource.uuid, "daa01937-2576-5dc8-9fb0-4da240946a5e");
}

/// BMB-004.04, ERR-013.02: a key with an identifier gives a builder error and
/// not a parse error.
///
/// spec: BMB-004.04 ERR-013.02
#[test]
fn key_with_an_identifier() {
    let error = ResourceBuilder::new()
        .key("https://example.org/policies/access-control")
        .identifier("0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c")
        .build()
        .expect_err("the key and identifier are alternatives");
    assert_eq!(error.category(), Category::Builder);
    assert!(!error.is(Category::Parse));
    assert!(error.entries().is_empty());
}

/// BMB-004.05: an empty key gives a builder error.
///
/// spec: BMB-004.05
#[test]
fn empty_key() {
    let error = ResourceBuilder::new()
        .key("")
        .build()
        .expect_err("an empty key is invalid");
    assert_eq!(error.category(), Category::Builder);
    assert!(error.entries().is_empty());
}

/// BMB-003: the schema decides whether an explicit identifier is valid.
///
/// spec: BMB-003
#[test]
fn invalid_identifier() {
    let error = ResourceBuilder::new()
        .identifier("x")
        .build()
        .expect_err("the identifier is not a UUID");
    assert_eq!(error.category(), Category::Builder);
    entry_at(&error, "$[0]['uuid']");
}

/// BMB-003: the schema decides whether a title is valid.
///
/// spec: BMB-003
#[test]
fn invalid_title() {
    let error = ResourceBuilder::new()
        .title("a\nb")
        .build()
        .expect_err("a line break is not a markup line");
    assert_eq!(error.category(), Category::Builder);
    entry_at(&error, "$[0]['title']");
}

/// A second call of one setter replaces the first value.
#[test]
fn second_setter_call_replaces_the_first() {
    let value = H64.repeat(2);
    let hash = HashBuilder::new(value)
        .algorithm("SHA-384")
        .algorithm("SHA-512")
        .build()
        .expect("the SHA-512 hash is valid");
    assert_eq!(hash.algorithm, HashAlgorithm::Sha512);
}

/// A built resource passes the standalone element validation of its JSON.
#[test]
fn built_resource_is_a_valid_element() {
    let rlink = RlinkBuilder::new("https://example.org/a.pdf")
        .media_type("application/pdf")
        .hashes([hash()])
        .build()
        .expect("the rlink is valid");
    let resource = ResourceBuilder::new()
        .key("https://example.org/policies/access-control")
        .title("T")
        .rlinks([rlink])
        .document_ids([DocumentIdInput::new("doc-1")])
        .build()
        .expect("the resource is valid");
    let text = codec::encode_text(&resource);
    let result = validate_element(text, "back-matter-resource").expect("the JSON is readable");
    assert!(result.is_valid(), "{:?}", result.failures());
}

/// The three element-type names are members of the vendored manifest.
#[test]
fn element_type_names_are_vendored() {
    for name in [HASH_ELEMENT_TYPE, RLINK_ELEMENT_TYPE, RESOURCE_ELEMENT_TYPE] {
        assert!(schema::vendored().element(name).is_some(), "{name}");
    }
}

/// BMB-003: a multiline description is accepted and stays in the result.
///
/// spec: BMB-003
#[test]
fn resource_description_is_accepted() {
    let resource = ResourceBuilder::new()
        .identifier("0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c")
        .description("first line\nsecond line")
        .build()
        .expect("the multiline description is valid");
    assert_eq!(
        resource.description.as_deref(),
        Some("first line\nsecond line")
    );
}

/// BMB-002: an empty media type is a schema failure at its own location.
///
/// spec: BMB-002
#[test]
fn rlink_media_type_is_validated() {
    let error = RlinkBuilder::new("https://example.org/a.pdf")
        .media_type("")
        .build()
        .expect_err("the empty media type is invalid");
    assert_eq!(error.category(), Category::Builder);
    entry_at(&error, "$[0]['media-type']");
}

/// BMB-003: a document identifier keeps a valid scheme, and an invalid scheme
/// fails at its own location.
///
/// spec: BMB-003
#[test]
fn document_identifier_scheme_is_validated() {
    let resource = ResourceBuilder::new()
        .document_ids([DocumentIdInput::new("doc-1").scheme("http://www.doi.org/")])
        .build()
        .expect("the document identifier scheme is valid");
    assert_eq!(resource.document_ids.len(), 1);
    assert_eq!(
        resource.document_ids[0]
            .scheme
            .as_ref()
            .map(|scheme| scheme.as_str()),
        Some("http://www.doi.org/")
    );

    let error = ResourceBuilder::new()
        .document_ids([DocumentIdInput::new("doc-1").scheme("a b")])
        .build()
        .expect_err("the space is not a URI");
    assert_eq!(error.category(), Category::Builder);
    entry_at(&error, "$[0]['document-ids'][0]['scheme']");
}

/// BMB-003: the rlink uniqueness key contains the media type as well as the
/// reference.
///
/// spec: BMB-003
#[test]
fn rlink_uniqueness_includes_media_type() {
    let href = "https://example.com/a";
    let pdf = RlinkBuilder::new(href)
        .media_type("application/pdf")
        .build()
        .expect("the rlink is valid");
    let text = RlinkBuilder::new(href)
        .media_type("text/plain")
        .build()
        .expect("the rlink is valid");
    let resource = ResourceBuilder::new()
        .rlinks([pdf.clone(), text.clone()])
        .build()
        .expect("one reference with two media types is unique");
    assert_eq!(resource.rlinks, vec![pdf.clone(), text]);

    let error = ResourceBuilder::new()
        .rlinks([pdf.clone(), pdf])
        .build()
        .expect_err("one reference and one media type is a duplicate");
    assert_eq!(error.category(), Category::Builder);
    let entry = entry_at(&error, "$[0]['rlinks'][1]");
    assert_eq!(entry.id(), Some("oscal-unique-resource-rlink-href"));
}

/// A second call of each optional setter replaces the value of the first
/// call. The first value is invalid in each case, so a kept value would make
/// the build fail.
#[test]
fn second_call_of_each_builder_setter_replaces_the_first() {
    let rlink = RlinkBuilder::new("https://example.org/a.pdf")
        .media_type("")
        .media_type("application/pdf")
        .hashes(std::iter::empty::<Hash>())
        .hashes([hash()])
        .build()
        .expect("the second values are valid");
    assert_eq!(rlink.media_type.as_deref(), Some("application/pdf"));
    assert_eq!(rlink.hashes, vec![hash()]);

    let document_id = DocumentIdInput::new("doc-1")
        .scheme("a b")
        .scheme("http://www.doi.org/");
    let resource = ResourceBuilder::new()
        .title("a\nb")
        .title("T")
        .description("")
        .description("D")
        .identifier("x")
        .identifier("0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c")
        .rlinks([rlink.clone(), rlink.clone()])
        .rlinks([rlink.clone()])
        .document_ids([DocumentIdInput::new("")])
        .document_ids([document_id])
        .build()
        .expect("the second values are valid");
    assert_eq!(resource.title.as_deref(), Some("T"));
    assert_eq!(resource.description.as_deref(), Some("D"));
    assert_eq!(&*resource.uuid, "0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c");
    assert_eq!(resource.rlinks, vec![rlink]);
    assert_eq!(
        resource.document_ids[0]
            .scheme
            .as_ref()
            .map(|scheme| scheme.as_str()),
        Some("http://www.doi.org/")
    );

    let key = "https://example.org/policies/access-control";
    let resource = ResourceBuilder::new()
        .key("")
        .key(key)
        .build()
        .expect("the second key is valid");
    assert_eq!(&*resource.uuid, "51beb3e9-30bb-535f-ba49-e68d4661aaa9");
}

/// The identifier input errors have the documented order and messages. An
/// empty key together with an identifier reports the key-and-identifier error
/// first.
#[test]
fn resource_identifier_errors_have_the_documented_order_and_messages() {
    let identifier = "0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c";
    for key in ["", "https://example.org/policies/access-control"] {
        let error = ResourceBuilder::new()
            .key(key)
            .identifier(identifier)
            .build()
            .expect_err("the key and identifier are alternatives");
        assert_eq!(error.category(), Category::Builder);
        assert!(error.entries().is_empty());
        assert_eq!(error.message(), "the resource has a key and an identifier");
    }

    let error = ResourceBuilder::new()
        .key("")
        .build()
        .expect_err("the empty key is invalid");
    assert_eq!(error.category(), Category::Builder);
    assert!(error.entries().is_empty());
    assert_eq!(error.message(), "the key of the resource is empty");
}

/// Each builder error has no path and no portable property. A validation error
/// carries complete structured entries.
#[test]
fn builder_errors_have_no_path_or_portable_properties() {
    let errors = [
        HashBuilder::new(H64)
            .algorithm(" SHA-256")
            .build()
            .expect_err("the algorithm is invalid"),
        RlinkBuilder::new("a b")
            .build()
            .expect_err("the reference is invalid"),
        ResourceBuilder::new()
            .key("")
            .build()
            .expect_err("the key is invalid"),
        ResourceBuilder::new()
            .key("https://example.org/policies/access-control")
            .identifier("0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c")
            .build()
            .expect_err("the key and identifier are alternatives"),
    ];
    for error in errors {
        assert_eq!(error.category(), Category::Builder);
        assert!(!error.is(Category::Parse));
        assert!(error.path().is_none(), "{error}");
        assert!(error.limit().is_none(), "{error}");
        assert!(error.version().is_none(), "{error}");
        assert!(!error.entries_incomplete(), "{error}");
    }
}

/// A failure of the JSON reader for an encoded item stays in the builder
/// category and carries no entry.
#[test]
fn internal_item_read_failure_is_a_builder_error() {
    struct InvalidEncoding;

    impl codec::Encode for InvalidEncoding {
        fn encode(&self, out: &mut codec::Writer) {
            out.number("not-json");
        }
    }

    let error = encoded_value(&InvalidEncoding).expect_err("the encoding is not JSON");
    assert_eq!(error.category(), Category::Builder);
    assert!(!error.is(Category::Parse));
    assert!(error.entries().is_empty());
    assert!(error.path().is_none());
    assert!(error.limit().is_none());
    assert!(error.version().is_none());
}

/// A decoder failure after a successful element check stays in the builder
/// category and carries no entry.
#[test]
fn internal_decode_failure_is_a_builder_error() {
    let tree = Value::Object(vec![
        ("algorithm".to_owned(), Value::String("SHA-256".to_owned())),
        ("value".to_owned(), Value::String(H64.to_owned())),
    ]);
    let error = finish::<BackMatterResource>(HASH_ELEMENT_TYPE, &tree)
        .expect_err("a hash tree is not a back-matter resource");
    assert_eq!(error.category(), Category::Builder);
    assert!(!error.is(Category::Parse));
    assert!(error.entries().is_empty());
    assert!(
        error.message().starts_with("internal error"),
        "{}",
        error.message()
    );
}
