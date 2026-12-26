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

//! The tests of the generated model.
//!
//! The tests read the pinned archive through `xtask::pinned_archive`, so they
//! fail when `OSCAL_SPECS_ARCHIVE` is missing. Test 1 compares the public
//! types of the model with the manifest. Tests 2 to 7 compile against the
//! generated forms, so a wrong name or field type fails the build.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::v1::Category;
use crate::v1::json::Value;
use crate::v1::pattern::tests::{archive_value, member, pinned_archive};

/// The 15 scalar types of decision 4 of the design.
const SCALAR_TYPES: [&str; 15] = [
    "Base64Datatype",
    "DateDatatype",
    "DateTimeWithTimezoneDatatype",
    "DecimalDatatype",
    "EmailAddressDatatype",
    "MarkupLineDatatype",
    "IntegerDatatype",
    "MarkupMultilineDatatype",
    "NonNegativeIntegerDatatype",
    "PositiveIntegerDatatype",
    "StringDatatype",
    "TokenDatatype",
    "UriDatatype",
    "UriReferenceDatatype",
    "UuidDatatype",
];

/// Returns the root of the crate.
fn crate_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Returns the `name` text of an object member.
fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    match member(value, name) {
        Some(Value::String(text)) => text,
        _ => panic!("the manifest has no string {name}"),
    }
}

/// Returns the `types` array of `names.json`.
fn manifest_types(value: &Value) -> &[Value] {
    match member(value, "types") {
        Some(Value::Array(types)) => types,
        _ => panic!("the manifest has no types array"),
    }
}

/// Scans one generated file for its public types.
///
/// The map holds the Rust item kind of each name. A public line at column 0
/// that is not a `pub struct` or `pub enum` fails the scan, so the generated
/// files hold no other public item.
fn scan_types(path: &Path) -> BTreeMap<String, &'static str> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
    let mut types = BTreeMap::new();
    for line in text.lines() {
        let (kind, rest) = if let Some(rest) = line.strip_prefix("pub struct ") {
            ("struct", rest)
        } else if let Some(rest) = line.strip_prefix("pub enum ") {
            ("enum", rest)
        } else {
            assert!(
                !line.starts_with("pub ") || line.starts_with("pub(crate)"),
                "{}: unexpected public line: {line}",
                path.display()
            );
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .collect();
        types.insert(name, kind);
    }
    types
}

/// Scans `types.rs` and `scalar.rs` of the model.
fn model_types() -> BTreeMap<String, &'static str> {
    let directory = crate_root().join("src/v1/model");
    let mut types = scan_types(&directory.join("types.rs"));
    types.extend(scan_types(&directory.join("scalar.rs")));
    types
}

/// GEN-005: each manifest type has its canonical name, and the module holds no
/// other public type.
///
/// spec: GEN-005, GEN-006.02
#[test]
fn gen_005_each_manifest_type_has_its_name() {
    let archive = pinned_archive();
    let names = archive_value(&archive, "manifest/1.2.3/names.json");
    let entries = manifest_types(&names);
    let types = model_types();

    let manifest_names: BTreeSet<&str> = entries.iter().map(|entry| text(entry, "name")).collect();
    assert_eq!(manifest_names.len(), 244, "the manifest holds 244 types");
    let scalar_names: BTreeSet<&str> = SCALAR_TYPES.into_iter().collect();
    let expected: BTreeSet<&str> = manifest_names.union(&scalar_names).copied().collect();
    let actual: BTreeSet<&str> = types.keys().map(String::as_str).collect();
    assert_eq!(actual, expected, "the public types of v1::model");

    for entry in entries {
        let name = text(entry, "name");
        let kind = text(entry, "kind");
        let expected_kind = match kind {
            "object" | "document" => "struct",
            _ => "enum",
        };
        assert_eq!(types.get(name), Some(&expected_kind), "{name} is a {kind}");
    }
    for name in SCALAR_TYPES {
        assert_eq!(types.get(name), Some(&"struct"), "{name} is a newtype");
    }

    let model = fs::read_to_string(crate_root().join("src/v1/model.rs"))
        .expect("src/v1/model.rs can be read");
    for line in model.lines() {
        if line.starts_with("pub ") {
            assert!(
                line == "pub use scalar::*;" || line == "pub use types::*;",
                "unexpected public line in model.rs: {line}"
            );
        }
    }
}

/// Uses the two control-implementation types in a signature, so this test
/// compiles only when both exist.
fn use_control_implementations(
    _: ComponentDefinitionControlImplementation,
    _: SspControlImplementation,
) {
}

/// GEN-005.01: the two `control-implementation` types have their own names.
#[test]
fn gen_005_01_control_implementation_names() {
    let types = model_types();
    assert!(!types.contains_key("ControlImplementation"));
    assert!(types.contains_key("ComponentDefinitionControlImplementation"));
    assert!(types.contains_key("SspControlImplementation"));
    let _ = use_control_implementations;
}

