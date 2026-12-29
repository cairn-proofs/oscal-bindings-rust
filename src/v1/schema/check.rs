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

//! The walk that checks a JSON tree against a compiled schema.
//!
//! The walk follows one schema path for each tree node. It checks the
//! structure of objects and arrays in place, and it computes one verdict for a
//! scalar value. Each rejected value gives one fault, each unknown or absent
//! object member gives its own fault at the object, and a union object gives
//! the faults of the branch that its distinguishing property selects. A fault
//! also records whether the vendored schema accepts the value, which gives the
//! departure of the contract rule that adds the failure.

use std::collections::HashSet;

use super::number;
use super::version::major;
use super::*;
use crate::v1::datatype::{self, Datatype};
use crate::v1::json::{Location, Step, Value};
use crate::v1::{Category, Entry, Error, OSCAL_RELEASE};

/// One fault that waits for the entries of the returned error.
#[derive(Clone, Debug)]
struct Pending {
    /// The RFC 9535 Normalized Path of the failing node.
    location: String,
    /// The fault text.
    message: String,
    /// The departure of the contract rule, when the vendored schema accepts
    /// the value.
    departure: Option<String>,
}

/// The reason that the root members of a tree select no document type.
#[derive(Clone, Debug)]
enum RootFault {
    /// No member names a document type.
    NoDocumentType,
    /// Two or more members name document types. Holds the fault text.
    Multiple(String),
}

/// The mutable state of one walk.
#[derive(Default)]
struct State {
    /// The faults in document order, with a parent before its children.
    entries: Vec<Pending>,
    /// The number of faults and accepted values that the vendored schema
    /// rejects.
    vendored_rejections: usize,
}

/// The result of applying the keywords of one schema node to one value.
#[derive(Clone, Debug)]
struct Verdict {
    /// Whether the contract accepts the value.
    contract: bool,
    /// Whether the vendored schema accepts the value.
    vendored: bool,
    /// The requirements of the contract rules that reject the value.
    requirements: Vec<&'static str>,
    /// The texts of the keyword failures.
    reasons: Vec<String>,
}

impl Verdict {
    /// Builds an accepting verdict.
    fn new() -> Verdict {
        Verdict {
            contract: true,
            vendored: true,
            requirements: Vec::new(),
            reasons: Vec::new(),
        }
    }

    /// Records a failure of both the contract and the vendored schema.
    fn reject(&mut self, reason: String) {
        self.contract = false;
        self.vendored = false;
        self.reasons.push(reason);
    }

    /// Adds a requirement once, in first-seen order.
    fn add_requirement(&mut self, requirement: &'static str) {
        if !self.requirements.contains(&requirement) {
            self.requirements.push(requirement);
        }
    }

    /// Adds the requirements and reasons of a child verdict.
    fn absorb(&mut self, child: Verdict) {
        for requirement in child.requirements {
            self.add_requirement(requirement);
        }
        self.reasons.extend(child.reasons);
    }
}

impl Schema {
    /// Checks `tree` against this compiled schema and `departures`.
    ///
    /// The function returns the selected document type when the tree conforms.
    /// A tree with no root body field gives a parse error with
    /// [`NO_DOCUMENT_TYPE`] and no entry. A tree with faults gives one entry
    /// for each fault, at the failing node.
    pub(crate) fn check(
        &self,
        tree: &Value,
        departures: &Departures,
    ) -> Result<&DocumentType, Error> {
        let members = match tree {
            Value::Object(members) => members,
            _ => return Err(Error::new(Category::Parse, NO_DOCUMENT_TYPE)),
        };
        let (document, branch) = match self.select_document(members) {
            Ok(selected) => selected,
            Err(RootFault::NoDocumentType) => {
                return Err(Error::new(Category::Parse, NO_DOCUMENT_TYPE));
            }
            Err(RootFault::Multiple(message)) => {
                let mut state = State::default();
                state.entries.push(Pending {
                    location: "$".to_string(),
                    message,
                    departure: None,
                });
                return Err(error_with_entries(state.entries));
            }
        };
        let mut state = State::default();
        let mut location = Location::root();
        walk(self, departures, &mut state, tree, branch, &mut location);
        if state.entries.is_empty() {
            Ok(document)
        } else {
            Err(error_with_entries(state.entries))
        }
    }

