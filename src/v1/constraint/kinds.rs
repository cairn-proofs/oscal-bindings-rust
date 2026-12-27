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

//! The check of the seven kinds of the manifest.
//!
//! Each kind fills the failure list of its entries. `allowed-values` runs once
//! for all its entries, because the applicable set of a node holds each entry
//! that selects the node (CNS-008). The two index kinds run once for each
//! index name, because they share one index. `check` concatenates the lists in
//! manifest order, so a failure keeps its entry by position.

use std::collections::HashMap;

use super::key::{Key, keys};
use super::nodes::{context_nodes, merge_unique};
use super::{Entry, Failure, Input, Manifest, Rule};
use crate::v1::json::{Location, Value};
use crate::v1::query::{Node, select_union_in};

/// Applies each kind and returns the failures in entry and location order.
pub(super) fn check<'a>(manifest: &Manifest, input: &Input<'a>) -> Vec<Failure<'a>> {
    let mut failures: Vec<Vec<Failure<'a>>> = vec![Vec::new(); manifest.entries.len()];
    allowed_values(manifest, input, &mut failures);
    for (position, entry) in manifest.entries.iter().enumerate() {
        if !entry.reportable {
            continue;
        }
        match &entry.rule {
            Rule::Matches { .. } => matches(entry, position, input, &mut failures[position]),
            Rule::HasCardinality { .. } => {
                has_cardinality(entry, position, input, &mut failures[position]);
            }
            Rule::IsUnique { .. } => {
                is_unique(entry, position, input, &mut failures[position]);
            }
            Rule::Expect { .. } => expect(entry, position, input, &mut failures[position]),
            Rule::AllowedValues { .. } | Rule::Index { .. } | Rule::IndexHasKey { .. } => {}
        }
    }
    indexes(manifest, input, &mut failures);
    for list in &mut failures {
        list.sort_by(|left, right| left.location.cmp(&right.location));
    }
    failures.into_iter().flatten().collect()
}

/// Collects the target nodes of `entry` over each context node, once for each
/// location.
fn target_nodes<'a>(entry: &Entry, input: &Input<'a>) -> Vec<Node<'a>> {
    let mut targets = Vec::new();
    for context in context_nodes(entry, input) {
        merge_unique(&mut targets, select_union_in(&entry.target, &context));
    }
    targets
}

/// Checks all `allowed-values` entries as one applicable set for each node.
///
/// A node fails when an entry of its set is closed and no entry of the set
/// lists its value. The failure belongs to each reportable closed entry of the
/// set. A non-reportable entry stays in the set, because it can list a value
/// that makes the node valid.
fn allowed_values<'a>(manifest: &Manifest, input: &Input<'a>, failures: &mut [Vec<Failure<'a>>]) {
    let mut selected: Vec<(Location<'a>, usize, Option<&'a str>)> = Vec::new();
    for (position, entry) in manifest.entries.iter().enumerate() {
        if !matches!(entry.rule, Rule::AllowedValues { .. }) {
            continue;
        }
        for target in target_nodes(entry, input) {
            let value = match target.value {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            };
            selected.push((target.location, position, value));
        }
    }
    selected.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));

    let mut start = 0;
    while start < selected.len() {
        let mut end = start + 1;
        while end < selected.len() && selected[end].0 == selected[start].0 {
            end += 1;
        }
        let location = &selected[start].0;
        let value = selected[start].2;
        let listed = match value {
            Some(text) => selected[start..end].iter().any(|(_, position, _)| {
                match &manifest.entries[*position].rule {
                    Rule::AllowedValues { values, .. } => values.contains(text),
                    _ => false,
                }
            }),
            None => false,
        };
        if !listed {
            for (_, position, _) in &selected[start..end] {
                let entry = &manifest.entries[*position];
                let Rule::AllowedValues { allow_other, .. } = &entry.rule else {
                    continue;
                };
                if entry.reportable && !allow_other {
                    failures[*position].push(Failure {
                        entry: *position,
                        location: location.clone(),
                    });
                }
            }
        }
        start = end;
    }
}

/// Checks one `matches` entry.
///
/// A target that is not a JSON string, or whose text the pattern rejects,
/// gives one failure.
fn matches<'a>(entry: &Entry, position: usize, input: &Input<'a>, failures: &mut Vec<Failure<'a>>) {
    let Rule::Matches { pattern } = &entry.rule else {
        return;
    };
    for target in target_nodes(entry, input) {
        let matched = matches!(target.value, Value::String(text) if pattern.is_match(text));
        if !matched {
            failures.push(Failure {
                entry: position,
                location: target.location,
            });
        }
    }
}