/// GEN-006.01: a scalar wrapper is a constrained newtype, not a struct with
/// one public field.
#[test]
fn gen_006_01_scalar_wrapper_is_constrained() {
    let uuid =
        UuidDatatype::new("f47ac10b-58cc-4372-a567-0e02b2c3d479").expect("the UUID is valid");
    assert_eq!(&*uuid, "f47ac10b-58cc-4372-a567-0e02b2c3d479");
    let error = UuidDatatype::new("not-a-uuid").expect_err("the UUID is invalid");
    assert_eq!(error.category(), Category::Builder);

    let hash = Hash::new(
        HashAlgorithm::Sha256,
        StringDatatype::new("ab").expect("the string is valid"),
    );
    assert_eq!(&*hash.value, "ab");
}

/// GEN-006.01: the checked constructor of each scalar type applies the rules
/// of its datatype.
///
/// spec: GEN-006.01
#[test]
fn scalar_constructors_apply_the_datatype_rules() {
    assert_eq!(&*Base64Datatype::new("QQ==").expect("valid base64"), "QQ==");
    assert!(Base64Datatype::new("QQ").is_err());
    assert_eq!(
        &*DateDatatype::new("2024-01-02").expect("valid date"),
        "2024-01-02"
    );
    assert!(DateDatatype::new("2024-13-01").is_err());
    assert_eq!(
        &*DateTimeWithTimezoneDatatype::new("2024-01-02T03:04:05Z").expect("valid date-time"),
        "2024-01-02T03:04:05Z"
    );
    assert!(DateTimeWithTimezoneDatatype::new("2024-01-02T03:04:05").is_err());
    assert_eq!(&*DecimalDatatype::new("0.5").expect("valid decimal"), "0.5");
    assert!(DecimalDatatype::new(".5").is_err());
    assert_eq!(
        &*EmailAddressDatatype::new("a@example.org").expect("valid email"),
        "a@example.org"
    );
    assert!(EmailAddressDatatype::new("a").is_err());
    assert_eq!(&*MarkupLineDatatype::new("a").expect("valid line"), "a");
    assert!(MarkupLineDatatype::new("a\nb").is_err());
    assert_eq!(
        &*MarkupMultilineDatatype::new("a\nb").expect("valid multiline"),
        "a\nb"
    );
    assert_eq!(&*IntegerDatatype::new("-1").expect("valid integer"), "-1");
    assert_eq!(
        &*NonNegativeIntegerDatatype::new("0").expect("valid integer"),
        "0"
    );
    assert_eq!(
        &*PositiveIntegerDatatype::new("1").expect("valid integer"),
        "1"
    );
    assert!(PositiveIntegerDatatype::new("0").is_err());
    assert_eq!(&*StringDatatype::new("a b").expect("valid string"), "a b");
    assert!(StringDatatype::new(" a").is_err());
    assert_eq!(&*TokenDatatype::new("a-b").expect("valid token"), "a-b");
    assert!(TokenDatatype::new("a b").is_err());
    assert_eq!(
        &*UriDatatype::new("https://example.org").expect("valid URI"),
        "https://example.org"
    );
    assert!(UriDatatype::new("a").is_err());
    assert_eq!(
        &*UriReferenceDatatype::new("../a").expect("valid URI-reference"),
        "../a"
    );
    assert!(UriReferenceDatatype::new("a b").is_err());
    assert_eq!(
        &*UuidDatatype::new("f47ac10b-58cc-4372-a567-0e02b2c3d479").expect("valid UUID"),
        "f47ac10b-58cc-4372-a567-0e02b2c3d479"
    );
    assert!(UuidDatatype::new("not-a-uuid").is_err());
}

/// Matches the two forms of the single-or-many type.
fn mapping_forms(value: MappingCollectionMappings) {
    match value {
        MappingCollectionMappings::One(mapping) => {
            let _: Mapping = mapping;
        }
        MappingCollectionMappings::Many(mappings) => {
            let _: Vec<Mapping> = mappings;
        }
    }
}

/// Matches all eight document types by name.
fn document_forms(document: OscalDocument) {
    match document {
        OscalDocument::AssessmentPlan(value) => {
            let _: AssessmentPlanDocument = value;
        }
        OscalDocument::AssessmentResults(value) => {
            let _: AssessmentResultsDocument = value;
        }
        OscalDocument::Catalog(value) => {
            let _: CatalogDocument = value;
        }
        OscalDocument::ComponentDefinition(value) => {
            let _: ComponentDefinitionDocument = value;
        }
        OscalDocument::MappingCollection(value) => {
            let _: MappingCollectionDocument = value;
        }
        OscalDocument::PlanOfActionAndMilestones(value) => {
            let _: PlanOfActionAndMilestonesDocument = value;
        }
        OscalDocument::Profile(value) => {
            let _: ProfileDocument = value;
        }
        OscalDocument::SystemSecurityPlan(value) => {
            let _: SystemSecurityPlanDocument = value;
        }
    }
}

