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

//! The scenario tests of the import-reference resolution.
//!
//! The tests read the documents of the pinned corpus archive and give the
//! resolver the table of the corpus case with the same input and reference.
//! A missing archive is a failure, never a skip.

use std::cell::RefCell;
use std::rc::Rc;

use super::{
    ImportReference, MediaKind, Resolver, ResolverError, Retrieved, check_hash, media_kind,
    resolve_import,
};
use crate::v1::Category;
use crate::v1::model::{
    BackMatter, BackMatterResource, BackMatterResourceRlink, HashAlgorithm, Import, OscalDocument,
    UriReferenceDatatype, UuidDatatype,
};
use crate::v1::parse;
use crate::v1::pattern::tests::pinned_archive;

/// The profile with direct import `href` values.
const P: &str = "documents/resolution/profile-hrefs.json";
/// The profile with fragment import `href` values and back-matter resources.
const F: &str = "documents/resolution/profile-fragments.json";
/// The valid catalog.
const K: &str = "documents/valid/catalog.json";
/// The minimal valid catalog.
const M: &str = "documents/valid/minimal-catalog.json";
/// The component definition with two imports.
const D2: &str = "documents/resolution/component-definition-two-imports.json";
/// The component definition with three imports.
const D3: &str = "documents/resolution/component-definition-three-imports.json";
/// The component definition whose earlier import has no target resource.
const DM: &str = "documents/resolution/component-definition-missing-fragment.json";
/// The component definition whose imports resolve in a chain.
const DC: &str = "documents/resolution/component-definition-chained-imports.json";

/// One answer of a recording resolver.
#[derive(Clone, Debug)]
enum Answer {
    /// The bytes of an archive file and their retrieval URI.
    Bytes(Vec<u8>, String),
    /// A not-found error.
    NotFound,
    /// A read error.
    Read,
}

/// A resolver that records each requested URI and answers from a table.
struct Recorder {
    /// The answers by URI.
    answers: Vec<(String, Answer)>,
    /// The requested URIs, in order.
    requests: Rc<RefCell<Vec<String>>>,
}