    /// Selects the document type and root branch of `members`.
    ///
    /// No member that names a document type gives [`RootFault::NoDocumentType`].
    /// Two or more members that name document types give
    /// [`RootFault::Multiple`] with the fault text of the second root key.
    fn select_document(
        &self,
        members: &[(String, Value)],
    ) -> Result<(&DocumentType, NodeId), RootFault> {
        let mut selected = None;
        let mut root_names = Vec::new();
        for (name, _) in members {
            if let Some((document, branch)) = self
                .documents
                .iter()
                .find(|(document, _)| document.body_field() == name)
            {
                root_names.push(name.as_str());
                if selected.is_none() {
                    selected = Some((document, *branch));
                }
            }
        }
        if root_names.is_empty() {
            return Err(RootFault::NoDocumentType);
        }
        if root_names.len() > 1 {
            let names = root_names
                .iter()
                .map(|name| format!("{name:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            let message = format!("the object names more than one OSCAL document type: {names}");
            return Err(RootFault::Multiple(message));
        }
        Ok(selected.expect("one root key selects one document"))
    }

    /// Checks a standalone `value` of the element type `element`.
    ///
    /// Each location is a Normalized Path in an array that holds only the
    /// element, so it starts with `$[0]`. The walk applies the union rules of
    /// the schema. A result has no departure, and it is empty when the element
    /// conforms (ELV-001, ELV-006).
    pub(crate) fn check_element(&self, element: &ElementType, value: &Value) -> Vec<Entry> {
        let mut state = State::default();
        let mut location = Location::root();
        location.push(Step::Index(0));
        if element.node() == self.root {
            match value {
                Value::Object(members) => match self.select_document(members) {
                    Ok((_, branch)) => {
                        walk(
                            self,
                            Departures::vendored(),
                            &mut state,
                            value,
                            branch,
                            &mut location,
                        );
                    }
                    Err(RootFault::NoDocumentType) => state.entries.push(Pending {
                        location: location.to_string(),
                        message: NO_DOCUMENT_TYPE.to_string(),
                        departure: None,
                    }),
                    Err(RootFault::Multiple(message)) => state.entries.push(Pending {
                        location: location.to_string(),
                        message,
                        departure: None,
                    }),
                },
                _ => state.entries.push(Pending {
                    location: location.to_string(),
                    message: NO_DOCUMENT_TYPE.to_string(),
                    departure: None,
                }),
            }
        } else {
            walk(
                self,
                Departures::vendored(),
                &mut state,
                value,
                element.node(),
                &mut location,
            );
        }
        state
            .entries
            .into_iter()
            .map(|pending| Entry::new(pending.location, pending.message))
            .collect()
    }
}

/// Walks one value against one schema node.
///
/// A reference does not change the tree location. An object or an array takes
/// the structure path only when the schema admits its type. Each other value
/// gets one verdict, so one scalar gives at most one fault.
fn walk<'a>(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    value: &'a Value,
    mut id: NodeId,
    location: &mut Location<'a>,
) {
    while let Some(target) = schema.nodes[id.0 as usize].target {
        id = target;
    }
    let node = &schema.nodes[id.0 as usize];
    match value {
        Value::Object(members) if node.admits.contains(TypeSet::OBJECT) => {
            if let Some(union) = &node.union {
                walk_union(schema, departures, state, members, node, union, location);
            } else if !node.any_of.is_empty() {
                walk_dispatched(
                    schema,
                    departures,
                    state,
                    value,
                    node,
                    node.dispatch[0],
                    location,
                );
            } else {
                walk_object(schema, departures, state, members, node, location);
            }
        }
        Value::Array(items) if node.admits.contains(TypeSet::ARRAY) => {
            if !node.any_of.is_empty() && node.union.is_none() {
                walk_dispatched(
                    schema,
                    departures,
                    state,
                    value,
                    node,
                    node.dispatch[1],
                    location,
                );
            } else {
                walk_array(schema, departures, state, items, node, location);
            }
        }
        _ => check_value(schema, departures, state, value, node, location),
    }
}

/// Walks a value that the `anyOf` dispatch of `node` selects, or checks it
/// against `node` when no branch applies.
fn walk_dispatched<'a>(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    value: &'a Value,
    node: &Node,
    branch: Option<NodeId>,
    location: &mut Location<'a>,
) {
    if let Some(branch) = branch {
        walk(schema, departures, state, value, branch, location);
    } else {
        check_value(schema, departures, state, value, node, location);
    }
}

