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

//! The schema check of one JSON tree of the OSCAL 1.x binding.
//!
//! The module compiles the vendored OSCAL schema and the naming manifest once,
//! then checks a tree of [`crate::v1::json`] against the validation keywords
//! of the schema and the datatype rules of the contract. It is crate-private
//! because no contract requirement defines a public validation operation.
//! Each fault identifies its failing node, and each error entry can carry the
//! departure of a contract rule that the vendored schema does not state.

mod check;
mod compile;
mod departure;
mod number;
mod version;

pub(crate) use departure::Departures;
pub(crate) use number::{compare, is_integer};
pub(crate) use version::{declared_version, other_major};

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::v1::pattern::Pattern;

/// The OSCAL JSON Schema of the pinned archive, without a text decode.
const SCHEMA_JSON: &[u8] = include_bytes!("../../data/schemas/1.2.3/oscal_complete_schema.json");

/// The naming manifest of the pinned archive, without a text decode.
const NAMES_JSON: &[u8] = include_bytes!("../../data/manifest/1.2.3/names.json");

/// The requirement index of the pinned archive, without a text decode.
const REQUIREMENTS_JSON: &[u8] = include_bytes!("../../data/openspec/requirements.json");

/// The problem text for an input with no OSCAL document root key.
pub(crate) const NO_DOCUMENT_TYPE: &str = "the input names no OSCAL document type";

/// The members that a union object must hold in addition to the schema.
///
/// Each tuple names a union of `names.json` and the required members of each
/// branch. The order is the order of the faults.
pub(crate) const REQUIRED_FLAGS: [(&str, &[&str]); 5] = [
    ("AssessmentSubject", &["type"]),
    ("Parameter", &["id"]),
    ("MetadataParty", &["uuid", "type"]),
    ("Import", &["href"]),
    ("ModifySetParameter", &["param-id"]),
];

/// The index of one compiled schema object in [`Schema::nodes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeId(u32);

/// A set of JSON type names of the `type` keyword.
///
/// The bits keep the declared names. `integer` and `number` both match an
/// integer JSON value, so the verdict handles their overlap instead of treating
/// them as disjoint types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TypeSet(u8);

impl TypeSet {
    /// The JSON object type.
    pub(crate) const OBJECT: TypeSet = TypeSet(1 << 0);
    /// The JSON array type.
    pub(crate) const ARRAY: TypeSet = TypeSet(1 << 1);
    /// The JSON string type.
    pub(crate) const STRING: TypeSet = TypeSet(1 << 2);
    /// The JSON number type, including an integer value.
    pub(crate) const NUMBER: TypeSet = TypeSet(1 << 3);
    /// The JSON integer type, which matches a number with no fraction.
    pub(crate) const INTEGER: TypeSet = TypeSet(1 << 4);
    /// The JSON boolean type.
    pub(crate) const BOOLEAN: TypeSet = TypeSet(1 << 5);
    /// The JSON null type.
    pub(crate) const NULL: TypeSet = TypeSet(1 << 6);
    /// Each JSON type.
    pub(crate) const ALL: TypeSet = TypeSet(0x7f);

    /// Returns an empty set.
    pub(crate) const fn empty() -> TypeSet {
        TypeSet(0)
    }

    /// Adds `other` to this set and returns the result.
    pub(crate) const fn with(self, other: TypeSet) -> TypeSet {
        TypeSet(self.0 | other.0)
    }

    /// Returns the intersection of two sets.
    pub(crate) const fn intersect(self, other: TypeSet) -> TypeSet {
        TypeSet(self.0 & other.0)
    }

    /// Returns the union of two sets.
    pub(crate) const fn union(self, other: TypeSet) -> TypeSet {
        TypeSet(self.0 | other.0)
    }

    /// Tells whether the set holds `other`.
    pub(crate) const fn contains(self, other: TypeSet) -> bool {
        self.0 & other.0 == other.0
    }