impl Recorder {
    /// Builds a recorder for `answers`.
    fn new(answers: Vec<(String, Answer)>) -> Self {
        Recorder {
            answers,
            requests: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Returns the requested URIs.
    fn requests(&self) -> Vec<String> {
        self.requests.borrow().clone()
    }
}

impl Resolver for Recorder {
    /// Records the URI and gives the answer of the table, or a not-found
    /// error when the table has no entry.
    fn resolve(&mut self, uri: &str) -> Result<Retrieved, ResolverError> {
        self.requests.borrow_mut().push(uri.to_string());
        match self.answers.iter().find(|(candidate, _)| candidate == uri) {
            Some((_, Answer::Bytes(bytes, retrieval_uri))) => {
                let retrieval_uri = if retrieval_uri.is_empty() {
                    uri.to_string()
                } else {
                    retrieval_uri.clone()
                };
                Ok(Retrieved::new(bytes.clone(), retrieval_uri))
            }
            Some((_, Answer::NotFound)) => Err(ResolverError::not_found("not found")),
            Some((_, Answer::Read)) => Err(ResolverError::read("read error")),
            None => Err(ResolverError::not_found("no answer")),
        }
    }
}

/// Reads a file of the corpus archive.
fn file(path: &str) -> Vec<u8> {
    let archive = pinned_archive();
    let path = format!("corpus/1.2.3/{path}");
    archive
        .file(&path)
        .unwrap_or_else(|| panic!("the archive has no {path}"))
        .to_vec()
}

/// Parses a document of the corpus archive.
fn document(path: &str) -> OscalDocument {
    parse(file(path)).unwrap_or_else(|error| panic!("{path} does not parse: {error}"))
}

/// An answer with the bytes of `path` and the request URI as retrieval URI.
fn answer(uri: &str, path: &str) -> (String, Answer) {
    answer_at(uri, path, uri)
}

/// An answer with the bytes of `path` and `retrieval` as retrieval URI.
fn answer_at(uri: &str, path: &str, retrieval: &str) -> (String, Answer) {
    (
        uri.to_string(),
        Answer::Bytes(file(path), retrieval.to_string()),
    )
}

/// An answer with literal bytes.
fn bytes_answer(uri: &str, bytes: Vec<u8>) -> (String, Answer) {
    (uri.to_string(), Answer::Bytes(bytes, uri.to_string()))
}

/// A resolver with no answer.
fn no_answers() -> Recorder {
    Recorder::new(Vec::new())
}

/// A back-matter resource with one rlink.
fn resource(uuid: &str, href: &str) -> BackMatterResource {
    let mut resource =
        BackMatterResource::new(UuidDatatype::new(uuid).expect("the test UUID is valid"));
    resource.rlinks.push(BackMatterResourceRlink::new(
        UriReferenceDatatype::new(href).expect("the test href is valid"),
    ));
    resource
}

/// Back matter with one rlink resource.
fn resource_back_matter(uuid: &str, href: &str) -> BackMatter {
    let mut back_matter = BackMatter::new();
    back_matter.resources.push(resource(uuid, href));
    back_matter
}

/// The base URI of the NIST low-baseline profile case.
const NIST_BASE: &str = "https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/nist.gov/SP800-53/rev5/json/NIST_SP-800-53_rev5_LOW-baseline_profile.json";
/// The URI of the NIST catalog in the resolver table.
const NIST_CATALOG: &str = "https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/nist.gov/SP800-53/rev5/json/NIST_SP-800-53_rev5_catalog.json";

/// spec: REF-001.01, REF-003.02
#[test]
fn resolver_reads_the_target() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-001.02
#[test]
fn resolver_not_found() {
    let mut resolver = Recorder::new(vec![(
        "https://example.org/c/catalog.json".to_string(),
        Answer::NotFound,
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert_eq!(
        error.message(),
        "the resolver cannot find https://example.org/c/catalog.json: not found"
    );
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-001.03
#[test]
fn resolver_read_error() {
    let mut resolver = Recorder::new(vec![(
        "https://example.org/c/catalog.json".to_string(),
        Answer::Read,
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Read);
    assert_eq!(
        error.message(),
        "the resolver cannot read https://example.org/c/catalog.json: read error"
    );
}

/// spec: REF-002.01
#[test]
fn relative_base_uri() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(1),
        Some("p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-002.02
#[test]
fn relative_base_uri_and_absolute_href() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        Some("p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-002.03
#[test]
fn base_uri_with_a_fragment() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/p/catalog.json", K)]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(1),
        Some("https://example.org/p/profile.json#top"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), ["https://example.org/p/catalog.json"]);
}

/// spec: REF-003.01, REF-004.03
#[test]
fn relative_href() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/a/profiles/moderate.json",
        "documents/valid/profile.json",
    )]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(2),
        Some("https://example.org/a/b/ssp.json"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Profile(_)));
    assert_eq!(
        resolver.requests(),
        ["https://example.org/a/profiles/moderate.json"]
    );
}

/// spec: REF-003.03, ERR-009.03
#[test]
fn relative_href_with_no_base_uri() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(1),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(!error.is(Category::Parse));
    assert!(!error.is(Category::NotFound));
    assert!(resolver.requests().is_empty());
}

/// spec: REF-003.04
#[test]
fn href_with_a_fragment() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/p/catalog.json", K)]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(3),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), ["https://example.org/p/catalog.json"]);
}

/// spec: REF-003.05
#[test]
fn absolute_href_with_dot_segments() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    resolve_import(
        &document(P),
        ImportReference::Profile(4),
        None,
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-003.06
#[test]
fn no_other_normalization() {
    let mut resolver = Recorder::new(vec![answer("https://EXAMPLE.org/c/catalog.json", K)]);
    resolve_import(
        &document(P),
        ImportReference::Profile(5),
        None,
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://EXAMPLE.org/c/catalog.json"]);
}

/// spec: REF-003.07
#[test]
fn more_dot_segments_than_the_base_path() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/catalog.json", K)]);
    resolve_import(
        &document(P),
        ImportReference::Profile(6),
        Some("https://example.org/b/c/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://example.org/catalog.json"]);
}

/// spec: REF-003.08
#[test]
fn strict_parser() {
    let mut resolver = Recorder::new(vec![answer("http:catalog.json", K)]);
    resolve_import(
        &document(P),
        ImportReference::Profile(7),
        Some("http://example.org/b/c/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["http:catalog.json"]);
}

/// spec: REF-004.01
#[test]
fn ssp_imports_a_catalog() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let result = resolve_import(
        &document("documents/resolution/ssp-links.json"),
        ImportReference::SystemSecurityPlan,
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
}

/// spec: REF-004.02
#[test]
fn ap_imports_a_profile() {
    let uri = "https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/examples/ssp/xml/ifa_ssp.xml";
    let mut resolver = Recorder::new(vec![answer(uri, "documents/valid/profile.json")]);
    let error = resolve_import(
        &document("documents/valid/assessment-plan.json"),
        ImportReference::AssessmentPlan,
        Some("https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/examples/ap/json/ifa_assessment-plan.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
    assert!(error.message().contains("system-security-plan"));
}

/// spec: REF-004.04
#[test]
fn ar_imports_an_ssp() {
    let uri = "https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/examples/ap/xml/ifa_assessment-plan.xml";
    let mut resolver = Recorder::new(vec![answer(
        uri,
        "documents/valid/system-security-plan.json",
    )]);
    let error = resolve_import(
        &document("documents/valid/assessment-results.json"),
        ImportReference::AssessmentResults,
        Some("https://raw.githubusercontent.com/usnistgov/oscal-content/78650f02ad9321bb7b817846f8fbd4f2bcd620de/examples/ar/json/ifa_assessment-results.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
    assert!(error.message().contains("assessment-plan"));
}

/// spec: REF-004.05
#[test]
fn component_definition_imports_a_component_definition() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/d/first.json",
        "documents/valid/component-definition.json",
    )]);
    let result = resolve_import(
        &document(D2),
        ImportReference::ComponentDefinition(0),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::ComponentDefinition(_)
    ));
}

/// spec: REF-004.06
#[test]
fn profile_imports_an_ssp() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/c/catalog.json",
        "documents/valid/system-security-plan.json",
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
    assert!(error.message().contains("catalog"));
    assert!(error.message().contains("profile"));
}

/// spec: REF-005.01, REF-006.01, REF-007.01
#[test]
fn fragment_names_a_resource() {
    let mut resolver = Recorder::new(vec![answer(NIST_CATALOG, K)]);
    let result = resolve_import(
        &document("documents/resolution/profile-nist-sp800-53-rev5-low-baseline.json"),
        ImportReference::Profile(0),
        Some(NIST_BASE),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), [NIST_CATALOG]);
}

/// spec: REF-005.02
#[test]
fn fragment_with_no_resource() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(1),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-005.03
#[test]
fn profile_import_does_not_search_another_import() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(2),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-005.04, REF-013.03
#[test]
fn component_definition_searches_an_earlier_import() {
    let mut resolver = Recorder::new(vec![
        answer(
            "https://example.org/d/first.json",
            "documents/resolution/component-definition-with-resource-a.json",
        ),
        answer(
            "https://example.org/d/second.json",
            "documents/valid/component-definition.json",
        ),
    ]);
    let result = resolve_import(
        &document(D2),
        ImportReference::ComponentDefinition(1),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::ComponentDefinition(_)
    ));
    assert_eq!(result.base_uri(), Some("https://example.org/d/second.json"));
    assert_eq!(
        resolver.requests(),
        [
            "https://example.org/d/first.json",
            "https://example.org/d/second.json"
        ]
    );
}

/// spec: REF-005.05
#[test]
fn uuid_in_another_case() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(3),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-014.01, REF-014.02
#[test]
fn media_types() {
    assert_eq!(
        media_kind("Application/JSON; charset=utf-8"),
        MediaKind::Json
    );
    assert_eq!(
        media_kind("application/oscal.catalog+json"),
        MediaKind::Json
    );
    assert_eq!(
        media_kind("application/oscal.catalog+yaml"),
        MediaKind::Yaml
    );
    assert_eq!(media_kind("application/yaml"), MediaKind::Yaml);
    assert_eq!(
        media_kind("application/oscal.catalog+zip"),
        MediaKind::Other
    );
    assert_eq!(media_kind("application/xml"), MediaKind::Other);

    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    resolve_import(
        &document(F),
        ImportReference::Profile(13),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);

    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(14),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-006.02
#[test]
fn no_candidate() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document("documents/valid/system-security-plan.json"),
        ImportReference::SystemSecurityPlan,
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-006.03
#[test]
fn first_candidate_fails() {
    let mut resolver = Recorder::new(vec![
        (
            "https://example.org/c/one.json".to_string(),
            Answer::NotFound,
        ),
        answer(
            "https://example.org/c/two.json",
            "documents/valid/catalog.json",
        ),
    ]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(4),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert_eq!(resolver.requests(), ["https://example.org/c/one.json"]);
}

/// spec: REF-006.04, REF-007.02, REF-010.02
#[test]
fn base64_after_the_rlinks() {
    let mut resolver = no_answers();
    let result = resolve_import(
        &document(F),
        ImportReference::Profile(5),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(result.document(), &document(M));
    assert_eq!(
        result.base_uri(),
        Some("https://example.org/p/profile.json")
    );
    assert!(resolver.requests().is_empty());

    let mut resolver = no_answers();
    let result = resolve_import(
        &document(F),
        ImportReference::Profile(5),
        None,
        &mut resolver,
    )
    .unwrap();
    assert_eq!(result.base_uri(), None);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-006.05
#[test]
fn yaml_rlink_before_a_json_rlink() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    resolve_import(
        &document(F),
        ImportReference::Profile(6),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-006.06
#[test]
fn only_a_yaml_rlink() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(7),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-006.08
#[test]
fn yaml_rlink_and_base64() {
    let mut resolver = no_answers();
    let result = resolve_import(
        &document(F),
        ImportReference::Profile(8),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert!(resolver.requests().is_empty());
}

/// spec: REF-006.09
#[test]
fn yaml_base64() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(9),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());
}

/// spec: REF-007.05
#[test]
fn rlink_href_that_starts_with_a_hash() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/p/profile.json",
        "documents/valid/profile.json",
    )]);
    resolve_import(
        &document(F),
        ImportReference::Profile(10),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert_eq!(resolver.requests(), ["https://example.org/p/profile.json"]);
}

/// spec: REF-008.01
#[test]
fn hash_matches() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let result = resolve_import(
        &document(F),
        ImportReference::Profile(11),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
}

/// spec: REF-008.02
#[test]
fn hash_differs() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", M)]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(11),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Integrity);
}

/// spec: REF-008.03
#[test]
fn hash_in_uppercase() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    resolve_import(
        &document(F),
        ImportReference::Profile(12),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap();
}

/// spec: REF-008.04, ERR-009.04
#[test]
fn hash_algorithm_not_supported() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(15),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Integrity);
    assert!(error.message().contains("SHA-999"));
    assert!(!error.is(Category::Parse));
    assert!(!error.is(Category::Reference));
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-008.05
#[test]
fn hash_matches_and_hash_not_supported() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(16),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Integrity);
}

