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

//! Evaluation of a compiled query on a JSON tree.
//!
//! A child segment applies its selectors to each input node, in order. A
//! descendant segment visits each input node and its descendants in document
//! order, with the parent first. The evaluation identifies each node by its
//! location and never searches a list of nodes.

use super::{Expr, Node, Operand, Query, Segment, Selector, SingularStep};
use crate::v1::json::{Location, Step, Value};

/// Selects the nodes of `segments` in `root`.
pub(super) fn select<'a>(root: &'a Value, segments: &[Segment]) -> Vec<Node<'a>> {
    apply_segments(segments, root)
}

/// Evaluates `queries` on `root`, sorts the locations once and removes
/// duplicates.
pub(super) fn select_union<'a>(queries: &[Query], root: &'a Value) -> Vec<Node<'a>> {
    let mut nodes = Vec::new();
    for query in queries {
        nodes.extend(query.select(root));
    }
    nodes.sort_unstable_by(|left, right| left.location.cmp(&right.location));
    nodes.dedup_by(|left, right| left.location.eq(&right.location));
    nodes
}

/// Applies `segments` to the root of `root`.
fn apply_segments<'a>(segments: &[Segment], root: &'a Value) -> Vec<Node<'a>> {
    let mut nodes = vec![Node {
        location: Location::root(),
        value: root,
    }];
    for segment in segments {
        nodes = match segment {
            Segment::Child(selectors) => child_nodes(&nodes, selectors),
            Segment::Descendant(selectors) => descendant_nodes(&nodes, selectors),
        };
    }
    nodes
}

/// Applies a child segment to each input node.
fn child_nodes<'a>(input: &[Node<'a>], selectors: &[Selector]) -> Vec<Node<'a>> {
    let mut result = Vec::new();
    for node in input {
        apply_selectors(&mut result, &node.location, node.value, selectors);
    }
    result
}

/// Applies a descendant segment to each input node, in document order.
fn descendant_nodes<'a>(input: &[Node<'a>], selectors: &[Selector]) -> Vec<Node<'a>> {
    let mut result = Vec::new();
    for node in input {
        let mut location = node.location.clone();
        walk(&mut result, node.value, &mut location, selectors);
    }
    result
}

/// Visits `value` and its descendants, with the parent first, and applies the
/// selectors to each visited node.
fn walk<'a>(
    result: &mut Vec<Node<'a>>,
    value: &'a Value,
    location: &mut Location<'a>,
    selectors: &[Selector],
) {
    apply_selectors(result, location, value, selectors);
    match value {
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                location.push(Step::Index(index));
                walk(result, item, location, selectors);
                location.pop();
            }
        }
        Value::Object(members) => {
            for (name, member) in members {
                location.push(Step::Name(name));
                walk(result, member, location, selectors);
                location.pop();
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Applies each selector of one segment to `value` with location `base`.
fn apply_selectors<'a>(
    result: &mut Vec<Node<'a>>,
    base: &Location<'a>,
    value: &'a Value,
    selectors: &[Selector],
) {
    for selector in selectors {
        match selector {
            Selector::Name(name) => {
                if let Some((key, member)) = member_named(value, name) {
                    push_node(result, base, Step::Name(key), member);
                }
            }
            Selector::Wildcard => match value {
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        push_node(result, base, Step::Index(index), item);
                    }
                }
                Value::Object(members) => {
                    for (name, member) in members {
                        push_node(result, base, Step::Name(name), member);
                    }
                }
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            },
            Selector::Index(index) => {
                if let Some((index, item)) = index_item(value, *index) {
                    push_node(result, base, Step::Index(index), item);
                }
            }
            Selector::Filter(expression) => match value {
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        if eval_expr(expression, item) {
                            push_node(result, base, Step::Index(index), item);
                        }
                    }
                }
                Value::Object(members) => {
                    for (name, member) in members {
                        if eval_expr(expression, member) {
                            push_node(result, base, Step::Name(name), member);
                        }
                    }
                }
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            },
        }
    }
}

/// Adds the node at `step` below `base` to `result`.
fn push_node<'a>(
    result: &mut Vec<Node<'a>>,
    base: &Location<'a>,
    step: Step<'a>,
    value: &'a Value,
) {
    let mut location = base.clone();
    location.push(step);
    result.push(Node { location, value });
}

/// Returns the first member with `name` and its key as the tree stores it.
fn member_named<'a>(value: &'a Value, name: &str) -> Option<(&'a str, &'a Value)> {
    let Value::Object(members) = value else {
        return None;
    };
    members
        .iter()
        .find(|(key, _)| key == name)
        .map(|(key, member)| (key.as_str(), member))
}

/// Returns the item of `index` in an array, with its non-negative index.
fn index_item(value: &Value, index: i64) -> Option<(usize, &Value)> {
    let Value::Array(items) = value else {
        return None;
    };
    let length = items.len() as i128;
    let index = if index < 0 {
        length + i128::from(index)
    } else {
        i128::from(index)
    };
    if index < 0 || index >= length {
        return None;
    }
    let index = index as usize;
    Some((index, &items[index]))
}

/// Returns the node of the singular `steps` from `value`.
fn singular_value<'a>(mut value: &'a Value, steps: &[SingularStep]) -> Option<&'a Value> {
    for step in steps {
        value = match step {
            SingularStep::Name(name) => member_named(value, name)?.1,
            SingularStep::Index(index) => index_item(value, *index)?.1,
        };
    }
    Some(value)
}

/// Evaluates a filter expression with `@` as `current`.
fn eval_expr(expression: &Expr, current: &Value) -> bool {
    match expression {
        Expr::Or(terms) => terms.iter().any(|term| eval_expr(term, current)),
        Expr::And(terms) => terms.iter().all(|term| eval_expr(term, current)),
        Expr::Not(inner) => !eval_expr(inner, current),
        Expr::Exists(segments) => !apply_segments(segments, current).is_empty(),
        Expr::ExistsSingular(steps) => singular_value(current, steps).is_some(),
        Expr::Equal(left, right) => equal(left, right, current),
        Expr::Match(steps, pattern) => {
            let Some(pattern) = pattern else {
                return false;
            };
            let Some(Value::String(text)) = singular_value(current, steps) else {
                return false;
            };
            pattern.is_match(text)
        }
    }
}

/// Compares two operands. A missing node equals a missing node, and a node
/// equals a literal only when the node is a JSON string with the literal text.
fn equal(left: &Operand, right: &Operand, current: &Value) -> bool {
    match (left, right) {
        (Operand::Literal(left), Operand::Literal(right)) => left == right,
        (Operand::Literal(literal), Operand::Query(steps))
        | (Operand::Query(steps), Operand::Literal(literal)) => {
            matches!(singular_value(current, steps), Some(Value::String(text)) if text == literal)
        }
        (Operand::Query(left), Operand::Query(right)) => {
            match (
                singular_value(current, left),
                singular_value(current, right),
            ) {
                (None, None) => true,
                (Some(left), Some(right)) => left == right,
                _ => false,
            }
        }
    }
}
