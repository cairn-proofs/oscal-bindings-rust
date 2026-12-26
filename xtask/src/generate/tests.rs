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

//! The unit tests of the model generator.
//!
//! The behavior tests use small inline manifests and schemas. The archive
//! tests read the pinned archive through `xtask::pinned_archive`, so they fail
//! when `OSCAL_SPECS_ARCHIVE` is missing.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{MODEL_DIR, check, escape_doc, field_name, generate, upper_camel, write};

/// Builds the manifest and schema bytes for a small `types` array.
///
/// The schema holds the 16 datatype definitions of the scalar table and the
/// definitions in `extra`. The manifest names the schema by its actual
/// sha256.
fn manifest(types: Value, extra: Value) -> (String, Vec<u8>) {
    let mut definitions = datatype_definitions();
    if let Some(extra) = extra.as_object() {
        for (name, value) in extra {
            definitions.insert(name.clone(), value.clone());
        }
    }
    let schema = json!({ "definitions": Value::Object(definitions) });
    let bytes = serde_json::to_vec(&schema).expect("the schema serializes");
    let digest = Sha256::digest(&bytes);
    let mut sha256 = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        write!(sha256, "{byte:02x}").expect("writing to a String cannot fail");
    }
    let manifest = json!({
        "format": 1,
        "oscal-release": "1.2.3",
        "schema": { "file": "oscal_complete_schema.json", "sha256": sha256 },
        "types": types,
    });
    (
        serde_json::to_string(&manifest).expect("the manifest serializes"),
        bytes,
    )
}

/// Returns the 16 datatype definitions of the scalar table.
fn datatype_definitions() -> serde_json::Map<String, Value> {
    let definitions = json!({
        "Base64Datatype": { "type": "string" },
        "BooleanDatatype": { "type": "boolean" },
        "DateDatatype": { "type": "string" },
        "DateTimeWithTimezoneDatatype": { "type": "string" },
        "DecimalDatatype": { "type": "number" },
        "EmailAddressDatatype": {
            "allOf": [
                { "$ref": "#/definitions/StringDatatype" },
                { "type": "string" }
            ]
        },
        "MarkupLineDatatype": { "type": "string", "pattern": "^[^\\n]+$" },
        "IntegerDatatype": { "type": "integer" },
        "MarkupMultilineDatatype": { "type": "string" },
        "NonNegativeIntegerDatatype": {
            "allOf": [
                { "$ref": "#/definitions/IntegerDatatype" },
                { "type": "number", "minimum": 0 }
            ]
        },
        "PositiveIntegerDatatype": {
            "allOf": [
                { "$ref": "#/definitions/IntegerDatatype" },
                { "type": "number", "minimum": 1 }
            ]
        },
        "StringDatatype": { "type": "string", "pattern": "^\\S(.*\\S)?$" },
        "TokenDatatype": {
            "type": "string",
            "pattern": "^(\\p{L}|_)(\\p{L}|\\p{N}|[.\\-_])*$"
        },
        "URIDatatype": { "type": "string" },
        "URIReferenceDatatype": { "type": "string" },
        "UUIDDatatype": {
            "type": "string",
            "pattern": "^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[45][0-9A-Fa-f]{3}-[89ABab][0-9A-Fa-f]{3}-[0-9A-Fa-f]{12}$"
        }
    });
    definitions
        .as_object()
        .expect("the definitions are an object")
        .clone()
}

/// Returns the generated `types.rs` for a small manifest.
fn types_for(types: Value, extra: Value) -> Result<String, String> {
    let (manifest, schema) = manifest(types, extra);
    let files = generate(&manifest, &schema)?;
    Ok(files
        .into_iter()
        .find(|(name, _)| *name == "types.rs")
        .expect("types.rs is an output")
        .1)
}

/// The field name is the OSCAL key with `$` removed and `-` as `_`.
#[test]
fn field_names_follow_the_keys() {
    assert_eq!(field_name("type").expect("type is a keyword"), "r#type");
    assert_eq!(field_name("$schema").expect("the key maps"), "schema");
    assert_eq!(
        field_name("addr-lines").expect("the key maps"),
        "addr_lines"
    );
}

