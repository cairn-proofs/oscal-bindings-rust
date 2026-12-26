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

//! The parser of the supported RFC 9535 syntax.
//!
//! The parser is a recursive descent parser over the bytes of one query text.
//! It builds the syntax tree of the query module, or returns the first problem
//! from left to right. Blank space is SPACE, TAB, LF and CR, and the parser
//! accepts it only where RFC 9535 has `S`.

use super::{Expr, MAX_NESTING, Operand, Query, QueryError, Segment, Selector, SingularStep};
use crate::v1::pattern::{Dialect, Pattern};

/// The query does not start with `$`.
pub(super) const NOT_A_QUERY: &str = "the query does not start with $";
/// A character is not valid at its position.
pub(super) const UNEXPECTED: &str = "unexpected character";
/// The query ends in the middle of a construct.
pub(super) const UNEXPECTED_END: &str = "the query ends early";
/// An index has a leading zero, is minus zero or is out of range.
pub(super) const BAD_INDEX: &str = "the index has a leading zero, is minus zero or is out of range";
/// A string literal holds an invalid escape.
pub(super) const BAD_ESCAPE: &str = "the string literal holds an invalid escape";
/// A string literal holds an unescaped control character.
pub(super) const CONTROL_CHARACTER: &str =
    "the string literal holds an unescaped control character";
/// A string literal holds a lone surrogate escape.
pub(super) const LONE_SURROGATE: &str = "the string literal holds a lone surrogate";
/// An operand or argument is not a relative singular query.
pub(super) const NOT_SINGULAR: &str = "the operand is not a singular query";
/// A `match()` result is not comparable.
pub(super) const NOT_COMPARABLE: &str = "the result of match() is not comparable";
/// A literal stands where a test is required.
pub(super) const NOT_A_TEST: &str = "a literal is not a test";
/// A function name is not a function of RFC 9535.
pub(super) const UNKNOWN_FUNCTION: &str = "the function is not a function of RFC 9535";
/// `match()` does not have two arguments.
pub(super) const ARGUMENT_COUNT: &str = "match() takes two arguments";
/// The query uses dot notation.
pub(super) const SHORTHAND: &str = "the dot notation";
/// A selector is a slice.
pub(super) const SLICE: &str = "the slice selector";
/// A comparison uses an operator other than `==`.
pub(super) const OPERATOR: &str = "a comparison operator other than ==";
/// A literal is not a string.
pub(super) const LITERAL: &str = "a literal other than a string";
/// A filter uses an absolute query.
pub(super) const ABSOLUTE: &str = "an absolute query in a filter";
/// A comparison has two queries.
pub(super) const TWO_QUERIES: &str = "a comparison of two queries";
/// A query uses one of the functions `count`, `length`, `search` or `value`.
pub(super) const FUNCTION: &str = "the functions count, length, search and value";
/// A `match()` argument is not a relative singular query or a string literal.
pub(super) const MATCH_ARGUMENT: &str =
    "a match() argument other than a singular query and a string literal";
/// A query nests more than [`MAX_NESTING`] brackets and parentheses.
pub(super) const NESTING: &str = "more than 32 nested brackets and parentheses";

/// The largest absolute value of an index selector, 2^53 - 1.
const MAX_INDEX: i64 = (1_i64 << 53) - 1;

/// Parses `text` into a query.
pub(super) fn parse(text: &str) -> Result<Query, QueryError> {
    Parser {
        text,
        bytes: text.as_bytes(),
        pos: 0,
        nesting: 0,
    }
    .parse_query()
}

/// The recursive descent parser of one query text.
struct Parser<'a> {
    /// The query text, for character boundaries and function names.
    text: &'a str,
    /// The bytes of `text`, for the grammar.
    bytes: &'a [u8],
    /// The next byte to read.
    pos: usize,
    /// The number of open brackets and parentheses at `pos`.
    nesting: usize,
}

/// One parsed bracketed selection and the singular step that it holds.
struct ParsedBracket {
    /// The selectors between the brackets.
    selectors: Vec<Selector>,
    /// The single name or index of the brackets, when there is no blank space.
    singular: Option<SingularStep>,
}

/// One parsed relative query after `@`.
struct RelativeQuery {
    /// The segments of the query.
    segments: Vec<Segment>,
    /// The singular steps, or `None` when the query is not singular.
    singular: Option<Vec<SingularStep>>,
}

impl<'a> Parser<'a> {
    /// Parses the complete query: `$` and its segments.
    fn parse_query(mut self) -> Result<Query, QueryError> {
        if self.bytes.first() != Some(&b'$') {
            return Err(self.invalid(0, NOT_A_QUERY));
        }
        self.pos = 1;
        let mut segments = Vec::new();
        loop {
            let blank_start = self.pos;
            let had_blank = self.skip_blanks();
            if self.pos == self.bytes.len() {
                if had_blank {
                    return Err(self.invalid(blank_start, UNEXPECTED));
                }
                break;
            }
            match self.bytes[self.pos] {
                b'[' => {
                    let bracket = self.parse_bracketed()?;
                    segments.push(Segment::Child(bracket.selectors));
                }
                b'.' => segments.push(self.parse_dot_segment()?),
                _ => return Err(self.invalid(self.pos, UNEXPECTED)),
            }
        }
        Ok(Query { segments })
    }

