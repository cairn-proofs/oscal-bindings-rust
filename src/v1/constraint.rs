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

//! The constraint check of the seven kinds of the pinned manifest.
//!
//! [`Manifest`] holds the entries of `manifest/1.2.3/constraints.json` in
//! manifest order. [`Manifest::check`] applies the entries to a document or to
//! a standalone element and returns one [`Failure`] for each failing node. A
//! failure names its entry by the position in the manifest, not by the `id`,
//! because two entries can share an `id` and only one of them can hold a
//! departure. The caller reads the `id` and the `departure` with
//! [`Manifest::entry`].
//!
//! An entry that is not reportable gives no failure. A non-reportable
//! `allowed-values` entry stays in the applicable set of a node, because the
//! set holds each entry that selects the node (CNS-008). The module is
//! crate-private because no contract requirement defines a public constraint
//! operation.

mod key;
mod kinds;
mod load;
mod nodes;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use crate::v1::json::{Location, Value};
use crate::v1::pattern::Pattern;
use crate::v1::query::{Node, Query};

/// The vendored constraint manifest, in the order of its entries.
///
/// A position in the entry slice is the position in the manifest file. Two
/// entries can share an `id`, so a caller keeps a failure's entry by position.
#[derive(Debug)]
pub(crate) struct Manifest {
    /// Each entry of the manifest, in file order.
    entries: Vec<Entry>,
}

impl Manifest {
    /// Reads a manifest from its JSON bytes.
    ///
    /// The load checks the `format`, the `oscal-release` and each entry, and
    /// stops at the first problem. The error names the entry by position when
    /// the problem is in an entry. The function returns no manifest on an
    /// error.
    pub(crate) fn load(bytes: &[u8]) -> Result<Manifest, ManifestError> {
        load::load(bytes)
    }

    /// Returns each entry in manifest order.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the tests read each entry of the vendored manifest"
        )
    )]
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns the entry at `position` in the manifest.
    ///
    /// The caller must pass a position below the length of [`Self::entries`].
    pub(crate) fn entry(&self, position: usize) -> &Entry {
        &self.entries[position]
    }

    /// Returns the context nodes of the entry at `position` for `input`.
    ///
    /// A document gives the nodes of the document context queries. An element
    /// gives the nodes of the element context queries of its type. An element
    /// of a `single-or-many` type gives the nodes of each item, because the
    /// queries start with `$[0]` and apply to one item (CNS-023).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "element validation of #19 evaluates the element context queries"
        )
    )]
    pub(crate) fn context_nodes<'a>(&self, position: usize, input: &Input<'a>) -> Vec<Node<'a>> {
        nodes::context_nodes(&self.entries[position], input)
    }

    /// Applies the manifest to `input` and returns each failure in entry and
    /// location order.
    ///
    /// The result is empty when the input meets the manifest. The caller must
    /// run the schema check first: CNS-017 gives a result only for an input
    /// that conforms to the schema.
    pub(crate) fn check<'a>(&self, input: &Input<'a>) -> Vec<Failure<'a>> {
        kinds::check(self, input)
    }
}

/// The vendored manifest of the pinned archive, loaded once.
///
/// The function panics when the vendored file is defective. The file comes
/// from the pinned archive, so a failure is a defect of the binding or of the
/// pin, and the load is fatal.
pub(crate) fn vendored() -> &'static Manifest {
    static VENDORED: std::sync::LazyLock<Manifest> = std::sync::LazyLock::new(|| {
        const MANIFEST_JSON: &[u8] = include_bytes!("../../data/manifest/1.2.3/constraints.json");
        match Manifest::load(MANIFEST_JSON) {
            Ok(manifest) => manifest,
            Err(error) => panic!("the vendored constraint manifest loads: {error}"),
        }
    });
    &VENDORED
}

/// One entry of the constraint manifest.
///
/// The fields are private because only the check reads an entry. A caller
/// reads the `id`, the departure, the reportable flag and the kind with the
/// methods.
#[derive(Debug)]
pub(crate) struct Entry {
    /// The identifier of the entry, or `None` for a non-reportable entry that
    /// has none.
    id: Option<String>,
    /// The departure of the contract rule that the entry implements.
    departure: Option<String>,
    /// Whether a failure of the entry is reportable.
    reportable: bool,
    /// The queries that select the context nodes in a document.
    document_context: Vec<Query>,
    /// The queries of each element type, keyed by the type name.
    element_context: BTreeMap<String, Vec<Query>>,
    /// The queries that select the target nodes in one context node.
    target: Vec<Query>,
    /// The members of the kind of the entry.
    rule: Rule,
}

impl Entry {
    /// Returns the `id` of the entry, or `None` when it has none.
    pub(crate) fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Returns the departure of the entry, or `None` when it has none.
    pub(crate) fn departure(&self) -> Option<&str> {
        self.departure.as_deref()
    }

