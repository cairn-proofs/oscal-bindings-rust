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

//! Builders of the back-matter `hash`, `rlink` and `resource` elements.
//!
//! Each builder collects raw strings for the scalar inputs, so validation
//! applies the same schema and datatype rules as [`validate_element`]. A
//! list of hashes or rlinks takes the model values that another builder
//! returned. A document identifier takes a [`DocumentIdInput`] because an
//! invalid raw item must reach [`ResourceBuilder::build`] before validation.
//!
//! A build validates the complete element and decodes it into the typed
//! model. Each error is a [`Category::Builder`] error. The entries of a
//! validation error locate the invalid input below `$[0]`.

use super::codec::{self, Decode, Encode};
use super::element;
use super::json::{self, Value};
use super::model::{BackMatterResource, BackMatterResourceRlink, Hash};
use super::schema;
use super::uuid::{self, BACK_MATTER_RESOURCE_NAMESPACE};
use super::{Category, Entry, Error};

/// The element-type name of a back-matter hash.
const HASH_ELEMENT_TYPE: &str = "hash";

/// The element-type name of an rlink of a back-matter resource.
const RLINK_ELEMENT_TYPE: &str = "back-matter-resource-rlink";

/// The element-type name of a back-matter resource.
const RESOURCE_ELEMENT_TYPE: &str = "back-matter-resource";

/// Builds a validated [`struct@Hash`] from a digest value and an optional algorithm.
///
/// `new` takes the digest text. [`HashBuilder::algorithm`] replaces the
/// algorithm, and the default is `SHA-256`. The builder accepts each
/// algorithm string that the schema accepts, including a name that OSCAL
/// does not list. Validation occurs in [`HashBuilder::build`], not in a
/// setter.
#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug)]
pub struct HashBuilder {
    /// The digest text to validate and decode.
    value: String,
    /// The algorithm text, or `None` to use `SHA-256`.
    algorithm: Option<String>,
}

impl HashBuilder {
    /// Starts a hash builder with the digest `value`.
    ///
    /// The value stays unvalidated until [`HashBuilder::build`] runs. The
    /// algorithm defaults to `SHA-256`.
    pub fn new(value: impl Into<String>) -> HashBuilder {
        HashBuilder {
            value: value.into(),
            algorithm: None,
        }
    }

    /// Sets the algorithm text and returns the builder.
    ///
    /// A second call replaces the first algorithm. The setter performs no
    /// validation.
    pub fn algorithm(mut self, algorithm: impl Into<String>) -> HashBuilder {
        self.algorithm = Some(algorithm.into());
        self
    }

    /// Builds and validates the hash.
    ///
    /// The result is a [`struct@Hash`] with the given value and the given algorithm,
    /// or `SHA-256` when the caller omitted the algorithm. A listed
    /// algorithm maps to its named variant. Any other schema-valid algorithm
    /// maps to `HashAlgorithm::Unlisted`.
    ///
    /// # Errors
    ///
    /// Returns [`Category::Builder`] when the schema or the constraint
    /// manifest rejects the element. The error message is
    /// `the hash element is not valid`, and its entries locate each invalid
    /// input. A read or decode failure also gives [`Category::Builder`] with
    /// no entry. That failure is a defect of the crate and is not
    /// recoverable.
    pub fn build(&self) -> Result<Hash, Error> {
        let algorithm = self.algorithm.as_deref().unwrap_or("SHA-256");
        let tree = Value::Object(vec![
            ("algorithm".to_owned(), Value::String(algorithm.to_owned())),
            ("value".to_owned(), Value::String(self.value.clone())),
        ]);
        finish(HASH_ELEMENT_TYPE, &tree)
    }
}

/// Builds a validated [`BackMatterResourceRlink`] from a reference and
/// optional metadata.
///
/// `new` takes the target reference. [`RlinkBuilder::media_type`] and
/// [`RlinkBuilder::hashes`] set the optional inputs. An input that the caller
/// omits is absent from the result. A hash list takes [`struct@Hash`] model values,
/// such as the result of [`HashBuilder::build`].
#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug)]
pub struct RlinkBuilder {
    /// The target reference text to validate and decode.
    href: String,
    /// The optional media type text.
    media_type: Option<String>,
    /// The optional hash list, including an explicitly empty list.
    hashes: Option<Vec<Hash>>,
}

