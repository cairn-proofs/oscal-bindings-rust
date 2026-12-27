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

//! The RFC 9535 query engine of the constraint manifest.
//!
//! A [`Query`] holds one parsed query text, and [`Query::select`] evaluates it
//! on a JSON tree of `v1::json`. The engine supports the syntax that the
//! manifest of the pinned archive uses: the root identifier, child and
//! descendant segments in bracket notation, the name, wildcard and index
//! selectors, and filter selectors with `==`, `&&`, `||`, `!`, parentheses,
//! existence tests and `match()`. Each other RFC 9535 construct gives an
//! error. The module is crate-private because no contract requirement defines
//! a public query operation.
//!
//! Each selected [`Node`] holds the value and its RFC 9535 Normalized Path.
//! [`select_union`] evaluates several queries, gives each node once and returns
//! the nodes in the order of their locations.
//!
//! [`Query::select_in`] evaluates a query on an array that holds one node of
//! the input, and [`select_union_in`] does the same for several queries. The
//! constraint check uses them for its context and target queries, whose paths
//! start with `$[0]` (CNS-007, CNS-024).

use crate::v1::json::{Location, Value};
use crate::v1::pattern::Pattern;

pub(crate) mod eval;
pub(crate) mod parse;
#[cfg(test)]
mod tests;

/// The maximum number of open brackets and parentheses of one query.
///
/// The parser refuses the bracket or parenthesis that opens level 33. The
/// limit bounds the recursion of the parser and of the evaluation of a filter.
/// The pinned manifest needs four levels. The limit applies to the vendored
/// queries and to no input of an operation.
pub(crate) const MAX_NESTING: usize = 32;

/// One parsed RFC 9535 query.
///
/// The query holds its segments in evaluation order. A query is reusable, and
/// a clone owns a copy of its syntax tree.
#[derive(Clone, Debug)]
pub(crate) struct Query {
    /// The segments after the root identifier `$`, in order.
    segments: Vec<Segment>,
}

impl Query {
    /// Parses `text` into a query.
    ///
    /// The error is [`QueryError::Invalid`] when `text` is not a valid RFC 9535
    /// query, and [`QueryError::Unsupported`] when the query uses syntax that
    /// this engine does not support. The caller gets no query on an error.
    pub(crate) fn parse(text: &str) -> Result<Query, QueryError> {
        parse::parse(text)
    }

    /// Selects the nodes of this query in `root`.
    ///
    /// The result is the nodelist of RFC 9535, in its order, with each
    /// duplicate that the semantics keeps. Each location borrows the member
    /// names of `root`.
    pub(crate) fn select<'a>(&self, root: &'a Value) -> Vec<Node<'a>> {
        eval::select(root, &self.segments)
    }

    /// Selects the nodes of this query on an array that holds only `node`.
    ///
    /// The array is virtual. The first segment sees one item, which is
    /// `node.value`, and each selected node keeps the location of `node`
    /// followed by its path in that item. The result has no node for a query
    /// with no segment, because the virtual array is not a node of the input.
    /// Each location borrows the member names of the tree of `node`.
    pub(crate) fn select_in<'a>(&self, node: &Node<'a>) -> Vec<Node<'a>> {
        eval::select_in(node, &self.segments)
    }
}

/// Evaluates `queries` on `root` and returns each selected node once.
///
/// The function sorts the locations of all selections once and removes equal
/// locations. The result does not depend on the order of `queries`.
pub(crate) fn select_union<'a>(queries: &[Query], root: &'a Value) -> Vec<Node<'a>> {
    eval::select_union(queries, root)
}

/// Evaluates `queries` on an array that holds only `node` and returns each
/// selected node once.
///
/// The function sorts the locations of all selections once and removes equal
/// locations, as [`select_union`] does. Each location starts with the location
/// of `node`.
pub(crate) fn select_union_in<'a>(queries: &[Query], node: &Node<'a>) -> Vec<Node<'a>> {
    eval::select_union_in(queries, node)
}

/// One node that a query selects.
///
/// `location` is the RFC 9535 Normalized Path of `value` from the root of the
/// tree. Two nodes of one tree are the same node when their locations are
/// equal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node<'a> {
    /// The path from the root to the selected value.
    pub(crate) location: Location<'a>,
    /// The selected value of the tree.
    pub(crate) value: &'a Value,
}

/// A failure to parse a query.
///
/// Each failure holds the byte offset of the first byte of the construct that
/// the reason names. An invalid query is not RFC 9535. An unsupported query is
/// valid RFC 9535, but the engine does not implement it, or it nests more than
/// [`MAX_NESTING`] levels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QueryError {
    /// The text is not a valid RFC 9535 query.
    Invalid {
        /// The byte offset of the first byte of the problem.
        offset: usize,
        /// The reason text of the problem.
        reason: &'static str,
    },
    /// The text is valid RFC 9535 with syntax that the engine does not support.
    Unsupported {
        /// The byte offset of the first byte of the construct.
        offset: usize,
        /// The reason text of the construct.
        reason: &'static str,
    },
}

impl std::fmt::Display for QueryError {
    /// Writes the kind of the error, its reason and its byte offset.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryError::Invalid { offset, reason } => {
                write!(
                    formatter,
                    "invalid RFC 9535 query: {reason} at byte {offset}"
                )
            }
            QueryError::Unsupported { offset, reason } => {
                write!(
                    formatter,
                    "unsupported RFC 9535 syntax: {reason} at byte {offset}"
                )
            }
        }
    }
}

/// One child or descendant segment of a query.
#[derive(Clone, Debug)]
enum Segment {
    /// A child segment `[selectors]`.
    Child(Vec<Selector>),
    /// A descendant segment `..[selectors]`.
    Descendant(Vec<Selector>),
}

/// One selector of a segment.
#[derive(Clone, Debug)]
enum Selector {
    /// A member name, decoded from a string literal.
    Name(String),
    /// The wildcard `*`.
    Wildcard,
    /// An array index, which can be negative.
    Index(i64),
    /// A filter expression.
    Filter(Expr),
}

/// One logical expression of a filter.
#[derive(Clone, Debug)]
enum Expr {
    /// A disjunction of expressions.
    Or(Vec<Expr>),
    /// A conjunction of expressions.
    And(Vec<Expr>),
    /// The negation of an expression.
    Not(Box<Expr>),
    /// An existence test with a relative query that is not singular.
    Exists(Vec<Segment>),
    /// An existence test with a relative singular query.
    ExistsSingular(Vec<SingularStep>),
    /// A comparison of two operands with `==`.
    Equal(Operand, Operand),
    /// A `match()` test. `None` holds a pattern that is not an I-Regexp, which
    /// gives LogicalFalse as RFC 9535, Section 2.4.6, defines.
    Match(Vec<SingularStep>, Option<Pattern>),
}

/// One operand of a comparison.
#[derive(Clone, Debug)]
enum Operand {
    /// A string literal.
    Literal(String),
    /// A relative singular query.
    Query(Vec<SingularStep>),
}

/// One step of a relative singular query.
#[derive(Clone, Debug)]
enum SingularStep {
    /// A member name.
    Name(String),
    /// An array index, which can be negative.
    Index(i64),
}