/// Checks one `has-cardinality` entry.
///
/// The context node gives one failure when its number of target nodes is
/// below `min` or above `max`.
fn has_cardinality<'a>(
    entry: &Entry,
    position: usize,
    input: &Input<'a>,
    failures: &mut Vec<Failure<'a>>,
) {
    let Rule::HasCardinality { min, max } = &entry.rule else {
        return;
    };
    for context in context_nodes(entry, input) {
        let count = select_union_in(&entry.target, &context).len() as u64;
        let below = min.is_some_and(|min| count < min);
        let above = max.is_some_and(|max| count > max);
        if below || above {
            failures.push(Failure {
                entry: position,
                location: context.location,
            });
        }
    }
}

/// Checks one `is-unique` entry.
///
/// For each context node, the first target of a key keeps the key, and each
/// later target with that key fails. A target without a key gives no failure.
fn is_unique<'a>(
    entry: &Entry,
    position: usize,
    input: &Input<'a>,
    failures: &mut Vec<Failure<'a>>,
) {
    let Rule::IsUnique { key_fields } = &entry.rule else {
        return;
    };
    let mut failing = Vec::new();
    for context in context_nodes(entry, input) {
        let targets = select_union_in(&entry.target, &context);
        let mut least: HashMap<Key<'a>, Location<'a>> = HashMap::new();
        for target in &targets {
            for key in keys(key_fields, target) {
                least.entry(key).or_insert_with(|| target.location.clone());
            }
        }
        let mut next = Vec::new();
        for target in targets {
            let fails = keys(key_fields, &target)
                .iter()
                .any(|key| least.get(key) != Some(&target.location));
            if fails {
                next.push(target);
            }
        }
        merge_unique(&mut failing, next);
    }
    for target in failing {
        failures.push(Failure {
            entry: position,
            location: target.location,
        });
    }
}

/// Checks one `expect` entry.
///
/// A target node for which the test query selects no node gives one failure.
fn expect<'a>(entry: &Entry, position: usize, input: &Input<'a>, failures: &mut Vec<Failure<'a>>) {
    let Rule::Expect { test } = &entry.rule else {
        return;
    };
    for target in target_nodes(entry, input) {
        if test.select_in(&target).is_empty() {
            failures.push(Failure {
                entry: position,
                location: target.location,
            });
        }
    }
}

/// Checks each index and its `index-has-key` entries.
fn indexes<'a>(manifest: &Manifest, input: &Input<'a>, failures: &mut [Vec<Failure<'a>>]) {
    let mut names: Vec<&str> = Vec::new();
    for entry in &manifest.entries {
        if let Rule::Index { name, .. } = &entry.rule {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
    }
    for name in names {
        index(manifest, input, name, failures);
    }
}

/// Builds the index `name` and checks its members and references.
///
/// A node is a member once, and the earliest entry in manifest order owns it.
/// The owner gives the key fields of the member. The least location of a key
/// keeps the key, and each other member with that key fails. A partial index
/// gives no reference failure (CNS-014, CNS-015).
fn index<'a>(
    manifest: &Manifest,
    input: &Input<'a>,
    name: &str,
    failures: &mut [Vec<Failure<'a>>],
) {
    let mut members: Vec<(Location<'a>, usize, Node<'a>)> = Vec::new();
    let mut partial = false;
    for (position, entry) in manifest.entries.iter().enumerate() {
        let Rule::Index {
            name: index_name,
            partial: entry_partial,
            ..
        } = &entry.rule
        else {
            continue;
        };
        if index_name != name {
            continue;
        }
        partial |= *entry_partial;
        for context in context_nodes(entry, input) {
            for node in select_union_in(&entry.target, &context) {
                members.push((node.location.clone(), position, node));
            }
        }
    }
    members.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    members.dedup_by(|left, right| left.0 == right.0);

    let mut least: HashMap<Key<'a>, Location<'a>> = HashMap::new();
    for (location, position, node) in &members {
        let Rule::Index { key_fields, .. } = &manifest.entries[*position].rule else {
            continue;
        };
        for key in keys(key_fields, node) {
            least.entry(key).or_insert_with(|| location.clone());
        }
    }
    for (location, position, node) in &members {
        let Rule::Index { key_fields, .. } = &manifest.entries[*position].rule else {
            continue;
        };
        let fails = keys(key_fields, node)
            .iter()
            .any(|key| least.get(key) != Some(location));
        if fails {
            failures[*position].push(Failure {
                entry: *position,
                location: location.clone(),
            });
        }
    }

    for (position, entry) in manifest.entries.iter().enumerate() {
        let Rule::IndexHasKey {
            name: index_name,
            key_fields,
        } = &entry.rule
        else {
            continue;
        };
        if index_name != name || !entry.reportable || partial {
            continue;
        }
        for target in target_nodes(entry, input) {
            for key in keys(key_fields, &target) {
                if !least.contains_key(&key) {
                    failures[position].push(Failure {
                        entry: position,
                        location: target.location.clone(),
                    });
                }
            }
        }
    }
}