/// spec: REF-009.01
#[test]
fn json_after_a_line_feed() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/c/catalog.json",
        "documents/resolution/catalog-after-line-feed.json",
    )]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
}

/// spec: REF-009.03
#[test]
fn xml_target() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/c/catalog.json",
        "documents/resolution/short.xml",
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Parse);
    assert!(error.message().contains("offers no YAML"));
}

/// spec: REF-009.04
#[test]
fn yaml_target() {
    let mut resolver = Recorder::new(vec![bytes_answer(
        "https://example.org/c/catalog.json",
        b"catalog:\n".to_vec(),
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Parse);
}

/// spec: REF-009.05
#[test]
fn byte_order_mark_before_json() {
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend(file(M));
    let direct = parse(&bytes).unwrap_err();
    let mut resolver = Recorder::new(vec![bytes_answer(
        "https://example.org/c/catalog.json",
        bytes,
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.message(), direct.message());
    assert!(!error.message().contains("offers no YAML"));
}

/// spec: REF-010.01
#[test]
fn retrieval_uri_is_the_base_uri() {
    let mut resolver = Recorder::new(vec![answer_at(
        "https://example.org/c/catalog.json",
        K,
        "https://example.org/v2/catalog.json",
    )]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap();
    assert_eq!(
        result.base_uri(),
        Some("https://example.org/v2/catalog.json")
    );
}

/// spec: REF-010.03
#[test]
fn relative_retrieval_uri() {
    let mut resolver = Recorder::new(vec![answer_at(
        "https://example.org/c/catalog.json",
        K,
        "catalog.json",
    )]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Read);
    assert_eq!(
        error.message(),
        "the retrieval URI of https://example.org/c/catalog.json is not an absolute URI: catalog.json"
    );
    assert_eq!(resolver.requests(), ["https://example.org/c/catalog.json"]);
}

/// spec: REF-013.01
#[test]
fn search_stops_at_the_first_match() {
    let mut resolver = Recorder::new(vec![
        answer(
            "https://example.org/d/first.json",
            "documents/resolution/component-definition-with-resource-a.json",
        ),
        answer(
            "https://example.org/d/second.json",
            "documents/valid/component-definition.json",
        ),
    ]);
    let result = resolve_import(
        &document(D3),
        ImportReference::ComponentDefinition(2),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::ComponentDefinition(_)
    ));
    assert_eq!(
        resolver.requests(),
        [
            "https://example.org/d/first.json",
            "https://example.org/d/second.json"
        ]
    );
}

/// spec: REF-013.02
#[test]
fn earlier_import_fails() {
    let mut resolver = Recorder::new(vec![answer(
        "https://example.org/d/first.json",
        "documents/valid/profile.json",
    )]);
    let error = resolve_import(
        &document(DM),
        ImportReference::ComponentDefinition(1),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::DocumentTypeMismatch);
}

/// spec: REF-013.04
#[test]
fn earlier_import_resolves_once() {
    let mut resolver = Recorder::new(vec![
        answer(
            "https://example.org/d/first.json",
            "documents/resolution/component-definition-with-resource-a.json",
        ),
        answer(
            "https://example.org/d/second.json",
            "documents/resolution/component-definition-with-resource-b.json",
        ),
        answer(
            "https://example.org/d/third.json",
            "documents/valid/component-definition.json",
        ),
    ]);
    let result = resolve_import(
        &document(DC),
        ImportReference::ComponentDefinition(2),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::ComponentDefinition(_)
    ));
    assert_eq!(
        resolver.requests(),
        [
            "https://example.org/d/first.json",
            "https://example.org/d/second.json",
            "https://example.org/d/third.json"
        ]
    );
}

#[test]
fn resolver_is_not_called_before_a_read() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(1),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::NotFound);
    assert!(resolver.requests().is_empty());

    let mut resolver = no_answers();
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(1),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());

    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        Some("p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(resolver.requests().is_empty());

    let mut fragments = document(F);
    let OscalDocument::Profile(wrapper) = &mut fragments else {
        panic!("the fixture is a profile");
    };
    let resource = wrapper
        .profile
        .back_matter
        .as_mut()
        .unwrap()
        .resources
        .iter_mut()
        .find(|resource| &*resource.uuid == "00000000-0000-4000-8000-000000000025")
        .unwrap();
    resource.rlinks[0].href = UriReferenceDatatype::new("catalog.json").unwrap();
    let mut resolver = no_answers();
    let error = resolve_import(
        &fragments,
        ImportReference::Profile(13),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert_eq!(
        error.message(),
        "the rlink href catalog.json is relative, and the caller gives no base URI"
    );
    assert!(resolver.requests().is_empty());
}

#[test]
fn reference_that_does_not_fit() {
    let mut resolver = no_answers();
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(8),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Access);
    assert!(resolver.requests().is_empty());

    let mut resolver = no_answers();
    let error = resolve_import(
        &document(P),
        ImportReference::SystemSecurityPlan,
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Access);
    assert!(resolver.requests().is_empty());

    for reference in [
        ImportReference::AssessmentPlan,
        ImportReference::AssessmentResults,
        ImportReference::PlanOfActionAndMilestones,
        ImportReference::ComponentDefinition(0),
    ] {
        let mut resolver = no_answers();
        let error = resolve_import(&document(P), reference, None, &mut resolver).unwrap_err();
        assert_eq!(error.category(), Category::Access, "{reference:?}");
        assert!(resolver.requests().is_empty(), "{reference:?}");
    }

    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let error = resolve_import(
        &document(P),
        ImportReference::SystemSecurityPlan,
        Some("p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Reference);
    assert!(error.message().starts_with("the base URI"));
    assert!(resolver.requests().is_empty());

    let mut poam = document("documents/valid/plan-of-action-and-milestones.json");
    let OscalDocument::PlanOfActionAndMilestones(wrapper) = &mut poam else {
        panic!("the fixture is a plan of action and milestones");
    };
    wrapper.plan_of_action_and_milestones.import_ssp = None;
    let mut resolver = no_answers();
    let error = resolve_import(
        &poam,
        ImportReference::PlanOfActionAndMilestones,
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Access);
    assert!(resolver.requests().is_empty());

    let mut resolver = no_answers();
    let error = resolve_import(
        &document(D2),
        ImportReference::ComponentDefinition(9),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Access);
    assert!(resolver.requests().is_empty());

    let mut profile = document(P);
    let OscalDocument::Profile(wrapper) = &mut profile else {
        panic!("the fixture is a profile");
    };
    let Import::IncludeAll(import) = &mut wrapper.profile.imports[0] else {
        panic!("the fixture uses include-all");
    };
    import.href = None;
    let mut resolver = no_answers();
    let error =
        resolve_import(&profile, ImportReference::Profile(0), None, &mut resolver).unwrap_err();
    assert_eq!(error.category(), Category::Access);
    assert_eq!(error.message(), "the profile import 0 has no href");
    assert!(resolver.requests().is_empty());
}

#[test]
fn each_supported_algorithm() {
    let vectors = [
        (
            "SHA-224",
            HashAlgorithm::Sha224,
            "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7",
        ),
        (
            "SHA-256",
            HashAlgorithm::Sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            "SHA-384",
            HashAlgorithm::Sha384,
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
        ),
        (
            "SHA-512",
            HashAlgorithm::Sha512,
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        ),
        (
            "SHA3-224",
            HashAlgorithm::Sha3_224,
            "e642824c3f8cf24ad09234ee7d3c766fc9a3a5168d0c94ad73b46fdf",
        ),
        (
            "SHA3-256",
            HashAlgorithm::Sha3_256,
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532",
        ),
        (
            "SHA3-384",
            HashAlgorithm::Sha3_384,
            "ec01498288516fc926459f58e2c6ad8df9b473cb0fc08c2596da7cf0e49be4b298d88cea927ac7f539f1edf228376d25",
        ),
        (
            "SHA3-512",
            HashAlgorithm::Sha3_512,
            "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0",
        ),
    ];
    for (name, algorithm, digest) in vectors {
        assert!(
            check_hash(&algorithm, digest, b"abc", "test").is_ok(),
            "{name}"
        );
        let mut changed = digest.to_string();
        let last = changed.pop().unwrap();
        changed.push(if last == '0' { '1' } else { '0' });
        let error = check_hash(&algorithm, &changed, b"abc", "test").unwrap_err();
        assert_eq!(error.category(), Category::Integrity, "{name}");
    }
}

/// A resolver that a caller implements as a struct.
struct StructResolver {
    /// The bytes to return.
    bytes: Vec<u8>,
}

impl Resolver for StructResolver {
    /// Returns the catalog for each URI.
    fn resolve(&mut self, _uri: &str) -> Result<Retrieved, ResolverError> {
        Ok(Retrieved::new(
            self.bytes.clone(),
            "https://example.org/c/catalog.json",
        ))
    }
}

#[test]
fn trait_object_resolver() {
    let mut resolver = StructResolver { bytes: file(K) };
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver as &mut dyn Resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
}

/// spec: REF-003.01, REF-004.03
#[test]
fn include_controls_import_resolves() {
    let uri = "https://example.org/catalog/xml/basic_catalog.xml";
    let mut resolver = Recorder::new(vec![answer(uri, K)]);
    let result = resolve_import(
        &document("documents/valid/profile.json"),
        ImportReference::Profile(0),
        Some("https://example.org/a/b/profile.json"),
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), [uri]);
}

/// spec: REF-005.01
#[test]
fn fragment_imports_use_each_document_back_matter() {
    let uuid = "00000000-0000-4000-8000-0000000000aa";

    let target = "https://example.org/targets/profile.json";
    let mut ssp = document("documents/valid/system-security-plan.json");
    let OscalDocument::SystemSecurityPlan(wrapper) = &mut ssp else {
        panic!("the fixture is a system security plan");
    };
    wrapper.system_security_plan.import_profile.href =
        UriReferenceDatatype::new(format!("#{uuid}")).unwrap();
    wrapper.system_security_plan.back_matter = Some(resource_back_matter(uuid, target));
    let mut resolver = Recorder::new(vec![answer(target, "documents/valid/profile.json")]);
    let result = resolve_import(
        &ssp,
        ImportReference::SystemSecurityPlan,
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(result.document(), OscalDocument::Profile(_)));
    assert_eq!(result.base_uri(), Some(target));
    assert_eq!(resolver.requests(), [target]);

    let target = "https://example.org/targets/ssp.json";
    let mut plan = document("documents/valid/assessment-plan.json");
    let OscalDocument::AssessmentPlan(wrapper) = &mut plan else {
        panic!("the fixture is an assessment plan");
    };
    wrapper.assessment_plan.import_ssp.href =
        UriReferenceDatatype::new(format!("#{uuid}")).unwrap();
    wrapper.assessment_plan.back_matter = Some(resource_back_matter(uuid, target));
    let mut resolver = Recorder::new(vec![answer(
        target,
        "documents/valid/system-security-plan.json",
    )]);
    let result =
        resolve_import(&plan, ImportReference::AssessmentPlan, None, &mut resolver).unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::SystemSecurityPlan(_)
    ));
    assert_eq!(result.base_uri(), Some(target));
    assert_eq!(resolver.requests(), [target]);

    let target = "https://example.org/targets/assessment-plan.json";
    let mut results = document("documents/valid/assessment-results.json");
    let OscalDocument::AssessmentResults(wrapper) = &mut results else {
        panic!("the fixture is assessment results");
    };
    wrapper.assessment_results.import_ap.href =
        UriReferenceDatatype::new(format!("#{uuid}")).unwrap();
    wrapper.assessment_results.back_matter = Some(resource_back_matter(uuid, target));
    let mut resolver = Recorder::new(vec![answer(target, "documents/valid/assessment-plan.json")]);
    let result = resolve_import(
        &results,
        ImportReference::AssessmentResults,
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::AssessmentPlan(_)
    ));
    assert_eq!(result.base_uri(), Some(target));
    assert_eq!(resolver.requests(), [target]);

    let target = "https://example.org/targets/ssp-for-poam.json";
    let mut poam = document("documents/valid/plan-of-action-and-milestones.json");
    let OscalDocument::PlanOfActionAndMilestones(wrapper) = &mut poam else {
        panic!("the fixture is a plan of action and milestones");
    };
    wrapper
        .plan_of_action_and_milestones
        .import_ssp
        .as_mut()
        .expect("the fixture imports an SSP")
        .href = UriReferenceDatatype::new(format!("#{uuid}")).unwrap();
    wrapper.plan_of_action_and_milestones.back_matter = Some(resource_back_matter(uuid, target));
    let mut resolver = Recorder::new(vec![answer(
        target,
        "documents/valid/system-security-plan.json",
    )]);
    let result = resolve_import(
        &poam,
        ImportReference::PlanOfActionAndMilestones,
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::SystemSecurityPlan(_)
    ));
    assert_eq!(result.base_uri(), Some(target));
    assert_eq!(resolver.requests(), [target]);
}

