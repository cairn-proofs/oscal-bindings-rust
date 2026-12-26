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

//! The reader of the JSON tree.
//!
//! [`read`] takes the bytes of one JSON document and returns a [`Value`], or a
//! parse error. It checks UTF-8 first, then reads the document with a stack of
//! open arrays and objects on the heap. The reader does not call itself, so the
//! depth of the input does not use the call stack. The depth limit protects the
//! later phases and the drop of a tree.
//!
//! The reader stops at the first problem that it finds. It finds a duplicate
//! key when its object closes, so a problem later in the same object comes
//! first. Each failure is a [`Category::Parse`] error, and only the depth
//! error carries the limit property.

use std::collections::HashSet;

use super::{Location, MAX_DEPTH, MAX_DEPTH_LIMIT, Step, Value};
use crate::v1::{Category, Error};

/// The problem text for bytes that are not valid UTF-8.
pub(super) const INVALID_UTF8: &str = "input is not valid UTF-8";
/// The problem text for an input that ends inside a value.
pub(super) const UNEXPECTED_END: &str = "unexpected end of input";
/// The problem text for a byte that is not valid at its position.
pub(super) const UNEXPECTED_CHARACTER: &str = "unexpected character";
/// The problem text for bytes after the root value and white space.
pub(super) const TRAILING_DATA: &str = "trailing data";
/// The problem text for a number outside the JSON number grammar.
pub(super) const INVALID_NUMBER: &str = "invalid number";
/// The problem text for a raw control character in a string.
pub(super) const CONTROL_CHARACTER: &str = "control character in a string";
/// The problem text for an escape that the JSON grammar does not allow.
pub(super) const INVALID_ESCAPE: &str = "invalid escape";
/// The problem text for a surrogate escape with no pair.
pub(super) const LONE_SURROGATE: &str = "lone surrogate escape";
/// The problem text for a second member with the same decoded name.
pub(super) const DUPLICATE_KEY: &str = "duplicate key";

/// An open array or object of the reader.
///
/// The reader keeps these frames on the heap, so the call stack does not grow
/// with the depth of the input.
enum Frame {
    /// An open array and its items so far.
    Array(Vec<Value>),
    /// An open object and its members so far.
    Object(ObjectFrame),
}

/// An open object of the reader.
#[derive(Default)]
struct ObjectFrame {
    /// The complete members, in document order.
    members: Vec<(String, Value)>,
    /// The byte offset of the opening quote of each member name, in the same
    /// order as `members`.
    name_offsets: Vec<usize>,
    /// The decoded name and the byte offset of the member whose value the
    /// reader reads now.
    pending: Option<(String, usize)>,
}

/// What the reader expects next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// A value at the root, in an array, or as a member value.
    Value,
    /// The first item of an array, or its closing bracket.
    ArrayFirst,
    /// The first member name of an object, or its closing brace.
    ObjectFirst,
    /// A member name after a comma.
    ObjectName,
    /// The separator or the closing bracket or brace after a value.
    AfterValue,
}

