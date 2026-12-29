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

//! The compiler of the vendored OSCAL schema.
//!
//! The compiler reads the schema forms that the walk supports and rejects each
//! other form with a [`CompileError`]. It builds an arena of schema nodes once,
//! resolves the references and the union sites of `names.json`, and proves the
//! properties that keep the walk to one branch per value. A schema that passes
//! the compiler needs no runtime choice between alternatives at one tree node.

use std::collections::{HashMap, HashSet};

use super::number;
use super::*;
use crate::v1::datatype::Datatype;
use crate::v1::json::Value;
use crate::v1::pattern::{Dialect, Pattern};

/// The validation keywords of draft-07 that the compiler reads.
const VALIDATION_KEYWORDS: [&str; 13] = [
    "type",
    "$ref",
    "properties",
    "items",
    "minItems",
    "required",
    "additionalProperties",
    "anyOf",
    "allOf",
    "enum",
    "pattern",
    "minimum",
    "oneOf",
];

/// The annotation keywords that the walk ignores.
const ANNOTATION_KEYWORDS: [&str; 7] = [
    "title",
    "description",
    "$id",
    "$schema",
    "$comment",
    "format",
    "contentEncoding",
];

/// One document entry of the naming manifest.
#[derive(Clone, Debug)]
struct DocumentSpec {
    /// The document type name.
    name: String,
    /// The root member that selects the type.
    body_field: String,
    /// The root `oneOf` sites of the entry.
    sites: Vec<String>,
}

/// One union entry of the naming manifest.
#[derive(Clone, Debug)]
struct UnionSpec {
    /// The union name.
    name: String,
    /// The schema sites of the union.
    sites: Vec<String>,
    /// The distinguishing properties of the branches.
    variants: Vec<String>,
}

/// One element type entry of the naming manifest.
#[derive(Clone, Debug)]
struct ElementSpec {
    /// The canonical name of the type.
    name: String,
    /// The kind of the entry, for example `object` or `single-or-many`.
    kind: String,
    /// The schema sites of the type.
    sites: Vec<String>,
}

/// The parts of `names.json` that the compiler reads.
#[derive(Clone, Debug, Default)]
struct Manifest {
    /// The document entries.
    documents: Vec<DocumentSpec>,
    /// The union entries.
    unions: Vec<UnionSpec>,
    /// The element type entries, including the document and union entries.
    elements: Vec<ElementSpec>,
}

impl Manifest {
    /// Reads the document, union and element type entries of a naming
    /// manifest.
    ///
    /// The reader keeps one element type entry for each entry with a string
    /// `kind`, including a document or union entry. It keeps the document and
    /// union entries as well. An entry with no `kind` stays skipped. A kept
    /// entry without its required members gives a [`CompileError`].
    fn parse(names: &Value) -> Result<Manifest, CompileError> {
        let object = as_object(names).ok_or_else(|| error("#", "names.json is not an object"))?;
        let types = match member(object, "types") {
            Some(Value::Array(types)) => types,
            Some(_) => return Err(error("#", "the types of names.json are not an array")),
            None => return Err(error("#", "names.json has no types member")),
        };

        let mut manifest = Manifest::default();
        for (position, entry) in types.iter().enumerate() {
            let entry = as_object(entry).ok_or_else(|| {
                error(
                    "#",
                    format!("type entry {position} of names.json is not an object"),
                )
            })?;
            let kind = match member(entry, "kind") {
                Some(Value::String(kind)) => kind.as_str(),
                Some(_) => {
                    return Err(error(
                        "#",
                        format!("the kind of type entry {position} is not a string"),
                    ));
                }
                None => continue,
            };
            let name = required_string(entry, "name", position)?;
            let sites = required_strings(entry, "sites", position)?;
            manifest.elements.push(ElementSpec {
                name: name.clone(),
                kind: kind.to_string(),
                sites: sites.clone(),
            });
            if kind == "document" {
                let body_field = required_string(entry, "body-field", position)?;
                manifest.documents.push(DocumentSpec {
                    name,
                    body_field,
                    sites,
                });
            } else if kind == "union" {
                let variants = match member(entry, "variants") {
                    Some(Value::Array(variants)) => variants,
                    Some(_) => {
                        return Err(error(
                            "#",
                            format!("the variants of union {name:?} are not an array"),
                        ));
                    }
                    None => {
                        return Err(error("#", format!("union {name:?} has no variants member")));
                    }
                };
                let mut properties = Vec::with_capacity(variants.len());
                let mut seen = HashSet::new();
                for (variant_position, variant) in variants.iter().enumerate() {
                    let variant = as_object(variant).ok_or_else(|| {
                        error(
                            "#",
                            format!(
                                "variant {variant_position} of union {name:?} is not an object"
                            ),
                        )
                    })?;
                    let property = match member(variant, "property") {
                        Some(Value::String(property)) => property.clone(),
                        _ => {
                            return Err(error(
                                "#",
                                format!(
                                    "variant {variant_position} of union {name:?} has no string property"
                                ),
                            ));
                        }
                    };
                    if !matches!(member(variant, "type"), Some(Value::String(_))) {
                        return Err(error(
                            "#",
                            format!(
                                "variant {variant_position} of union {name:?} has no string type"
                            ),
                        ));
                    }
                    if !seen.insert(property.clone()) {
                        return Err(error(
                            "#",
                            format!("union {name:?} repeats variant property {property:?}"),
                        ));
                    }
                    properties.push(property);
                }
                manifest.unions.push(UnionSpec {
                    name,
                    sites,
                    variants: properties,
                });
            }
        }
        Ok(manifest)
    }
}

/// Reads a required string member of a manifest entry.
fn required_string(
    object: &[(String, Value)],
    name: &str,
    position: usize,
) -> Result<String, CompileError> {
    match member(object, name) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(error(
            "#",
            format!("the {name} of type entry {position} is not a string"),
        )),
        None => Err(error(
            "#",
            format!("type entry {position} has no {name} member"),
        )),
    }
}

/// Reads a required array of strings of a manifest entry.
fn required_strings(
    object: &[(String, Value)],
    name: &str,
    position: usize,
) -> Result<Vec<String>, CompileError> {
    let values = match member(object, name) {
        Some(Value::Array(values)) => values,
        Some(_) => {
            return Err(error(
                "#",
                format!("the {name} of type entry {position} is not an array"),
            ));
        }
        None => {
            return Err(error(
                "#",
                format!("type entry {position} has no {name} member"),
            ));
        }
    };
    let mut result = Vec::with_capacity(values.len());
    for value in values {
        match value {
            Value::String(value) => result.push(value.clone()),
            _ => {
                return Err(error(
                    "#",
                    format!("the {name} of type entry {position} holds a non-string"),
                ));
            }
        }
    }
    Ok(result)
}

/// A `$ref` that the resolver must connect after all definitions compile.
#[derive(Clone, Debug)]
struct Reference {
    /// The node that holds the reference.
    from: NodeId,
    /// The unescaped name of the target definition.
    name: String,
    /// The pointer of the reference, for the error.
    pointer: String,
}