/// Checks the members of a non-union object.
///
/// The function first adds the faults of the object itself: an absent required
/// member and an unknown member of a closed object. It then walks each known
/// member in document order.
fn walk_object<'a>(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    members: &'a [(String, Value)],
    node: &Node,
    location: &mut Location<'a>,
) {
    let mut present = vec![false; node.property_indices.len()];
    let mut names = HashSet::with_capacity(members.len());
    for (name, _) in members {
        names.insert(name.as_str());
        if let Some(index) = node.property_indices.get(name) {
            present[*index] = true;
        }
    }
    for required in &node.required {
        if !names.contains(required.as_str()) {
            push_vendored_fault(
                state,
                location,
                format!("the object has no member {required:?}"),
            );
        }
    }
    if node.closed {
        for (name, _) in members {
            if !node.properties.contains_key(name) {
                push_vendored_fault(
                    state,
                    location,
                    format!(
                        "the object holds the member {name:?}, which the schema does not define"
                    ),
                );
            }
        }
    }
    for (name, value) in members {
        if let Some(child) = node.properties.get(name) {
            location.push(Step::Name(name));
            walk(schema, departures, state, value, *child, location);
            location.pop();
        }
    }
}

/// Checks an array and its items in document order.
fn walk_array<'a>(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    items: &'a [Value],
    node: &Node,
    location: &mut Location<'a>,
) {
    if let Some(minimum) = node.min_items {
        if items.len() < minimum {
            push_vendored_fault(
                state,
                location,
                format!(
                    "the array has {} items, and the schema requires at least {minimum}",
                    items.len()
                ),
            );
        }
    }
    if let Some(child) = node.items {
        for (index, item) in items.iter().enumerate() {
            location.push(Step::Index(index));
            walk(schema, departures, state, item, child, location);
            location.pop();
        }
    }
}

/// Checks an object at a union site.
///
/// Exactly one distinguishing property selects a branch. With no selection or
/// with several selections, the object gets one fault for each distinct absent
/// required name of the branches, one for each member that no branch defines,
/// and one union fault when no branch accepts its member set. The walk of known
/// members uses the merged property map, so a shared member is checked once.
fn walk_union<'a>(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    members: &'a [(String, Value)],
    node: &Node,
    union: &Union,
    location: &mut Location<'a>,
) {
    // The snapshot is before each fault of the object itself. A flag gets a
    // departure only when the vendored schema accepts the object and every
    // node below it.
    let before = state.vendored_rejections;
    let mut names = HashSet::with_capacity(members.len());
    for (name, _) in members {
        names.insert(name.as_str());
    }
    let mut selected = None;
    for (index, branch) in union.branches.iter().enumerate() {
        if names.contains(branch.variant.as_str()) {
            if selected.is_some() {
                selected = None;
                break;
            }
            selected = Some(index);
        }
    }

    if let Some(index) = selected {
        for required in &union.branches[index].required {
            if !names.contains(required.as_str()) {
                push_vendored_fault(
                    state,
                    location,
                    format!("the object has no member {required:?}"),
                );
            }
        }
    } else {
        let mut listed = HashSet::new();
        for branch in &union.branches {
            for required in &branch.required {
                if listed.insert(required.as_str()) && !names.contains(required.as_str()) {
                    push_vendored_fault(
                        state,
                        location,
                        format!("the object has no member {required:?}"),
                    );
                }
            }
        }
    }

    let mut flag_entries = Vec::new();
    for flag in &node.flags {
        if !names.contains(flag.as_str()) {
            flag_entries.push(state.entries.len());
            state.entries.push(Pending {
                location: location.to_string(),
                message: format!("the object has no member {flag:?}"),
                departure: None,
            });
        }
    }

    match selected {
        Some(index) => {
            let properties = &union.branches[index].properties;
            for (name, _) in members {
                if !properties.contains_key(name) {
                    push_vendored_fault(
                        state,
                        location,
                        format!(
                            "the object holds the member {name:?}, which the schema does not define"
                        ),
                    );
                }
            }
        }
        None => {
            for (name, _) in members {
                if !union.properties.contains_key(name) {
                    push_vendored_fault(
                        state,
                        location,
                        format!(
                            "the object holds the member {name:?}, which the schema does not define"
                        ),
                    );
                }
            }
            let accepted = union.branches.iter().any(|branch| {
                members.iter().all(|(name, _)| {
                    !union.properties.contains_key(name) || branch.properties.contains_key(name)
                })
            });
            if !accepted {
                push_vendored_fault(
                    state,
                    location,
                    format!("the object matches no branch of the union {}", union.name),
                );
            }
        }
    }

    for (name, value) in members {
        if let Some(child) = union.properties.get(name) {
            location.push(Step::Name(name));
            walk(schema, departures, state, value, *child, location);
            location.pop();
        }
    }

    if !flag_entries.is_empty() {
        let departure = if state.vendored_rejections == before {
            // The snapshot stays equal only when the vendored schema accepts
            // this object and each node below it.
            const FLAG_REQUIREMENT: &str = "PRS-032";
            departures.first(&[FLAG_REQUIREMENT]).map(str::to_string)
        } else {
            None
        };
        for index in flag_entries {
            state.entries[index].departure = departure.clone();
        }
    }
}