/// A failure of the string reader.
enum StringError {
    /// The input ended inside the string. The caller uses the input length as
    /// the byte offset.
    End,
    /// The problem at the given byte offset, as one of the problem constants.
    At(usize, &'static str),
}

impl StringError {
    /// Builds the parse error at `location`, with the input length as the
    /// offset of an end failure.
    fn into_error(self, input_len: usize, location: &Location<'_>) -> Error {
        match self {
            StringError::End => end_error(input_len, location),
            StringError::At(offset, problem) => parse_error(problem, offset, location),
        }
    }
}

/// Reads one JSON value from `input`.
///
/// The input is bytes, so a caller parses bytes with no decode step. The reader
/// first checks the whole input as UTF-8. Invalid UTF-8 gives a parse error
/// that holds the byte offset of the first invalid byte and no lower-level
/// source error (PRS-001.03). The only white space is space, tab, line feed and
/// carriage return, so a byte order mark at the start is an unexpected
/// character.
///
/// On success the tree holds members in document order, number text as given,
/// and a depth of at most [`MAX_DEPTH`]. On failure the error is
/// [`Category::Parse`]. The depth error carries the limit property
/// [`MAX_DEPTH_LIMIT`]. The input is not changed.
pub(crate) fn read(input: &[u8]) -> Result<Value, Error> {
    let text = match std::str::from_utf8(input) {
        Ok(text) => text,
        Err(error) => {
            return Err(Error::new(
                Category::Parse,
                format!("{INVALID_UTF8}: byte {}", error.valid_up_to()),
            ));
        }
    };
    let bytes = text.as_bytes();
    let mut pos = 0;
    let mut stack: Vec<Frame> = Vec::new();
    let mut root: Option<Value> = None;
    let mut state = State::Value;

    // The loop reads one token in each state. `Value` starts a value, the
    // `First` states close an empty container or start its content, and
    // `AfterValue` attaches the completed value and reads the separator. The
    // stack holds the open containers, so the loop needs no recursion.
    loop {
        match state {
            State::Value => {
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                match bytes[pos] {
                    b'[' => {
                        open_frame(&stack, pos)?;
                        stack.push(Frame::Array(Vec::new()));
                        pos += 1;
                        state = State::ArrayFirst;
                    }
                    b'{' => {
                        open_frame(&stack, pos)?;
                        stack.push(Frame::Object(ObjectFrame::default()));
                        pos += 1;
                        state = State::ObjectFirst;
                    }
                    b'"' => {
                        let string = parse_string(text, &mut pos).map_err(|problem| {
                            problem.into_error(bytes.len(), &current_location(&stack))
                        })?;
                        attach(&mut stack, &mut root, Value::String(string));
                        state = State::AfterValue;
                    }
                    b't' | b'f' | b'n' => {
                        let (literal, value) = match bytes[pos] {
                            b't' => ("true", Value::Bool(true)),
                            b'f' => ("false", Value::Bool(false)),
                            _ => ("null", Value::Null),
                        };
                        parse_literal(text, &mut pos, literal).map_err(|problem| {
                            problem.into_error(bytes.len(), &current_location(&stack))
                        })?;
                        attach(&mut stack, &mut root, value);
                        state = State::AfterValue;
                    }
                    b'-' | b'0'..=b'9' => {
                        let start = pos;
                        let Some(number) = parse_number(text, &mut pos) else {
                            return Err(parse_error(
                                INVALID_NUMBER,
                                start,
                                &current_location(&stack),
                            ));
                        };
                        attach(&mut stack, &mut root, Value::Number(number));
                        state = State::AfterValue;
                    }
                    _ => {
                        return Err(parse_error(
                            UNEXPECTED_CHARACTER,
                            pos,
                            &current_location(&stack),
                        ));
                    }
                }
            }
            State::ArrayFirst => {
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                if bytes[pos] == b']' {
                    pos += 1;
                    let items = pop_array(&mut stack);
                    attach(&mut stack, &mut root, Value::Array(items));
                    state = State::AfterValue;
                } else {
                    state = State::Value;
                }
            }
            State::ObjectFirst => {
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                if bytes[pos] == b'}' {
                    pos += 1;
                    let object = pop_object(&mut stack);
                    attach(&mut stack, &mut root, Value::Object(object.members));
                    state = State::AfterValue;
                } else {
                    state = State::ObjectName;
                }
            }
            State::ObjectName => {
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                if bytes[pos] != b'"' {
                    return Err(parse_error(
                        UNEXPECTED_CHARACTER,
                        pos,
                        &current_location(&stack),
                    ));
                }
                let name_offset = pos;
                let name = parse_string(text, &mut pos).map_err(|problem| {
                    problem.into_error(bytes.len(), &current_location(&stack))
                })?;
                // The name is complete, so a problem in the colon or in the
                // value has the location of the member.
                if let Some(Frame::Object(object)) = stack.last_mut() {
                    object.pending = Some((name, name_offset));
                }
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                if bytes[pos] != b':' {
                    return Err(parse_error(
                        UNEXPECTED_CHARACTER,
                        pos,
                        &current_location(&stack),
                    ));
                }
                pos += 1;
                state = State::Value;
            }
            State::AfterValue => {
                if stack.is_empty() {
                    skip_whitespace(bytes, &mut pos);
                    if pos < bytes.len() {
                        return Err(parse_error(TRAILING_DATA, pos, &Location::root()));
                    }
                    return match root.take() {
                        Some(value) => Ok(value),
                        None => Err(end_error(bytes.len(), &Location::root())),
                    };
                }
                skip_whitespace_to_token(bytes, &mut pos, &stack)?;
                match stack.last() {
                    Some(Frame::Array(_)) => match bytes[pos] {
                        b',' => {
                            pos += 1;
                            state = State::Value;
                        }
                        b']' => {
                            pos += 1;
                            let items = pop_array(&mut stack);
                            attach(&mut stack, &mut root, Value::Array(items));
                            state = State::AfterValue;
                        }
                        _ => {
                            return Err(parse_error(
                                UNEXPECTED_CHARACTER,
                                pos,
                                &current_location(&stack),
                            ));
                        }
                    },
                    Some(Frame::Object(_)) => match bytes[pos] {
                        b',' => {
                            pos += 1;
                            state = State::ObjectName;
                        }
                        b'}' => {
                            pos += 1;
                            close_object(&mut stack, &mut root)?;
                            state = State::AfterValue;
                        }
                        _ => {
                            return Err(parse_error(
                                UNEXPECTED_CHARACTER,
                                pos,
                                &current_location(&stack),
                            ));
                        }
                    },
                    None => unreachable!("the stack is not empty"),
                }
            }
        }
    }
}

/// Advances `pos` over the four JSON white-space bytes.
fn skip_whitespace(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

/// Advances `pos` over white space, or gives the end error when no token follows.
fn skip_whitespace_to_token(bytes: &[u8], pos: &mut usize, stack: &[Frame]) -> Result<(), Error> {
    skip_whitespace(bytes, pos);
    if *pos >= bytes.len() {
        return Err(end_error(bytes.len(), &current_location(stack)));
    }
    Ok(())
}

/// Checks the depth limit before the reader opens an array or an object.
///
/// `stack` holds the open containers, so its length is the depth of the new
/// value. An input that opens `MAX_DEPTH + 1` containers is a parse error with
/// the limit property.
fn open_frame(stack: &[Frame], offset: usize) -> Result<(), Error> {
    if stack.len() >= MAX_DEPTH {
        let location = current_location(stack);
        return Err(Error::new(
            Category::Parse,
            format!("{}: byte {offset}, location {location}", depth_problem()),
        )
        .with_limit(MAX_DEPTH_LIMIT));
    }
    Ok(())
}

/// Gives the location of the value that the reader reads now.
///
/// An array frame gives the index of its next item. An object frame gives the
/// name of the member whose value is read, or no step when the reader reads a
/// member name, so a problem in a name has the location of the object.
fn current_location(stack: &[Frame]) -> Location<'_> {
    let mut location = Location::root();
    for frame in stack {
        let step = match frame {
            Frame::Array(items) => Some(Step::Index(items.len())),
            Frame::Object(object) => object
                .pending
                .as_ref()
                .map(|(name, _)| Step::Name(name.as_str())),
        };
        if let Some(step) = step {
            location.push(step);
        }
    }
    location
}

/// Adds a completed value to the open container, or makes it the root.
fn attach(stack: &mut [Frame], root: &mut Option<Value>, value: Value) {
    match stack.last_mut() {
        None => *root = Some(value),
        Some(Frame::Array(items)) => items.push(value),
        Some(Frame::Object(object)) => {
            if let Some((name, offset)) = object.pending.take() {
                object.members.push((name, value));
                object.name_offsets.push(offset);
            }
        }
    }
}

/// Removes the open array from the top of the stack.
fn pop_array(stack: &mut Vec<Frame>) -> Vec<Value> {
    match stack.pop() {
        Some(Frame::Array(items)) => items,
        _ => unreachable!("the top frame is an array"),
    }
}

/// Removes the open object from the top of the stack.
fn pop_object(stack: &mut Vec<Frame>) -> ObjectFrame {
    match stack.pop() {
        Some(Frame::Object(object)) => object,
        _ => unreachable!("the top frame is an object"),
    }
}

/// Closes the open object, checks its names, and adds it to its parent.
///
/// The duplicate check runs here, so a later problem in the same object comes
/// first. The location of the duplicate is the location of the second member.
fn close_object(stack: &mut Vec<Frame>, root: &mut Option<Value>) -> Result<(), Error> {
    let object = pop_object(stack);
    if let Some((index, name)) = duplicate_member(&object.members) {
        let offset = object.name_offsets[index];
        let mut location = current_location(stack);
        location.push(Step::Name(name));
        return Err(parse_error(DUPLICATE_KEY, offset, &location));
    }
    attach(stack, root, Value::Object(object.members));
    Ok(())
}

/// Finds the first member name that occurs before its position.
///
/// Names compare as their decoded text. The pair test needs no allocation for
/// an object with at most 8 members. A larger object uses a hash set, which
/// keeps the check linear in the number of members.
fn duplicate_member(members: &[(String, Value)]) -> Option<(usize, &str)> {
    if members.len() <= 8 {
        for (index, (name, _)) in members.iter().enumerate() {
            if members[..index]
                .iter()
                .any(|(previous, _)| previous == name)
            {
                return Some((index, name.as_str()));
            }
        }
        return None;
    }
    let mut seen: HashSet<&str> = HashSet::with_capacity(members.len());
    for (index, (name, _)) in members.iter().enumerate() {
        if !seen.insert(name.as_str()) {
            return Some((index, name.as_str()));
        }
    }
    None
}

/// Reads `literal` at `pos`, or gives the failure at the token or at the end.
///
/// A literal that differs from the expected text is an unexpected character at
/// the first byte of the token. An input that ends first is an unexpected end.
fn parse_literal(text: &str, pos: &mut usize, literal: &str) -> Result<(), StringError> {
    let remaining = &text.as_bytes()[*pos..];
    for (index, expected) in literal.bytes().enumerate() {
        match remaining.get(index) {
            Some(actual) if *actual == expected => {}
            Some(_) => return Err(StringError::At(*pos, UNEXPECTED_CHARACTER)),
            None => return Err(StringError::End),
        }
    }
    *pos += literal.len();
    Ok(())
}

/// Reads the longest run of number bytes at `pos` and checks the JSON grammar.
///
/// The run takes the bytes `-+.0123456789eE`, so `01`, `1.` and `1e` fail as
/// one invalid number and not as a number followed by trailing data. The
/// returned text is the text of the input.
fn parse_number(text: &str, pos: &mut usize) -> Option<String> {
    let bytes = text.as_bytes();
    let start = *pos;
    let mut end = start;
    while end < bytes.len() && matches!(bytes[end], b'-' | b'+' | b'.' | b'0'..=b'9' | b'e' | b'E')
    {
        end += 1;
    }
    let number = &text[start..end];
    if !is_json_number(number) {
        return None;
    }
    *pos = end;
    Some(number.to_string())
}

/// Tests `number` against `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`.
pub(crate) fn is_json_number(number: &str) -> bool {
    let bytes = number.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut pos = 0;
    if bytes[pos] == b'-' {
        pos += 1;
        if pos == bytes.len() {
            return false;
        }
    }
    match bytes[pos] {
        b'0' => pos += 1,
        b'1'..=b'9' => {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                pos += 1;
            }
        }
        _ => return false,
    }
    if pos < bytes.len() && bytes[pos] == b'.' {
        pos += 1;
        let first_fraction = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == first_fraction {
            return false;
        }
    }
    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        pos += 1;
        if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
            pos += 1;
        }
        let first_exponent = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == first_exponent {
            return false;
        }
    }
    pos == bytes.len()
}