    /// Tells whether the set holds no type.
    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Gives the type names in the order of the `type` keyword diagnostic.
    pub(crate) fn names(self) -> impl Iterator<Item = &'static str> {
        const NAMES: [(&str, TypeSet); 7] = [
            ("object", TypeSet::OBJECT),
            ("array", TypeSet::ARRAY),
            ("string", TypeSet::STRING),
            ("number", TypeSet::NUMBER),
            ("integer", TypeSet::INTEGER),
            ("boolean", TypeSet::BOOLEAN),
            ("null", TypeSet::NULL),
        ];
        NAMES
            .into_iter()
            .filter_map(move |(name, bit)| self.contains(bit).then_some(name))
    }
}

/// One selected branch of a union site.
#[derive(Clone, Debug)]
pub(crate) struct Branch {
    /// The distinguishing property of the branch.
    pub(crate) variant: String,
    /// The required members of the branch, in schema order.
    pub(crate) required: Vec<String>,
    /// The properties that the branch defines.
    pub(crate) properties: HashMap<String, NodeId>,
}

/// The branch selection data of one union of `names.json`.
#[derive(Clone, Debug)]
pub(crate) struct Union {
    /// The name of the union entry.
    pub(crate) name: String,
    /// The branches in `anyOf` order.
    pub(crate) branches: Vec<Branch>,
    /// The union of the properties of the branches.
    pub(crate) properties: HashMap<String, NodeId>,
}

/// One schema object of the compiled arena.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    /// The JSON pointer of the schema object, with a leading `#`.
    pub(crate) pointer: String,
    /// The nearest definition name, for a pattern diagnostic.
    pub(crate) definition: Option<String>,
    /// The declared type names, or every name when `type` is absent.
    pub(crate) types: TypeSet,
    /// The target of a `$ref` at the same value.
    pub(crate) target: Option<NodeId>,
    /// The property schemas of an object.
    pub(crate) properties: HashMap<String, NodeId>,
    /// The index of each property in the presence vector of an object.
    pub(crate) property_indices: HashMap<String, usize>,
    /// The required member names, in schema order.
    pub(crate) required: Vec<String>,
    /// Whether `additionalProperties` is false.
    pub(crate) closed: bool,
    /// The item schema of an array.
    pub(crate) items: Option<NodeId>,
    /// The minimum number of array items.
    pub(crate) min_items: Option<usize>,
    /// The alternatives that apply to the same value.
    pub(crate) any_of: Vec<NodeId>,
    /// The schemas that all apply to the same value.
    pub(crate) all_of: Vec<NodeId>,
    /// The document alternatives of the root.
    pub(crate) one_of: Vec<NodeId>,
    /// The accepted strings of an `enum`.
    pub(crate) enumeration: Option<Vec<String>>,
    /// The compiled pattern of a non-datatype node.
    pub(crate) pattern: Option<Pattern>,
    /// The exact minimum of a `minimum` keyword.
    pub(crate) minimum: Option<String>,
    /// The datatype whose contract check replaces the schema patterns.
    pub(crate) datatype: Option<crate::v1::datatype::Datatype>,
    /// The vendored pattern of a date datatype.
    pub(crate) vendored_pattern: Option<Pattern>,
    /// The JSON types that this node can accept.
    pub(crate) admits: TypeSet,
    /// The union site data, when this node is a union of `names.json`.
    pub(crate) union: Option<Union>,
    /// The one object branch and the one array branch of a non-union `anyOf`.
    pub(crate) dispatch: [Option<NodeId>; 2],
    /// The required flags of a union site, in fault order.
    pub(crate) flags: Vec<String>,
}

impl Node {
    /// Builds an empty node at `pointer`.
    fn new(pointer: String, definition: Option<String>) -> Node {
        Node {
            pointer,
            definition,
            types: TypeSet::ALL,
            target: None,
            properties: HashMap::new(),
            property_indices: HashMap::new(),
            required: Vec::new(),
            closed: false,
            items: None,
            min_items: None,
            any_of: Vec::new(),
            all_of: Vec::new(),
            one_of: Vec::new(),
            enumeration: None,
            pattern: None,
            minimum: None,
            datatype: None,
            vendored_pattern: None,
            admits: TypeSet::ALL,
            union: None,
            dispatch: [None, None],
            flags: Vec::new(),
        }
    }
}

