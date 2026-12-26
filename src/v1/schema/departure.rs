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

//! The departures of the requirement index of the contract.
//!
//! A schema check can reject a value that the vendored schema accepts, because
//! the contract adds a rule to that schema. The requirement index gives each
//! such rule a departure identifier. [`Departures`] reads the index once and
//! selects the first departure in identifier order for the rules that reject
//! one value.

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use super::REQUIREMENTS_JSON;
use super::number;
use crate::v1::json::{Value, read};

/// A malformed requirement index.
///
/// The reason names the item that fails when an item of the `requirements`
/// array fails. A malformed index builds no [`Departures`] value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IndexError {
    /// The description of the first malformed member.
    pub(crate) reason: String,
}

impl fmt::Display for IndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

/// The departure identifiers of each requirement of the contract index.
///
/// An unknown requirement has no departure. The value owns its strings, so a
/// caller can build it from a temporary tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Departures {
    /// The departure lists keyed by requirement identifier.
    by_requirement: HashMap<String, Vec<String>>,
}

impl Departures {
    /// Reads a requirement index of the form of `openspec/requirements.json`.
    ///
    /// The member `format` must be the number `1`, and `requirements` must be
    /// an array of objects with a unique string `id`. An optional `departures`
    /// member is an array of strings of the form `D-` and three ASCII digits.
    /// The reader ignores each other member. Each failure gives an
    /// [`IndexError`] with the item index when the failure is in an item.
    pub(crate) fn from_index(index: &Value) -> Result<Departures, IndexError> {
        let object = as_object(index).ok_or_else(|| IndexError {
            reason: "the requirement index is not an object".to_string(),
        })?;
        match member(object, "format") {
            Some(Value::Number(text))
                if number::is_integer(text)
                    && number::compare(text, "1") == std::cmp::Ordering::Equal => {}
            Some(_) => {
                return Err(IndexError {
                    reason: "the format of the requirement index is not 1".to_string(),
                });
            }
            None => {
                return Err(IndexError {
                    reason: "the requirement index has no format".to_string(),
                });
            }
        }
        let requirements = match member(object, "requirements") {
            Some(Value::Array(requirements)) => requirements,
            Some(_) => {
                return Err(IndexError {
                    reason: "the requirements member is not an array".to_string(),
                });
            }
            None => {
                return Err(IndexError {
                    reason: "the requirement index has no requirements member".to_string(),
                });
            }
        };

        let mut by_requirement = HashMap::new();
        for (position, item) in requirements.iter().enumerate() {
            let item_object = as_object(item).ok_or_else(|| IndexError {
                reason: format!("requirement item {position} is not an object"),
            })?;
            let id = match member(item_object, "id") {
                Some(Value::String(id)) => id,
                Some(_) => {
                    return Err(IndexError {
                        reason: format!("the id of requirement item {position} is not a string"),
                    });
                }
                None => {
                    return Err(IndexError {
                        reason: format!("requirement item {position} has no id"),
                    });
                }
            };
            if by_requirement.contains_key(id) {
                return Err(IndexError {
                    reason: format!("requirement item {position} repeats the id {id:?}"),
                });
            }
            let departures = match member(item_object, "departures") {
                None => Vec::new(),
                Some(Value::Array(departures)) => {
                    let mut result = Vec::with_capacity(departures.len());
                    for (departure_position, departure) in departures.iter().enumerate() {
                        match departure {
                            Value::String(departure) if is_departure(departure) => {
                                result.push(departure.clone());
                            }
                            Value::String(departure) => {
                                return Err(IndexError {
                                    reason: format!(
                                        "departure {departure_position} of requirement item {position} is not D- and three digits: {departure:?}"
                                    ),
                                });
                            }
                            _ => {
                                return Err(IndexError {
                                    reason: format!(
                                        "departure {departure_position} of requirement item {position} is not a string"
                                    ),
                                });
                            }
                        }
                    }
                    result
                }
                Some(_) => {
                    return Err(IndexError {
                        reason: format!(
                            "the departures of requirement item {position} are not an array"
                        ),
                    });
                }
            };
            by_requirement.insert(id.clone(), departures);
        }
        Ok(Departures { by_requirement })
    }

    /// Returns the first departure in byte order of the union of the
    /// `departures` of `requirements`.
    ///
    /// Each departure has three digits, so byte order is identifier order. An
    /// unknown requirement adds nothing, and an empty union gives `None`.
    pub(crate) fn first(&self, requirements: &[&str]) -> Option<&str> {
        let mut first: Option<&str> = None;
        for requirement in requirements {
            let Some(departures) = self.by_requirement.get(*requirement) else {
                continue;
            };
            for departure in departures {
                if first.is_none_or(|current| departure.as_str() < current) {
                    first = Some(departure);
                }
            }
        }
        first
    }