/// Reads a JSON string at `pos`, which points at its opening quote.
///
/// The reader copies each run that holds no quote, reverse solidus or control
/// character. It decodes the escapes of the JSON grammar. For a `\u` escape, a
/// high surrogate must have a low surrogate directly after it, and a low
/// surrogate must follow a high surrogate. The two give one character
/// (PRS-023). The returned text holds the decoded characters.
fn parse_string(text: &str, pos: &mut usize) -> Result<String, StringError> {
    let bytes = text.as_bytes();
    let mut index = *pos + 1;
    let mut run_start = index;
    let mut value = String::new();
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                value.push_str(&text[run_start..index]);
                *pos = index + 1;
                return Ok(value);
            }
            b'\\' => {
                value.push_str(&text[run_start..index]);
                let escape_offset = index;
                index += 1;
                if index >= bytes.len() {
                    return Err(StringError::End);
                }
                match bytes[index] {
                    b'"' => {
                        value.push('"');
                        index += 1;
                    }
                    b'\\' => {
                        value.push('\\');
                        index += 1;
                    }
                    b'/' => {
                        value.push('/');
                        index += 1;
                    }
                    b'b' => {
                        value.push('\u{0008}');
                        index += 1;
                    }
                    b'f' => {
                        value.push('\u{000C}');
                        index += 1;
                    }
                    b'n' => {
                        value.push('\n');
                        index += 1;
                    }
                    b'r' => {
                        value.push('\r');
                        index += 1;
                    }
                    b't' => {
                        value.push('\t');
                        index += 1;
                    }
                    b'u' => {
                        index += 1;
                        let first = parse_hex4(bytes, &mut index, escape_offset)?;
                        if (0xD800..=0xDBFF).contains(&first) {
                            let second_escape = index;
                            if index + 1 < bytes.len()
                                && bytes[index] == b'\\'
                                && bytes[index + 1] == b'u'
                            {
                                index += 2;
                                let second = parse_hex4(bytes, &mut index, second_escape)?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err(StringError::At(escape_offset, LONE_SURROGATE));
                                }
                                let code = 0x10000
                                    + (((first as u32) - 0xD800) << 10)
                                    + ((second as u32) - 0xDC00);
                                match char::from_u32(code) {
                                    Some(character) => value.push(character),
                                    None => {
                                        return Err(StringError::At(escape_offset, LONE_SURROGATE));
                                    }
                                }
                            } else {
                                return Err(StringError::At(escape_offset, LONE_SURROGATE));
                            }
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            return Err(StringError::At(escape_offset, LONE_SURROGATE));
                        } else {
                            match char::from_u32(first as u32) {
                                Some(character) => value.push(character),
                                None => {
                                    return Err(StringError::At(escape_offset, LONE_SURROGATE));
                                }
                            }
                        }
                    }
                    _ => return Err(StringError::At(escape_offset, INVALID_ESCAPE)),
                }
                run_start = index;
            }
            byte if byte < 0x20 => {
                return Err(StringError::At(index, CONTROL_CHARACTER));
            }
            _ => index += 1,
        }
    }
    Err(StringError::End)
}