impl RlinkBuilder {
    /// Starts an rlink builder with the target reference `href`.
    ///
    /// The reference stays unvalidated until [`RlinkBuilder::build`] runs.
    /// The media type and hashes start absent.
    pub fn new(href: impl Into<String>) -> RlinkBuilder {
        RlinkBuilder {
            href: href.into(),
            media_type: None,
            hashes: None,
        }
    }

    /// Sets the media type and returns the builder.
    ///
    /// A second call replaces the first media type. The setter performs no
    /// validation.
    pub fn media_type(mut self, media_type: impl Into<String>) -> RlinkBuilder {
        self.media_type = Some(media_type.into());
        self
    }

    /// Sets the hash list and returns the builder.
    ///
    /// A second call replaces the first list. An empty iterator stores an
    /// empty list, which [`RlinkBuilder::build`] rejects. The setter performs
    /// no validation.
    pub fn hashes(mut self, hashes: impl IntoIterator<Item = Hash>) -> RlinkBuilder {
        self.hashes = Some(hashes.into_iter().collect());
        self
    }

    /// Builds and validates the rlink.
    ///
    /// The result is a [`BackMatterResourceRlink`] with the reference and
    /// each input that the caller supplied. An omitted optional input is
    /// absent from the result.
    ///
    /// # Errors
    ///
    /// Returns [`Category::Builder`] when the schema or the constraint
    /// manifest rejects the element. The error message is
    /// `the back-matter-resource-rlink element is not valid`, and its entries
    /// locate each invalid input. A read or decode failure also gives
    /// [`Category::Builder`] with no entry. That failure is a defect of the
    /// crate and is not recoverable.
    pub fn build(&self) -> Result<BackMatterResourceRlink, Error> {
        let mut members = vec![("href".to_owned(), Value::String(self.href.clone()))];
        if let Some(media_type) = &self.media_type {
            members.push(("media-type".to_owned(), Value::String(media_type.clone())));
        }
        if let Some(hashes) = &self.hashes {
            let mut items = Vec::with_capacity(hashes.len());
            for hash in hashes {
                items.push(encoded_value(hash)?);
            }
            members.push(("hashes".to_owned(), Value::Array(items)));
        }
        finish(RLINK_ELEMENT_TYPE, &Value::Object(members))
    }
}

/// Builds a validated [`BackMatterResource`] from optional resource inputs.
///
/// [`ResourceBuilder::title`], [`ResourceBuilder::description`],
/// [`ResourceBuilder::rlinks`], [`ResourceBuilder::identifier`],
/// [`ResourceBuilder::key`] and [`ResourceBuilder::document_ids`] set the
/// inputs. An omitted input is absent from the result. An rlink list takes
/// [`BackMatterResourceRlink`] model values, such as the result of
/// [`RlinkBuilder::build`].
///
/// A resource has an identifier in one of three forms. An explicit
/// identifier supplies it directly. A key derives a UUID version 5 from the
/// key. With neither input, each call of [`ResourceBuilder::build`]
/// generates a fresh UUID version 4. A key and an identifier cannot occur
/// together, and a key cannot be empty.
#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug, Default)]
pub struct ResourceBuilder {
    /// The optional title text.
    title: Option<String>,
    /// The optional description text.
    description: Option<String>,
    /// The optional rlink list, including an explicitly empty list.
    rlinks: Option<Vec<BackMatterResourceRlink>>,
    /// The optional explicit UUID text.
    identifier: Option<String>,
    /// The optional key that derives the UUID.
    key: Option<String>,
    /// The optional document identifier list, including an explicitly empty
    /// list.
    document_ids: Option<Vec<DocumentIdInput>>,
}

impl ResourceBuilder {
    /// Starts an empty resource builder.
    ///
    /// Each optional input starts absent. [`ResourceBuilder::build`]
    /// generates a fresh UUID version 4 when the caller supplies neither an
    /// identifier nor a key.
    pub fn new() -> ResourceBuilder {
        ResourceBuilder::default()
    }

    /// Sets the title and returns the builder.
    ///
    /// A second call replaces the first title. The setter performs no
    /// validation.
    pub fn title(mut self, title: impl Into<String>) -> ResourceBuilder {
        self.title = Some(title.into());
        self
    }

    /// Sets the description and returns the builder.
    ///
    /// A second call replaces the first description. The setter performs no
    /// validation.
    pub fn description(mut self, description: impl Into<String>) -> ResourceBuilder {
        self.description = Some(description.into());
        self
    }

