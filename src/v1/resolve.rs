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

//! The resolution of one import reference of an OSCAL document.
//!
//! [`resolve_import`] reads the target of an import only through the
//! [`Resolver`] of the caller. It resolves the `href` by RFC 3986, Section 5,
//! finds the resource of a fragment, checks the hashes of an `rlink`, parses
//! the target and checks its document type. The operation calls the resolver
//! only for an absolute URI with no fragment.

use sha2::Digest;

use super::datatype::{base64, uri};
use super::model::{
    BackMatter, BackMatterResource, BackMatterResourceRlink, HashAlgorithm, Import, OscalDocument,
};
use super::parse::{self, root_key};
use super::{Category, Error};

/// Reads the bytes at an absolute URI with no fragment (REF-001).
///
/// The operation gives the resolver only absolute URIs with no fragment.
/// A resolver reports a target that does not exist with
/// [`ResolverError::not_found`] and each other read failure with
/// [`ResolverError::read`]. A panic of the resolver unwinds through
/// [`resolve_import`].
///
/// The trait has a blanket implementation for each closure with the signature
/// `FnMut(&str) -> Result<Retrieved, ResolverError>`. A closure needs the
/// parameter annotation `|uri: &str|`.
pub trait Resolver {
    /// Reads the bytes at `uri` and returns them with their retrieval URI.
    fn resolve(&mut self, uri: &str) -> Result<Retrieved, ResolverError>;
}

impl<F> Resolver for F
where
    F: FnMut(&str) -> Result<Retrieved, ResolverError>,
{
    /// Calls the closure with `uri`.
    fn resolve(&mut self, uri: &str) -> Result<Retrieved, ResolverError> {
        self(uri)
    }
}

/// The bytes and the retrieval URI that a [`Resolver`] returns.
///
/// The retrieval URI is the URI that identifies the bytes after a redirect.
/// The operation checks it with the production `URI` of RFC 3986 before it
/// uses it as the base URI of the target.
#[derive(Clone, Debug)]
pub struct Retrieved {
    /// The bytes of the target.
    bytes: Vec<u8>,
    /// The URI that identifies the bytes.
    retrieval_uri: String,
}

impl Retrieved {
    /// Builds a result from the target bytes and their retrieval URI.
    pub fn new(bytes: impl Into<Vec<u8>>, retrieval_uri: impl Into<String>) -> Retrieved {
        Retrieved {
            bytes: bytes.into(),
            retrieval_uri: retrieval_uri.into(),
        }
    }
}

/// A failure that a [`Resolver`] reports (REF-001).
///
/// Only the not-found and read-error categories exist, so a resolver cannot
/// report another category. The operation names the category and the message
/// in the error that it returns.
#[derive(Clone, Debug)]
pub struct ResolverError {
    /// The category of the failure.
    category: Category,
    /// The text of the resolver.
    message: String,
}

impl ResolverError {
    /// Reports that the resolver cannot find the URI.
    pub fn not_found(message: impl Into<String>) -> ResolverError {
        ResolverError {
            category: Category::NotFound,
            message: message.into(),
        }
    }

    /// Reports that the resolver cannot read the URI.
    pub fn read(message: impl Into<String>) -> ResolverError {
        ResolverError {
            category: Category::Read,
            message: message.into(),
        }
    }
}

/// One import reference of a document (REF-010).
///
/// The index of a profile import and of a component-definition import is the
/// zero-based position in the import array. A reference that does not fit the
/// document gives [`Category::Access`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImportReference {
    /// `imports[index]` of a profile.
    Profile(usize),
    /// `import-profile` of a system security plan.
    SystemSecurityPlan,
    /// `import-ssp` of an assessment plan.
    AssessmentPlan,
    /// `import-ap` of assessment results.
    AssessmentResults,
    /// `import-ssp` of a plan of action and milestones.
    PlanOfActionAndMilestones,
    /// `import-component-definitions[index]` of a component definition.
    ComponentDefinition(usize),
}