/// A variant name is the upper camel case of its value.
#[test]
fn variant_names_follow_the_values() {
    assert_eq!(upper_camel("include-all"), "IncludeAll");
    assert_eq!(upper_camel("SHA3-224"), "Sha3_224");
    assert_eq!(
        upper_camel("http://fedramp.gov/ns/oscal"),
        "HttpFedrampGovNsOscal"
    );
    assert_eq!(
        upper_camel("https://www.first.org/cvss/v4-0"),
        "HttpsWwwFirstOrgCvssV4_0"
    );
    assert_eq!(upper_camel("4x"), "V4x");
}

/// Two values with one variant name, and two keys with one field name, are errors.
#[test]
fn collisions_are_errors() {
    let enum_types = json!([{
        "kind": "enum",
        "name": "Code",
        "closed": true,
        "sites": ["#/definitions/code"]
    }]);
    let enum_schema = json!({ "code": { "enum": ["a-b", "a_b"] } });
    let error = types_for(enum_types, enum_schema).expect_err("the variants collide");
    assert!(error.contains("a-b"), "{error}");
    assert!(error.contains("a_b"), "{error}");

    let object_types = json!([{
        "kind": "object",
        "name": "Thing",
        "sites": ["#/definitions/thing"]
    }]);
    let object_schema = json!({
        "thing": {
            "type": "object",
            "properties": {
                "$schema": { "$ref": "#/definitions/StringDatatype" },
                "schema": { "$ref": "#/definitions/StringDatatype" }
            }
        }
    });
    let error = types_for(object_types, object_schema).expect_err("the fields collide");
    assert!(error.contains("$schema"), "{error}");
    assert!(error.contains("schema"), "{error}");
}

/// A datatype outside the scalar table, and a bare object, each name the type,
/// the key and the pointer.
#[test]
fn unknown_shapes_are_errors() {
    let types = json!([{
        "kind": "object",
        "name": "Gadget",
        "sites": ["#/definitions/gadget"]
    }]);
    let extra = json!({
        "FooDatatype": { "type": "string" },
        "gadget": {
            "type": "object",
            "properties": {
                "bad": { "$ref": "#/definitions/FooDatatype" }
            }
        }
    });
    let error = types_for(types, extra).expect_err("the datatype is not in the table");
    assert!(error.contains("Gadget"), "{error}");
    assert!(error.contains("bad"), "{error}");
    assert!(
        error.contains("#/definitions/gadget/properties/bad"),
        "{error}"
    );

    let types = json!([{
        "kind": "object",
        "name": "Gadget",
        "sites": ["#/definitions/gadget"]
    }]);
    let extra = json!({
        "gadget": {
            "type": "object",
            "properties": {
                "object": { "type": "object" }
            }
        }
    });
    let error = types_for(types, extra).expect_err("the object has no mapped shape");
    assert!(error.contains("Gadget"), "{error}");
    assert!(error.contains("object"), "{error}");
    assert!(
        error.contains("#/definitions/gadget/properties/object"),
        "{error}"
    );
}

/// A manifest whose `schema.sha256` differs from the schema bytes is an error.
#[test]
fn schema_hash_mismatch_is_an_error() {
    let (manifest, schema) = manifest(json!([]), json!({}));
    let wrong = "00".repeat(32);
    let manifest = manifest.replace(
        &Sha256::digest(&schema)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        &wrong,
    );
    let error = generate(&manifest, &schema).expect_err("the hash differs");
    assert!(error.contains("schema.sha256"), "{error}");
    assert!(error.contains(&wrong), "{error}");
}

/// Two objects that hold each other through required fields are an error.
#[test]
fn cycle_without_array_is_an_error() {
    let types = json!([
        { "kind": "object", "name": "A", "sites": ["#/definitions/a"] },
        { "kind": "object", "name": "B", "sites": ["#/definitions/b"] }
    ]);
    let extra = json!({
        "a": {
            "type": "object",
            "properties": { "b": { "$ref": "#/definitions/b" } },
            "required": ["b"]
        },
        "b": {
            "type": "object",
            "properties": { "a": { "$ref": "#/definitions/a" } },
            "required": ["a"]
        }
    });
    let error = types_for(types, extra).expect_err("the cycle has no array");
    assert!(error.contains("cycle"), "{error}");
    assert!(error.contains('A'), "{error}");
    assert!(error.contains('B'), "{error}");
}