    /// Sets the rlink list and returns the builder.
    ///
    /// A second call replaces the first list. An empty iterator stores an
    /// empty list, which [`ResourceBuilder::build`] rejects. The setter
    /// performs no validation.
    pub fn rlinks(
        mut self,
        rlinks: impl IntoIterator<Item = BackMatterResourceRlink>,
    ) -> ResourceBuilder {
        self.rlinks = Some(rlinks.into_iter().collect());
        self
    }

    /// Sets the explicit resource identifier and returns the builder.
    ///
    /// A second call replaces the first identifier. The setter performs no
    /// validation. An identifier together with a key is an error of
    /// [`ResourceBuilder::build`].
    pub fn identifier(mut self, identifier: impl Into<String>) -> ResourceBuilder {
        self.identifier = Some(identifier.into());
        self
    }

    /// Sets the key that derives the resource identifier and returns the
    /// builder.
    ///
    /// A second call replaces the first key. The setter performs no
    /// validation. An empty key, or a key together with an identifier, is an
    /// error of [`ResourceBuilder::build`].
    pub fn key(mut self, key: impl Into<String>) -> ResourceBuilder {
        self.key = Some(key.into());
        self
    }

    /// Sets the document identifier list and returns the builder.
    ///
    /// A second call replaces the first list. An empty iterator stores an
    /// empty list, which [`ResourceBuilder::build`] rejects. The setter
    /// performs no validation.
    pub fn document_ids(
        mut self,
        document_ids: impl IntoIterator<Item = DocumentIdInput>,
    ) -> ResourceBuilder {
        self.document_ids = Some(document_ids.into_iter().collect());
        self
    }

    /// Builds and validates the resource.
    ///
    /// The result is a [`BackMatterResource`] with the identifier and each
    /// input that the caller supplied. An omitted optional input is absent
    /// from the result. A key gives the UUID version 5 of the key in the
    /// namespace `3942257f-e1cf-5e06-9c6f-eeb97ecabe77`. Without a key or an
    /// identifier, each call generates a fresh UUID version 4.
    ///
    /// # Errors
    ///
    /// Each error is in [`Category::Builder`]. The first error follows this
    /// order:
    ///
    /// 1. A key with an identifier gives
    ///    `the resource has a key and an identifier` and no entry.
    /// 2. An empty key gives `the key of the resource is empty` and no
    ///    entry.
    /// 3. A schema or constraint failure gives
    ///    `the back-matter-resource element is not valid` and one entry for
    ///    each failure.
    /// 4. An operating-system random-source failure gives
    ///    `the operating system gives no random bytes for the resource
    ///    identifier: <getrandom error>` and no entry.
    /// 5. A read or decode failure gives the reader or decoder message and no
    ///    entry. A decoder failure is a defect of the crate and is not
    ///    recoverable.
    pub fn build(&self) -> Result<BackMatterResource, Error> {
        let identifier = self.identifier_source();
        let uuid = match identifier {
            Identifier::Explicit(identifier) => identifier,
            Identifier::Derived(uuid) | Identifier::Generated(uuid) => uuid,
            Identifier::Invalid => {
                return Err(Error::new(
                    Category::Builder,
                    "the resource has a key and an identifier",
                ));
            }
            Identifier::EmptyKey => {
                return Err(Error::new(
                    Category::Builder,
                    "the key of the resource is empty",
                ));
            }
            Identifier::Random(error) => {
                return Err(Error::new(
                    Category::Builder,
                    format!(
                        "the operating system gives no random bytes for the resource identifier: {error}"
                    ),
                ));
            }
        };
        let mut members = vec![("uuid".to_owned(), Value::String(uuid))];
        if let Some(title) = &self.title {
            members.push(("title".to_owned(), Value::String(title.clone())));
        }
        if let Some(description) = &self.description {
            members.push(("description".to_owned(), Value::String(description.clone())));
        }
        if let Some(document_ids) = &self.document_ids {
            let items = document_ids.iter().map(DocumentIdInput::value).collect();
            members.push(("document-ids".to_owned(), Value::Array(items)));
        }
        if let Some(rlinks) = &self.rlinks {
            let mut items = Vec::with_capacity(rlinks.len());
            for rlink in rlinks {
                items.push(encoded_value(rlink)?);
            }
            members.push(("rlinks".to_owned(), Value::Array(items)));
        }
        finish(RESOURCE_ELEMENT_TYPE, &Value::Object(members))
    }
}

