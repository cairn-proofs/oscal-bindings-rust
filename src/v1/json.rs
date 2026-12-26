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

//! The JSON tree of the OSCAL 1.x binding.
//!
//! The tree keeps what the contract compares: the members of an object in
//! document order, and the text of each number as the input gives it. The
//! reader of this module is crate-private, because no contract requirement
//! defines a public reader or tree (SRF-001).
//!
//! A tree from [`read`] has at most [`MAX_DEPTH`] open arrays and objects at
//! one point. The limit bounds the recursion of each later phase and of the
//! drop of a tree, because a Rust program aborts on a stack overflow. The
//! reader keeps its own stack on the heap, so the limit protects the later
//! phases and not the reader itself.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the JSON tests and the corpus tests compare canonical forms"
    )
)]
pub(crate) mod canonical;
mod location;
mod read;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use location::{Location, Step};
pub(crate) use read::is_json_number;
pub(crate) use read::read;

/// The maximum number of arrays and objects that are open at one point of the
/// input.
///
/// The input `[[]]` has depth 2, and a scalar root has depth 0. The reader
/// accepts a depth of `MAX_DEPTH` and rejects one more level with the limit
/// property [`MAX_DEPTH_LIMIT`].
pub(crate) const MAX_DEPTH: usize = 128;

/// The name of the depth limit in an error and in `docs/limits.md`.
pub(crate) const MAX_DEPTH_LIMIT: &str = "max-depth";

/// One value of a JSON document.
///
/// A number holds its input text, so no later phase loses a digit. A string
/// and a member name hold the decoded text after the JSON escapes. An object
/// holds its members in document order, because the contract compares that
/// order. The tree holds no location in a node: [`Value::visit`] gives the
/// location of each node without that memory cost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    /// The JSON literal `null`.
    Null,
    /// A JSON boolean.
    Bool(bool),
    /// The text of a JSON number, which matches the JSON number grammar.
    Number(String),
    /// The decoded text of a JSON string.
    String(String),
    /// The items of a JSON array, in document order.
    Array(Vec<Value>),
    /// The members of a JSON object, in document order, with their decoded
    /// names.
    Object(Vec<(String, Value)>),
}

impl Value {
    /// Calls `f` once for each node of the tree, in document order, with the
    /// parent before its children.
    ///
    /// The root has the location `$`. The function is recursive, and the depth
    /// limit of [`read`] bounds its depth. A name of a location borrows from
    /// the tree, so the walk makes no copy of a name.
    #[cfg_attr(
        not(any(test, fuzzing)),
        expect(dead_code, reason = "the JSON tests and the fuzz reader walk the tree")
    )]
    pub(crate) fn visit(&self, f: &mut dyn FnMut(&Location<'_>, &Value)) {
        fn walk<'a>(
            value: &'a Value,
            location: &mut Location<'a>,
            f: &mut dyn FnMut(&Location<'_>, &Value),
        ) {
            f(location, value);
            match value {
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        location.push(Step::Index(index));
                        walk(item, location, f);
                        location.pop();
                    }
                }
                Value::Object(members) => {
                    for (name, member) in members {
                        location.push(Step::Name(name));
                        walk(member, location, f);
                        location.pop();
                    }
                }
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            }
        }

        walk(self, &mut Location::root(), f);
    }
}