/// Reads four hexadecimal digits at `pos` for a `\u` escape.
///
/// `escape_offset` is the byte offset of the reverse solidus of this escape.
/// A non-hexadecimal byte is an invalid escape. An input that ends first is an
/// unexpected end.
fn parse_hex4(bytes: &[u8], pos: &mut usize, escape_offset: usize) -> Result<u16, StringError> {
    let mut value = 0u16;
    for _ in 0..4 {
        if *pos >= bytes.len() {
            return Err(StringError::End);
        }
        let digit = match bytes[*pos] {
            b'0'..=b'9' => bytes[*pos] - b'0',
            b'a'..=b'f' => bytes[*pos] - b'a' + 10,
            b'A'..=b'F' => bytes[*pos] - b'A' + 10,
            _ => return Err(StringError::At(escape_offset, INVALID_ESCAPE)),
        };
        value = value * 16 + u16::from(digit);
        *pos += 1;
    }
    Ok(value)
}

/// Builds a parse error with a byte offset and a location.
fn parse_error(problem: &str, offset: usize, location: &Location<'_>) -> Error {
    Error::new(
        Category::Parse,
        format!("{problem}: byte {offset}, location {location}"),
    )
}

/// Builds the parse error for an input that ends inside a value.
fn end_error(offset: usize, location: &Location<'_>) -> Error {
    parse_error(UNEXPECTED_END, offset, location)
}

