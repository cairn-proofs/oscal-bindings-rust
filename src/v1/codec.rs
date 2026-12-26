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

//! The crate-private decoder and encoder of the generated typed model.
//!
//! The caller of [`decode`] first checks a JSON tree with
//! [`crate::v1::schema::check`]. The generated implementations in
//! `v1::model::codec` then build the model without a second mapping through
//! an untyped value. The encoder writes compact OSCAL JSON, keeps the text of
//! each number and datetime, and uses one [`Writer`] for both the text and the
//! byte entry functions.
//!
//! A decode failure is a parse error whose message starts with [`INTERNAL`].
//! Such a failure after a successful schema check is a defect of this crate.
//! The decoder returns an error instead of a panic, also for a tree that the
//! schema check would reject.

use crate::v1::json::canonical::write_escaped;
use crate::v1::json::{Location, Step, Value};
use crate::v1::{Category, Error};

#[cfg(test)]
mod tests;

/// The prefix of each internal decode failure.
pub(crate) const INTERNAL: &str = "internal error: the tree does not decode into the model";

/// Builds one model value from a JSON tree that the schema check accepted.
///
/// `at` is the location of `value`. A decoder pushes a step before it decodes
/// a child and pops the step after a successful decode. An error carries the
/// location of the value that cannot be mapped.
pub(crate) trait Decode: Sized {
    /// Decodes `value` at `at`, or returns the internal parse error of the
    /// first value that the model cannot hold.
    fn decode<'a>(value: &'a Value, at: &mut Location<'a>) -> Result<Self, Error>;
}

/// Writes one model value as OSCAL JSON.
pub(crate) trait Encode {
    /// Writes the complete JSON value of `self` to `out`.
    fn encode(&self, out: &mut Writer);
}

/// Decodes `tree` into `T` from the root location.
///
/// The caller must have accepted `tree` with `schema::check`. This function
/// does not repeat that check. A tree that the check would reject can still
/// return an error here, and it never causes a panic.
pub(crate) fn decode<T: Decode>(tree: &Value) -> Result<T, Error> {
    T::decode(tree, &mut Location::root())
}

/// Encodes `value` as compact OSCAL JSON text.
///
/// The member order is the model field order, which is the property order of
/// the vendored schema. The output has no whitespace, omits absent optional
/// members and empty arrays, and never writes `null`.
pub(crate) fn encode_text<T: Encode>(value: &T) -> String {
    let mut out = Writer::default();
    value.encode(&mut out);
    out.output
}

/// Encodes `value` as the bytes of [`encode_text`].
///
/// Both entry functions use the same writer, so no path can write another key
/// or another member order.
pub(crate) fn encode_bytes<T: Encode>(value: &T) -> Vec<u8> {
    encode_text(value).into_bytes()
}

/// Returns the internal parse error with `reason` and the location `at`.
pub(crate) fn error(reason: impl Into<String>, at: &Location<'_>) -> Error {
    Error::new(
        Category::Parse,
        format!("{INTERNAL}: {}, location {at}", reason.into()),
    )
}

/// Returns the members of an object value.
///
/// A non-object value gives `the value is not an object` at `at`.
pub(crate) fn object<'a>(
    value: &'a Value,
    at: &Location<'a>,
) -> Result<&'a [(String, Value)], Error> {
    match value {
        Value::Object(members) => Ok(members),
        _ => Err(error("the value is not an object", at)),
    }
}

/// Decodes one member into an empty field slot.
///
/// A second value for one slot gives `the member appears twice`. The caller
/// holds `at` at the member value.
pub(crate) fn member<'a, T: Decode>(
    slot: &mut Option<T>,
    value: &'a Value,
    at: &mut Location<'a>,
) -> Result<(), Error> {
    if slot.is_some() {
        return Err(error("the member appears twice", at));
    }
    *slot = Some(T::decode(value, at)?);
    Ok(())
}

/// Decodes one array member into an empty field slot.
///
/// This is the array form of [`member`]. A second value for one slot gives
/// `the member appears twice`, and a non-array value gives
/// `the value is not an array`.
pub(crate) fn member_array<'a, T: Decode>(
    slot: &mut Option<Vec<T>>,
    value: &'a Value,
    at: &mut Location<'a>,
) -> Result<(), Error> {
    if slot.is_some() {
        return Err(error("the member appears twice", at));
    }
    *slot = Some(array(value, at)?);
    Ok(())
}

/// Takes the decoded items of an array field, or an empty vector when the
/// member is absent.
///
/// The function uses `mem::take` because the decoder builds each field slot
/// once. It has no panic path.
pub(crate) fn array_field<T>(slot: &mut Option<Vec<T>>) -> Vec<T> {
    std::mem::take(slot).map_or_else(Vec::new, core::convert::identity)
}