/// One element type of `names.json` and the schema node that defines it.
#[derive(Clone, Debug)]
pub(crate) struct ElementType {
    /// The element-type name, for example `back-matter`.
    name: String,
    /// The node of the first site of the type.
    node: NodeId,
    /// Whether the type is the kind `single-or-many`.
    items: bool,
}

impl ElementType {
    /// Builds an element type from its name, first site node and kind.
    fn new(name: String, node: NodeId, items: bool) -> ElementType {
        ElementType { name, node, items }
    }

    /// Returns the element-type name, for example `back-matter`.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Returns the node of the first site of the type.
    pub(crate) fn node(&self) -> NodeId {
        self.node
    }

    /// Tells whether the type is the kind `single-or-many`.
    pub(crate) fn items(&self) -> bool {
        self.items
    }
}

/// A compiled OSCAL schema, the document types of its root, and its element
/// types.
#[derive(Clone, Debug)]
pub(crate) struct Schema {
    /// Each schema object, indexed by [`NodeId`].
    pub(crate) nodes: Vec<Node>,
    /// The root schema object.
    pub(crate) root: NodeId,
    /// The document type and root branch for each `oneOf` branch, in root
    /// order.
    pub(crate) documents: Vec<(DocumentType, NodeId)>,
    /// The element types of `names.json`, sorted by name in code-point order.
    pub(crate) elements: Vec<ElementType>,
}

impl Schema {
    /// Returns the element types, sorted by name in code-point order.
    pub(crate) fn elements(&self) -> &[ElementType] {
        &self.elements
    }

    /// Returns the element type with `name`, or `None` when no type has it.
    pub(crate) fn element(&self, name: &str) -> Option<&ElementType> {
        self.elements
            .binary_search_by(|element| element.name().cmp(name))
            .ok()
            .map(|index| &self.elements[index])
    }
}

/// The document type that one root body field selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DocumentType {
    /// The name of the document type of `names.json`.
    name: String,
    /// The root member that selects the document type.
    body_field: String,
}

impl DocumentType {
    /// Builds a document type from its name and body field.
    fn new(name: String, body_field: String) -> DocumentType {
        DocumentType { name, body_field }
    }

    /// Returns the name of the document type, for example `CatalogDocument`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the schema tests compare the document type names")
    )]
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Returns the root member that selects this type, for example `catalog`.
    pub(crate) fn body_field(&self) -> &str {
        &self.body_field
    }
}

/// A schema form that the compiled walk does not support.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompileError {
    /// The JSON pointer of the schema object that has the unsupported form.
    pub(crate) pointer: String,
    /// The reason of the failure.
    pub(crate) reason: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} at {}", self.reason, self.pointer)
    }
}

/// Returns the schema of the vendored OSCAL release.
///
/// The first call reads and compiles the two vendored files. A failure is a
/// defect of the binding or of the pin, so the function panics. Later calls
/// reuse the same compiled value.
pub(crate) fn vendored() -> &'static Schema {
    use std::sync::LazyLock;

    static VENDORED: LazyLock<Schema> = LazyLock::new(|| {
        let schema = match crate::v1::json::read(SCHEMA_JSON) {
            Ok(schema) => schema,
            Err(error) => panic!("the vendored schema compiles: {error}"),
        };
        let names = match crate::v1::json::read(NAMES_JSON) {
            Ok(names) => names,
            Err(error) => panic!("the vendored schema compiles: {error}"),
        };
        match Schema::compile(&schema, &names, &REQUIRED_FLAGS) {
            Ok(schema) => schema,
            Err(error) => panic!("the vendored schema compiles: {error}"),
        }
    });
    &VENDORED
}

/// Checks `tree` against the vendored schema and returns its document type.
///
/// The function gives each fault one structured entry. An input that names no
/// document type gives the message [`NO_DOCUMENT_TYPE`] and no entry.
pub(crate) fn check(
    tree: &crate::v1::json::Value,
) -> Result<&'static DocumentType, crate::v1::Error> {
    vendored().check(tree, Departures::vendored())
}