/// The state of the recursive schema compilation.
struct Builder<'a> {
    /// The compiled nodes.
    nodes: Vec<Node>,
    /// The source value of each node, at the same index.
    sources: Vec<&'a Value>,
    /// The node of each schema pointer.
    pointers: HashMap<String, NodeId>,
    /// The node of each top-level definition name.
    definitions: HashMap<String, NodeId>,
    /// The references that need a target.
    references: Vec<Reference>,
}

impl<'a> Builder<'a> {
    /// Builds an empty compiler.
    fn new() -> Builder<'a> {
        Builder {
            nodes: Vec::new(),
            sources: Vec::new(),
            pointers: HashMap::new(),
            definitions: HashMap::new(),
            references: Vec::new(),
        }
    }

    /// Compiles one schema object and each schema below it.
    ///
    /// `pointer` starts with `#`, `definition` is the nearest definition name,
    /// and `definition_root` tells whether this node is the direct value of a
    /// `definitions` member.
    fn compile_node(
        &mut self,
        source: &'a Value,
        pointer: String,
        definition: Option<String>,
        definition_root: bool,
    ) -> Result<NodeId, CompileError> {
        let object =
            as_object(source).ok_or_else(|| error(&pointer, "a schema is not an object"))?;
        self.check_keywords(object, &pointer)?;
        self.check_annotations(object, &pointer)?;

        let id = NodeId(self.nodes.len() as u32);
        let mut node = Node::new(pointer.clone(), definition.clone());
        self.nodes.push(node.clone());
        self.sources.push(source);
        if self.pointers.insert(pointer.clone(), id).is_some() {
            return Err(error(&pointer, "two schema objects have one pointer"));
        }
        if definition_root {
            node.datatype = definition.as_deref().and_then(Datatype::from_definition);
        }

        if let Some(value) = member(object, "type") {
            node.types = parse_types(value, &pointer)?;
        }
        if node.datatype.is_some() {
            // A datatype is a string rule. `EmailAddressDatatype` holds its
            // type in an `allOf`, so the declared type cannot narrow it.
            node.types = TypeSet::STRING;
        }
        let keep = node.datatype.is_none();

        if let Some(value) = member(object, "$ref") {
            if has_validation_sibling(object) {
                return Err(error(
                    &pointer,
                    "a $ref has a validation keyword next to it",
                ));
            }
            let reference = match value {
                Value::String(reference) => reference,
                _ => return Err(error(&pointer, "a $ref is not a string")),
            };
            let name = definition_name(reference).ok_or_else(|| {
                error(
                    &pointer,
                    format!("the $ref {reference:?} is not a member of definitions"),
                )
            })?;
            self.references.push(Reference {
                from: id,
                name,
                pointer: pointer.clone(),
            });
        }

        if let Some(value) = member(object, "definitions") {
            let definitions = as_object(value)
                .ok_or_else(|| error(&pointer, "the definitions member is not an object"))?;
            for (name, definition_value) in definitions {
                let child_pointer = format!("{pointer}/definitions/{}", escape(name));
                let child =
                    self.compile_node(definition_value, child_pointer, Some(name.clone()), true)?;
                if self.definitions.insert(name.clone(), child).is_some() {
                    return Err(error(&pointer, format!("definition {name:?} occurs twice")));
                }
            }
        }

        if let Some(value) = member(object, "properties") {
            let properties = as_object(value)
                .ok_or_else(|| error(&pointer, "the properties member is not an object"))?;
            if keep {
                let mut compiled = HashMap::with_capacity(properties.len());
                for (name, property) in properties {
                    let child_pointer = format!("{pointer}/properties/{}", escape(name));
                    let child =
                        self.compile_node(property, child_pointer, definition.clone(), false)?;
                    compiled.insert(name.clone(), child);
                }
                node.property_indices = property_indices(&compiled);
                node.properties = compiled;
            } else {
                // A datatype keeps only its type. Its other keywords still
                // compile, so a changed form of the definition fails here.
                for (name, property) in properties {
                    let child_pointer = format!("{pointer}/properties/{}", escape(name));
                    self.compile_node(property, child_pointer, definition.clone(), false)?;
                }
            }
        }

        if let Some(value) = member(object, "required") {
            let required = string_array(value, &pointer, "required")?;
            if keep {
                node.required = required;
            }
        }
        if let Some(value) = member(object, "additionalProperties") {
            match value {
                Value::Bool(false) => {
                    if keep {
                        node.closed = true;
                    }
                }
                Value::Bool(true) => {
                    return Err(error(
                        &pointer,
                        "additionalProperties true is not supported",
                    ));
                }
                _ => {
                    return Err(error(
                        &pointer,
                        "the additionalProperties member is not a boolean",
                    ));
                }
            }
        }
        if let Some(value) = member(object, "items") {
            if !matches!(value, Value::Object(_)) {
                return Err(error(&pointer, "the items member is not a schema object"));
            }
            let child =
                self.compile_node(value, format!("{pointer}/items"), definition.clone(), false)?;
            if keep {
                node.items = Some(child);
            }
        }
        if let Some(value) = member(object, "minItems") {
            let text = match value {
                Value::Number(text) => text,
                _ => return Err(error(&pointer, "the minItems member is not a number")),
            };
            let minimum = number::to_usize(text)
                .ok_or_else(|| error(&pointer, "minItems is not a non-negative integer"))?;
            if keep {
                node.min_items = Some(minimum);
            }
        }
        if let Some(value) = member(object, "anyOf") {
            let children = self.compile_alternatives(value, &pointer, "anyOf", &definition)?;
            if keep {
                node.any_of = children;
            }
        }
        if let Some(value) = member(object, "allOf") {
            let children = self.compile_alternatives(value, &pointer, "allOf", &definition)?;
            if keep {
                node.all_of = children;
            }
        }
        if let Some(value) = member(object, "oneOf") {
            if pointer != "#" {
                return Err(error(&pointer, "oneOf occurs below the root"));
            }
            let children = self.compile_alternatives(value, &pointer, "oneOf", &definition)?;
            if keep {
                node.one_of = children;
            }
        }
        if let Some(value) = member(object, "enum") {
            let values = string_array(value, &pointer, "enum")?;
            if values.is_empty() {
                return Err(error(&pointer, "the enum is empty"));
            }
            if keep {
                node.enumeration = Some(values);
            }
        }
        if let Some(value) = member(object, "pattern") {
            let source_pattern = match value {
                Value::String(pattern) => pattern,
                _ => return Err(error(&pointer, "the pattern member is not a string")),
            };
            let compiled = Pattern::new(Dialect::Schema, source_pattern).map_err(|failure| {
                error(&pointer, format!("the pattern does not compile: {failure}"))
            })?;
            if keep {
                node.pattern = Some(compiled);
            } else if matches!(
                node.datatype,
                Some(Datatype::Date | Datatype::DateTimeWithTimezone)
            ) {
                node.vendored_pattern = Some(compiled);
            }
        }
        if let Some(value) = member(object, "minimum") {
            let minimum = match value {
                Value::Number(minimum) => minimum.clone(),
                _ => return Err(error(&pointer, "the minimum member is not a number")),
            };
            if keep {
                node.minimum = Some(minimum);
            }
        }

        self.nodes[id.0 as usize] = node;
        Ok(id)
    }

    /// Compiles an array of schemas of `anyOf`, `allOf`, or `oneOf`.
    fn compile_alternatives(
        &mut self,
        value: &'a Value,
        pointer: &str,
        keyword: &str,
        definition: &Option<String>,
    ) -> Result<Vec<NodeId>, CompileError> {
        let alternatives = match value {
            Value::Array(alternatives) if !alternatives.is_empty() => alternatives,
            Value::Array(_) => {
                return Err(error(pointer, format!("the {keyword} array is empty")));
            }
            _ => {
                return Err(error(
                    pointer,
                    format!("the {keyword} member is not an array"),
                ));
            }
        };
        let mut result = Vec::with_capacity(alternatives.len());
        for (index, alternative) in alternatives.iter().enumerate() {
            if !matches!(alternative, Value::Object(_)) {
                return Err(error(
                    pointer,
                    format!("{keyword} item {index} is not a schema object"),
                ));
            }
            result.push(self.compile_node(
                alternative,
                format!("{pointer}/{keyword}/{index}"),
                definition.clone(),
                false,
            )?);
        }
        Ok(result)
    }

    /// Rejects a keyword that the walk does not implement.
    fn check_keywords(
        &self,
        object: &[(String, Value)],
        pointer: &str,
    ) -> Result<(), CompileError> {
        for (name, _) in object {
            if name == "definitions" {
                if pointer != "#" {
                    return Err(error(pointer, "definitions occurs below the root"));
                }
                continue;
            }
            if VALIDATION_KEYWORDS.contains(&name.as_str())
                || ANNOTATION_KEYWORDS.contains(&name.as_str())
            {
                continue;
            }
            return Err(error(
                pointer,
                format!("the keyword {name:?} is not supported"),
            ));
        }
        Ok(())
    }

    /// Checks the JSON types of the annotation keywords.
    fn check_annotations(
        &self,
        object: &[(String, Value)],
        pointer: &str,
    ) -> Result<(), CompileError> {
        for name in ANNOTATION_KEYWORDS {
            if let Some(value) = member(object, name) {
                if !matches!(value, Value::String(_)) {
                    return Err(error(
                        pointer,
                        format!("the annotation {name:?} is not a string"),
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Schema {
    /// Compiles the validation keywords of `schema` and the union data of
    /// `names`.
    ///
    /// `flags` names the members that each named union must hold. The compiler
    /// rejects each schema form that the walk does not support, a reference to
    /// a missing definition, a reference cycle at one value, a malformed union,
    /// and a root that the document entries do not describe.
    pub(crate) fn compile(
        schema: &Value,
        names: &Value,
        flags: &[(&str, &[&str])],
    ) -> Result<Schema, CompileError> {
        let manifest = Manifest::parse(names)?;
        let mut flag_map: HashMap<&str, Vec<&str>> = HashMap::new();
        for (union, members) in flags {
            if !manifest.unions.iter().any(|entry| entry.name == *union) {
                return Err(error(
                    "#",
                    format!("{union:?} of the required flags is not a union of names.json"),
                ));
            }
            flag_map
                .entry(*union)
                .or_default()
                .extend_from_slice(members);
        }

        let mut builder = Builder::new();
        let root = builder.compile_node(schema, "#".to_string(), None, false)?;
        for reference in &builder.references {
            let target = builder.definitions.get(&reference.name).ok_or_else(|| {
                error(
                    &reference.pointer,
                    format!("the definition {:?} does not exist", reference.name),
                )
            })?;
            builder.nodes[reference.from.0 as usize].target = Some(*target);
        }

        let mut compiled = Schema {
            nodes: builder.nodes,
            root,
            documents: Vec::new(),
            elements: Vec::new(),
        };
        check_cycles(&compiled)?;
        attach_unions(
            &mut compiled,
            &builder.sources,
            &builder.pointers,
            &manifest,
            &flag_map,
        )?;
        compute_admits(&mut compiled)?;
        check_combinators(&mut compiled)?;
        compiled.documents = compile_documents(&compiled, &builder.sources, &manifest)?;
        compiled.elements = compile_elements(&builder.pointers, &manifest)?;
        Ok(compiled)
    }
}

/// Resolves a `$ref` of the form `#/definitions/<name>`.
fn definition_name(reference: &str) -> Option<String> {
    let rest = reference.strip_prefix("#/definitions/")?;
    if rest.is_empty() || rest.contains('/') {
        return None;
    }
    unescape(rest)
}

/// Escapes one raw member name as an RFC 6901 reference token.
fn escape(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// Unescapes one RFC 6901 reference token.
fn unescape(token: &str) -> Option<String> {
    let mut result = String::with_capacity(token.len());
    let mut chars = token.chars();
    while let Some(character) = chars.next() {
        if character != '~' {
            result.push(character);
            continue;
        }
        match chars.next()? {
            '0' => result.push('~'),
            '1' => result.push('/'),
            _ => return None,
        }
    }
    Some(result)
}

/// Parses the `type` keyword.
fn parse_types(value: &Value, pointer: &str) -> Result<TypeSet, CompileError> {
    match value {
        Value::String(name) => type_bit(name)
            .map(|bit| TypeSet::empty().with(bit))
            .ok_or_else(|| error(pointer, format!("the type {name:?} is not a JSON type"))),
        Value::Array(names) if !names.is_empty() => {
            let mut result = TypeSet::empty();
            for name in names {
                match name {
                    Value::String(name) => {
                        let bit = type_bit(name).ok_or_else(|| {
                            error(pointer, format!("the type {name:?} is not a JSON type"))
                        })?;
                        result = result.with(bit);
                    }
                    _ => return Err(error(pointer, "the type array holds a non-string")),
                }
            }
            Ok(result)
        }
        Value::Array(_) => Err(error(pointer, "the type array is empty")),
        _ => Err(error(
            pointer,
            "the type member is not a string or an array",
        )),
    }
}

/// Returns the bit of one JSON type name.
fn type_bit(name: &str) -> Option<TypeSet> {
    match name {
        "object" => Some(TypeSet::OBJECT),
        "array" => Some(TypeSet::ARRAY),
        "string" => Some(TypeSet::STRING),
        "number" => Some(TypeSet::NUMBER),
        "integer" => Some(TypeSet::INTEGER),
        "boolean" => Some(TypeSet::BOOLEAN),
        "null" => Some(TypeSet::NULL),
        _ => None,
    }
}

/// Reads an array of strings of a schema keyword.
fn string_array(value: &Value, pointer: &str, keyword: &str) -> Result<Vec<String>, CompileError> {
    let values = match value {
        Value::Array(values) => values,
        _ => {
            return Err(error(
                pointer,
                format!("the {keyword} member is not an array"),
            ));
        }
    };
    let mut result = Vec::with_capacity(values.len());
    for value in values {
        match value {
            Value::String(value) => result.push(value.clone()),
            _ => {
                return Err(error(
                    pointer,
                    format!("the {keyword} array holds a non-string"),
                ));
            }
        }
    }
    Ok(result)
}

/// Tells whether an object with `$ref` also holds another validation keyword.
fn has_validation_sibling(object: &[(String, Value)]) -> bool {
    object.iter().any(|(name, _)| {
        name != "$ref" && name != "definitions" && VALIDATION_KEYWORDS.contains(&name.as_str())
    })
}

/// Builds the presence index map of a property map.
fn property_indices(properties: &HashMap<String, NodeId>) -> HashMap<String, usize> {
    properties
        .keys()
        .enumerate()
        .map(|(index, name)| (name.clone(), index))
        .collect()
}

/// Detects a cycle through `$ref`, `allOf`, `anyOf`, and `oneOf` edges.
///
/// The function checks each node, because a definition that a property or an
/// item reaches is a root for the walk too. It does not follow `properties` or
/// `items`, because those edges move to a child value.
fn check_cycles(schema: &Schema) -> Result<(), CompileError> {
    fn visit(schema: &Schema, id: NodeId, marks: &mut [u8]) -> Result<(), CompileError> {
        let mark = &mut marks[id.0 as usize];
        if *mark == 1 {
            return Err(error(
                &schema.nodes[id.0 as usize].pointer,
                "a reference or alternative cycle applies to one value",
            ));
        }
        if *mark == 2 {
            return Ok(());
        }
        *mark = 1;
        let node = &schema.nodes[id.0 as usize];
        if let Some(target) = node.target {
            visit(schema, target, marks)?;
        }
        for child in node.all_of.iter().chain(&node.any_of).chain(&node.one_of) {
            visit(schema, *child, marks)?;
        }
        marks[id.0 as usize] = 2;
        Ok(())
    }

    let mut marks = vec![0; schema.nodes.len()];
    for index in 0..schema.nodes.len() {
        visit(schema, NodeId(index as u32), &mut marks)?;
    }
    Ok(())
}

/// Attaches the union data of each union site of the manifest.
fn attach_unions(
    schema: &mut Schema,
    sources: &[&Value],
    pointers: &HashMap<String, NodeId>,
    manifest: &Manifest,
    flag_map: &HashMap<&str, Vec<&str>>,
) -> Result<(), CompileError> {
    let mut claimed_sites = HashSet::new();
    for union_spec in &manifest.unions {
        for site in &union_spec.sites {
            if !claimed_sites.insert(site.clone()) {
                return Err(error(site, "two union entries name one site"));
            }
            let id = *pointers
                .get(site)
                .ok_or_else(|| error(site, "the union site is not a schema object"))?;
            if schema.nodes[id.0 as usize].union.is_some() {
                return Err(error(site, "two union entries name one site"));
            }
            let any_of = schema.nodes[id.0 as usize].any_of.clone();
            if any_of.is_empty() {
                return Err(error(site, "the union site has no anyOf"));
            }
            if schema.nodes[id.0 as usize].types != TypeSet::OBJECT {
                return Err(error(site, "the union site is not of type object"));
            }

            let mut branches = Vec::with_capacity(any_of.len());
            let mut raw_properties = Vec::with_capacity(any_of.len());
            let mut variants = HashMap::new();
            for (branch_position, branch_id) in any_of.iter().copied().enumerate() {
                let branch_node = &schema.nodes[branch_id.0 as usize];
                let source = as_object(sources[branch_id.0 as usize])
                    .expect("a compiled schema node holds an object");
                for (name, _) in source {
                    if name != "properties"
                        && name != "required"
                        && name != "additionalProperties"
                        && !ANNOTATION_KEYWORDS.contains(&name.as_str())
                    {
                        return Err(error(
                            &branch_node.pointer,
                            format!("union branch keyword {name:?} is not supported"),
                        ));
                    }
                }
                if !branch_node.closed {
                    return Err(error(&branch_node.pointer, "a union branch is not closed"));
                }
                if branch_node.properties.is_empty() {
                    return Err(error(
                        &branch_node.pointer,
                        "a union branch has no properties",
                    ));
                }
                if branch_node
                    .required
                    .iter()
                    .any(|name| !branch_node.properties.contains_key(name))
                {
                    return Err(error(
                        &branch_node.pointer,
                        "a union branch requires a member that it does not define",
                    ));
                }
                let branch_properties = as_object(
                    member(source, "properties")
                        .expect("the properties member exists after the key check"),
                )
                .expect("the properties member is an object after compilation");
                let mut branch_variants: Vec<&String> = union_spec
                    .variants
                    .iter()
                    .filter(|variant| branch_node.properties.contains_key(*variant))
                    .collect();
                if branch_variants.len() != 1 {
                    return Err(error(
                        &branch_node.pointer,
                        format!(
                            "a branch of union {:?} defines {} variant properties",
                            union_spec.name,
                            branch_variants.len()
                        ),
                    ));
                }
                let variant = branch_variants.pop().expect("one variant").clone();
                if variants.insert(variant.clone(), branch_position).is_some() {
                    return Err(error(
                        &branch_node.pointer,
                        format!(
                            "two branches of union {:?} define {variant:?}",
                            union_spec.name
                        ),
                    ));
                }
                branches.push(Branch {
                    variant,
                    required: branch_node.required.clone(),
                    properties: branch_node.properties.clone(),
                });
                raw_properties.push(branch_properties);
            }
            for variant in &union_spec.variants {
                if !variants.contains_key(variant) {
                    return Err(error(
                        site,
                        format!(
                            "no branch of union {:?} defines variant {variant:?}",
                            union_spec.name
                        ),
                    ));
                }
            }

            // A property that two branches define has one schema, so the walk
            // can check it once without selecting the branch.
            let mut shared: HashMap<&str, &Value> = HashMap::new();
            for properties in &raw_properties {
                for (name, value) in *properties {
                    if let Some(previous) = shared.insert(name, value) {
                        if *previous != *value {
                            return Err(error(
                                site,
                                format!(
                                    "the branches of union {:?} define {name:?} differently",
                                    union_spec.name
                                ),
                            ));
                        }
                    }
                }
            }

            let mut properties = HashMap::new();
            for branch in &branches {
                for (name, child) in &branch.properties {
                    properties.entry(name.clone()).or_insert(*child);
                }
            }

            let mut node = schema.nodes[id.0 as usize].clone();
            node.union = Some(Union {
                name: union_spec.name.clone(),
                branches,
                properties,
            });
            if let Some(flags) = flag_map.get(union_spec.name.as_str()) {
                let union = node.union.as_ref().expect("the union is set");
                for flag in flags {
                    for branch in &union.branches {
                        if !branch.properties.contains_key(*flag) {
                            return Err(error(
                                site,
                                format!(
                                    "the flag {flag:?} is not a property of each branch of union {:?}",
                                    union_spec.name
                                ),
                            ));
                        }
                        if branch.required.iter().any(|required| required == flag) {
                            return Err(error(
                                site,
                                format!(
                                    "the flag {flag:?} is required by a branch of union {:?}",
                                    union_spec.name
                                ),
                            ));
                        }
                    }
                }
                node.flags
                    .extend(flags.iter().map(|flag| (*flag).to_string()));
            }
            schema.nodes[id.0 as usize] = node;
        }
    }
    Ok(())
}

/// Computes the JSON types that each schema node can accept.
fn compute_admits(schema: &mut Schema) -> Result<(), CompileError> {
    fn admit(nodes: &mut [Node], id: NodeId, memo: &mut [Option<TypeSet>]) -> TypeSet {
        if let Some(admits) = memo[id.0 as usize] {
            return admits;
        }
        let node = &nodes[id.0 as usize];
        if node.datatype.is_some() {
            let admits = TypeSet::STRING;
            nodes[id.0 as usize].admits = admits;
            memo[id.0 as usize] = Some(admits);
            return admits;
        }
        let mut result = node.types;
        let target = node.target;
        let all_of = node.all_of.clone();
        let any_of = node.any_of.clone();
        let one_of = node.one_of.clone();
        let has_enum = node.enumeration.is_some();
        if let Some(target) = target {
            result = result.intersect(admit(nodes, target, memo));
        }
        for child in all_of {
            result = result.intersect(admit(nodes, child, memo));
        }
        for children in [any_of, one_of] {
            if !children.is_empty() {
                let mut alternatives = TypeSet::empty();
                for child in children {
                    alternatives = alternatives.union(admit(nodes, child, memo));
                }
                result = result.intersect(alternatives);
            }
        }
        if has_enum {
            // The compiler accepts string enum items only.
            result = result.intersect(TypeSet::STRING);
        }
        nodes[id.0 as usize].admits = result;
        memo[id.0 as usize] = Some(result);
        result
    }

    let mut memo = vec![None; schema.nodes.len()];
    for index in 0..schema.nodes.len() {
        admit(&mut schema.nodes, NodeId(index as u32), &mut memo);
    }
    Ok(())
}

/// Checks the shape conditions that let one walk handle each value.
fn check_combinators(schema: &mut Schema) -> Result<(), CompileError> {
    for index in 0..schema.nodes.len() {
        let node = &schema.nodes[index];
        for child in &node.all_of {
            let admits = schema.nodes[child.0 as usize].admits;
            if !admits
                .intersect(TypeSet::OBJECT.union(TypeSet::ARRAY))
                .is_empty()
            {
                return Err(error(
                    &node.pointer,
                    "an allOf item admits an object or an array",
                ));
            }
        }
        if !node.any_of.is_empty() && node.union.is_none() {
            let mut object_branch = None;
            let mut array_branch = None;
            for child in &node.any_of {
                let admits = schema.nodes[child.0 as usize].admits;
                if admits.contains(TypeSet::OBJECT) {
                    if object_branch.is_some() {
                        return Err(error(&node.pointer, "two anyOf branches admit an object"));
                    }
                    object_branch = Some(*child);
                }
                if admits.contains(TypeSet::ARRAY) {
                    if array_branch.is_some() {
                        return Err(error(&node.pointer, "two anyOf branches admit an array"));
                    }
                    array_branch = Some(*child);
                }
            }
            schema.nodes[index].dispatch = [object_branch, array_branch];
        }
    }
    Ok(())
}

/// Validates the root `oneOf` branches against the document entries.
fn compile_documents(
    schema: &Schema,
    sources: &[&Value],
    manifest: &Manifest,
) -> Result<Vec<(DocumentType, NodeId)>, CompileError> {
    let root = &schema.nodes[schema.root.0 as usize];
    if root.one_of.is_empty() {
        return Err(error(&root.pointer, "the root has no oneOf"));
    }
    let mut specs = HashMap::new();
    for document in &manifest.documents {
        for site in &document.sites {
            if specs.insert(site.clone(), document).is_some() {
                return Err(error(site, "two document entries name one site"));
            }
        }
    }
    if specs.len() != root.one_of.len() {
        return Err(error(
            &root.pointer,
            "the document entries and the root oneOf branches do not match",
        ));
    }

    let mut documents = Vec::with_capacity(root.one_of.len());
    for (index, branch) in root.one_of.iter().copied().enumerate() {
        let site = format!("#/oneOf/{index}");
        let document = specs
            .get(&site)
            .ok_or_else(|| error(&site, "no document entry names this root oneOf branch"))?;
        let node = &schema.nodes[branch.0 as usize];
        let source =
            as_object(sources[branch.0 as usize]).expect("a compiled schema node holds an object");
        for (name, _) in source {
            if name != "properties"
                && name != "required"
                && name != "additionalProperties"
                && !ANNOTATION_KEYWORDS.contains(&name.as_str())
            {
                return Err(error(
                    &node.pointer,
                    format!("document branch keyword {name:?} is not supported"),
                ));
            }
        }
        if !node.closed {
            return Err(error(&node.pointer, "a document branch is not closed"));
        }
        if node.required.len() != 1 || node.required[0] != document.body_field {
            return Err(error(
                &node.pointer,
                "a document branch must require only its body field",
            ));
        }
        if node.properties.len() != 2
            || !node.properties.contains_key("$schema")
            || !node.properties.contains_key(&document.body_field)
        {
            return Err(error(
                &node.pointer,
                "a document branch must define $schema and its body field",
            ));
        }
        documents.push((
            DocumentType::new(document.name.clone(), document.body_field.clone()),
            branch,
        ));
    }
    Ok(documents)
}

/// Returns the kebab-case element-type name of a canonical name.
///
/// The rule inserts `-` before each ASCII uppercase letter except the first
/// character, then makes each letter lowercase. No canonical name of the
/// pinned manifest holds two consecutive uppercase letters.
fn element_type_name(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                result.push('-');
            }
            result.push(character.to_ascii_lowercase());
        } else {
            result.push(character);
        }
    }
    result
}

/// Compiles the element types of `manifest` against the schema nodes.
///
/// Each element type takes the node of its first site. The sites of one type
/// hold equal schema objects in the pinned manifest, so the first site gives
/// the same faults as each other site. The function sorts the types by name in
/// byte order, which is code-point order for UTF-8. It rejects an empty site
/// list, a site with no compiled node, and two types with one element-type
/// name.
fn compile_elements(
    pointers: &HashMap<String, NodeId>,
    manifest: &Manifest,
) -> Result<Vec<ElementType>, CompileError> {
    let mut elements = Vec::with_capacity(manifest.elements.len());
    let mut names = HashMap::new();
    for spec in &manifest.elements {
        let site = spec
            .sites
            .first()
            .ok_or_else(|| error("#", format!("the type {:?} has no site", spec.name)))?;
        let node = pointers.get(site).copied().ok_or_else(|| {
            error(
                site,
                format!(
                    "the site of the type {:?} is not a schema object",
                    spec.name
                ),
            )
        })?;
        let name = element_type_name(&spec.name);
        if names.insert(name.clone(), ()).is_some() {
            return Err(error(
                "#",
                format!("two types have the element-type name {name:?}"),
            ));
        }
        elements.push(ElementType::new(name, node, spec.kind == "single-or-many"));
    }
    elements.sort_by(|left, right| left.name().cmp(right.name()));
    Ok(elements)
}

/// Returns the members of a JSON object, or `None` for another value.
fn as_object(value: &Value) -> Option<&[(String, Value)]> {
    match value {
        Value::Object(members) => Some(members),
        _ => None,
    }
}

/// Returns the first value of the member `name`.
fn member<'a>(object: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    object
        .iter()
        .find_map(|(member, value)| (member == name).then_some(value))
}

/// Builds a compile error at `pointer`.
fn error(pointer: &str, reason: impl Into<String>) -> CompileError {
    CompileError {
        pointer: pointer.to_string(),
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one-document manifest of the compiler tests.
    fn names() -> Value {
        read(
            br##"{"types":[{"kind":"document","name":"TestDocument","body-field":"doc","sites":["#/oneOf/0"]}]}"##,
        )
    }

    /// Builds a root with one document branch and the definition `body`.
    fn schema(body: &str) -> Value {
        read(
            format!(
                r##"{{"definitions":{{"body":{body}}},"oneOf":[{{"properties":{{"$schema":{{"type":"string"}},"doc":{{"$ref":"#/definitions/body"}}}},"required":["doc"],"additionalProperties":false}}]}}"##
            )
            .as_bytes(),
        )
    }

    /// Reads a JSON value of a compiler test.
    fn read(bytes: &[u8]) -> Value {
        crate::v1::json::read(bytes).expect("the compiler test input is JSON")
    }

    /// One document entry for a synthetic manifest.
    const DOCUMENT_ENTRY: &str =
        r##"{"kind":"document","name":"TestDocument","body-field":"doc","sites":["#/oneOf/0"]}"##;

    /// Builds one union entry with `site` and the variant property names.
    fn union_entry(site: &str, variants: &[&str]) -> String {
        let variants = variants
            .iter()
            .map(|variant| format!(r#"{{"property":"{variant}","type":"string"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"kind":"union","name":"U","sites":["{site}"],"variants":[{variants}]}}"#)
    }

    /// Builds a manifest with the test document and one union entry.
    fn names_with_union(union: &str) -> Value {
        read(format!(r#"{{"types":[{DOCUMENT_ENTRY},{union}]}}"#).as_bytes())
    }

    /// Asserts that a schema compile fails with the expected reason.
    fn compile_error(schema: &Value, names: &Value, flags: &[(&str, &[&str])], expected: &str) {
        let error = Schema::compile(schema, names, flags)
            .expect_err("the synthetic schema must not compile");
        assert!(
            error.reason.contains(expected),
            "expected {expected:?} in {error}"
        );
    }

    /// An unknown validation keyword gives a compile error at its schema.
    #[test]
    fn unknown_keyword_is_a_compile_error() {
        let error = Schema::compile(&schema(r#"{"uniqueItems":true}"#), &names(), &[])
            .expect_err("the keyword is not supported");
        assert_eq!(error.pointer, "#/definitions/body");
        assert!(error.reason.contains("uniqueItems"), "{error}");
    }

    /// A reference to a definition that does not exist gives a compile error.
    #[test]
    fn reference_to_a_missing_definition_is_a_compile_error() {
        let error = Schema::compile(
            &schema(r##"{"$ref":"#/definitions/missing"}"##),
            &names(),
            &[],
        )
        .expect_err("the definition is missing");
        assert!(error.reason.contains("missing"), "{error}");
    }

    /// Two definitions that reference each other give a compile error.
    #[test]
    fn cycle_of_references_is_a_compile_error() {
        let schema = read(
            br##"{"definitions":{"body":{"$ref":"#/definitions/a"},"a":{"$ref":"#/definitions/b"},"b":{"$ref":"#/definitions/a"}},"oneOf":[{"properties":{"$schema":{"type":"string"},"doc":{"$ref":"#/definitions/body"}},"required":["doc"],"additionalProperties":false}]}"##,
        );
        let error = Schema::compile(&schema, &names(), &[]).expect_err("the reference cycle fails");
        assert!(error.reason.contains("cycle"), "{error}");
    }

    /// Each malformed naming manifest gives a compile error.
    #[test]
    fn malformed_manifest_is_a_compile_error() {
        let cases = [
            (r#"[]"#, "names.json is not an object"),
            (r#"{}"#, "no types member"),
            (r#"{"types":{}}"#, "types of names.json are not an array"),
            (
                r#"{"types":[1]}"#,
                "type entry 0 of names.json is not an object",
            ),
            (
                r#"{"types":[{"kind":1}]}"#,
                "the kind of type entry 0 is not a string",
            ),
            (
                r#"{"types":[{"kind":"document"}]}"#,
                "type entry 0 has no name member",
            ),
            (
                r#"{"types":[{"kind":"document","name":1}]}"#,
                "the name of type entry 0 is not a string",
            ),
            (
                r#"{"types":[{"kind":"document","name":"D"}]}"#,
                "type entry 0 has no sites member",
            ),
            (
                r#"{"types":[{"kind":"document","name":"D","sites":1}]}"#,
                "the sites of type entry 0 is not an array",
            ),
            (
                r#"{"types":[{"kind":"document","name":"D","sites":[1]}]}"#,
                "the sites of type entry 0 holds a non-string",
            ),
            (
                r##"{"types":[{"kind":"document","name":"D","sites":["#/oneOf/0"]}]}"##,
                "type entry 0 has no body-field member",
            ),
            (
                r##"{"types":[{"kind":"document","name":"D","sites":["#/oneOf/0"],"body-field":1}]}"##,
                "the body-field of type entry 0 is not a string",
            ),
        ];
        for (text, expected) in cases {
            let names = read(text.as_bytes());
            compile_error(&schema("{}"), &names, &[], expected);
        }

        let union_cases = [
            (
                r##"{"kind":"union","sites":["#/definitions/body"]}"##,
                "has no name member",
            ),
            (
                r##"{"kind":"union","name":1,"sites":["#/definitions/body"]}"##,
                "the name of type entry 1 is not a string",
            ),
            (
                r#"{"kind":"union","name":"U"}"#,
                "type entry 1 has no sites member",
            ),
            (
                r##"{"kind":"union","name":"U","sites":"#/definitions/body"}"##,
                "the sites of type entry 1 is not an array",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"]}"##,
                "has no variants member",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":{}}"##,
                "the variants of union \"U\" are not an array",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":[1]}"##,
                "variant 0 of union \"U\" is not an object",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":[{"type":"string"}]}"##,
                "variant 0 of union \"U\" has no string property",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":[{"property":"a"}]}"##,
                "variant 0 of union \"U\" has no string type",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":[{"property":"a","type":1}]}"##,
                "variant 0 of union \"U\" has no string type",
            ),
            (
                r##"{"kind":"union","name":"U","sites":["#/definitions/body"],"variants":[{"property":"a","type":"string"},{"property":"a","type":"number"}]}"##,
                "repeats variant property \"a\"",
            ),
        ];
        for (entry, expected) in union_cases {
            let names = names_with_union(entry);
            compile_error(&schema("{}"), &names, &[], expected);
        }
    }

    /// Each unsupported keyword value gives a compile error.
    #[test]
    fn unsupported_keyword_values_are_compile_errors() {
        let cases = [
            ("[]", "a schema is not an object"),
            (r#"{"type":"bogus"}"#, "is not a JSON type"),
            (r#"{"type":[]}"#, "the type array is empty"),
            (r#"{"type":["string","bogus"]}"#, "is not a JSON type"),
            (r#"{"type":["string",1]}"#, "holds a non-string"),
            (
                r#"{"type":1}"#,
                "the type member is not a string or an array",
            ),
            (
                r#"{"properties":[]}"#,
                "the properties member is not an object",
            ),
            (
                r#"{"required":"doc"}"#,
                "the required member is not an array",
            ),
            (
                r#"{"required":["doc",1]}"#,
                "the required array holds a non-string",
            ),
            (
                r#"{"additionalProperties":true}"#,
                "additionalProperties true is not supported",
            ),
            (
                r#"{"additionalProperties":1}"#,
                "the additionalProperties member is not a boolean",
            ),
            (r#"{"items":[]}"#, "the items member is not a schema object"),
            (r#"{"minItems":"1"}"#, "the minItems member is not a number"),
            (
                r#"{"minItems":-1}"#,
                "minItems is not a non-negative integer",
            ),
            (
                r#"{"minItems":1.5}"#,
                "minItems is not a non-negative integer",
            ),
            (r#"{"anyOf":[]}"#, "the anyOf array is empty"),
            (r#"{"anyOf":{}}"#, "the anyOf member is not an array"),
            (r#"{"anyOf":[1]}"#, "anyOf item 0 is not a schema object"),
            (r#"{"allOf":{}}"#, "the allOf member is not an array"),
            (r#"{"allOf":[1]}"#, "allOf item 0 is not a schema object"),
            (r#"{"oneOf":[]}"#, "oneOf occurs below the root"),
            (r#"{"enum":[]}"#, "the enum is empty"),
            (r#"{"enum":"x"}"#, "the enum member is not an array"),
            (r#"{"enum":["x",1]}"#, "the enum array holds a non-string"),
            (r#"{"pattern":1}"#, "the pattern member is not a string"),
            (r#"{"pattern":"["}"#, "the pattern does not compile"),
            (r#"{"minimum":"1"}"#, "the minimum member is not a number"),
            (r#"{"$ref":1}"#, "a $ref is not a string"),
            (
                r##"{"$ref":"#/other/x"}"##,
                "is not a member of definitions",
            ),
            (
                r##"{"$ref":"#/definitions/body","type":"string"}"##,
                "a $ref has a validation keyword next to it",
            ),
            (r#"{"definitions":{}}"#, "definitions occurs below the root"),
            (r#"{"title":1}"#, "the annotation \"title\" is not a string"),
        ];
        for (body, expected) in cases {
            compile_error(&schema(body), &names(), &[], expected);
        }
    }

    /// Combinator shapes that need more than one walk give a compile error.
    #[test]
    fn combinator_shapes_are_compile_errors() {
        let cases = [
            (
                r#"{"allOf":[{"type":"object"}]}"#,
                "an allOf item admits an object or an array",
            ),
            (
                r#"{"allOf":[{"type":"array","items":{"type":"string"}}]}"#,
                "an allOf item admits an object or an array",
            ),
            (
                r#"{"anyOf":[{"type":"object"},{"type":"object"}]}"#,
                "two anyOf branches admit an object",
            ),
            (
                r#"{"anyOf":[{"type":"array"},{"type":"array"}]}"#,
                "two anyOf branches admit an array",
            ),
        ];
        for (body, expected) in cases {
            compile_error(&schema(body), &names(), &[], expected);
        }
    }

    /// Each unsupported root document form gives a compile error.
    #[test]
    fn root_document_forms_are_compile_errors() {
        let branch = r#"{"properties":{"$schema":{"type":"string"},"doc":{"type":"string"}},"required":["doc"],"additionalProperties":false}"#;
        let valid = format!(r#"{{"oneOf":[{branch}]}}"#);
        let valid_schema = read(valid.as_bytes());
        assert!(
            Schema::compile(&valid_schema, &names(), &[]).is_ok(),
            "the synthetic document form compiles"
        );

        compile_error(&read(br#"{}"#), &names(), &[], "the root has no oneOf");

        let missing_site = read(
            br##"{"types":[{"kind":"document","name":"D","body-field":"doc","sites":["#/oneOf/1"]}]}"##,
        );
        compile_error(
            &valid_schema,
            &missing_site,
            &[],
            "no document entry names this root oneOf branch",
        );

        let two_branches = read(format!(r#"{{"oneOf":[{branch},{branch}]}}"#).as_bytes());
        compile_error(
            &two_branches,
            &names(),
            &[],
            "the document entries and the root oneOf branches do not match",
        );

        let duplicate_sites = read(
            format!(
                r##"{{"types":[{DOCUMENT_ENTRY},{{"kind":"document","name":"Other","body-field":"doc","sites":["#/oneOf/0"]}}]}}"##
            )
            .as_bytes(),
        );
        compile_error(
            &valid_schema,
            &duplicate_sites,
            &[],
            "two document entries name one site",
        );

        let extra_keyword = read(
            br#"{"oneOf":[{"type":"object","properties":{"$schema":{"type":"string"},"doc":{"type":"string"}},"required":["doc"],"additionalProperties":false}]}"#,
        );
        compile_error(
            &extra_keyword,
            &names(),
            &[],
            "document branch keyword \"type\" is not supported",
        );

        let open_branch = read(
            br#"{"oneOf":[{"properties":{"$schema":{"type":"string"},"doc":{"type":"string"}},"required":["doc"]}]}"#,
        );
        compile_error(
            &open_branch,
            &names(),
            &[],
            "a document branch is not closed",
        );

        let wrong_required = read(
            br#"{"oneOf":[{"properties":{"$schema":{"type":"string"},"doc":{"type":"string"}},"required":["other"],"additionalProperties":false}]}"#,
        );
        compile_error(
            &wrong_required,
            &names(),
            &[],
            "a document branch must require only its body field",
        );

        for properties in [
            r#"{"doc":{"type":"string"}}"#,
            r#"{"$schema":{"type":"string"},"doc":{"type":"string"},"extra":{"type":"string"}}"#,
        ] {
            let bad_properties = read(
                format!(
                    r#"{{"oneOf":[{{"properties":{properties},"required":["doc"],"additionalProperties":false}}]}}"#
                )
                .as_bytes(),
            );
            compile_error(
                &bad_properties,
                &names(),
                &[],
                "a document branch must define $schema and its body field",
            );
        }
    }

    /// Each unsupported union site and required flag gives a compile error.
    #[test]
    fn union_sites_and_flags_are_compile_errors() {
        let branch_a = r#"{"properties":{"a":{"type":"string"},"common":{"type":"string"}},"required":["a"],"additionalProperties":false}"#;
        let branch_b = r#"{"properties":{"b":{"type":"string"},"common":{"type":"string"}},"required":["b"],"additionalProperties":false}"#;
        let union_body = |a: &str, b: &str| format!(r#"{{"type":"object","anyOf":[{a},{b}]}}"#);
        let union = union_entry("#/definitions/body", &["a", "b"]);
        let names = names_with_union(&union);
        let valid_body = union_body(branch_a, branch_b);
        let valid = Schema::compile(&schema(&valid_body), &names, &[("U", &["common"])]);
        assert!(valid.is_ok(), "the synthetic union compiles: {valid:?}");

        let missing_site = names_with_union(&union_entry("#/definitions/missing", &["a", "b"]));
        compile_error(
            &schema(&valid_body),
            &missing_site,
            &[],
            "the union site is not a schema object",
        );

        compile_error(
            &schema(r#"{"type":"object"}"#),
            &names,
            &[],
            "the union site has no anyOf",
        );
        compile_error(
            &schema(&format!(
                r#"{{"type":"array","anyOf":[{branch_a},{branch_b}]}}"#
            )),
            &names,
            &[],
            "the union site is not of type object",
        );

        let extra_keyword = r#"{"type":"object","properties":{"a":{"type":"string"},"common":{"type":"string"}},"required":["a"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(extra_keyword, branch_b)),
            &names,
            &[],
            "union branch keyword \"type\" is not supported",
        );

        let open_branch =
            r#"{"properties":{"a":{"type":"string"},"common":{"type":"string"}},"required":["a"]}"#;
        compile_error(
            &schema(&union_body(open_branch, branch_b)),
            &names,
            &[],
            "a union branch is not closed",
        );

        let no_properties = r#"{"required":["a"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(no_properties, branch_b)),
            &names,
            &[],
            "a union branch has no properties",
        );

        let undefined_required = r#"{"properties":{"a":{"type":"string"}},"required":["b"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(undefined_required, branch_b)),
            &names,
            &[],
            "a union branch requires a member that it does not define",
        );

        let no_variant = r#"{"properties":{"common":{"type":"string"}},"required":[],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(no_variant, branch_b)),
            &names,
            &[],
            "defines 0 variant properties",
        );

        let two_variants = r#"{"properties":{"a":{"type":"string"},"b":{"type":"string"},"common":{"type":"string"}},"required":["a"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(two_variants, branch_b)),
            &names,
            &[],
            "defines 2 variant properties",
        );

        let missing_variant =
            names_with_union(&union_entry("#/definitions/body", &["a", "b", "c"]));
        compile_error(
            &schema(&valid_body),
            &missing_variant,
            &[],
            "no branch of union \"U\" defines variant \"c\"",
        );

        let different_shared = r#"{"properties":{"b":{"type":"string"},"common":{"type":"number"}},"required":["b"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(branch_a, different_shared)),
            &names,
            &[],
            "define \"common\" differently",
        );

        let same_variant_names = names_with_union(&union_entry("#/definitions/body", &["a"]));
        let second_a = r#"{"properties":{"a":{"type":"number"}},"required":["a"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(branch_a, second_a)),
            &same_variant_names,
            &[],
            "two branches of union \"U\" define \"a\"",
        );

        let duplicate_sites = read(
            format!(
                r#"{{"types":[{DOCUMENT_ENTRY},{},{}]}}"#,
                union_entry("#/definitions/body", &["a", "b"]),
                union_entry("#/definitions/body", &["a", "b"])
                    .replace(r#""name":"U""#, r#""name":"V""#)
            )
            .as_bytes(),
        );
        compile_error(
            &schema(&valid_body),
            &duplicate_sites,
            &[],
            "two union entries name one site",
        );

        compile_error(
            &schema(&valid_body),
            &names,
            &[("Missing", &["common"])],
            "of the required flags is not a union of names.json",
        );

        let missing_flag = r#"{"properties":{"b":{"type":"string"}},"required":["b"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(branch_a, missing_flag)),
            &names,
            &[("U", &["common"])],
            "the flag \"common\" is not a property of each branch",
        );

        let required_flag = r#"{"properties":{"a":{"type":"string"},"common":{"type":"string"}},"required":["a","common"],"additionalProperties":false}"#;
        compile_error(
            &schema(&union_body(required_flag, branch_b)),
            &names,
            &[("U", &["common"])],
            "the flag \"common\" is required by a branch",
        );
    }

    /// The kebab-case rule of the element-type names.
    #[test]
    fn element_type_names_are_kebab_case() {
        assert_eq!(element_type_name("Parameter"), "parameter");
        assert_eq!(element_type_name("HashAlgorithm"), "hash-algorithm");
        assert_eq!(
            element_type_name("BackMatterResourceBase64"),
            "back-matter-resource-base64"
        );
        assert_eq!(element_type_name("OscalDocument"), "oscal-document");
    }

    /// A synthetic manifest gives the sorted element types and their nodes.
    #[test]
    fn element_types_follow_the_manifest() {
        let names = read(
            br##"{"types":[
                {"kind":"document","name":"TestDocument","body-field":"doc","sites":["#/oneOf/0"]},
                {"kind":"object","name":"Zeta","sites":["#/definitions/body"]},
                {"kind":"single-or-many","name":"Alpha","sites":["#/definitions/body"]}
            ]}"##,
        );
        let compiled = Schema::compile(&schema(r#"{"type":"string"}"#), &names, &[])
            .expect("the synthetic schema compiles");
        let body = compiled
            .nodes
            .iter()
            .position(|node| node.pointer == "#/definitions/body")
            .expect("the body node compiles");
        let document = compiled
            .nodes
            .iter()
            .position(|node| node.pointer == "#/oneOf/0")
            .expect("the document branch compiles");
        let actual = compiled
            .elements()
            .iter()
            .map(|element| (element.name(), element.node(), element.items()))
            .collect::<Vec<_>>();
        assert_eq!(
            actual,
            [
                ("alpha", NodeId(body as u32), true),
                ("test-document", NodeId(document as u32), false),
                ("zeta", NodeId(body as u32), false),
            ]
        );
        assert_eq!(
            compiled.element("alpha").map(ElementType::name),
            Some("alpha")
        );
        assert!(compiled.element("Alpha").is_none());
    }

    /// Each malformed element type entry gives a compile error.
    #[test]
    fn malformed_element_types_are_compile_errors() {
        let manifest =
            |entries: &str| read(format!(r#"{{"types":[{DOCUMENT_ENTRY},{entries}]}}"#).as_bytes());
        let no_site = manifest(r#"{"kind":"object","name":"Thing","sites":[]}"#);
        compile_error(
            &schema("{}"),
            &no_site,
            &[],
            "the type \"Thing\" has no site",
        );

        let missing_site =
            manifest(r##"{"kind":"object","name":"Thing","sites":["#/definitions/missing"]}"##);
        compile_error(
            &schema("{}"),
            &missing_site,
            &[],
            "the site of the type \"Thing\" is not a schema object",
        );

        let duplicate = manifest(
            r##"{"kind":"object","name":"Parameter","sites":["#/definitions/body"]},
               {"kind":"enum","name":"parameter","sites":["#/definitions/body"]}"##,
        );
        compile_error(
            &schema("{}"),
            &duplicate,
            &[],
            "two types have the element-type name \"parameter\"",
        );
    }
}