/// The parsed target of one import reference and its base URI (REF-010).
///
/// The base URI is the retrieval URI for bytes from a resolver. For bytes of
/// a `base64` object, it is the base URI of the document that holds the
/// resource. It is `None` when that document has no base URI.
#[derive(Clone, Debug)]
pub struct ResolvedImport {
    /// The parsed target document.
    document: OscalDocument,
    /// The base URI of the target.
    base_uri: Option<String>,
}

impl ResolvedImport {
    /// Returns the parsed target document.
    pub fn document(&self) -> &OscalDocument {
        &self.document
    }

    /// Returns the base URI of the target, or `None` when it has none.
    pub fn base_uri(&self) -> Option<&str> {
        self.base_uri.as_deref()
    }

    /// Returns the parsed target document and drops the base URI.
    pub fn into_document(self) -> OscalDocument {
        self.document
    }
}

/// Resolves one import reference of `document` (REF-002 to REF-010, REF-013,
/// REF-014).
///
/// `reference` selects the import. `base_uri` is the base URI of `document`,
/// or `None`. `resolver` reads each target that the reference names.
///
/// The operation first checks `base_uri` with the production `URI` of RFC
/// 3986. An invalid base gives [`Category::Reference`] before any other step.
/// A reference that does not select an import of `document`, or a profile
/// import with no `href`, gives [`Category::Access`]. A relative `href` with
/// no base URI gives [`Category::Reference`]. A fragment with no resource
/// gives [`Category::NotFound`]. A resource with no candidate that this
/// binding can read gives [`Category::Reference`].
///
/// The resolver gets only absolute URIs with no fragment. A not-found error
/// of the resolver gives [`Category::NotFound`], and a read error gives
/// [`Category::Read`]. A retrieval URI that is not an absolute URI gives
/// [`Category::Read`]. An unsupported hash algorithm or a differing digest
/// gives [`Category::Integrity`]. A target that does not start with `{` after
/// a byte order mark and JSON whitespace gives [`Category::Parse`]. A parsed
/// target of another document type gives
/// [`Category::DocumentTypeMismatch`].
///
/// The operation makes no second read when the first candidate fails. For a
/// component-definition import, it searches the targets of earlier imports in
/// their order and resolves each earlier import at most once.
pub fn resolve_import<R: Resolver + ?Sized>(
    document: &OscalDocument,
    reference: ImportReference,
    base_uri: Option<&str>,
    resolver: &mut R,
) -> Result<ResolvedImport, Error> {
    let base = match base_uri {
        Some(text) => match uri::parse_uri(text) {
            Ok(base) => Some(base),
            Err(error) => {
                return Err(Error::new(
                    Category::Reference,
                    format!(
                        "the base URI is not an absolute URI: {text}: {} at byte {}",
                        error.reason, error.offset
                    ),
                ));
            }
        },
        None => None,
    };

    let mut cache = Vec::new();
    resolve_one(
        document,
        reference,
        base.as_ref(),
        base_uri,
        resolver,
        &mut cache,
    )
}

/// The `href` and the message name of one selected import.
struct Selected<'a> {
    /// The text of the `href`.
    href: &'a str,
    /// The name of the reference in error messages.
    text: String,
}