/// spec: REF-005.01, REF-013.01
#[test]
fn resource_search_uses_the_first_local_resource() {
    let uuid = "00000000-0000-4000-8000-000000000011";
    let first = "https://example.org/first.json";
    let second = "https://example.org/second.json";
    let mut profile = document(F);
    let OscalDocument::Profile(wrapper) = &mut profile else {
        panic!("the fixture is a profile");
    };
    let mut back_matter = BackMatter::new();
    back_matter.resources.push(resource(uuid, first));
    back_matter.resources.push(resource(uuid, second));
    wrapper.profile.back_matter = Some(back_matter);
    let mut resolver = Recorder::new(vec![answer(first, K), answer(second, M)]);
    let result =
        resolve_import(&profile, ImportReference::Profile(1), None, &mut resolver).unwrap();
    assert!(matches!(result.document(), OscalDocument::Catalog(_)));
    assert_eq!(resolver.requests(), [first]);

    let uuid = "00000000-0000-4000-8000-0000000000aa";
    let own = "https://example.org/own-component-definition.json";
    let mut definition = document(D2);
    let OscalDocument::ComponentDefinition(wrapper) = &mut definition else {
        panic!("the fixture is a component definition");
    };
    wrapper.component_definition.import_component_definitions[1].href =
        UriReferenceDatatype::new(format!("#{uuid}")).unwrap();
    wrapper.component_definition.back_matter = Some(resource_back_matter(uuid, own));
    let mut resolver = Recorder::new(vec![
        answer(
            "https://example.org/d/first.json",
            "documents/resolution/component-definition-with-resource-a.json",
        ),
        answer(
            "https://example.org/d/second.json",
            "documents/valid/component-definition.json",
        ),
        answer(own, "documents/valid/component-definition.json"),
    ]);
    let result = resolve_import(
        &definition,
        ImportReference::ComponentDefinition(1),
        None,
        &mut resolver,
    )
    .unwrap();
    assert!(matches!(
        result.document(),
        OscalDocument::ComponentDefinition(_)
    ));
    assert_eq!(result.base_uri(), Some(own));
    assert_eq!(resolver.requests(), [own]);
}