impl ResourceBuilder {
    /// Selects the identifier source of one build.
    ///
    /// The caller has not changed the builder, so repeated builds without a
    /// key or an identifier each generate a new UUID.
    fn identifier_source(&self) -> Identifier {
        if self.key.is_some() && self.identifier.is_some() {
            return Identifier::Invalid;
        }
        if let Some(key) = &self.key {
            if key.is_empty() {
                return Identifier::EmptyKey;
            }
            return Identifier::Derived(
                uuid::Uuid::v5(BACK_MATTER_RESOURCE_NAMESPACE, key).to_string(),
            );
        }
        if let Some(identifier) = &self.identifier {
            return Identifier::Explicit(identifier.clone());
        }
        let mut random = [0_u8; 16];
        if let Err(error) = getrandom::fill(&mut random) {
            return Identifier::Random(error.to_string());
        }
        Identifier::Generated(uuid::Uuid::v4(random).to_string())
    }
}

/// The identifier source of one resource build.
///
/// The invalid and error variants let [`ResourceBuilder::build`] return the
/// first error of decision 4 before it assembles the element.
enum Identifier {
    /// The caller supplied identifier text.
    Explicit(String),
    /// The UUID version 5 derived from the key.
    Derived(String),
    /// A fresh UUID version 4.
    Generated(String),
    /// Both a key and an identifier were supplied.
    Invalid,
    /// The supplied key is empty.
    EmptyKey,
    /// The operating system supplied no random bytes.
    Random(String),
}

/// Holds one raw document identifier for [`ResourceBuilder::document_ids`].
///
/// `new` takes the identifier text, and [`DocumentIdInput::scheme`] sets the
/// optional scheme. Both values stay unvalidated until
/// [`ResourceBuilder::build`] runs, so an invalid item produces the builder
/// validation error at its position in `document-ids`.
#[derive(Clone, Debug)]
pub struct DocumentIdInput {
    /// The raw identifier text.
    identifier: String,
    /// The optional scheme text.
    scheme: Option<String>,
}

impl DocumentIdInput {
    /// Starts a document identifier input with `identifier`.
    ///
    /// The scheme starts absent. The function performs no validation.
    pub fn new(identifier: impl Into<String>) -> DocumentIdInput {
        DocumentIdInput {
            identifier: identifier.into(),
            scheme: None,
        }
    }

    /// Sets the scheme and returns the document identifier input.
    ///
    /// A second call replaces the first scheme. The setter performs no
    /// validation.
    pub fn scheme(mut self, scheme: impl Into<String>) -> DocumentIdInput {
        self.scheme = Some(scheme.into());
        self
    }

    /// Makes the JSON object of the item in schema member order.
    fn value(&self) -> Value {
        let mut members = vec![(
            "identifier".to_owned(),
            Value::String(self.identifier.clone()),
        )];
        if let Some(scheme) = &self.scheme {
            members.push(("scheme".to_owned(), Value::String(scheme.clone())));
        }
        Value::Object(members)
    }
}

/// Encodes one model item and reads it back as a JSON tree.
///
/// The round trip makes the item part of the tree that the element check
/// sees. An item that came from a builder already passed its own check, but
/// the complete list can still fail a constraint. A read failure is a crate
/// defect, so it uses [`Category::Builder`] like each other builder error.
fn encoded_value<T: Encode>(value: &T) -> Result<Value, Error> {
    json::read(&codec::encode_bytes(value))
        .map_err(|error| Error::new(Category::Builder, error.message()))
}

/// Checks and decodes one complete builder element.
///
/// The three names are constants of this module and are members of the
/// vendored naming manifest. A schema failure suppresses the constraint
/// failures, and the returned error carries the entries at their `$[0]`
/// locations. A successful check is the precondition of [`codec::decode`].
fn finish<T: Decode>(type_name: &str, tree: &Value) -> Result<T, Error> {
    let element = schema::vendored()
        .element(type_name)
        .expect("names.json has the element type");
    let failures: Vec<Entry> = element::check(element, tree);
    if !failures.is_empty() {
        return Err(Error::new(
            Category::Builder,
            format!("the {type_name} element is not valid"),
        )
        .with_entries(failures));
    }
    codec::decode(tree).map_err(|error| Error::new(Category::Builder, error.message()))
}

#[cfg(test)]
mod tests;