/// Returns the problem text of the depth error.
fn depth_problem() -> String {
    format!("nesting deeper than {MAX_DEPTH} (limit {MAX_DEPTH_LIMIT})")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the error of `input`, and fails when the input reads.
    fn parse_error_of(input: &[u8]) -> Error {
        match read(input) {
            Ok(value) => panic!("input reads as {value:?}: {input:?}"),
            Err(error) => error,
        }
    }

    /// Checks the documented shape and full message of a non-depth parse
    /// error (decision 7).
    fn assert_parse_failure(input: &[u8], problem: &str, offset: usize, location: &str) {
        let error = parse_error_of(input);
        assert_eq!(error.category(), Category::Parse, "{input:?}");
        assert_eq!(error.limit(), None, "{input:?}");
        assert!(error.path().is_none(), "{input:?}");
        assert!(error.version().is_none(), "{input:?}");
        assert!(error.entries().is_empty(), "{input:?}");
        assert!(!error.entries_incomplete(), "{input:?}");
        assert_eq!(
            error.message(),
            format!("{problem}: byte {offset}, location {location}"),
            "{input:?}"
        );
    }

    /// Checks the documented shape and full message of the depth error
    /// (PRS-010.02 and decision 7).
    fn assert_depth_failure(input: &[u8], offset: usize, location: &str) {
        let error = parse_error_of(input);
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.limit(), Some(MAX_DEPTH_LIMIT));
        assert!(error.path().is_none());
        assert!(error.version().is_none());
        assert!(error.entries().is_empty());
        assert!(!error.entries_incomplete());
        assert_eq!(
            error.message(),
            format!("{}: byte {offset}, location {location}", depth_problem())
        );
    }

    /// Reads `null`, both booleans, a number and a string, with each kind of
    /// JSON white space around them.
    #[test]
    fn reads_each_scalar() {
        assert!(matches!(
            read(b" \t\r\n null \n").expect("null reads"),
            Value::Null
        ));

        match read(b"\ttrue\r").expect("true reads") {
            Value::Bool(value) => assert!(value),
            other => panic!("expected a boolean, got {other:?}"),
        }
        match read(b"\nfalse \t").expect("false reads") {
            Value::Bool(value) => assert!(!value),
            other => panic!("expected a boolean, got {other:?}"),
        }

        match read(b" \t-12.5e2\r\n").expect("number reads") {
            Value::Number(text) => assert_eq!(text, "-12.5e2"),
            other => panic!("expected a number, got {other:?}"),
        }

        match read(b"\n\"text\"\r").expect("string reads") {
            Value::String(text) => assert_eq!(text, "text"),
            other => panic!("expected a string, got {other:?}"),
        }
    }

    /// An object keeps its members in document order.
    #[test]
    fn keeps_member_order() {
        let value = read(br#"{"b":1,"a":2}"#).expect("object reads");
        match &value {
            Value::Object(members) => {
                let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
                assert_eq!(names, ["b", "a"]);
                match &members[0].1 {
                    Value::Number(text) => assert_eq!(text, "1"),
                    other => panic!("expected a number, got {other:?}"),
                }
            }
            other => panic!("expected an object, got {other:?}"),
        }
    }

    /// The reader keeps the text of a number exactly as the input gives it.
    #[test]
    fn keeps_number_text() {
        for text in ["1.0", "-0", "1E+2", "0.5e-3", "12345678901234567890123"] {
            match read(text.as_bytes()).expect("number reads") {
                Value::Number(actual) => assert_eq!(actual, text),
                other => panic!("expected a number, got {other:?}"),
            }
        }
    }

    /// Each number outside the JSON number grammar is a parse error.
    #[test]
    fn rejects_numbers_outside_the_grammar() {
        for input in [
            &b"01"[..],
            &b"-01"[..],
            &b"-"[..],
            &b"1."[..],
            &b".5"[..],
            &b"+1"[..],
            &b"1e"[..],
            &b"1e+"[..],
            &b"0x1"[..],
            &b"NaN"[..],
            &b"Infinity"[..],
        ] {
            let error = parse_error_of(input);
            assert_eq!(error.category(), Category::Parse, "{input:?}");
            assert_eq!(error.limit(), None, "{input:?}");
        }
    }

    /// Input that is not one JSON value is a parse error.
    #[test]
    fn rejects_invalid_json() {
        for input in [
            &b""[..],
            &b"{"[..],
            &b"[1,]"[..],
            &b"{\"a\":1,}"[..],
            &b"{\"a\" 1}"[..],
            &b"{1:2}"[..],
            &b"tru"[..],
            &b"'a'"[..],
            &b"\"a"[..],
            &b"[1 2]"[..],
        ] {
            let error = parse_error_of(input);
            assert_eq!(error.category(), Category::Parse, "{input:?}");
        }
    }

    /// Data after the root value and white space is `trailing data`.
    #[test]
    fn rejects_trailing_data() {
        for input in [&b"{} {}"[..], &b"1 2"[..], &b"{}x"[..]] {
            let error = parse_error_of(input);
            assert!(
                error.message().starts_with(TRAILING_DATA),
                "{}: {input:?}",
                error.message()
            );
        }
        match read(b"{} \n").expect("white space after the root reads") {
            Value::Object(members) => assert!(members.is_empty()),
            other => panic!("expected an object, got {other:?}"),
        }
    }

    /// A byte order mark is not JSON white space, so it is an unexpected
    /// character at byte 0.
    #[test]
    fn rejects_a_byte_order_mark() {
        let error = parse_error_of(b"\xEF\xBB\xBF{}");
        assert_eq!(
            error.message(),
            format!("{UNEXPECTED_CHARACTER}: byte 0, location $")
        );
    }

    /// Invalid UTF-8 is a parse error at the first invalid byte, with no
    /// lower-level source error (PRS-001.03).
    #[test]
    fn rejects_invalid_utf8() {
        let error = parse_error_of(&[b'"', 0xFF, b'"']);
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.message(), "input is not valid UTF-8: byte 1");
        assert!(std::error::Error::source(&error).is_none());
    }

    /// A raw control character and an escape outside the grammar are parse
    /// errors at their own bytes.
    #[test]
    fn rejects_control_characters_and_invalid_escapes() {
        let control = parse_error_of(b"\"\x01\"");
        assert!(
            control.message().starts_with(CONTROL_CHARACTER),
            "{}",
            control.message()
        );
        for input in [
            &b"\"\x01\""[..],
            &br#""\x""#[..],
            &br#""\u12""#[..],
            &br#""\u12G4""#[..],
        ] {
            let error = parse_error_of(input);
            assert_eq!(error.category(), Category::Parse, "{input:?}");
        }
        for input in [&br#""\x""#[..], &br#""\u12""#[..], &br#""\u12G4""#[..]] {
            let error = parse_error_of(input);
            assert!(
                error.message().starts_with(INVALID_ESCAPE),
                "{}: {input:?}",
                error.message()
            );
        }
    }

    /// PRS-020.01: two members with the same name are a duplicate key, and the
    /// location is the second member.
    #[test]
    fn rejects_a_duplicate_key() {
        let error = parse_error_of(br#"{"name":1,"name":2}"#);
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.limit(), None);
        assert_eq!(
            error.message(),
            format!("{DUPLICATE_KEY}: byte 10, location $['name']")
        );
    }

    /// PRS-020.02: names compare after the JSON escapes are decoded.
    #[test]
    fn rejects_a_duplicate_key_after_an_escape() {
        let error = parse_error_of(br#"{"name":1,"\u006eame":2}"#);
        assert_eq!(error.category(), Category::Parse);
        assert!(
            error.message().starts_with(DUPLICATE_KEY),
            "{}",
            error.message()
        );
        assert!(
            error.message().ends_with("location $['name']"),
            "{}",
            error.message()
        );
    }

    /// An object with more than 8 members uses the hash-set path of the
    /// duplicate check.
    #[test]
    fn duplicate_key_in_a_large_object() {
        let mut input = String::from("{");
        for index in 0..100 {
            input.push_str(&format!("\"k{index}\":0,"));
        }
        input.push_str("\"k0\":0}");
        let error = parse_error_of(input.as_bytes());
        assert_eq!(error.category(), Category::Parse);
        assert!(
            error.message().starts_with(DUPLICATE_KEY),
            "{}",
            error.message()
        );
        assert!(
            error.message().ends_with("location $['k0']"),
            "{}",
            error.message()
        );
    }

    /// The same name in two objects, and names that differ in case, are not
    /// duplicates.
    #[test]
    fn same_key_in_two_objects_reads() {
        let value = read(br#"[{"a":1},{"a":2}]"#).expect("two objects read");
        match &value {
            Value::Array(items) => {
                assert_eq!(items.len(), 2);
                for item in items {
                    match item {
                        Value::Object(members) => {
                            assert_eq!(members.len(), 1);
                            assert_eq!(members[0].0, "a");
                        }
                        other => panic!("expected an object, got {other:?}"),
                    }
                }
            }
            other => panic!("expected an array, got {other:?}"),
        }

        let value = read(br#"{"a":1,"A":2}"#).expect("case-sensitive names read");
        match &value {
            Value::Object(members) => {
                let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
                assert_eq!(names, ["a", "A"]);
            }
            other => panic!("expected an object, got {other:?}"),
        }
    }

    /// PRS-023.01: a high surrogate without a low surrogate directly after it
    /// is a lone surrogate escape.
    #[test]
    fn rejects_a_lone_high_surrogate() {
        for input in [
            &br#""\ud800""#[..],
            &br#""\ud800x""#[..],
            &br#""\ud800\u0041""#[..],
            &br#""\ud800\ud800""#[..],
        ] {
            let error = parse_error_of(input);
            assert_eq!(error.category(), Category::Parse, "{input:?}");
            assert!(
                error.message().starts_with(LONE_SURROGATE),
                "{}: {input:?}",
                error.message()
            );
        }
    }

    /// PRS-023.02: a low surrogate that is not the second half of a pair is a
    /// lone surrogate escape.
    #[test]
    fn rejects_a_lone_low_surrogate() {
        for input in [&br#""\udc00""#[..], &br#""a\udc00""#[..]] {
            let error = parse_error_of(input);
            assert_eq!(error.category(), Category::Parse, "{input:?}");
            assert!(
                error.message().starts_with(LONE_SURROGATE),
                "{}: {input:?}",
                error.message()
            );
        }
    }

    /// PRS-023.03: a surrogate pair is one character, with either hex case.
    #[test]
    fn reads_a_surrogate_pair() {
        for input in [&br#""\ud83d\ude00""#[..], &br#""\uD83D\uDE00""#[..]] {
            match read(input).expect("surrogate pair reads") {
                Value::String(text) => {
                    assert_eq!(text, "\u{1F600}");
                    assert_eq!(text.chars().count(), 1);
                }
                other => panic!("expected a string, got {other:?}"),
            }
        }
    }

    /// A depth of exactly `MAX_DEPTH` reads, for arrays and for alternating
    /// objects and arrays.
    #[test]
    fn depth_at_the_limit_reads() {
        let arrays = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(read(arrays.as_bytes()).is_ok());

        let mut alternating = String::new();
        for _ in 0..MAX_DEPTH / 2 {
            alternating.push_str("{\"a\":[");
        }
        alternating.push('0');
        for _ in 0..MAX_DEPTH / 2 {
            alternating.push_str("]}");
        }
        assert!(read(alternating.as_bytes()).is_ok());
    }

    /// PRS-010.02: one level more than the limit is a parse error with the
    /// limit property, in the parse category.
    #[test]
    fn rejects_depth_over_the_limit() {
        let input = "[".repeat(MAX_DEPTH + 1);
        let error = parse_error_of(input.as_bytes());
        assert_eq!(error.category(), Category::Parse);
        assert_eq!(error.limit(), Some(MAX_DEPTH_LIMIT));
        assert!(
            error.message().starts_with(&depth_problem()),
            "{}",
            error.message()
        );
    }

    /// Each other error carries no limit property (ERR-010.02).
    #[test]
    fn other_errors_carry_no_limit() {
        let inputs: Vec<&[u8]> = vec![
            b"01",
            b"-01",
            b"-",
            b"1.",
            b".5",
            b"+1",
            b"1e",
            b"1e+",
            b"0x1",
            b"NaN",
            b"Infinity",
            b"",
            b"{",
            b"[1,]",
            b"{\"a\":1,}",
            b"{\"a\" 1}",
            b"{1:2}",
            b"tru",
            b"'a'",
            b"\"a",
            b"[1 2]",
            b"{} {}",
            b"1 2",
            b"{}x",
            b"\xEF\xBB\xBF{}",
            &[b'"', 0xFF, b'"'],
            b"\"\x01\"",
            br#""\x""#,
            br#""\u12""#,
            br#""\u12G4""#,
            br#"{"name":1,"name":2}"#,
            br#"{"name":1,"\u006eame":2}"#,
            br#""\ud800""#,
            br#""\ud800x""#,
            br#""\ud800\u0041""#,
            br#""\ud800\ud800""#,
            br#""\udc00""#,
            br#""a\udc00""#,
        ];
        for input in inputs {
            let error = parse_error_of(input);
            assert_eq!(error.limit(), None, "{input:?}");
        }
    }

    /// The message gives the byte offset of the problem and the location of
    /// the value that the reader reads.
    #[test]
    fn message_gives_offset_and_location() {
        let error = parse_error_of(br#"{"a":[1,tru]}"#);
        assert_eq!(
            error.message(),
            format!("{UNEXPECTED_CHARACTER}: byte 8, location $['a'][1]")
        );

        let error = parse_error_of(b"tru");
        assert_eq!(
            error.message(),
            format!("{UNEXPECTED_END}: byte 3, location $")
        );
    }

    /// The empty array and empty object success paths keep their types.
    #[test]
    fn reads_empty_containers() {
        match read(b" \t[ ]\r\n").expect("an empty array reads") {
            Value::Array(items) => assert!(items.is_empty()),
            other => panic!("expected an array, got {other:?}"),
        }
        match read(b"\n{\t}\r").expect("an empty object reads") {
            Value::Object(members) => assert!(members.is_empty()),
            other => panic!("expected an object, got {other:?}"),
        }
    }

    /// Each JSON escape decodes to its character, including the short escapes,
    /// the escaped solidus, and non-surrogate `\u` escapes.
    #[test]
    fn decodes_each_json_escape() {
        let input = br#""\"\\\/\b\f\n\r\t\u0041\u00e9\u0000\u001f""#;
        match read(input).expect("all JSON escapes read") {
            Value::String(text) => {
                assert_eq!(text, "\"\\/\u{0008}\u{000C}\n\r\tAé\u{0000}\u{001F}")
            }
            other => panic!("expected a string, got {other:?}"),
        }
    }

    /// Each malformed structure gives its documented problem, byte offset and
    /// location. This covers the array, object, colon and literal branches of
    /// the state machine.
    #[test]
    fn malformed_structures_report_offset_and_location() {
        for (input, offset, location) in [
            (&b"[1,]"[..], 3, "$[1]"),
            (&b"{\"a\":1,}"[..], 7, "$"),
            (&b"{\"a\" 1}"[..], 5, "$['a']"),
            (&b"{1:2}"[..], 1, "$"),
            (&b"'a'"[..], 0, "$"),
            (&b"[1 2]"[..], 3, "$[1]"),
            (&b"trux"[..], 0, "$"),
            (&b"{\"a\":1 \"b\":2}"[..], 7, "$"),
        ] {
            assert_parse_failure(input, UNEXPECTED_CHARACTER, offset, location);
        }
    }

    /// Each input outside the number grammar gives the problem that the reader
    /// can identify at its first token: `invalid number`, `unexpected
    /// character`, or trailing data after a valid prefix.
    #[test]
    fn number_errors_report_offset_and_location() {
        for input in [
            &b"01"[..],
            &b"-01"[..],
            &b"-"[..],
            &b"1."[..],
            &b"1e"[..],
            &b"1e+"[..],
        ] {
            assert_parse_failure(input, INVALID_NUMBER, 0, "$");
        }
        for input in [&b".5"[..], &b"+1"[..], &b"NaN"[..], &b"Infinity"[..]] {
            assert_parse_failure(input, UNEXPECTED_CHARACTER, 0, "$");
        }
        assert_parse_failure(b"0x1", TRAILING_DATA, 1, "$");
    }

    /// A control character, invalid escape or lone surrogate in a string gives
    /// its exact byte offset and value location.
    #[test]
    fn string_errors_report_offset_and_location() {
        assert_parse_failure(b"\"\x01\"", CONTROL_CHARACTER, 1, "$");
        assert_parse_failure(br#""\x""#, INVALID_ESCAPE, 1, "$");
        assert_parse_failure(br#""\u12G4""#, INVALID_ESCAPE, 1, "$");
        assert_parse_failure(br#""\ud800x""#, LONE_SURROGATE, 1, "$");
        assert_parse_failure(br#""a\udc00""#, LONE_SURROGATE, 2, "$");
        assert_parse_failure(br#"{"a":"\x"}"#, INVALID_ESCAPE, 6, "$['a']");
    }

    /// A failure in a member name has the location of the object that holds
    /// the name, not the location of the member value.
    #[test]
    fn member_name_errors_use_object_location() {
        assert_parse_failure(b"{\"a\x01b\":0}", CONTROL_CHARACTER, 3, "$");
        assert_parse_failure(br#"{"a\xb":0}"#, INVALID_ESCAPE, 3, "$");
        assert_parse_failure(br#"{"\ud800":0}"#, LONE_SURROGATE, 2, "$");
        assert_parse_failure(br#"{"\udc00":0}"#, LONE_SURROGATE, 2, "$");
        assert_parse_failure(
            b"{\"outer\":{\"bad\x01\":0}}",
            CONTROL_CHARACTER,
            14,
            "$['outer']",
        );
    }

    /// The end of input during a string, a `\u` escape or a member value gives
    /// `unexpected end of input` at the input length and at the value being
    /// read.
    #[test]
    fn truncated_strings_and_hex_escapes_report_end() {
        assert_parse_failure(b"", UNEXPECTED_END, 0, "$");
        assert_parse_failure(b"\"\\u12", UNEXPECTED_END, 5, "$");
        assert_parse_failure(b"\"\\u123", UNEXPECTED_END, 6, "$");
        assert_parse_failure(b"\"\\u1234", UNEXPECTED_END, 7, "$");
        assert_parse_failure(b"\"abc\\", UNEXPECTED_END, 5, "$");
        assert_parse_failure(b"{\"a\":\"\\u12", UNEXPECTED_END, 10, "$['a']");
    }

    /// One level over the limit gives the byte of the opening bracket or brace
    /// and the location of the value that it would open, for both arrays and
    /// objects.
    #[test]
    fn depth_errors_report_offset_and_location() {
        let arrays = "[".repeat(MAX_DEPTH + 1);
        let array_location = format!("${}", "[0]".repeat(MAX_DEPTH));
        assert_depth_failure(arrays.as_bytes(), MAX_DEPTH, &array_location);

        let objects = "{\"a\":".repeat(MAX_DEPTH + 1);
        let object_location = format!("${}", "['a']".repeat(MAX_DEPTH));
        assert_depth_failure(
            objects.as_bytes(),
            "{\"a\":".len() * MAX_DEPTH,
            &object_location,
        );
    }

    /// A duplicate in a nested object gives the byte of the second opening
    /// quote and the path of the second member.
    #[test]
    fn nested_duplicate_key_reports_its_location() {
        assert_parse_failure(
            br#"{"outer":{"name":1,"name":2}}"#,
            DUPLICATE_KEY,
            19,
            "$['outer']['name']",
        );
        assert_parse_failure(
            br#"{"outer":{"name":1,"\u006eame":2}}"#,
            DUPLICATE_KEY,
            19,
            "$['outer']['name']",
        );
    }
}