/// Takes a required field from its slot.
///
/// An empty slot gives `the required member \`<key>\` is absent` at the
/// location of the object that the caller passes as `at`.
pub(crate) fn required<T>(slot: Option<T>, key: &str, at: &Location<'_>) -> Result<T, Error> {
    slot.ok_or_else(|| error(format!("the required member `{key}` is absent"), at))
}

/// Decodes an array value into a vector.
///
/// A non-array value gives `the value is not an array` at `at`. Each item
/// decodes at its own index. The helper does not reject an empty array.
pub(crate) fn array<'a, T: Decode>(
    value: &'a Value,
    at: &mut Location<'a>,
) -> Result<Vec<T>, Error> {
    let Value::Array(items) = value else {
        return Err(error("the value is not an array", at));
    };
    let mut decoded = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        at.push(Step::Index(index));
        let item = T::decode(item, at);
        at.pop();
        decoded.push(item?);
    }
    Ok(decoded)
}

/// Returns the text of a string value.
///
/// A non-string value gives `the value is not a string` at `at`.
pub(crate) fn string<'a>(value: &'a Value, at: &Location<'a>) -> Result<&'a str, Error> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(error("the value is not a string", at)),
    }
}

/// Returns the text of a number value.
///
/// A non-number value gives `the value is not a number` at `at`. The text is
/// exactly the text that the JSON reader kept.
pub(crate) fn number<'a>(value: &'a Value, at: &Location<'a>) -> Result<&'a str, Error> {
    match value {
        Value::Number(text) => Ok(text),
        _ => Err(error("the value is not a number", at)),
    }
}

impl Decode for bool {
    /// Decodes a JSON boolean, or returns `the value is not a boolean`.
    fn decode<'a>(value: &'a Value, at: &mut Location<'a>) -> Result<Self, Error> {
        match value {
            Value::Bool(value) => Ok(*value),
            _ => Err(error("the value is not a boolean", at)),
        }
    }
}

impl Encode for bool {
    /// Writes the JSON literal `true` or `false`.
    fn encode(&self, out: &mut Writer) {
        out.boolean(*self);
    }
}

/// The one writer of compact OSCAL JSON.
///
/// The writer writes no whitespace. Its output is complete only after the
/// top-level value has been encoded. The writer cannot fail.
#[derive(Default)]
pub(crate) struct Writer {
    /// The encoded output, in the order in which the model writes it.
    output: String,
}

impl Writer {
    /// Writes `text` as a JSON string with the RFC 8785 escapes.
    pub(crate) fn string(&mut self, text: &str) {
        write_escaped(&mut self.output, text);
    }

    /// Writes a number from the text that a checked scalar keeps.
    ///
    /// The caller supplies only text that the JSON number grammar accepts.
    pub(crate) fn number(&mut self, text: &str) {
        self.output.push_str(text);
    }

    /// Writes `true` or `false`.
    pub(crate) fn boolean(&mut self, value: bool) {
        self.output.push_str(if value { "true" } else { "false" });
    }

    /// Starts an object and returns its member writer.
    pub(crate) fn object(&mut self) -> Object<'_> {
        self.output.push('{');
        Object {
            out: self,
            first: true,
        }
    }

    /// Writes `items` as a JSON array, also when `items` is empty.
    ///
    /// The array writer of an object uses this method only after it has
    /// written the member name, and the single-or-many encoder uses it for
    /// the form that holds an array.
    pub(crate) fn array<T: Encode>(&mut self, items: &[T]) {
        self.output.push('[');
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.output.push(',');
            }
            item.encode(self);
        }
        self.output.push(']');
    }
}

/// The member writer of one open object.
///
/// An `Object` borrows its [`Writer`] until [`Object::end`] writes the closing
/// brace. It writes a comma before each member after the first.
pub(crate) struct Object<'a> {
    /// The writer that holds the output.
    out: &'a mut Writer,
    /// Whether no member has been written yet.
    first: bool,
}

impl Object<'_> {
    /// Writes the member name and the colon before a value.
    fn prefix(&mut self, key: &str) {
        if !self.first {
            self.out.output.push(',');
        }
        self.first = false;
        self.out.string(key);
        self.out.output.push(':');
    }

    /// Writes one required member and its value.
    pub(crate) fn required<T: Encode>(&mut self, key: &str, value: &T) {
        self.prefix(key);
        value.encode(self.out);
    }

    /// Writes one optional member when it is present.
    ///
    /// `None` writes nothing, so an absent member never becomes `null`.
    pub(crate) fn optional<T: Encode>(&mut self, key: &str, value: &Option<T>) {
        if let Some(value) = value {
            self.required(key, value);
        }
    }

    /// Writes one array member when it has at least one item.
    ///
    /// An empty slice writes nothing, so an empty array never appears in the
    /// output.
    pub(crate) fn array<T: Encode>(&mut self, key: &str, values: &[T]) {
        if values.is_empty() {
            return;
        }
        self.prefix(key);
        self.out.array(values);
    }

    /// Writes the closing brace and ends this object.
    pub(crate) fn end(self) {
        self.out.output.push('}');
    }
}
