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

//! The context nodes and the target nodes of a manifest entry.
//!
//! A document starts the document context queries at the root. An element
//! starts the element context queries on a virtual array that holds the
//! element at `$[0]`. An element of a `single-or-many` type starts them once
//! for each item, at `$[0][i]` (CNS-023). The target queries then run on a
//! virtual array that holds each context node.

use super::{Entry, Input};
use crate::v1::json::{Location, Step, Value};
use crate::v1::query::{Node, select_union, select_union_in};

/// Returns the context nodes of `entry` for `input`.
///
/// The result is in the order of the locations. An entry with no element
/// context for the type of the input gives no node.
pub(super) fn context_nodes<'a>(entry: &Entry, input: &Input<'a>) -> Vec<Node<'a>> {
    match input {
        Input::Document(root) => select_union(&entry.document_context, root),
        Input::Element {
            type_name,
            value,
            items,
        } => {
            let Some(queries) = entry.element_context.get(*type_name) else {
                return Vec::new();
            };
            if *items {
                if let Value::Array(elements) = value {
                    let mut result = Vec::new();
                    for (index, item) in elements.iter().enumerate() {
                        let node = Node {
                            location: item_location(index),
                            value: item,
                        };
                        result.extend(select_union_in(queries, &node));
                    }
                    return result;
                }
            }
            let node = Node {
                location: element_location(),
                value,
            };
            select_union_in(queries, &node)
        }
    }
}

/// Returns the location `$[0]` of a standalone element.
fn element_location<'a>() -> Location<'a> {
    let mut location = Location::root();
    location.push(Step::Index(0));
    location
}

/// Returns the location `$[0][index]` of an item of a list of items.
fn item_location<'a>(index: usize) -> Location<'a> {
    let mut location = Location::root();
    location.push(Step::Index(0));
    location.push(Step::Index(index));
    location
}

/// Merges the sorted unique nodes of `next` into the sorted unique nodes of
/// `acc`.
///
/// Both lists hold one node for each location. The function replaces the tail
/// that can overlap `next` with one linear merge, so it copies no node twice.
/// It keeps one node for equal locations.
pub(super) fn merge_unique<'a>(acc: &mut Vec<Node<'a>>, next: Vec<Node<'a>>) {
    if next.is_empty() {
        return;
    }
    let start = acc.partition_point(|node| node.location < next[0].location);
    if start == acc.len() {
        acc.extend(next);
        return;
    }
    let tail = acc.split_off(start);
    let mut merged = Vec::with_capacity(tail.len() + next.len());
    let mut left = tail.into_iter().peekable();
    let mut right = next.into_iter().peekable();
    loop {
        match (left.peek(), right.peek()) {
            (Some(left_node), Some(right_node)) => {
                if left_node.location < right_node.location {
                    merged.push(left.next().expect("the left node is present"));
                } else if right_node.location < left_node.location {
                    merged.push(right.next().expect("the right node is present"));
                } else {
                    merged.push(left.next().expect("the left node is present"));
                    right.next();
                }
            }
            (Some(_), None) => {
                merged.extend(left);
                break;
            }
            (None, Some(_)) => {
                merged.extend(right);
                break;
            }
            (None, None) => break,
        }
    }
    acc.extend(merged);
}