/// Selects the `href` of `reference` in `document`.
fn select(document: &OscalDocument, reference: ImportReference) -> Result<Selected<'_>, Error> {
    match reference {
        ImportReference::Profile(index) => match document {
            OscalDocument::Profile(wrapper) => {
                let imports = &wrapper.profile.imports;
                let Some(import) = imports.get(index) else {
                    return Err(access(format!(
                        "the profile has no import {index}: it has {} imports",
                        imports.len()
                    )));
                };
                let href = match import {
                    Import::IncludeAll(import) => import.href.as_ref(),
                    Import::IncludeControls(import) => import.href.as_ref(),
                };
                let Some(href) = href else {
                    return Err(access(format!("the profile import {index} has no href")));
                };
                Ok(Selected {
                    href,
                    text: format!("import {index} of the profile"),
                })
            }
            _ => Err(access(format!(
                "the document has no import {index} of the profile: it is a {}",
                root_key(document)
            ))),
        },
        ImportReference::SystemSecurityPlan => match document {
            OscalDocument::SystemSecurityPlan(wrapper) => Ok(Selected {
                href: &wrapper.system_security_plan.import_profile.href,
                text: "import-profile of the system security plan".to_string(),
            }),
            _ => Err(access(format!(
                "the document has no import-profile: it is a {}",
                root_key(document)
            ))),
        },
        ImportReference::AssessmentPlan => match document {
            OscalDocument::AssessmentPlan(wrapper) => Ok(Selected {
                href: &wrapper.assessment_plan.import_ssp.href,
                text: "import-ssp of the assessment plan".to_string(),
            }),
            _ => Err(access(format!(
                "the document has no import-ssp: it is a {}",
                root_key(document)
            ))),
        },
        ImportReference::AssessmentResults => match document {
            OscalDocument::AssessmentResults(wrapper) => Ok(Selected {
                href: &wrapper.assessment_results.import_ap.href,
                text: "import-ap of the assessment results".to_string(),
            }),
            _ => Err(access(format!(
                "the document has no import-ap: it is a {}",
                root_key(document)
            ))),
        },
        ImportReference::PlanOfActionAndMilestones => match document {
            OscalDocument::PlanOfActionAndMilestones(wrapper) => {
                let Some(import) = &wrapper.plan_of_action_and_milestones.import_ssp else {
                    return Err(access(
                        "the plan of action and milestones has no import-ssp",
                    ));
                };
                Ok(Selected {
                    href: &import.href,
                    text: "import-ssp of the plan of action and milestones".to_string(),
                })
            }
            _ => Err(access(format!(
                "the document has no import-ssp: it is a {}",
                root_key(document)
            ))),
        },
        ImportReference::ComponentDefinition(index) => match document {
            OscalDocument::ComponentDefinition(wrapper) => {
                let imports = &wrapper.component_definition.import_component_definitions;
                let Some(import) = imports.get(index) else {
                    return Err(access(format!(
                        "the component definition has no import {index}: it has {} imports",
                        imports.len()
                    )));
                };
                Ok(Selected {
                    href: &import.href,
                    text: format!("import {index} of the component definition"),
                })
            }
            _ => Err(access(format!(
                "the document has no import {index} of the component definition: it is a {}",
                root_key(document)
            ))),
        },
    }
}