/// Tells whether `location` is the `oscal-version` of the `metadata` of a root
/// document body.
///
/// The schema walk enters only members that the schema defines. Its root
/// branches define only the document body and `$schema`, so a path with one
/// body name, then `metadata`, then `oscal-version` is the declared version of
/// the document. A nested `metadata` or a revision has a longer path.
fn is_declared_version_location(location: &Location<'_>) -> bool {
    matches!(
        location.steps(),
        [
            Step::Name(_),
            Step::Name("metadata"),
            Step::Name("oscal-version")
        ]
    )
}

/// Applies the keywords of `node` to a non-structure value and records one
/// fault when the contract rejects it.
fn check_value(
    schema: &Schema,
    departures: &Departures,
    state: &mut State,
    value: &Value,
    node: &Node,
    location: &Location<'_>,
) {
    let mut verdict = verdict(schema, node, value);
    if !verdict.vendored {
        state.vendored_rejections += 1;
    }
    if verdict.contract && is_declared_version_location(location) {
        if let Value::String(declared) = value {
            if other_major(declared) {
                let active_major = major(OSCAL_RELEASE).unwrap_or(OSCAL_RELEASE);
                verdict.contract = false;
                verdict.add_requirement("PRS-026");
                verdict.reasons.push(format!(
                    "the major version of the declared version {declared} is not {active_major}, the major version of OSCAL {OSCAL_RELEASE}"
                ));
            }
        }
    }
    if verdict.contract {
        return;
    }
    let departure = if verdict.vendored {
        departures.first(&verdict.requirements).map(str::to_string)
    } else {
        None
    };
    state.entries.push(Pending {
        location: location.to_string(),
        message: verdict.reasons.join(", and "),
        departure,
    });
}

