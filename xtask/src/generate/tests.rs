//! The unit tests of the model generator.
//!
//! The behavior tests use small inline manifests and schemas. The archive
//! tests read the pinned archive through `xtask::pinned_archive`, so they fail
//! when `OSCAL_SPECS_ARCHIVE` is missing.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{MODEL_DIR, field_name, generate, upper_camel};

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

/// A small manifest gives the exact `types.rs` text.
#[test]
fn small_manifest_gives_the_expected_text() {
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
    let actual = types_for(types, extra).expect("the small manifest generates");
    let expected: &str = "// @generated by cargo xtask gen from names.json and oscal_complete_schema.json. Do not edit.\n//! The 3 types of the naming manifest in their Rust forms.\n//!\n//! This file is generated by `cargo xtask gen`. Do not edit it.\n\nuse super::scalar::*;\n\n/// A widget.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub struct Widget {\n    /// The name.\n    pub name: StringDatatype,\n    /// The mode.\n    pub mode: Option<Mode>,\n    /// The member `tags`.\n    pub tags: Vec<TokenDatatype>,\n}\n\nimpl Widget {\n    /// Builds a value from the required members.\n    ///\n    /// Each optional member starts absent, and each array member starts empty.\n    pub fn new(name: StringDatatype) -> Self {\n        Self {\n            name,\n            mode: None,\n            tags: Vec::new(),\n        }\n    }\n}\n\n/// The mode.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub enum Mode {\n    /// The value `fast`.\n    Fast,\n    /// The value `slow`.\n    Slow,\n    /// A value that is not in the list of allowed values of this OSCAL release.\n    ///\n    /// Use the variant of a listed value when the value is in the list.\n    Unlisted(StringDatatype),\n}\n\nimpl Mode {\n    /// Returns the OSCAL text of the value.\n    pub fn as_str(&self) -> &str {\n        match self {\n            Self::Fast => \"fast\",\n            Self::Slow => \"slow\",\n            Self::Unlisted(value) => value,\n        }\n    }\n}\n\n/// A choice.\n#[derive(Clone, Debug, PartialEq, Eq)]\n#[non_exhaustive]\npub enum Choice {\n    /// The branch with the member `widget`.\n    Widget(Widget),\n    /// The branch with the member `mode`.\n    Mode(Mode),\n}\n\n";
    assert_eq!(actual, expected);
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