/// Resolves one selected import, through `cache` for an earlier import.
fn resolve_one<R: Resolver + ?Sized>(
    document: &OscalDocument,
    reference: ImportReference,
    base: Option<&uri::Reference<'_>>,
    base_uri: Option<&str>,
    resolver: &mut R,
    cache: &mut Vec<Option<ResolvedImport>>,
) -> Result<ResolvedImport, Error> {
    let selected = select(document, reference)?;

    if let Some(uuid) = selected.href.strip_prefix('#') {
        if let Some(resource) = resource_with_uuid(back_matter(document), uuid) {
            return resolve_resource(
                resource,
                uuid,
                reference,
                &selected.text,
                base,
                base_uri,
                resolver,
            );
        }

        if let ImportReference::ComponentDefinition(index) = reference {
            for earlier in 0..index {
                if cache.get(earlier).is_none() {
                    let resolved = resolve_one(
                        document,
                        ImportReference::ComponentDefinition(earlier),
                        base,
                        base_uri,
                        resolver,
                        cache,
                    )?;
                    debug_assert_eq!(cache.len(), earlier);
                    cache.push(Some(resolved));
                }
                let target = cache[earlier]
                    .as_ref()
                    .expect("the cache holds each resolved earlier import");
                if let Some(resource) = resource_with_uuid(back_matter(&target.document), uuid) {
                    let target_base = target.base_uri.as_deref();
                    let target_reference = target_base.and_then(|text| uri::parse_uri(text).ok());
                    return resolve_resource(
                        resource,
                        uuid,
                        reference,
                        &selected.text,
                        target_reference.as_ref(),
                        target_base,
                        resolver,
                    );
                }
            }
        }

        return Err(Error::new(
            Category::NotFound,
            format!("no back-matter resource has the uuid {uuid}"),
        ));
    }

    let parsed = uri::parse_reference(selected.href).map_err(|error| {
        Error::new(
            Category::Reference,
            format!(
                "the href is not a URI reference: {}: {} at byte {}",
                selected.href, error.reason, error.offset
            ),
        )
    })?;
    let Some(target_uri) = uri::resolve(base, &parsed) else {
        return Err(Error::new(
            Category::Reference,
            format!(
                "the href {} is relative, and the caller gives no base URI",
                selected.href
            ),
        ));
    };
    let retrieved = read_uri(&target_uri, resolver)?;
    let document = parse_target(&retrieved.bytes, &target_uri)?;
    check_document_type(reference, &selected.text, &document)?;
    Ok(ResolvedImport {
        document,
        base_uri: Some(retrieved.retrieval_uri),
    })
}

/// Resolves the resource of a fragment reference.
fn resolve_resource<R: Resolver + ?Sized>(
    resource: &BackMatterResource,
    uuid: &str,
    reference: ImportReference,
    reference_text: &str,
    base: Option<&uri::Reference<'_>>,
    base_uri: Option<&str>,
    resolver: &mut R,
) -> Result<ResolvedImport, Error> {
    let rlink = resource.rlinks.iter().find(|rlink| {
        rlink
            .media_type
            .as_deref()
            .is_none_or(|media_type| media_kind(media_type) == MediaKind::Json)
    });
    if let Some(rlink) = rlink {
        return resolve_rlink(rlink, reference, reference_text, base, resolver);
    }

    if let Some(base64_object) = &resource.base64 {
        let readable = base64_object
            .media_type
            .as_deref()
            .is_none_or(|media_type| media_kind(media_type) == MediaKind::Json);
        if readable {
            let label = format!("the base64 object of resource {uuid}");
            let bytes = base64::decode(&base64_object.value).ok_or_else(|| {
                Error::new(
                    Category::Reference,
                    format!("the base64 object of resource {uuid} is not valid base64"),
                )
            })?;
            let document = parse_target(&bytes, &label)?;
            check_document_type(reference, reference_text, &document)?;
            return Ok(ResolvedImport {
                document,
                base_uri: base_uri.map(str::to_string),
            });
        }
    }

    Err(Error::new(
        Category::Reference,
        format!("the resource {uuid} has no rlink or base64 object that the binding can read"),
    ))
}

/// Reads and parses the target of one `rlink`.
fn resolve_rlink<R: Resolver + ?Sized>(
    rlink: &BackMatterResourceRlink,
    reference: ImportReference,
    reference_text: &str,
    base: Option<&uri::Reference<'_>>,
    resolver: &mut R,
) -> Result<ResolvedImport, Error> {
    let parsed = uri::parse_reference(&rlink.href).map_err(|error| {
        Error::new(
            Category::Reference,
            format!(
                "the rlink href is not a URI reference: {}: {} at byte {}",
                &*rlink.href, error.reason, error.offset
            ),
        )
    })?;
    let Some(target_uri) = uri::resolve(base, &parsed) else {
        return Err(Error::new(
            Category::Reference,
            format!(
                "the rlink href {} is relative, and the caller gives no base URI",
                &*rlink.href
            ),
        ));
    };
    let retrieved = read_uri(&target_uri, resolver)?;

    for hash in &rlink.hashes {
        check_hash(&hash.algorithm, &hash.value, &retrieved.bytes, &target_uri)?;
    }

    let document = parse_target(&retrieved.bytes, &target_uri)?;
    check_document_type(reference, reference_text, &document)?;
    Ok(ResolvedImport {
        document,
        base_uri: Some(retrieved.retrieval_uri),
    })
}