/// Returns the types and the schema extras of the small manifest.
fn small_manifest_input() -> (Value, Value) {
    let types = json!([
        {
            "kind": "object",
            "name": "Widget",
            "sites": ["#/definitions/widget"]
        },
        {
            "kind": "enum",
            "name": "Mode",
            "closed": false,
            "sites": ["#/definitions/widget/properties/mode/anyOf/1"]
        },
        {
            "kind": "union",
            "name": "Choice",
            "sites": ["#/definitions/choice"],
            "variants": [
                { "property": "widget", "type": "Widget" },
                { "property": "mode", "type": "Mode" }
            ]
        }
    ]);
    let extra = json!({
        "widget": {
            "type": "object",
            "description": "A widget.",
            "properties": {
                "name": {
                    "description": "The name.",
                    "$ref": "#/definitions/StringDatatype"
                },
                "mode": {
                    "description": "The mode.",
                    "anyOf": [
                        { "$ref": "#/definitions/StringDatatype" },
                        { "enum": ["fast", "slow"] }
                    ]
                },
                "tags": {
                    "type": "array",
                    "minItems": 1,
                    "items": { "$ref": "#/definitions/TokenDatatype" }
                }
            },
            "required": ["name"]
        },
        "choice": {
            "type": "object",
            "description": "A choice."
        }
    });
    (types, extra)
}

/// A small manifest gives the exact `types.rs` text.
#[test]
fn small_manifest_gives_the_expected_text() {
    let (types, extra) = small_manifest_input();
    let actual = types_for(types, extra).expect("the small manifest generates");
    let body: &str = "// @generated by cargo xtask gen from names.json and oscal_complete_schema.json. Do not edit.\n//! The 3 types of the naming manifest in their Rust forms.\n//!\n//! This file is generated by `cargo xtask gen`. Do not edit it.\n\nuse super::scalar::*;\n\n/// A widget.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub struct Widget {\n    /// The name.\n    pub name: StringDatatype,\n    /// The mode.\n    pub mode: Option<Mode>,\n    /// The member `tags`.\n    pub tags: Vec<TokenDatatype>,\n}\n\nimpl Widget {\n    /// Builds a value from the required members.\n    ///\n    /// Each optional member starts absent, and each array member starts empty.\n    pub fn new(name: StringDatatype) -> Self {\n        Self {\n            name,\n            mode: None,\n            tags: Vec::new(),\n        }\n    }\n}\n\n/// The mode.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub enum Mode {\n    /// The value `fast`.\n    Fast,\n    /// The value `slow`.\n    Slow,\n    /// A value that is not in the list of allowed values of this OSCAL release.\n    ///\n    /// Use the variant of a listed value when the value is in the list.\n    Unlisted(StringDatatype),\n}\n\nimpl Mode {\n    /// Returns the OSCAL text of the value.\n    pub fn as_str(&self) -> &str {\n        match self {\n            Self::Fast => \"fast\",\n            Self::Slow => \"slow\",\n            Self::Unlisted(value) => value,\n        }\n    }\n}\n\n/// A choice.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub enum Choice {\n    /// The branch with the member `widget`.\n    Widget(Widget),\n    /// The branch with the member `mode`.\n    Mode(Mode),\n}\n\n";
    let expected = format!(
        "{}\n{body}",
        crate::headers::render(crate::headers::Style::Slash)
    );
    assert_eq!(actual, expected);
}

/// A small manifest gives the exact `codec.rs` text.
#[test]
fn small_manifest_gives_the_expected_codec_text() {
    let (types, extra) = small_manifest_input();
    let (manifest, schema) = manifest(types, extra);
    let files = generate(&manifest, &schema).expect("the small manifest generates");
    assert_eq!(
        output_file(&files, "codec.rs"),
        include_str!("small-codec.rs")
    );
}