    /// Returns the process-wide index of the vendored requirement file.
    ///
    /// A read or parse failure is a defect of the binding or of the pin, so
    /// this function panics with the failure instead of returning an input
    /// error.
    pub(crate) fn vendored() -> &'static Departures {
        static VENDORED: LazyLock<Departures> = LazyLock::new(|| {
            let index = match read(REQUIREMENTS_JSON) {
                Ok(index) => index,
                Err(error) => panic!("the vendored requirement index reads: {error}"),
            };
            match Departures::from_index(&index) {
                Ok(departures) => departures,
                Err(error) => panic!("the vendored requirement index reads: {error}"),
            }
        });
        &VENDORED
    }
}

/// Returns the members of a JSON object, or `None` for another value.
fn as_object(value: &Value) -> Option<&[(String, Value)]> {
    match value {
        Value::Object(members) => Some(members),
        _ => None,
    }
}

/// Returns the first value of the member `name`.
///
/// The reader rejects duplicate member names, so one object holds at most one
/// member with a given name.
fn member<'a>(object: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    object
        .iter()
        .find_map(|(member, value)| (member == name).then_some(value))
}

/// Tells whether `value` has the departure form `D-` and three ASCII digits.
fn is_departure(value: &str) -> bool {
    value.strip_prefix("D-").is_some_and(|digits| {
        digits.len() == 3 && digits.bytes().all(|digit| digit.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::json::read;

    /// Reads one JSON value for a synthetic index.
    fn index(text: &str) -> Value {
        read(text.as_bytes()).expect("the synthetic index is JSON")
    }

    /// The first departure is the smallest identifier of the union of the
    /// named requirements.
    #[test]
    fn first_departure_in_id_order_of_the_union() {
        let index = index(
            r#"{"format":1,"requirements":[
                {"id":"A","departures":["D-903","D-904"]},
                {"id":"B","departures":["D-901"]}
            ]}"#,
        );
        let departures = Departures::from_index(&index).expect("the index reads");
        assert_eq!(departures.first(&["A", "B"]), Some("D-901"));
        assert_eq!(departures.first(&["A"]), Some("D-903"));
        assert_eq!(departures.first(&[]), None);
        assert_eq!(departures.first(&["C"]), None);
    }

    /// A requirement with no departures member adds no departure.
    #[test]
    fn requirement_without_departures_gives_none() {
        let index = index(r#"{"format":1,"requirements":[{"id":"A"}]}"#);
        let departures = Departures::from_index(&index).expect("the index reads");
        assert_eq!(departures.first(&["A"]), None);
    }

    /// Each malformed form gives an error and no index.
    #[test]
    fn malformed_index_is_an_error() {
        let cases = [
            r#"{"format":2,"requirements":[]}"#,
            r#"{"format":1,"requirements":[{"id":"A","departures":["X-001"]}]}"#,
            r#"{"format":1,"requirements":[{"id":"A","departures":["D-1"]}]}"#,
            r#"{"format":1,"requirements":[{"id":"A"},{"id":"A"}]}"#,
            r#"{"format":1,"requirements":[{"id":"A","departures":"D-001"}]}"#,
        ];
        for text in cases {
            let index = index(text);
            assert!(Departures::from_index(&index).is_err(), "{text}");
        }
    }

    /// Each malformed shape of a requirement index gives an error.
    #[test]
    fn malformed_index_shapes_are_errors() {
        let cases = [
            r#"[]"#,
            r#"{"requirements":[]}"#,
            r#"{"format":"1","requirements":[]}"#,
            r#"{"format":1}"#,
            r#"{"format":1,"requirements":{}}"#,
            r#"{"format":1,"requirements":[1]}"#,
            r#"{"format":1,"requirements":[{}]}"#,
            r#"{"format":1,"requirements":[{"id":1}]}"#,
            r#"{"format":1,"requirements":[{"id":"A","departures":[1]}]}"#,
            r#"{"format":1,"requirements":[{"id":"A","departures":["D-001x"]}]}"#,
        ];
        for text in cases {
            let index = index(text);
            assert!(Departures::from_index(&index).is_err(), "{text}");
        }

        let index = index(r#"{"format":1.0,"requirements":[],"ignored":{"x":1}}"#);
        assert!(Departures::from_index(&index).is_ok());
    }
}