/// GEN-006.02: the document union and the single-or-many type stay types.
#[test]
fn gen_006_02_preserved_wrappers_stay_types() {
    let _ = mapping_forms;
    let _ = document_forms;
    let types = model_types();
    assert_eq!(types.get("MappingCollectionMappings"), Some(&"enum"));
    assert_eq!(types.get("OscalDocument"), Some(&"enum"));
}

/// An open enum keeps a value that is not in the list.
#[test]
fn open_enum_keeps_an_unlisted_value() {
    let unlisted =
        HashAlgorithm::Unlisted(StringDatatype::new("MD5").expect("the string is valid"));
    assert_eq!(unlisted.as_str(), "MD5");
    assert_eq!(HashAlgorithm::Sha256.as_str(), "SHA-256");
}

/// Returns the key list of `name` in `KEYS`.
fn keys_of(name: &str) -> &'static [(&'static str, &'static str)] {
    let (_, keys) = super::keys::KEYS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .unwrap_or_else(|| panic!("KEYS has no entry for {name}"));
    keys
}

/// The key table maps each generated field back to its OSCAL key.
#[test]
fn keys_map_fields_to_oscal_keys() {
    assert_eq!(super::keys::KEYS.len(), 185);
    let address = keys_of("Address");
    assert!(address.contains(&("type", "type")), "{address:?}");
    let document = keys_of("CatalogDocument");
    assert!(document.contains(&("schema", "$schema")), "{document:?}");
}

/// Decision 4: a checked scalar constructor reports the definition and the
/// reason in the builder error.
#[test]
fn scalar_constructor_errors_name_the_definition_and_reason() {
    let error = StringDatatype::new(" a").expect_err("the string has leading whitespace");
    assert_eq!(error.category(), Category::Builder);
    assert_eq!(
        error.message(),
        "the value is not a valid StringDatatype: it does not match the pattern of the vendored schema"
    );

    let error = DecimalDatatype::new(".5").expect_err("the decimal is not a JSON number");
    assert_eq!(
        error.message(),
        "the value is not a valid DecimalDatatype: it is not a JSON number"
    );

    let error = PositiveIntegerDatatype::new("0").expect_err("the integer is zero");
    assert_eq!(
        error.message(),
        "the value is not a valid PositiveIntegerDatatype: it is less than 1"
    );

    let error = DateDatatype::new("2024-13-01").expect_err("the date is invalid");
    assert!(
        error
            .message()
            .starts_with("the value is not a valid DateDatatype: "),
        "{error}"
    );
}

/// The integer scalar types hold arbitrary-size integer text and do not
/// narrow it to a machine integer.
#[test]
fn integer_scalars_keep_unbounded_integer_text() {
    let huge = "340282366920938463463374607431768211456";
    assert_eq!(
        &*IntegerDatatype::new(huge).expect("the integer is valid"),
        huge
    );
    assert_eq!(
        &*NonNegativeIntegerDatatype::new(huge).expect("the integer is valid"),
        huge
    );
    assert_eq!(
        &*PositiveIntegerDatatype::new(huge).expect("the integer is valid"),
        huge
    );

    for text in ["1.0", "1e2", "-0", "0.0"] {
        assert_eq!(
            &*IntegerDatatype::new(text).expect("the integer is valid"),
            text
        );
    }
    assert_eq!(
        &*IntegerDatatype::new("-340282366920938463463374607431768211456")
            .expect("the integer is valid"),
        "-340282366920938463463374607431768211456"
    );
}

/// Each integer constructor reports the first rule that its text breaks.
#[test]
fn integer_scalars_report_the_first_failed_rule() {
    let error = IntegerDatatype::new("01").expect_err("the JSON number is invalid");
    assert_eq!(
        error.message(),
        "the value is not a valid IntegerDatatype: it is not a JSON number"
    );

    let error = NonNegativeIntegerDatatype::new("1.5").expect_err("the number is not an integer");
    assert_eq!(
        error.message(),
        "the value is not a valid NonNegativeIntegerDatatype: it is not an integer"
    );

    let error = PositiveIntegerDatatype::new("0.0").expect_err("the number is less than one");
    assert_eq!(
        error.message(),
        "the value is not a valid PositiveIntegerDatatype: it is less than 1"
    );

    let error = PositiveIntegerDatatype::new("zero").expect_err("the JSON number is invalid");
    assert_eq!(
        error.message(),
        "the value is not a valid PositiveIntegerDatatype: it is not a JSON number"
    );
}