/// spec: REF-008.02, REF-009.03, REF-009.04
#[test]
fn target_errors_follow_the_pipeline_order() {
    let uri = "https://example.org/c/catalog.json";
    let mut resolver = Recorder::new(vec![bytes_answer(uri, b"not JSON".to_vec())]);
    let error = resolve_import(
        &document(F),
        ImportReference::Profile(11),
        Some("https://example.org/p/profile.json"),
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Integrity);
    assert!(error.message().contains("SHA-256 digest"));

    let bytes = b"{\"catalog\":".to_vec();
    let direct = parse(&bytes).unwrap_err();
    let mut resolver = Recorder::new(vec![bytes_answer(uri, bytes)]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Parse);
    assert_eq!(error.message(), direct.message());
    assert!(!error.message().contains("offers no YAML"));

    let mut resolver = Recorder::new(vec![bytes_answer(uri, Vec::new())]);
    let error = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap_err();
    assert_eq!(error.category(), Category::Parse);
    assert!(error.message().contains("offers no YAML"));
    assert_eq!(resolver.requests(), [uri]);
}

#[test]
fn resolved_import_into_document_returns_the_target() {
    let mut resolver = Recorder::new(vec![answer("https://example.org/c/catalog.json", K)]);
    let result = resolve_import(
        &document(P),
        ImportReference::Profile(0),
        None,
        &mut resolver,
    )
    .unwrap();
    let expected = document(K);
    assert_eq!(result.document(), &expected);
    assert_eq!(result.into_document(), expected);
}