/// Calls the resolver once and checks the retrieval URI.
fn read_uri<R: Resolver + ?Sized>(uri: &str, resolver: &mut R) -> Result<Retrieved, Error> {
    match resolver.resolve(uri) {
        Ok(retrieved) => {
            if uri::parse_uri(&retrieved.retrieval_uri).is_err() {
                return Err(Error::new(
                    Category::Read,
                    format!(
                        "the retrieval URI of {uri} is not an absolute URI: {}",
                        retrieved.retrieval_uri
                    ),
                ));
            }
            Ok(retrieved)
        }
        Err(error) => {
            let (category, message) = if error.category == Category::NotFound {
                (
                    Category::NotFound,
                    format!("the resolver cannot find {uri}: {}", error.message),
                )
            } else {
                (
                    Category::Read,
                    format!("the resolver cannot read {uri}: {}", error.message),
                )
            };
            Err(Error::new(category, message))
        }
    }
}

/// Checks one hash value against the bytes.
fn check_hash(
    algorithm: &HashAlgorithm,
    expected: &str,
    bytes: &[u8],
    uri: &str,
) -> Result<(), Error> {
    let digest = match algorithm {
        HashAlgorithm::Sha224 => hex(&sha2::Sha224::digest(bytes)),
        HashAlgorithm::Sha256 => hex(&sha2::Sha256::digest(bytes)),
        HashAlgorithm::Sha384 => hex(&sha2::Sha384::digest(bytes)),
        HashAlgorithm::Sha512 => hex(&sha2::Sha512::digest(bytes)),
        HashAlgorithm::Sha3_224 => hex(&sha3::Sha3_224::digest(bytes)),
        HashAlgorithm::Sha3_256 => hex(&sha3::Sha3_256::digest(bytes)),
        HashAlgorithm::Sha3_384 => hex(&sha3::Sha3_384::digest(bytes)),
        HashAlgorithm::Sha3_512 => hex(&sha3::Sha3_512::digest(bytes)),
        _ => {
            return Err(Error::new(
                Category::Integrity,
                format!(
                    "the binding does not support the hash algorithm {} of {uri}",
                    algorithm.as_str()
                ),
            ));
        }
    };
    if digest != expected.to_ascii_lowercase() {
        return Err(Error::new(
            Category::Integrity,
            format!(
                "the {} digest of {uri} differs from the hash value",
                algorithm.as_str()
            ),
        ));
    }
    Ok(())
}

/// Writes the bytes as lowercase hexadecimal digits.
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from_digit(u32::from(byte >> 4), 16).expect("a hexadecimal digit"));
        text.push(char::from_digit(u32::from(byte & 0x0f), 16).expect("a hexadecimal digit"));
    }
    text
}

/// Parses the target bytes and checks the document type.
fn parse_target(bytes: &[u8], uri: &str) -> Result<OscalDocument, Error> {
    let start = bytes
        .iter()
        .position(|byte| !matches!(byte, 0xef | 0xbb | 0xbf | b' ' | b'\t' | b'\n' | b'\r'))
        .unwrap_or(bytes.len());
    if bytes.get(start) != Some(&b'{') {
        return Err(Error::new(
            Category::Parse,
            format!("the target {uri} is not JSON, and the binding offers no YAML"),
        ));
    }
    parse::parse(bytes)
}

/// The media type classes of REF-014.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MediaKind {
    /// `application/json` or a suffix `+json`.
    Json,
    /// `application/yaml` or a suffix `+yaml`.
    Yaml,
    /// Each other media type.
    Other,
}

