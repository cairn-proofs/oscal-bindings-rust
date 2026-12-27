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

//! Locations of the nodes of a JSON tree, and their RFC 9535 rendering.
//!
//! A [`Location`] is the path from the root of a tree to one node, as a list of
//! member names and array indexes. [`Location`]'s [`fmt::Display`] writes the
//! path as an RFC 9535 Normalized Path, so each later phase takes the location
//! text of an error entry from one place (CNS-024). A [`Step::Name`] borrows
//! the name from the tree, so a walk makes no copy of a name.
//!
//! The order of [`Location`] compares steps from the root. Two indexes compare
//! as numbers, two names compare by Unicode code point, an index comes before a
//! name, and a prefix comes first. The order agrees with equality and does not
//! read the rendered path.

use std::cmp::Ordering;
use std::fmt;

/// One step of a [`Location`]: a member name or an array index.
///
/// A name borrows from the tree that the walk reads. An index is 0-based, as in
/// an RFC 9535 Normalized Path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step<'a> {
    /// The name of an object member.
    Name(&'a str),
    /// The 0-based index of an array item.
    Index(usize),
}

/// The path from the root of a JSON tree to one node.
///
/// The root has no step and renders as `$`. Two locations are equal when their
/// steps are equal, so two selections with the same location are the same node
/// (CNS-024). The steps are in document order from the root to the node.
///
/// The order of two locations is the order of their first unequal step, from
/// the root: two indexes compare as numbers, two names compare by Unicode code
/// point, and an index comes before a name. When one location is a prefix of
/// the other, the prefix comes first. The order agrees with equality, and it
/// does not compare the rendered Normalized Path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Location<'a> {
    /// The steps from the root to the node, in order.
    steps: Vec<Step<'a>>,
}

impl<'a> Location<'a> {
    /// Returns the location of the root, which has no step and renders as `$`.
    pub(crate) fn root() -> Location<'a> {
        Location::default()
    }

    /// Adds `step` at the end of the path.
    pub(crate) fn push(&mut self, step: Step<'a>) {
        self.steps.push(step);
    }

    /// Removes the last step and returns it, or `None` when the path is the
    /// root.
    pub(crate) fn pop(&mut self) -> Option<Step<'a>> {
        self.steps.pop()
    }

    /// Returns the steps from the root to the node, in order.
    pub(crate) fn steps(&self) -> &[Step<'a>] {
        &self.steps
    }

    /// Returns the location with `step` appended.
    ///
    /// The new path allocates exactly the number of steps it holds. A query
    /// that selects many descendants builds one location for each result, so
    /// the exact size keeps the memory of a large result at the size of the
    /// paths.
    pub(crate) fn with_step(&self, step: Step<'a>) -> Location<'a> {
        let mut steps = Vec::with_capacity(self.steps.len() + 1);
        steps.extend_from_slice(&self.steps);
        steps.push(step);
        Location { steps }
    }
}

/// Compares locations by their steps from the root, as CNS-026 defines.
///
/// Two indexes compare as numbers. Two names compare with `str::cmp`, whose
/// UTF-8 byte order is the order of the Unicode code points. An index comes
/// before a name, which makes the order total for locations of one tree, where
/// such a pair never decides the order of two nodes. When all equal steps form
/// a prefix, the shorter location comes first. The result is `Equal` only when
/// the steps are equal, so the order agrees with `PartialEq`.
impl Ord for Location<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        for (left, right) in self.steps.iter().zip(&other.steps) {
            let order = match (left, right) {
                (Step::Index(left), Step::Index(right)) => left.cmp(right),
                (Step::Name(left), Step::Name(right)) => left.cmp(right),
                (Step::Index(_), Step::Name(_)) => Ordering::Less,
                (Step::Name(_), Step::Index(_)) => Ordering::Greater,
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        self.steps.len().cmp(&other.steps.len())
    }
}