/// The output is deterministic and equals the committed model.
#[test]
fn archive_output_is_deterministic_and_committed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent");
    let archive = crate::pinned_archive(root).unwrap_or_else(|message| panic!("{message}"));
    let names = std::str::from_utf8(
        archive
            .file(crate::VENDORED[1])
            .expect("the manifest is in the archive"),
    )
    .expect("the manifest is UTF-8");
    let schema = archive
        .file(crate::VENDORED[0])
        .expect("the schema is in the archive");

    let first = generate(names, schema).expect("the archive generates");
    let second = generate(names, schema).expect("the archive generates twice");
    assert_eq!(first, second, "the generator is deterministic");
    for (name, expected) in &first {
        let path = root.join(MODEL_DIR).join(name);
        let actual = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
        assert_eq!(&actual, expected, "{} is stale", path.display());
    }
}

/// One generated type of the line scanner.
#[derive(Debug)]
struct ScannedType {
    /// `struct` or `enum`.
    kind: &'static str,
    /// The fields of a struct, in order, as `(name, type)`.
    fields: Vec<(String, String)>,
    /// The variants of an enum, in order, as `(name, payload type)`.
    variants: Vec<(String, String)>,
}

/// Reads the one-item-per-line output of the generator.
fn scan_generated(text: &str) -> std::collections::BTreeMap<String, ScannedType> {
    let lines: Vec<&str> = text.lines().collect();
    let mut types = std::collections::BTreeMap::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let (kind, rest) = if let Some(rest) = line.strip_prefix("pub struct ") {
            ("struct", rest)
        } else if let Some(rest) = line.strip_prefix("pub enum ") {
            ("enum", rest)
        } else {
            index += 1;
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .collect();
        let mut fields = Vec::new();
        let mut variants = Vec::new();
        index += 1;
        while index < lines.len() && lines[index] != "}" {
            let item = lines[index];
            if kind == "struct" {
                if let Some(field) = item.strip_prefix("    pub ") {
                    let field = field.strip_suffix(',').expect("a field ends with a comma");
                    let (name, field_type) = field
                        .split_once(": ")
                        .expect("a field has a name and a type");
                    fields.push((name.to_string(), field_type.to_string()));
                }
            } else if let Some(variant) = item.strip_prefix("    ") {
                if !variant.starts_with("///") {
                    let variant = variant
                        .strip_suffix(',')
                        .expect("a variant ends with a comma");
                    if let Some((name, payload)) = variant.split_once('(') {
                        variants.push((
                            name.to_string(),
                            payload
                                .strip_suffix(')')
                                .expect("a tuple variant ends with a parenthesis")
                                .to_string(),
                        ));
                    } else {
                        variants.push((variant.to_string(), String::new()));
                    }
                }
            }
            index += 1;
        }
        types.insert(
            name,
            ScannedType {
                kind,
                fields,
                variants,
            },
        );
        index += 1;
    }
    types
}

/// Resolves a JSON pointer in the schema.
fn resolve<'a>(schema: &'a Value, pointer: &str) -> &'a Value {
    if pointer == "#" {
        return schema;
    }
    let mut node = schema;
    for part in pointer
        .strip_prefix("#/")
        .expect("the pointer starts with #/")
        .split('/')
    {
        let part = part.replace("~1", "/").replace("~0", "~");
        node = match node {
            Value::Object(object) => &object[&part],
            Value::Array(array) => &array[part.parse::<usize>().expect("an array index")],
            _ => panic!("the pointer {pointer} does not resolve"),
        };
    }
    node
}