/// Computes the contract and vendored verdict of one value.
fn verdict(schema: &Schema, node: &Node, value: &Value) -> Verdict {
    if let Some(datatype) = node.datatype {
        return datatype_verdict(node, datatype, value);
    }

    let mut verdict = Verdict::new();
    if !accepts_type(node.types, value) {
        let names = node.types.names().collect::<Vec<_>>().join(" or ");
        verdict.reject(format!("the value is not of type {names}"));
    }
    if let Some(enumeration) = &node.enumeration {
        let accepted = matches!(value, Value::String(text) if enumeration.contains(text));
        if !accepted {
            let values = enumeration
                .iter()
                .map(|value| format!("{value:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            verdict.reject(format!("the value is not one of {values}"));
        }
    }
    if let (Value::String(text), Some(pattern)) = (value, &node.pattern) {
        if !pattern.is_match(text) {
            let definition = node.definition.as_deref().unwrap_or("<unknown>");
            verdict.reject(format!(
                "the value does not match the pattern of {definition}"
            ));
        }
    }
    if let (Value::Number(text), Some(minimum)) = (value, &node.minimum) {
        if number::compare(text, minimum) == std::cmp::Ordering::Less {
            verdict.reject(format!("the value is less than {minimum}"));
        }
    }
    for child in &node.all_of {
        let child = verdict_at(schema, *child, value);
        verdict.contract &= child.contract;
        verdict.vendored &= child.vendored;
        verdict.absorb(child);
    }
    if !node.any_of.is_empty() {
        let mut alternatives = Vec::with_capacity(node.any_of.len());
        for child in &node.any_of {
            alternatives.push(verdict_at(schema, *child, value));
        }
        let mut contract = false;
        let mut vendored = false;
        let mut reasons = Vec::with_capacity(alternatives.len());
        for alternative in &alternatives {
            contract |= alternative.contract;
            vendored |= alternative.vendored;
            for requirement in &alternative.requirements {
                verdict.add_requirement(requirement);
            }
            reasons.push(alternative.reasons.join(", and "));
        }
        verdict.contract &= contract;
        verdict.vendored &= vendored;
        if !contract {
            let reasons = reasons.join(" or ");
            verdict
                .reasons
                .push(format!("the value matches no alternative: {reasons}"));
        }
    }
    if !node.one_of.is_empty() {
        let alternatives = node
            .one_of
            .iter()
            .map(|child| verdict_at(schema, *child, value))
            .collect::<Vec<_>>();
        let contract = alternatives
            .iter()
            .filter(|alternative| alternative.contract)
            .count()
            == 1;
        let vendored = alternatives
            .iter()
            .filter(|alternative| alternative.vendored)
            .count()
            == 1;
        verdict.contract &= contract;
        verdict.vendored &= vendored;
        for alternative in alternatives {
            verdict.absorb(alternative);
        }
        if !contract {
            verdict
                .reasons
                .push("the value does not match exactly one alternative".to_string());
        }
    }
    verdict
}

/// Computes the verdict of the node that `id` names, after its references.
fn verdict_at(schema: &Schema, mut id: NodeId, value: &Value) -> Verdict {
    while let Some(target) = schema.nodes[id.0 as usize].target {
        id = target;
    }
    verdict(schema, &schema.nodes[id.0 as usize], value)
}

/// Computes the verdict of a datatype value.
///
/// A non-string value fails the string type. A successful date correction can
/// leave the vendored verdict false, because the vendored date pattern is
/// narrower than the contract.
fn datatype_verdict(node: &Node, datatype: Datatype, value: &Value) -> Verdict {
    let mut verdict = Verdict::new();
    let text = match value {
        Value::String(text) => text,
        _ => {
            verdict.reject("the value is not of type string".to_string());
            return verdict;
        }
    };
    match datatype::check(datatype, text) {
        Ok(()) => {
            if matches!(datatype, Datatype::Date | Datatype::DateTimeWithTimezone) {
                verdict.vendored = node
                    .vendored_pattern
                    .as_ref()
                    .is_some_and(|pattern| pattern.is_match(text));
            }
        }
        Err(fault) => {
            verdict.vendored = !fault.rejects(datatype::Rule::VendoredPattern);
            for rule in fault.rules() {
                if let Some(requirement) = rule.requirement() {
                    verdict.add_requirement(requirement);
                }
            }
            verdict.contract = false;
            verdict.reasons.push(fault.to_string());
        }
    }
    verdict
}

/// Tells whether `types` accepts the JSON type of `value`.
fn accepts_type(types: TypeSet, value: &Value) -> bool {
    match value {
        Value::Null => types.contains(TypeSet::NULL),
        Value::Bool(_) => types.contains(TypeSet::BOOLEAN),
        Value::String(_) => types.contains(TypeSet::STRING),
        Value::Array(_) => types.contains(TypeSet::ARRAY),
        Value::Object(_) => types.contains(TypeSet::OBJECT),
        Value::Number(text) => {
            if number::is_integer(text) {
                types.contains(TypeSet::INTEGER) || types.contains(TypeSet::NUMBER)
            } else {
                types.contains(TypeSet::NUMBER)
            }
        }
    }
}

/// Adds a fault that the vendored schema rejects.
fn push_vendored_fault(state: &mut State, location: &Location<'_>, message: String) {
    state.vendored_rejections += 1;
    state.entries.push(Pending {
        location: location.to_string(),
        message,
        departure: None,
    });
}

/// Builds the parse error of one or more faults.
fn error_with_entries(pending: Vec<Pending>) -> Error {
    let count = pending.len();
    let message = format!(
        "the input does not conform to the OSCAL {OSCAL_RELEASE} schema: {count} {}",
        if count == 1 { "fault" } else { "faults" }
    );
    let entries = pending
        .into_iter()
        .map(|pending| {
            let entry = Entry::new(pending.location, pending.message);
            match pending.departure {
                Some(departure) => entry.with_departure(departure),
                None => entry,
            }
        })
        .collect();
    Error::new(Category::Parse, message).with_entries(entries)
}
