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

//! The keys of the key fields of an entry.
//!
//! A key field selects zero or more values in a target node. A key is the
//! product of the values of the fields. A key whose values are all `None` is
//! no key, and the key list holds each distinct key once (CNS-012).

use std::collections::HashSet;

use super::KeyField;
use crate::v1::json::Value;
use crate::v1::query::{Node, select_union_in};

/// The values of one key, in field order.
///
/// `None` is a field that selects no value, a value that is not a JSON string,
/// or a string that does not start with the prefix of the field.
pub(super) type Key<'a> = Vec<Option<&'a str>>;

/// Returns the distinct keys of `target` for `fields`.
///
/// The values of a field keep their selection order. The product keeps the
/// field order. A field that selects no node gives one `None` value. A key
/// with only `None` values is not a key. Each key that equals an earlier key
/// is removed.
pub(super) fn keys<'a>(fields: &[KeyField], target: &Node<'a>) -> Vec<Key<'a>> {
    let mut product: Vec<Key<'a>> = vec![Vec::new()];
    for field in fields {
        let mut values: Vec<Option<&'a str>> = Vec::new();
        for node in select_union_in(&field.target, target) {
            let text = match node.value {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            };
            values.push(match (&field.prefix, text) {
                (Some(prefix), Some(text)) => text.strip_prefix(prefix.as_str()),
                (Some(_), None) => None,
                (None, text) => text,
            });
        }
        if values.is_empty() {
            values.push(None);
        }
        let mut next = Vec::with_capacity(product.len() * values.len());
        for key in &product {
            for value in &values {
                let mut extended = key.clone();
                extended.push(*value);
                next.push(extended);
            }
        }
        product = next;
    }
    product.retain(|key| key.iter().any(Option::is_some));
    let mut seen: HashSet<Key<'a>> = HashSet::new();
    let mut unique = Vec::with_capacity(product.len());
    for key in product {
        if seen.insert(key.clone()) {
            unique.push(key);
        }
    }
    unique
}