    /// Parses a segment that starts with a dot.
    fn parse_dot_segment(&mut self) -> Result<Segment, QueryError> {
        let start = self.pos;
        if self.starts_with(b"..[") {
            self.pos += 2;
            let bracket = self.parse_bracketed()?;
            return Ok(Segment::Descendant(bracket.selectors));
        }
        Err(self.shorthand_error(start))
    }

    /// Returns the error for dot notation at `start`.
    ///
    /// A dot that `*`, a letter, `_` or a non-ASCII character follows is the
    /// unsupported dot notation. Any other character is invalid at that dot.
    fn shorthand_error(&self, start: usize) -> QueryError {
        let mut next = start + 1;
        if self.bytes.get(next) == Some(&b'.') {
            next += 1;
        }
        match self.bytes.get(next) {
            Some(b'*' | b'_') => self.unsupported(start, SHORTHAND),
            Some(byte) if byte.is_ascii_alphabetic() || *byte >= 0x80 => {
                self.unsupported(start, SHORTHAND)
            }
            Some(_) => self.invalid(start, UNEXPECTED),
            None => self.invalid(self.bytes.len(), UNEXPECTED_END),
        }
    }

    /// Parses a bracketed selection, including its brackets.
    fn parse_bracketed(&mut self) -> Result<ParsedBracket, QueryError> {
        let open = self.pos;
        self.open_level(open)?;
        self.pos += 1;
        let mut has_blank = self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] == b']' {
            return Err(self.invalid(self.pos, UNEXPECTED));
        }

        let mut selectors = Vec::new();
        loop {
            let selector_start = self.pos;
            selectors.push(self.parse_selector()?);
            if self.skip_blanks() {
                has_blank = true;
            }
            if self.pos == self.bytes.len() {
                return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
            }
            match self.bytes[self.pos] {
                b',' => {
                    self.pos += 1;
                    if self.skip_blanks() {
                        has_blank = true;
                    }
                    if self.pos == self.bytes.len() {
                        return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
                    }
                }
                b']' => {
                    self.pos += 1;
                    self.nesting -= 1;
                    break;
                }
                b':' => return Err(self.unsupported(selector_start, SLICE)),
                _ => return Err(self.invalid(self.pos, UNEXPECTED)),
            }
        }