/// Gives the same order as [`Ord`], as `Some` in each case.
impl PartialOrd for Location<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Writes the RFC 9535 Normalized Path of the location.
///
/// The path starts with `$`. An index renders as `[` and its decimal digits,
/// with no leading zero. A name renders as `['`, its escaped text, and `']`.
/// The escapes are the ones of RFC 9535, Section 2.7: the short escapes for
/// U+0008, U+0009, U+000A, U+000C and U+000D, `\u00` and two lowercase hex
/// digits for each other character below U+0020, `\'` for a single quote, and
/// `\\` for a reverse solidus. Each other character, including a double
/// quote, U+007F and each character above U+007F, renders as itself.
impl fmt::Display for Location<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("$")?;
        for step in &self.steps {
            match step {
                Step::Index(index) => write!(formatter, "[{index}]")?,
                Step::Name(name) => {
                    formatter.write_str("['")?;
                    for character in name.chars() {
                        write_name_character(formatter, character)?;
                    }
                    formatter.write_str("']")?;
                }
            }
        }
        Ok(())
    }
}

/// Writes one character of a member name in the Normalized Path form.
fn write_name_character(formatter: &mut fmt::Formatter<'_>, character: char) -> fmt::Result {
    match character {
        '\u{0008}' => formatter.write_str("\\b"),
        '\u{0009}' => formatter.write_str("\\t"),
        '\u{000A}' => formatter.write_str("\\n"),
        '\u{000C}' => formatter.write_str("\\f"),
        '\u{000D}' => formatter.write_str("\\r"),
        '\'' => formatter.write_str("\\'"),
        '\\' => formatter.write_str("\\\\"),
        character if (character as u32) < 0x20 => {
            write!(formatter, "\\u00{:02x}", character as u32)
        }
        character => write!(formatter, "{character}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The root renders as `$`.
    #[test]
    fn root_is_dollar() {
        assert_eq!(Location::root().to_string(), "$");
    }

    /// Steps render in the order in which `push` added them.
    #[test]
    fn steps_render_in_order() {
        let mut location = Location::root();
        location.push(Step::Name("a"));
        location.push(Step::Index(0));
        location.push(Step::Name("b"));
        assert_eq!(location.to_string(), "$['a'][0]['b']");
    }

    /// Each escape rule of RFC 9535, Section 2.7, renders as the design states.
    #[test]
    fn name_escapes() {
        let cases = [
            ('\'', "$['\\'']"),
            ('\\', "$['\\\\']"),
            ('\u{0008}', "$['\\b']"),
            ('\u{0009}', "$['\\t']"),
            ('\u{000A}', "$['\\n']"),
            ('\u{000C}', "$['\\f']"),
            ('\u{000D}', "$['\\r']"),
            ('\u{0000}', "$['\\u0000']"),
            ('\u{000B}', "$['\\u000b']"),
            ('\u{001F}', "$['\\u001f']"),
            ('"', "$['\"']"),
            ('\u{007F}', "$['\u{007F}']"),
            ('é', "$['é']"),
            ('\u{1F600}', "$['\u{1F600}']"),
        ];
        for (character, expected) in cases {
            let name = character.to_string();
            let mut location = Location::root();
            location.push(Step::Name(&name));
            assert_eq!(location.to_string(), expected, "character {character:?}");
        }
    }

    /// Equal steps give equal locations. A different step or a different
    /// length gives a different location.
    #[test]
    fn equal_steps_are_the_same_node() {
        let mut first = Location::root();
        first.push(Step::Name("a"));
        first.push(Step::Index(1));
        let mut same = Location::root();
        same.push(Step::Name("a"));
        same.push(Step::Index(1));
        assert_eq!(first, same);

        let mut other_index = Location::root();
        other_index.push(Step::Name("a"));
        other_index.push(Step::Index(2));
        assert_ne!(first, other_index);

        let mut shorter = Location::root();
        shorter.push(Step::Name("a"));
        assert_ne!(first, shorter);
    }

    /// `pop` removes the last step, and the root has none.
    #[test]
    fn pop_removes_the_last_step() {
        let mut location = Location::root();
        location.push(Step::Name("a"));
        location.push(Step::Index(3));
        assert_eq!(location.pop(), Some(Step::Index(3)));
        assert_eq!(location.to_string(), "$['a']");
        assert_eq!(location.pop(), Some(Step::Name("a")));
        assert_eq!(location.pop(), None);
        assert_eq!(location.to_string(), "$");
    }

    /// Returns a location with `steps`.
    fn location<'a>(steps: &[Step<'a>]) -> Location<'a> {
        let mut location = Location::root();
        for step in steps {
            location.push(*step);
        }
        location
    }

    /// Index segments compare as numbers, not as rendered text.
    #[test]
    fn index_segments_compare_as_numbers() {
        let two = location(&[Step::Index(2)]);
        let ten = location(&[Step::Index(10)]);
        assert_eq!(two.cmp(&ten), Ordering::Less);
        assert!(two < ten);
    }

    /// Name segments compare by Unicode code point, so `B` comes before `a`.
    #[test]
    fn names_compare_by_code_point() {
        let upper = location(&[Step::Name("B")]);
        let lower = location(&[Step::Name("a")]);
        assert_eq!(upper.cmp(&lower), Ordering::Less);
    }

    /// A code point above the Basic Multilingual Plane compares by code point,
    /// not by UTF-16 code unit. UTF-16 order gives the reverse order here.
    #[test]
    fn names_outside_the_bmp_compare_by_code_point() {
        let fullwidth_tilde = location(&[Step::Name("\u{FF5E}")]);
        let emoji = location(&[Step::Name("\u{1F600}")]);
        assert_eq!(fullwidth_tilde.cmp(&emoji), Ordering::Less);
    }

    /// A location that is a prefix of another comes first.
    #[test]
    fn a_prefix_comes_first() {
        let root = Location::root();
        let a = location(&[Step::Name("a")]);
        let a_b = location(&[Step::Name("a"), Step::Name("b")]);
        assert_eq!(a.cmp(&a_b), Ordering::Less);
        assert_eq!(root.cmp(&a), Ordering::Less);
    }

    /// The order agrees with equality, and `partial_cmp` gives `Some` of `cmp`.
    #[test]
    fn order_agrees_with_equality() {
        let first = location(&[Step::Name("a"), Step::Index(1)]);
        let same = location(&[Step::Name("a"), Step::Index(1)]);
        assert_eq!(first.cmp(&same), Ordering::Equal);
        assert_eq!(first.partial_cmp(&same), Some(Ordering::Equal));

        let a = location(&[Step::Name("a"), Step::Index(10), Step::Name("z")]);
        let b = location(&[Step::Name("b"), Step::Index(2), Step::Name("a")]);
        assert_eq!(a.cmp(&b), Ordering::Less);
        assert_eq!(a.partial_cmp(&b), Some(Ordering::Less));

        let index = location(&[Step::Index(0)]);
        let name = location(&[Step::Name("0")]);
        assert_eq!(index.cmp(&name), Ordering::Less);
        assert_eq!(index.partial_cmp(&name), Some(Ordering::Less));
    }

    /// The order reverses when the operands reverse.
    #[test]
    fn order_reverses_when_operands_reverse() {
        let index = location(&[Step::Index(0)]);
        let name = location(&[Step::Name("0")]);
        assert_eq!(index.cmp(&name), Ordering::Less);
        assert_eq!(name.cmp(&index), Ordering::Greater);

        let a = location(&[Step::Name("a")]);
        let a_b = location(&[Step::Name("a"), Step::Name("b")]);
        assert_eq!(a.cmp(&a_b), Ordering::Less);
        assert_eq!(a_b.cmp(&a), Ordering::Greater);
    }
}