/// The fields, cardinalities and variants of the committed model match the
/// schema and the manifest.
///
/// spec: GEN-005
#[test]
fn archive_fields_match_the_schema() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent");
    let archive = crate::pinned_archive(root).unwrap_or_else(|message| panic!("{message}"));
    let names: Value = serde_json::from_slice(
        archive
            .file(crate::VENDORED[1])
            .expect("the manifest is in the archive"),
    )
    .expect("the manifest is JSON");
    let schema: Value = serde_json::from_slice(
        archive
            .file(crate::VENDORED[0])
            .expect("the schema is in the archive"),
    )
    .expect("the schema is JSON");
    let generated = std::fs::read_to_string(root.join(MODEL_DIR).join("types.rs"))
        .expect("types.rs can be read");
    let scanned = scan_generated(&generated);
    let entries = names["types"].as_array().expect("types is an array");

    let mut field_count = 0;
    for entry in entries {
        let name = entry["name"].as_str().expect("a type name");
        let kind = entry["kind"].as_str().expect("a kind");
        let site = entry["sites"][0].as_str().expect("a site");
        let node = resolve(&schema, site);
        let generated = scanned
            .get(name)
            .unwrap_or_else(|| panic!("types.rs has no {name}"));
        match kind {
            "object" | "document" => {
                assert_eq!(generated.kind, "struct", "{name}");
                let properties = node["properties"].as_object().cloned().unwrap_or_default();
                let required: Vec<&str> = node["required"]
                    .as_array()
                    .map(|values| {
                        values
                            .iter()
                            .map(|value| value.as_str().expect("a required key"))
                            .collect()
                    })
                    .unwrap_or_default();
                assert_eq!(
                    generated.fields.len(),
                    properties.len(),
                    "{name} has one field for each property"
                );
                for (position, (key, property)) in properties.iter().enumerate() {
                    let (field_name, field_type) = &generated.fields[position];
                    assert_eq!(
                        field_name,
                        &super::field_name(key).expect("the key maps"),
                        "{name}"
                    );
                    let array = property["type"].as_str() == Some("array");
                    if array {
                        assert!(
                            field_type.starts_with("Vec<"),
                            "{name}.{key} is an array: {field_type}"
                        );
                    } else if required.contains(&key.as_str()) {
                        assert!(
                            !field_type.starts_with("Option<") && !field_type.starts_with("Vec<"),
                            "{name}.{key} is required: {field_type}"
                        );
                    } else {
                        assert!(
                            field_type.starts_with("Option<"),
                            "{name}.{key} is optional: {field_type}"
                        );
                    }
                }
                field_count += generated.fields.len();
            }
            "enum" => {
                assert_eq!(generated.kind, "enum", "{name}");
                let mut expected: Vec<String> = node["enum"]
                    .as_array()
                    .expect("an enum site")
                    .iter()
                    .map(|value| super::upper_camel(value.as_str().expect("an allowed value")))
                    .collect();
                if entry["closed"].as_bool() != Some(true) {
                    expected.push("Unlisted".to_string());
                }
                let actual: Vec<&str> = generated
                    .variants
                    .iter()
                    .map(|(variant, _)| variant.as_str())
                    .collect();
                assert_eq!(actual, expected, "{name} variants");
            }
            "union" => {
                assert_eq!(generated.kind, "enum", "{name}");
                let expected: Vec<String> = entry["variants"]
                    .as_array()
                    .expect("union variants")
                    .iter()
                    .map(|variant| {
                        super::upper_camel(variant["property"].as_str().expect("a property"))
                    })
                    .collect();
                let actual: Vec<&str> = generated
                    .variants
                    .iter()
                    .map(|(variant, _)| variant.as_str())
                    .collect();
                assert_eq!(actual, expected, "{name} variants");
            }
            _ => {}
        }
    }
    assert_eq!(
        field_count, 982,
        "the fields of all object and document types"
    );
}

/// Returns one generated file by name.
fn output_file<'a>(files: &'a [(&'static str, String)], name: &str) -> &'a str {
    &files
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .unwrap_or_else(|| panic!("{name} is an output"))
        .1
}

/// Returns an empty temporary directory that is unique to this test.
fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "oscal-bindings-generate-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("the temporary directory is created");
    root
}

/// Copies the vendored manifest and schema below `root`.
fn copy_vendored_data(root: &Path) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
        .join(crate::DATA_DIR);
    for relative in [crate::VENDORED[0], crate::VENDORED[1]] {
        let target = root.join(crate::DATA_DIR).join(relative);
        fs::create_dir_all(target.parent().expect("a data file has a parent"))
            .expect("the data directory is created");
        fs::copy(source.join(relative), &target).expect("the vendored file is copied");
    }
}