        let singular = if has_blank {
            None
        } else {
            match selectors.as_slice() {
                [Selector::Name(name)] => Some(SingularStep::Name(name.clone())),
                [Selector::Index(index)] => Some(SingularStep::Index(*index)),
                _ => None,
            }
        };
        Ok(ParsedBracket {
            selectors,
            singular,
        })
    }

    /// Parses one selector at the current position.
    fn parse_selector(&mut self) -> Result<Selector, QueryError> {
        match self.bytes[self.pos] {
            b'\'' | b'"' => self.parse_string().map(Selector::Name),
            b'*' => {
                self.pos += 1;
                Ok(Selector::Wildcard)
            }
            b'?' => {
                self.pos += 1;
                self.skip_blanks();
                self.parse_or().map(Selector::Filter)
            }
            b'-' | b'0'..=b'9' => self.parse_index().map(Selector::Index),
            b':' => Err(self.unsupported(self.pos, SLICE)),
            _ => Err(self.invalid(self.pos, UNEXPECTED)),
        }
    }

    /// Parses an index selector in the range -(2^53 - 1) to 2^53 - 1.
    fn parse_index(&mut self) -> Result<i64, QueryError> {
        let start = self.pos;
        let negative = if self.bytes[self.pos] == b'-' {
            self.pos += 1;
            true
        } else {
            false
        };
        if self.pos == self.bytes.len() {
            return Err(self.invalid(start, BAD_INDEX));
        }

        let mut value = 0_i64;
        match self.bytes[self.pos] {
            b'0' => {
                self.pos += 1;
                if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    return Err(self.invalid(start, BAD_INDEX));
                }
            }
            b'1'..=b'9' => {
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    value = value * 10 + i64::from(self.bytes[self.pos] - b'0');
                    if value > MAX_INDEX {
                        return Err(self.invalid(start, BAD_INDEX));
                    }
                    self.pos += 1;
                }
            }
            _ => return Err(self.invalid(start, BAD_INDEX)),
        }

        if negative {
            if value == 0 {
                return Err(self.invalid(start, BAD_INDEX));
            }
            Ok(-value)
        } else {
            Ok(value)
        }
    }

    /// Parses a string literal and decodes its escapes.
    fn parse_string(&mut self) -> Result<String, QueryError> {
        let quote = self.bytes[self.pos];
        self.pos += 1;
        let mut value = String::new();
        loop {
            if self.pos == self.bytes.len() {
                return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
            }
            let byte = self.bytes[self.pos];
            if byte == quote {
                self.pos += 1;
                return Ok(value);
            }
            match byte {
                b'\\' => self.parse_escape(quote, &mut value)?,
                byte if byte < 0x20 => {
                    return Err(self.invalid(self.pos, CONTROL_CHARACTER));
                }
                _ => {
                    let character = self.text[self.pos..]
                        .chars()
                        .next()
                        .expect("the position is at a character boundary");
                    value.push(character);
                    self.pos += character.len_utf8();
                }
            }
        }
    }

    /// Parses one escape after a backslash in a string literal.
    fn parse_escape(&mut self, quote: u8, value: &mut String) -> Result<(), QueryError> {
        let escape = self.pos;
        self.pos += 1;
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        let escaped = self.bytes[self.pos];
        let simple = match escaped {
            b'b' => Some('\u{0008}'),
            b'f' => Some('\u{000C}'),
            b'n' => Some('\n'),
            b'r' => Some('\r'),
            b't' => Some('\t'),
            b'/' => Some('/'),
            b'\\' => Some('\\'),
            b'\'' if quote == b'\'' => Some('\''),
            b'"' if quote == b'"' => Some('"'),
            _ => None,
        };
        if let Some(character) = simple {
            value.push(character);
            self.pos += 1;
            return Ok(());
        }
        if escaped != b'u' {
            return Err(self.invalid(escape, BAD_ESCAPE));
        }

        self.pos += 1;
        let code = self.parse_hex4(escape)?;
        if (0xD800..=0xDBFF).contains(&code) {
            if !(self.starts_with(b"\\u")) {
                return Err(self.invalid(escape, LONE_SURROGATE));
            }
            self.pos += 2;
            let low = self.parse_hex4(escape)?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(self.invalid(escape, LONE_SURROGATE));
            }
            let high = u32::from(code) - 0xD800;
            let low = u32::from(low) - 0xDC00;
            let scalar = 0x10000 + (high << 10) + low;
            value.push(char::from_u32(scalar).expect("a surrogate pair is a Unicode scalar"));
            return Ok(());
        }
        if (0xDC00..=0xDFFF).contains(&code) {
            return Err(self.invalid(escape, LONE_SURROGATE));
        }
        value.push(char::from_u32(u32::from(code)).expect("a non-surrogate is a Unicode scalar"));
        Ok(())
    }

    /// Parses four hexadecimal digits at `pos`.
    fn parse_hex4(&mut self, escape: usize) -> Result<u16, QueryError> {
        let mut value = 0_u16;
        for _ in 0..4 {
            if self.pos == self.bytes.len() {
                return Err(self.invalid(escape, BAD_ESCAPE));
            }
            let digit = match self.bytes[self.pos] {
                b'0'..=b'9' => u16::from(self.bytes[self.pos] - b'0'),
                b'a'..=b'f' => u16::from(self.bytes[self.pos] - b'a') + 10,
                b'A'..=b'F' => u16::from(self.bytes[self.pos] - b'A') + 10,
                _ => return Err(self.invalid(escape, BAD_ESCAPE)),
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    /// Parses a disjunction, whose operands are conjunctions.
    fn parse_or(&mut self) -> Result<Expr, QueryError> {
        let mut terms = vec![self.parse_and()?];
        loop {
            self.skip_blanks();
            if !self.starts_with(b"||") {
                break;
            }
            self.pos += 2;
            terms.push(self.parse_and()?);
        }
        if terms.len() == 1 {
            Ok(terms.pop().expect("one term"))
        } else {
            Ok(Expr::Or(terms))
        }
    }

    /// Parses a conjunction, whose operands are negations and tests.
    fn parse_and(&mut self) -> Result<Expr, QueryError> {
        let mut terms = vec![self.parse_basic()?];
        loop {
            self.skip_blanks();
            if !self.starts_with(b"&&") {
                break;
            }
            self.pos += 2;
            terms.push(self.parse_basic()?);
        }
        if terms.len() == 1 {
            Ok(terms.pop().expect("one term"))
        } else {
            Ok(Expr::And(terms))
        }
    }

    /// Parses a negation, a parenthesized expression or a test.
    fn parse_basic(&mut self) -> Result<Expr, QueryError> {
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] == b'!' {
            self.pos += 1;
            self.skip_blanks();
            if self.pos == self.bytes.len() {
                return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
            }
            let inner = if self.bytes[self.pos] == b'(' {
                self.parse_parenthesized()?
            } else {
                self.parse_test_expr()?
            };
            return Ok(Expr::Not(Box::new(inner)));
        }
        if self.bytes[self.pos] == b'(' {
            return self.parse_parenthesized();
        }
        self.parse_test()
    }

    /// Parses a test after `!`: a filter query or a function expression.
    /// RFC 9535, Section 2.3.5.2, does not make a comparison a test, so `!`
    /// takes a comparison only inside parentheses.
    fn parse_test_expr(&mut self) -> Result<Expr, QueryError> {
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        let start = self.pos;
        match self.bytes[self.pos] {
            b'@' => {
                let relative = self.parse_relative()?;
                self.skip_blanks();
                if self.starts_with(b"==") {
                    Err(self.invalid(self.pos, UNEXPECTED))
                } else if self.comparison_operator() {
                    Err(self.unsupported(self.pos, OPERATOR))
                } else {
                    Ok(match relative.singular {
                        Some(steps) => Expr::ExistsSingular(steps),
                        None => Expr::Exists(relative.segments),
                    })
                }
            }
            b'\'' | b'"' => Err(self.invalid(start, NOT_A_TEST)),
            b'$' => Err(self.unsupported(start, ABSOLUTE)),
            b'-' | b'0'..=b'9' => Err(self.unsupported(start, LITERAL)),
            b'a'..=b'z' => {
                let expression = self.parse_function_test()?;
                self.skip_blanks();
                if self.starts_with(b"==") {
                    Err(self.invalid(start, NOT_COMPARABLE))
                } else if self.comparison_operator() {
                    Err(self.unsupported(self.pos, OPERATOR))
                } else {
                    Ok(expression)
                }
            }
            _ => Err(self.invalid(start, UNEXPECTED)),
        }
    }

    /// Parses a parenthesized logical expression, including its parentheses.
    fn parse_parenthesized(&mut self) -> Result<Expr, QueryError> {
        let open = self.pos;
        self.open_level(open)?;
        self.pos += 1;
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        let expression = self.parse_or()?;
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] != b')' {
            return Err(self.invalid(self.pos, UNEXPECTED));
        }
        self.pos += 1;
        self.nesting -= 1;
        Ok(expression)
    }

    /// Parses one test: an existence test, a comparison or `match()`.
    fn parse_test(&mut self) -> Result<Expr, QueryError> {
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        let start = self.pos;
        match self.bytes[self.pos] {
            b'@' => {
                let relative = self.parse_relative()?;
                self.relative_test(start, relative)
            }
            b'\'' | b'"' => {
                let literal = self.parse_string()?;
                self.skip_blanks();
                if self.starts_with(b"==") {
                    self.pos += 2;
                    let right = self.parse_operand()?;
                    Ok(Expr::Equal(Operand::Literal(literal), right))
                } else if self.comparison_operator() {
                    Err(self.unsupported(self.pos, OPERATOR))
                } else {
                    Err(self.invalid(start, NOT_A_TEST))
                }
            }
            b'$' => Err(self.unsupported(start, ABSOLUTE)),
            b'-' | b'0'..=b'9' => Err(self.unsupported(start, LITERAL)),
            b'a'..=b'z' => {
                let expression = self.parse_function_test()?;
                self.skip_blanks();
                if self.starts_with(b"==") {
                    Err(self.invalid(start, NOT_COMPARABLE))
                } else if self.comparison_operator() {
                    Err(self.unsupported(self.pos, OPERATOR))
                } else {
                    Ok(expression)
                }
            }
            _ => Err(self.invalid(start, UNEXPECTED)),
        }
    }

    /// Parses a relative query after `@`.
    fn parse_relative(&mut self) -> Result<RelativeQuery, QueryError> {
        self.pos += 1;
        self.parse_relative_segments()
    }

    /// Parses the segments of a relative query. The current position is after
    /// `@`.
    fn parse_relative_segments(&mut self) -> Result<RelativeQuery, QueryError> {
        let mut segments = Vec::new();
        let mut singular = Some(Vec::new());
        loop {
            self.skip_blanks();
            if self.pos == self.bytes.len() {
                break;
            }
            if self.bytes[self.pos] == b'[' {
                let bracket = self.parse_bracketed()?;
                if let Some(steps) = singular.as_mut() {
                    if let Some(step) = bracket.singular {
                        steps.push(step);
                    } else {
                        singular = None;
                    }
                }
                segments.push(Segment::Child(bracket.selectors));
                continue;
            }
            if self.bytes[self.pos] == b'.' {
                let segment = self.parse_dot_segment()?;
                if matches!(&segment, Segment::Descendant(_)) {
                    singular = None;
                }
                segments.push(segment);
                continue;
            }
            break;
        }
        Ok(RelativeQuery { segments, singular })
    }

    /// Builds the test of a relative query: an existence test or `==`.
    fn relative_test(&mut self, start: usize, relative: RelativeQuery) -> Result<Expr, QueryError> {
        self.skip_blanks();
        if self.starts_with(b"==") {
            let Some(steps) = relative.singular else {
                return Err(self.invalid(start, NOT_SINGULAR));
            };
            self.pos += 2;
            let right = self.parse_operand()?;
            if matches!(right, Operand::Query(_)) {
                return Err(self.unsupported(start, TWO_QUERIES));
            }
            Ok(Expr::Equal(Operand::Query(steps), right))
        } else if self.comparison_operator() {
            Err(self.unsupported(self.pos, OPERATOR))
        } else {
            Ok(match relative.singular {
                Some(steps) => Expr::ExistsSingular(steps),
                None => Expr::Exists(relative.segments),
            })
        }
    }

    /// Parses a function call that starts with a lowercase name.
    fn parse_function_test(&mut self) -> Result<Expr, QueryError> {
        let start = self.pos;
        let name = self.parse_function_name();
        match name {
            "true" | "false" | "null" => Err(self.unsupported(start, LITERAL)),
            "count" | "length" | "search" | "value" => Err(self.unsupported(start, FUNCTION)),
            "match" => self.parse_match(start),
            _ => Err(self.invalid(start, UNKNOWN_FUNCTION)),
        }
    }

    /// Reads a function name: a lowercase letter, then lowercase letters,
    /// digits and `_`.
    fn parse_function_name(&mut self) -> &'a str {
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_lowercase()
                || self.bytes[self.pos].is_ascii_digit()
                || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }
        &self.text[start..self.pos]
    }

    /// Parses the arguments of `match()` and compiles its pattern.
    fn parse_match(&mut self, start: usize) -> Result<Expr, QueryError> {
        if !self.starts_with(b"(") {
            return Err(self.invalid(self.pos, UNEXPECTED));
        }
        let open = self.pos;
        self.open_level(open)?;
        self.pos += 1;
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] == b')' {
            return Err(self.invalid(start, ARGUMENT_COUNT));
        }

        let first_start = self.pos;
        let steps = if self.bytes[self.pos] == b'@' {
            let relative = self.parse_relative()?;
            match relative.singular {
                Some(steps) => steps,
                None => return Err(self.unsupported(first_start, MATCH_ARGUMENT)),
            }
        } else {
            return Err(self.unsupported(first_start, MATCH_ARGUMENT));
        };
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] == b')' {
            return Err(self.invalid(start, ARGUMENT_COUNT));
        }
        if self.bytes[self.pos] != b',' {
            return Err(self.invalid(self.pos, UNEXPECTED));
        }
        self.pos += 1;
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }

        let second_start = self.pos;
        if !matches!(self.bytes[self.pos], b'\'' | b'"') {
            return Err(self.unsupported(second_start, MATCH_ARGUMENT));
        }
        let source = self.parse_string()?;
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        if self.bytes[self.pos] == b',' {
            return Err(self.invalid(start, ARGUMENT_COUNT));
        }
        if self.bytes[self.pos] != b')' {
            return Err(self.invalid(self.pos, UNEXPECTED));
        }
        self.pos += 1;
        self.nesting -= 1;
        Ok(Expr::Match(
            steps,
            Pattern::new(Dialect::IRegexp, &source).ok(),
        ))
    }

    /// Parses one operand of a comparison.
    fn parse_operand(&mut self) -> Result<Operand, QueryError> {
        self.skip_blanks();
        if self.pos == self.bytes.len() {
            return Err(self.invalid(self.bytes.len(), UNEXPECTED_END));
        }
        let start = self.pos;
        match self.bytes[self.pos] {
            b'\'' | b'"' => self.parse_string().map(Operand::Literal),
            b'@' => {
                let relative = self.parse_relative()?;
                match relative.singular {
                    Some(steps) => Ok(Operand::Query(steps)),
                    None => Err(self.invalid(start, NOT_SINGULAR)),
                }
            }
            b'$' => Err(self.unsupported(start, ABSOLUTE)),
            b'-' | b'0'..=b'9' => Err(self.unsupported(start, LITERAL)),
            b'a'..=b'z' => {
                let name = self.parse_function_name();
                match name {
                    "true" | "false" | "null" => Err(self.unsupported(start, LITERAL)),
                    "count" | "length" | "search" | "value" => {
                        Err(self.unsupported(start, FUNCTION))
                    }
                    "match" => Err(self.invalid(start, NOT_COMPARABLE)),
                    _ => Err(self.invalid(start, UNKNOWN_FUNCTION)),
                }
            }
            _ => Err(self.invalid(start, UNEXPECTED)),
        }
    }

    /// Tells whether `token` starts at the current position.
    fn starts_with(&self, token: &[u8]) -> bool {
        self.bytes.get(self.pos..self.pos + token.len()) == Some(token)
    }

    /// Tells whether a comparison operator other than `==` starts at `pos`.
    fn comparison_operator(&self) -> bool {
        self.starts_with(b"!=")
            || self.starts_with(b"<=")
            || self.starts_with(b">=")
            || self.starts_with(b"<")
            || self.starts_with(b">")
    }

    /// Skips blank space and tells whether the parser moved.
    fn skip_blanks(&mut self) -> bool {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
        self.pos != start
    }

    /// Opens one bracket or parenthesis level.
    fn open_level(&mut self, offset: usize) -> Result<(), QueryError> {
        if self.nesting == MAX_NESTING {
            return Err(self.unsupported(offset, NESTING));
        }
        self.nesting += 1;
        Ok(())
    }

    /// Returns an invalid-query error.
    fn invalid(&self, offset: usize, reason: &'static str) -> QueryError {
        QueryError::Invalid { offset, reason }
    }

    /// Returns an unsupported-syntax error.
    fn unsupported(&self, offset: usize, reason: &'static str) -> QueryError {
        QueryError::Unsupported { offset, reason }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::json::read;
    use crate::v1::query::Query;

    /// Parses `text`, and fails the test on an error.
    fn parsed(text: &str) -> Query {
        Query::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
    }

    /// Asserts that `text` is invalid with `reason` at `offset`.
    fn assert_invalid(text: &str, reason: &'static str, offset: usize) {
        match Query::parse(text) {
            Err(QueryError::Invalid {
                offset: actual_offset,
                reason: actual_reason,
            }) => {
                assert_eq!(actual_offset, offset, "{text}");
                assert_eq!(actual_reason, reason, "{text}");
            }
            other => panic!("{text}: expected Invalid({reason}, {offset}), got {other:?}"),
        }
    }

    /// Asserts that `text` is unsupported with `reason` at `offset`.
    fn assert_unsupported(text: &str, reason: &'static str, offset: usize) {
        match Query::parse(text) {
            Err(QueryError::Unsupported {
                offset: actual_offset,
                reason: actual_reason,
            }) => {
                assert_eq!(actual_offset, offset, "{text}");
                assert_eq!(actual_reason, reason, "{text}");
            }
            other => panic!("{text}: expected Unsupported({reason}, {offset}), got {other:?}"),
        }
    }

    /// Returns the first member name of the first child segment of `text`.
    fn first_name(text: &str) -> String {
        let query = parsed(text);
        let Segment::Child(selectors) = &query.segments[0] else {
            panic!("{text}: the first segment is not a child segment");
        };
        let Selector::Name(name) = &selectors[0] else {
            panic!("{text}: the first selector is not a name");
        };
        name.clone()
    }

    /// Each supported query of the design parses.
    #[test]
    fn supported_queries_parse() {
        let queries = [
            "$",
            "$[0]",
            "$[-1]",
            "$['a']",
            "$[\"a\"]",
            "$[*]",
            "$..['a']",
            "$..[*]",
            "$['a', 0, *]",
            "$ ['a'] [0]",
            "$[ 'a' , 'b' ]",
            "$[?@['a']]",
            "$[?@]",
            "$[?@['a'] == 'x']",
            "$[?'x' == @['a']]",
            "$[?@[0]['a']=='x']",
            "$[? !@['a'] || @['b'] == 'x' && (@['c'])]",
            "$[?@['a'][?@['b']]]",
            "$[?@..['a']]",
            "$[?match(@, 'x')]",
            "$[-9007199254740991]",
            "$[?match(@['a'], 'x')]",
            r"$[?!match(@['a'], '#(.|\n|\r)*')]",
        ];
        for query in queries {
            parsed(query);
        }
        let nested = format!("$[?{}@{}]", "(".repeat(31), ")".repeat(31));
        parsed(&nested);
    }

    /// Each invalid query gives the reason and offset of the design.
    #[test]
    fn invalid_queries_fail() {
        assert_invalid("", NOT_A_QUERY, 0);
        assert_invalid("a", NOT_A_QUERY, 0);
        assert_invalid(" $", NOT_A_QUERY, 0);
        assert_invalid("$ ", UNEXPECTED, 1);
        assert_invalid("$[", UNEXPECTED_END, 2);
        assert_invalid("$['a'", UNEXPECTED_END, 5);
        assert_invalid("$[]", UNEXPECTED, 2);
        assert_invalid("$[01]", BAD_INDEX, 2);
        assert_invalid("$[-0]", BAD_INDEX, 2);
        assert_invalid("$[9007199254740992]", BAD_INDEX, 2);
        assert_invalid(r"$['\x']", BAD_ESCAPE, 3);
        assert_invalid(r#"$["\'"]"#, BAD_ESCAPE, 3);
        assert_invalid(r"$['\uD800']", LONE_SURROGATE, 3);
        assert_invalid(r"$['\uDC00']", LONE_SURROGATE, 3);
        assert_invalid("$['\u{0001}']", CONTROL_CHARACTER, 3);
        assert_invalid("$[?]", UNEXPECTED, 3);
        assert_invalid("$[?@[*] == 'x']", NOT_SINGULAR, 3);
        assert_invalid("$[?@[ 'a' ] == 'x']", NOT_SINGULAR, 3);
        assert_invalid("$[?match(@['a'], 'x') == 'x']", NOT_COMPARABLE, 3);
        assert_invalid("$[?'x']", NOT_A_TEST, 3);
        assert_invalid("$[?foo(@)]", UNKNOWN_FUNCTION, 3);
        assert_invalid("$[?match(@['a'])]", ARGUMENT_COUNT, 3);
        assert_invalid("$[?@['a'] == 'x' == 'y']", UNEXPECTED, 17);
        assert_invalid("$['a',", UNEXPECTED_END, 6);
        assert_invalid("$['a',   ", UNEXPECTED_END, 9);
        assert_invalid("$[?['a']]", UNEXPECTED, 3);
        assert_invalid("$[?!@['a'] == 'x']", UNEXPECTED, 11);
        assert_invalid("$[?!'x' == 'x']", NOT_A_TEST, 4);
        assert_invalid("$x", UNEXPECTED, 1);
        assert_invalid("$..", UNEXPECTED_END, 3);
        assert_invalid("$..0", UNEXPECTED, 1);
        assert_invalid("$[a]", UNEXPECTED, 2);
        assert_invalid("$[-]", BAD_INDEX, 2);
        assert_invalid("$['a',]", UNEXPECTED, 6);
        assert_invalid("$[ 'a' 'b' ]", UNEXPECTED, 7);
    }

    /// Each unsupported query gives the reason and offset of the design.
    #[test]
    fn unsupported_queries_fail() {
        assert_unsupported("$.a", SHORTHAND, 1);
        assert_unsupported("$.*", SHORTHAND, 1);
        assert_unsupported("$..a", SHORTHAND, 1);
        assert_unsupported("$..*", SHORTHAND, 1);
        assert_unsupported("$[?@.a]", SHORTHAND, 4);
        assert_unsupported("$[1:2]", SLICE, 2);
        assert_unsupported("$[:]", SLICE, 2);
        assert_unsupported("$[?@['a'] != 'x']", OPERATOR, 10);
        assert_unsupported("$[?@['a'] < 'x']", OPERATOR, 10);
        assert_unsupported("$[?@['a'] <= 'x']", OPERATOR, 10);
        assert_unsupported("$[?@['a'] > 'x']", OPERATOR, 10);
        assert_unsupported("$[?@['a'] >= 'x']", OPERATOR, 10);
        assert_unsupported("$[?@['a'] == 1]", LITERAL, 13);
        assert_unsupported("$[?@['a'] == -1]", LITERAL, 13);
        assert_unsupported("$[?@['a'] == true]", LITERAL, 13);
        assert_unsupported("$[?@['a'] == false]", LITERAL, 13);
        assert_unsupported("$[?@['a'] == null]", LITERAL, 13);
        assert_unsupported("$[?$['a']]", ABSOLUTE, 3);
        assert_unsupported("$[?@['a'] == $['b']]", ABSOLUTE, 13);
        assert_unsupported("$[?@['a'] == @['b']]", TWO_QUERIES, 3);
        assert_unsupported("$[?length(@['a']) == 1]", FUNCTION, 3);
        assert_unsupported("$[?count(@[*]) == 1]", FUNCTION, 3);
        assert_unsupported("$[?value(@['a']) == 'x']", FUNCTION, 3);
        assert_unsupported("$[?search(@['a'], 'x')]", FUNCTION, 3);
        assert_unsupported("$[?match('x', 'x')]", MATCH_ARGUMENT, 9);
        assert_unsupported("$[?match(@['a'], @['b'])]", MATCH_ARGUMENT, 17);
    }

    /// The parser accepts 32 levels and refuses the 33rd.
    #[test]
    fn nesting_beyond_the_limit_fails() {
        let accepted = format!("$[?{}@{}]", "(".repeat(31), ")".repeat(31));
        parsed(&accepted);

        let refused = format!("$[?{}@{}]", "(".repeat(32), ")".repeat(32));
        assert_unsupported(&refused, NESTING, 34);
    }

    /// An invalid I-Regexp pattern parses as `None` and matches nothing.
    #[test]
    fn invalid_match_pattern_parses_and_selects_nothing() {
        let query = parsed("$[?match(@['a'], '[')]");
        let Segment::Child(selectors) = &query.segments[0] else {
            panic!("the first segment is not a child segment");
        };
        let Selector::Filter(Expr::Match(_, pattern)) = &selectors[0] else {
            panic!("the selector is not match()");
        };
        assert!(pattern.is_none());

        let value = read(br#"[{"a":"["}]"#).expect("the document reads");
        assert!(query.select(&value).is_empty());
        let negated = parsed("$[?!match(@['a'], '[')]");
        let selected = negated.select(&value);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].location.to_string(), "$[0]");
    }

    /// The display text names the kind, the reason and the byte offset.
    #[test]
    fn error_display_names_the_kind_the_reason_and_the_offset() {
        assert_eq!(
            Query::parse("$.a").unwrap_err().to_string(),
            "unsupported RFC 9535 syntax: the dot notation at byte 1"
        );
        assert_eq!(
            Query::parse("a").unwrap_err().to_string(),
            "invalid RFC 9535 query: the query does not start with $ at byte 0"
        );
    }

    /// String literals decode the escapes of RFC 9535.
    #[test]
    fn string_literals_decode_their_escapes() {
        assert_eq!(
            first_name(r"$['\b\f\n\r\t\/\\\'']"),
            "\u{0008}\u{000C}\n\r\t/\\'"
        );
        assert_eq!(first_name(r#"$["\""]"#), "\"");
        assert_eq!(first_name(r#"$['"']"#), "\"");
        assert_eq!(first_name(r#"$["'"]"#), "'");
        assert_eq!(first_name(r"$['\u0041']"), "A");
        assert_eq!(first_name(r"$['\u0061']"), "a");
        assert_eq!(first_name(r"$['\uD83D\uDE00']"), "\u{1F600}");
        assert_eq!(first_name(r"$['\ud83d\ude00']"), "\u{1F600}");
    }

    /// Each truncated query gives `UNEXPECTED_END` and no panic.
    #[test]
    fn truncated_queries_end_with_an_error() {
        assert_invalid("$['a", UNEXPECTED_END, 4);
        assert_invalid("$['\\", UNEXPECTED_END, 4);
        assert_invalid("$[?(@['a']", UNEXPECTED_END, 10);
        assert_invalid("$[?!", UNEXPECTED_END, 4);
        assert_invalid("$[?match(@['a'], 'x'", UNEXPECTED_END, 20);
        assert_invalid("$[?match(@['a']", UNEXPECTED_END, 15);
        assert_invalid("$[?match(@['a'],", UNEXPECTED_END, 16);
        assert_invalid("$[?(", UNEXPECTED_END, 4);
        assert_invalid("$[?(@['a']]", UNEXPECTED, 10);
        assert_invalid("$[?@['a'] ||]", UNEXPECTED, 12);
    }

    /// The review findings give an error and never a selection.
    #[test]
    fn review_regressions_reject_invalid_query_forms() {
        assert_invalid("$..['a',", UNEXPECTED_END, 8);
        assert_invalid("$[?@['a'],", UNEXPECTED_END, 10);
        assert_invalid("$[?@['a'] && ['b']]", UNEXPECTED, 13);
        assert_unsupported("$[?!@['a'] != 'x']", OPERATOR, 11);
        assert_invalid("$[?!match(@['a'], 'x') == 'x']", NOT_COMPARABLE, 4);
        assert_unsupported("$[?!match(@['a'], 'x') != 'x']", OPERATOR, 23);
    }

    /// `match()` reports the shape of its arguments.
    #[test]
    fn match_argument_errors_are_reported() {
        assert_invalid("$[?match]", UNEXPECTED, 8);
        assert_unsupported("$[?match(@[*], 'x')]", MATCH_ARGUMENT, 9);
        assert_invalid("$[?match(@['a'], 'x', 'y')]", ARGUMENT_COUNT, 3);
        assert_invalid("$[?match(@['a'], 'x' 'y')]", UNEXPECTED, 21);
        assert_invalid("$[?match(@['a'] 'x')]", UNEXPECTED, 16);
    }

    /// Comparison operands and test literals give the documented error.
    #[test]
    fn operand_and_literal_errors_are_reported() {
        assert_invalid("$[?@['a'] == @[*]]", NOT_SINGULAR, 13);
        assert_invalid("$[?@['a'] == foo('x')]", UNKNOWN_FUNCTION, 13);
        assert_invalid("$[?@['a'] == match(@['a'], 'x')]", NOT_COMPARABLE, 13);
        assert_unsupported("$[?'x' != 'x']", OPERATOR, 7);
        assert_unsupported("$[?1]", LITERAL, 3);
        assert_unsupported("$[?true]", LITERAL, 3);
        assert_unsupported("$[?!$['a']]", ABSOLUTE, 4);
        assert_unsupported("$[?!count(@[*])]", FUNCTION, 4);
        assert_unsupported("$[?!1]", LITERAL, 4);
        assert_unsupported("$[?match(@['a'], 'x') != 'x']", OPERATOR, 22);
    }

    /// Bad escapes and surrogate pairs give the documented error.
    #[test]
    fn string_literal_failures_are_reported() {
        assert_invalid(r"$['\u12']", BAD_ESCAPE, 3);
        assert_invalid(r"$['\u12", BAD_ESCAPE, 3);
        assert_invalid(r"$['\uD800\u0041']", LONE_SURROGATE, 3);
    }
}