/// Classifies a media type by its type and subtype, with no parameter.
fn media_kind(media_type: &str) -> MediaKind {
    let essence = media_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim_matches([' ', '\t']);
    if essence.eq_ignore_ascii_case("application/json")
        || essence
            .get(essence.len().saturating_sub(5)..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case("+json"))
    {
        MediaKind::Json
    } else if essence.eq_ignore_ascii_case("application/yaml")
        || essence
            .get(essence.len().saturating_sub(5)..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case("+yaml"))
    {
        MediaKind::Yaml
    } else {
        MediaKind::Other
    }
}

/// Returns the first resource whose `uuid` equals `uuid` character for
/// character.
fn resource_with_uuid<'a>(
    back_matter: Option<&'a BackMatter>,
    uuid: &str,
) -> Option<&'a BackMatterResource> {
    back_matter?
        .resources
        .iter()
        .find(|resource| &*resource.uuid == uuid)
}

/// Returns the back matter of any document type.
fn back_matter(document: &OscalDocument) -> Option<&BackMatter> {
    match document {
        OscalDocument::AssessmentPlan(wrapper) => wrapper.assessment_plan.back_matter.as_ref(),
        OscalDocument::AssessmentResults(wrapper) => {
            wrapper.assessment_results.back_matter.as_ref()
        }
        OscalDocument::Catalog(wrapper) => wrapper.catalog.back_matter.as_ref(),
        OscalDocument::ComponentDefinition(wrapper) => {
            wrapper.component_definition.back_matter.as_ref()
        }
        OscalDocument::MappingCollection(wrapper) => {
            wrapper.mapping_collection.back_matter.as_ref()
        }
        OscalDocument::PlanOfActionAndMilestones(wrapper) => {
            wrapper.plan_of_action_and_milestones.back_matter.as_ref()
        }
        OscalDocument::Profile(wrapper) => wrapper.profile.back_matter.as_ref(),
        OscalDocument::SystemSecurityPlan(wrapper) => {
            wrapper.system_security_plan.back_matter.as_ref()
        }
    }
}

/// Checks the root key of the target against the types of the reference.
fn check_document_type(
    reference: ImportReference,
    reference_text: &str,
    document: &OscalDocument,
) -> Result<(), Error> {
    // The descriptions of `href` in these metaschema files name the allowed
    // types: oscal_profile_metaschema_RESOLVED.xml for a profile import,
    // oscal_ssp_metaschema_RESOLVED.xml for import-profile,
    // oscal_assessment-common_metaschema_RESOLVED.xml for import-ssp,
    // oscal_assessment-results_metaschema_RESOLVED.xml for import-ap, and
    // oscal_component_metaschema_RESOLVED.xml for
    // import-component-definition, which names no type, so the check uses the
    // document type of the operation.
    let allowed: &[&str] = match reference {
        ImportReference::Profile(_) | ImportReference::SystemSecurityPlan => {
            &["catalog", "profile"]
        }
        ImportReference::AssessmentPlan | ImportReference::PlanOfActionAndMilestones => {
            &["system-security-plan"]
        }
        ImportReference::AssessmentResults => &["assessment-plan"],
        ImportReference::ComponentDefinition(_) => &["component-definition"],
    };
    let actual = root_key(document);
    if allowed.contains(&actual) {
        return Ok(());
    }
    let expected = allowed
        .iter()
        .map(|key| format!("a {key}"))
        .collect::<Vec<_>>();
    let expected = match expected.as_slice() {
        [one] => one.clone(),
        [first, second] => format!("{first} or {second}"),
        _ => format!(
            "{} or {}",
            expected[..expected.len() - 1].join(", "),
            expected[expected.len() - 1]
        ),
    };
    Err(Error::new(
        Category::DocumentTypeMismatch,
        format!("the target of {reference_text} is not {expected}: it is a {actual}"),
    ))
}

/// Builds an access error.
fn access(message: impl Into<String>) -> Error {
    Error::new(Category::Access, message)
}

#[cfg(test)]
mod tests;