/// Review finding 1 and decision 8: an autolink keeps trailing punctuation
/// outside, and the escaped characters stay text for rustdoc.
#[test]
fn doc_autolinks_keep_trailing_punctuation_outside() {
    assert_eq!(
        escape_doc("The value `http://fedramp.gov/ns/oscal`."),
        "The value `<http://fedramp.gov/ns/oscal>`."
    );
    assert_eq!(
        escape_doc("A name. https://www.w3.org/TR/xmlschema11-2/#NCName."),
        "A name. <https://www.w3.org/TR/xmlschema11-2/#NCName>."
    );
    let bs = char::from(92);
    assert_eq!(
        escape_doc("A [link] and *emphasis* with <tag>."),
        format!("A {bs}[link{bs}] and {bs}*emphasis{bs}* with {bs}<tag{bs}>."),
        "the punctuation and brackets stay outside the escaped text"
    );

    let types = json!([{
        "kind": "enum",
        "name": "Namespace",
        "closed": true,
        "sites": ["#/definitions/namespace"]
    }]);
    let extra = json!({
        "namespace": { "enum": ["http://fedramp.gov/ns/oscal"] },
        "TokenDatatype": {
            "type": "string",
            "pattern": "^.*$",
            "description": "A non-colonized name. https://www.w3.org/TR/xmlschema11-2/#NCName."
        }
    });
    let (names, schema) = manifest(types, extra);
    let files = generate(&names, &schema).expect("the manifest generates");
    let types = output_file(&files, "types.rs");
    assert!(
        types.contains("    /// The value `<http://fedramp.gov/ns/oscal>`.\n"),
        "{types}"
    );
    let scalar = output_file(&files, "scalar.rs");
    assert!(
        scalar
            .contains("/// A non-colonized name. <https://www.w3.org/TR/xmlschema11-2/#NCName>.\n"),
        "{scalar}"
    );
}