    /// Tells whether the entry gives reportable failures.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the tests of the vendored manifest count the non-reportable entries"
        )
    )]
    pub(crate) fn reportable(&self) -> bool {
        self.reportable
    }

    /// Returns the kind of the entry.
    pub(crate) fn kind(&self) -> Kind {
        match self.rule {
            Rule::AllowedValues { .. } => Kind::AllowedValues,
            Rule::Matches { .. } => Kind::Matches,
            Rule::HasCardinality { .. } => Kind::HasCardinality,
            Rule::IsUnique { .. } => Kind::IsUnique,
            Rule::Index { .. } => Kind::Index,
            Rule::IndexHasKey { .. } => Kind::IndexHasKey,
            Rule::Expect { .. } => Kind::Expect,
        }
    }
}

/// The seven kinds of an entry of the manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A set of allowed values.
    AllowedValues,
    /// An I-Regexp that a value must match.
    Matches,
    /// The minimum or maximum number of target nodes.
    HasCardinality,
    /// A uniqueness constraint on the keys of the target nodes.
    IsUnique,
    /// The definition of an index of keys.
    Index,
    /// A reference to a key of an index.
    IndexHasKey,
    /// A query that each target node must satisfy.
    Expect,
}

impl Kind {
    /// Returns the name of the kind in the manifest.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::AllowedValues => "allowed-values",
            Kind::Matches => "matches",
            Kind::HasCardinality => "has-cardinality",
            Kind::IsUnique => "is-unique",
            Kind::Index => "index",
            Kind::IndexHasKey => "index-has-key",
            Kind::Expect => "expect",
        }
    }
}

/// The members of one kind of entry.
#[derive(Debug)]
enum Rule {
    /// The values and the open flag of an `allowed-values` entry.
    AllowedValues {
        /// The listed values, compared character for character.
        values: HashSet<String>,
        /// Whether a value that no entry of the applicable set lists is
        /// allowed.
        allow_other: bool,
    },
    /// The compiled pattern of a `matches` entry.
    Matches {
        /// The full-value I-Regexp of the target strings.
        pattern: Pattern,
    },
    /// The bounds of a `has-cardinality` entry.
    HasCardinality {
        /// The minimum number of target nodes, when stated.
        min: Option<u64>,
        /// The maximum number of target nodes, when stated.
        max: Option<u64>,
    },
    /// The key fields of an `is-unique` entry.
    IsUnique {
        /// The key fields, in key order.
        key_fields: Vec<KeyField>,
    },
    /// The index name, key fields and partial flag of an `index` entry.
    Index {
        /// The name that the `index-has-key` entries use.
        name: String,
        /// The key fields, in key order.
        key_fields: Vec<KeyField>,
        /// Whether the index is partial.
        partial: bool,
    },
    /// The index name and key fields of an `index-has-key` entry.
    IndexHasKey {
        /// The name of the referenced index.
        name: String,
        /// The key fields, in key order.
        key_fields: Vec<KeyField>,
    },
    /// The test of an `expect` entry.
    Expect {
        /// The query that must select a node for each target node.
        test: Query,
    },
}

/// One key field of a key.
///
/// The field selects zero or more values in a target node. The optional prefix
/// is removed from a value that starts with it.
#[derive(Debug)]
struct KeyField {
    /// The queries that select the values of the field.
    target: Vec<Query>,
    /// The prefix that a value must have, when stated.
    prefix: Option<String>,
}

/// The input of a constraint check.
///
/// A document starts the document context queries at its root. An element
/// starts the element context queries on the array that holds the element.
/// `items` is true when the element type has the kind `single-or-many`, so the
/// context queries apply to each item of the element list (CNS-023).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Input<'a> {
    /// A complete OSCAL document.
    Document(&'a Value),
    /// A standalone element of type `type_name`.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "element validation of #19 checks a standalone element"
        )
    )]
    Element {
        /// The element type name of `names.json`.
        type_name: &'a str,
        /// The value of the element.
        value: &'a Value,
        /// Whether the element type is `single-or-many`.
        items: bool,
    },
}

/// One failure of a constraint check.
///
/// `entry` is the position of the entry in the manifest, from 0. `location` is
/// the RFC 9535 Normalized Path of the failing node in the input. An entry
/// gives at most one failure for one location, or for one location and one key
/// (CNS-017).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure<'a> {
    /// The position of the entry in the manifest.
    pub(crate) entry: usize,
    /// The location of the failing node.
    pub(crate) location: Location<'a>,
}

/// A defect of a constraint manifest.
///
/// The manifest comes from the pinned archive, so each defect is fatal. The
/// reason is a stable text, and the detail gives the value or the member that
/// caused the defect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ManifestError {
    /// The position of the entry, or `None` for a problem of the root.
    pub(crate) entry: Option<usize>,
    /// The stable reason text of the problem.
    pub(crate) reason: &'static str,
    /// The value or the member that caused the problem.
    pub(crate) detail: String,
}

impl fmt::Display for ManifestError {
    /// Writes the scope, the reason and the non-empty detail.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.entry {
            Some(entry) => write!(
                formatter,
                "constraint manifest: entry {entry}: {}",
                self.reason
            )?,
            None => write!(formatter, "constraint manifest: {}", self.reason)?,
        }
        if !self.detail.is_empty() {
            write!(formatter, ": {}", self.detail)?;
        }
        Ok(())
    }
}