/// Review finding 2 and decision 5: the field doc marks a required array, and
/// marks no optional array or required scalar.
#[test]
fn required_array_fields_say_that_they_are_required() {
    let types = json!([{
        "kind": "object",
        "name": "Bag",
        "sites": ["#/definitions/bag"]
    }]);
    let extra = json!({
        "bag": {
            "type": "object",
            "properties": {
                "name": { "$ref": "#/definitions/StringDatatype" },
                "needed": {
                    "type": "array",
                    "minItems": 1,
                    "items": { "$ref": "#/definitions/TokenDatatype" }
                },
                "extra": {
                    "type": "array",
                    "minItems": 1,
                    "items": { "$ref": "#/definitions/TokenDatatype" }
                }
            },
            "required": ["name", "needed"]
        }
    });
    let text = types_for(types, extra).expect("the object generates");
    assert!(
        text.contains(
            "    /// The member `needed`.\n    /// This member is required.\n    pub needed: Vec<TokenDatatype>,\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("    /// The member `extra`.\n    pub extra: Vec<TokenDatatype>,\n"),
        "{text}"
    );
    assert!(
        !text.contains("/// The member `extra`.\n    /// This member is required."),
        "{text}"
    );
    assert!(
        text.contains("    /// The member `name`.\n    pub name: StringDatatype,\n"),
        "{text}"
    );
    assert!(
        !text.contains("/// The member `name`.\n    /// This member is required."),
        "{text}"
    );
}

/// Decision 8: a field without its own description uses the description of
/// the definition that its `$ref` names.
#[test]
fn field_docs_use_the_description_of_a_ref_target() {
    let types = json!([{
        "kind": "object",
        "name": "Thing",
        "sites": ["#/definitions/thing"]
    }]);
    let extra = json!({
        "StringDatatype": {
            "type": "string",
            "pattern": "^.*$",
            "description": "A string value."
        },
        "thing": {
            "type": "object",
            "properties": {
                "name": { "$ref": "#/definitions/StringDatatype" }
            }
        }
    });
    let text = types_for(types, extra).expect("the object generates");
    assert!(
        text.contains("    /// A string value.\n    pub name: Option<StringDatatype>,\n"),
        "{text}"
    );
}

/// Decision 10.2: a manifest or a schema that is not JSON names the input.
#[test]
fn malformed_inputs_are_errors() {
    let (names, schema) = manifest(json!([]), json!({}));
    let error = generate("{not JSON", &schema).expect_err("the manifest is not JSON");
    assert!(error.contains("names.json is not JSON"), "{error}");

    let error = generate(&names, b"not JSON").expect_err("the schema is not JSON");
    assert!(
        error.contains("oscal_complete_schema.json is not JSON"),
        "{error}"
    );
}

/// Decision 10.3: `format` and `schema.file` each name the member, the actual
/// value and the expected value.
#[test]
fn manifest_headers_are_validated() {
    let (names, schema) = manifest(json!([]), json!({}));
    let mut value: Value = serde_json::from_str(&names).expect("the manifest is JSON");
    value["format"] = json!(2);
    let changed = serde_json::to_string(&value).expect("the manifest serializes");
    let error = generate(&changed, &schema).expect_err("the format differs");
    assert!(error.contains("format is 2, expected 1"), "{error}");

    let mut value: Value = serde_json::from_str(&names).expect("the manifest is JSON");
    value["schema"]["file"] = json!("other_schema.json");
    let changed = serde_json::to_string(&value).expect("the manifest serializes");
    let error = generate(&changed, &schema).expect_err("the schema file differs");
    assert!(
        error.contains("schema.file is other_schema.json, expected oscal_complete_schema.json"),
        "{error}"
    );
}

/// Decisions 10.4 and 10.5: a site that does not resolve and two sites that
/// disagree are errors.
#[test]
fn missing_and_inconsistent_sites_are_errors() {
    let types = json!([{
        "kind": "object",
        "name": "Missing",
        "sites": ["#/definitions/nope"]
    }]);
    let error = types_for(types, json!({})).expect_err("the site is missing");
    assert!(
        error.contains("Missing: the site #/definitions/nope is not in the schema"),
        "{error}"
    );

    let types = json!([{
        "kind": "object",
        "name": "Thing",
        "sites": ["#/definitions/a", "#/definitions/b"]
    }]);
    let extra = json!({
        "a": {
            "type": "object",
            "properties": { "x": { "$ref": "#/definitions/StringDatatype" } }
        },
        "b": {
            "type": "object",
            "properties": { "y": { "$ref": "#/definitions/StringDatatype" } }
        }
    });
    let error = types_for(types, extra).expect_err("the sites differ");
    assert!(
        error.contains("Thing: the sites #/definitions/a and #/definitions/b differ"),
        "{error}"
    );
}

/// Decision 10.6: a scalar definition whose integer minimum differs from the
/// table is rejected.
#[test]
fn integer_minimum_mismatch_is_an_error() {
    let extra = json!({
        "PositiveIntegerDatatype": {
            "allOf": [
                { "$ref": "#/definitions/IntegerDatatype" },
                { "type": "number", "minimum": 2 }
            ]
        }
    });
    let error = types_for(json!([]), extra).expect_err("the integer minimum differs");
    assert_eq!(
        error,
        "PositiveIntegerDatatype: the minimum of the schema is 2, and the table has 1"
    );
}

/// Decision 10.6: a scalar definition with a different schema type or without
/// its pattern is rejected.
#[test]
fn scalar_definitions_must_match_the_table() {
    let extra = json!({
        "StringDatatype": { "type": "number", "pattern": "^.*$" }
    });
    let error = types_for(json!([]), extra).expect_err("the type differs");
    assert!(
        error
            .contains("StringDatatype: the schema type is number, the scalar table expects string"),
        "{error}"
    );

    let extra = json!({
        "TokenDatatype": { "type": "string" }
    });
    let error = types_for(json!([]), extra).expect_err("the pattern is missing");
    assert!(
        error.contains("TokenDatatype: TOKEN_DATATYPE_PATTERN needs a pattern in the schema"),
        "{error}"
    );
}

/// Decision 10.6: an open enum whose other branch maps to no scalar is an
/// error.
#[test]
fn open_enum_without_a_datatype_branch_is_an_error() {
    let types = json!([{
        "kind": "enum",
        "name": "Odd",
        "closed": false,
        "sites": ["#/definitions/odd/anyOf/1"]
    }]);
    let extra = json!({
        "odd": {
            "anyOf": [
                { "enum": ["a"] },
                { "enum": ["a", "b"] }
            ]
        }
    });
    let error = types_for(types, extra).expect_err("the enum has no scalar base");
    assert!(
        error.contains("Odd: the open enum site #/definitions/odd/anyOf/1 has no datatype branch"),
        "{error}"
    );
}

/// Decision 10.7: a manifest type may not take the name of a generated scalar
/// type.
#[test]
fn manifest_names_may_not_collide_with_scalar_types() {
    let types = json!([{
        "kind": "object",
        "name": "TokenDatatype",
        "sites": ["#/definitions/thing"]
    }]);
    let error = types_for(types, json!({ "thing": { "type": "object" } }))
        .expect_err("the manifest name is a scalar name");
    assert!(
        error.contains("TokenDatatype: the manifest name is also the scalar name of TokenDatatype"),
        "{error}"
    );
}

/// Decision 6: a key that gives a name Rust reserves, or no identifier, is an
/// error.
#[test]
fn reserved_and_invalid_field_names_are_errors() {
    for key in ["self", "super", "crate", "Self"] {
        let error = field_name(key).expect_err("the name is reserved");
        assert!(
            error.contains("gives a name that Rust reserves"),
            "{key}: {error}"
        );
    }
    let error = field_name("1value").expect_err("the name starts with a digit");
    assert!(error.contains("gives no Rust identifier"), "{error}");
}

/// Decisions 1, 10.1 and 10.10: `write` reads the data and writes the model,
/// `check` accepts the written model, and a changed or missing file is named.
#[test]
fn write_and_check_report_file_state() {
    let root = temp_root("write-check");
    let error = write(&root).expect_err("the data is missing");
    assert!(error.contains("names.json"), "{error}");
    assert!(error.contains("cannot be read"), "{error}");
    assert!(
        !root.join(MODEL_DIR).exists(),
        "a failed generation writes no model"
    );

    copy_vendored_data(&root);
    assert_eq!(
        write(&root).expect("the model is written"),
        "wrote 4 files (259 types)"
    );
    assert_eq!(
        check(&root).expect("the written model matches"),
        "gen --check: ok (4 files)"
    );

    let types = root.join(MODEL_DIR).join("types.rs");
    let mut text = fs::read_to_string(&types).expect("types.rs can be read");
    text.push_str("// stale\n");
    fs::write(&types, text).expect("types.rs is written");
    let error = check(&root).expect_err("the file differs");
    assert!(
        error.contains("src/v1/model/types.rs differs from the output of cargo xtask gen"),
        "{error}"
    );
    assert!(
        error.contains("run cargo xtask gen and commit the files"),
        "{error}"
    );

    fs::remove_file(root.join(MODEL_DIR).join("scalar.rs")).expect("scalar.rs is removed");
    let error = check(&root).expect_err("the file is missing");
    assert!(
        error.contains("src/v1/model/scalar.rs differs from the output of cargo xtask gen"),
        "{error}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// Decision 10.9: a model directory that cannot be created names the path.
#[test]
fn write_reports_a_directory_it_cannot_create() {
    let root = temp_root("write-blocked");
    copy_vendored_data(&root);
    fs::create_dir_all(root.join("src/v1")).expect("the parent is created");
    fs::write(root.join(MODEL_DIR), b"not a directory").expect("the blocking file is written");
    let error = write(&root).expect_err("the model directory cannot be created");
    assert!(error.contains(MODEL_DIR), "{error}");
    assert!(error.contains("cannot be created"), "{error}");
    let _ = fs::remove_dir_all(&root);
}
