# Design

Source: [#21](https://github.com/cairn-proofs/oscal-bindings-rust/issues/21), part of
[#1](https://github.com/cairn-proofs/oscal-bindings-rust/issues/1)

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `src/v1/datatype/uri.rs` has the crate-private `parse_reference` (production
   `URI-reference`) and `parse_uri` (production `URI`, which must have a scheme). Both give a
   `Reference` with the five components `scheme`, `authority`, `path`, `query` and `fragment`, and
   a `UriError` with `offset` and `reason`. The module has no resolution and no normalization.
2. `src/v1/datatype/base64.rs` has only `is_valid`, visible in `datatype`. The module is private
   (`mod base64;` in `src/v1/datatype.rs`). `Base64Datatype::new` runs that check, so each
   `Base64Datatype` of the model holds a valid RFC 4648, Section 4, encoding.
3. The model has `OscalDocument` with eight variants. The import references are
   `Profile::imports: Vec<Import>`, `SystemSecurityPlan::import_profile: ImportProfile`,
   `AssessmentPlan::import_ssp: ImportSsp`, `AssessmentResults::import_ap: ImportAp`,
   `PlanOfActionAndMilestones::import_ssp: Option<ImportSsp>` and
   `ComponentDefinition::import_component_definitions: Vec<ImportComponentDefinition>`. Each has
   `href: UriReferenceDatatype`, whose `new` checks the production `URI-reference`, except the two
   profile import structs `ImportWithIncludeAll` and `ImportWithIncludeControls`. Their `href` is
   `Option<UriReferenceDatatype>`, and their `new` constructors set it to `None`
   (`src/v1/model/types.rs`). Each document
   body has `back_matter: Option<BackMatter>`. `BackMatterResource` has `uuid`, `rlinks` and
   `base64: Option<BackMatterResourceBase64>`. An rlink has `href`, `media_type` and `hashes`.
   `HashAlgorithm` has the eight listed variants and `Unlisted(StringDatatype)`.
4. The `href` descriptions of the vendored metaschema
   (`metaschema/1.2.3/*_RESOLVED.xml` of the pinned archive) name these types: `import` of a
   profile "the base catalog or profile", `import-profile` of a system security plan "the profile
   or catalog", `import-ssp` of the assessment-common module "the system security plan", and
   `import-ap` of assessment results "the assessment plan". The description of
   `import-component-definition` names no type. The archive vendors the metaschema, but `data/`
   does not hold it.
5. `parse` in `src/v1/parse.rs` reads JSON bytes, checks the schema and the constraint manifest,
   and decodes an `OscalDocument`. The JSON reader rejects a byte order mark as an unexpected
   character (`src/v1/json/read.rs`, line 118). `parse::root_key` gives the root key of a document.
6. `Error::new` is crate-private. AGENTS.md states that only crate code builds an `Error`.
   `Category` already has `NotFound`, `Access`, `Read`, `Reference`, `Integrity`, `Parse` and
   `DocumentTypeMismatch`.
7. The corpus has 52 `resolve-import` cases. 3 cases have `yaml` `true` and have the reason
   `not run: the binding offers no YAML`. The other 49 cases have the reason
   `not run: no adapter for resolve-import` in `conformance/expected-failures.txt`, which has 235
   expected failures. 5 of the 49 cases have `yaml` `false`. The `reference` of a case is one of
   six Normalized Path forms: `$['profile']['imports'][N]['href']`,
   `$['system-security-plan']['import-profile']['href']`,
   `$['assessment-plan']['import-ssp']['href']`, `$['assessment-results']['import-ap']['href']`,
   `$['plan-of-action-and-milestones']['import-ssp']['href']` and
   `$['component-definition']['import-component-definitions'][N]['href']`.
8. `sha2` 0.11.0 is in `Cargo.lock` as a dependency of `xtask`. `sha3` 0.12.0 is not in the lock
   file. Both are `MIT OR Apache-2.0` with `rust-version` 1.85, and both have the default features
   `alloc` and `oid`.
9. The record has 41 `operations` entries, 91 `implemented`, 66 `not-implemented` and 22
   `not-offered` statuses. REF-012 is `not-offered` with the reason
   `the binding offers no built-in resolver`.

## Goals / Non-Goals

**Goals:**

1. The operation reads a target only through the resolver of the caller, and gives the resolver
   only absolute URIs with no fragment.
2. One resolution routine for a direct `href`, for a resource candidate and for an earlier
   component-definition import. Thus each path applies the same checks in the same order.
3. No change to the behavior of an existing operation.

**Non-Goals:**

1. REF-011, REF-015 and REF-016 (links). #21 names only import references. REF-012 stays
   `not-offered`, because the binding offers no resolver.
2. A YAML parse. The binding offers no YAML (YML-001), so the YAML branches of REF-006 and REF-009
   take the path that the contract states for a binding without YAML.
3. An asynchronous resolver. #21 item 1 states that the resolver is synchronous.

## Decisions

### 1. The public API

```rust
/// Reads the bytes at an absolute URI with no fragment (REF-001).
pub trait Resolver {
    fn resolve(&mut self, uri: &str) -> Result<Retrieved, ResolverError>;
}

impl<F> Resolver for F where F: FnMut(&str) -> Result<Retrieved, ResolverError> {
    fn resolve(&mut self, uri: &str) -> Result<Retrieved, ResolverError> { self(uri) }
}

#[derive(Clone, Debug)]
pub struct Retrieved { bytes: Vec<u8>, retrieval_uri: String }
impl Retrieved {
    pub fn new(bytes: impl Into<Vec<u8>>, retrieval_uri: impl Into<String>) -> Retrieved;
}

#[derive(Clone, Debug)]
pub struct ResolverError { category: Category, message: String }
impl ResolverError {
    pub fn not_found(message: impl Into<String>) -> ResolverError;
    pub fn read(message: impl Into<String>) -> ResolverError;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImportReference {
    Profile(usize),                 // imports[index] of a profile
    SystemSecurityPlan,             // import-profile
    AssessmentPlan,                 // import-ssp
    AssessmentResults,              // import-ap
    PlanOfActionAndMilestones,      // import-ssp
    ComponentDefinition(usize),     // import-component-definitions[index]
}

#[derive(Clone, Debug)]
pub struct ResolvedImport { document: OscalDocument, base_uri: Option<String> }
impl ResolvedImport {
    pub fn document(&self) -> &OscalDocument;
    pub fn base_uri(&self) -> Option<&str>;
    pub fn into_document(self) -> OscalDocument;
}

pub fn resolve_import<R: Resolver + ?Sized>(
    document: &OscalDocument,
    reference: ImportReference,
    base_uri: Option<&str>,
    resolver: &mut R,
) -> Result<ResolvedImport, Error>;
```

The items live in the new module `src/v1/resolve.rs`, and `src/v1.rs` re-exports them. Each public
item gets a rustdoc comment that states its inputs, its result and each error of decision 7, and the rustdoc comment of `resolve_import` names the error of
a profile import with no `href`. The
rustdoc comment of `Resolver` states that a closure needs the parameter annotation `|uri: &str|`.

1. A typed enum names the import reference, and a reference that does not fit the document gives
   `Category::Access`. Reason: the compiler checks the form of the reference, and the binding
   parses no path at run time. `Category::Access` is the category that REF-011 gives for a `link`
   that the operation does not accept. Alternative: the Normalized Path of the `href`, as the
   corpus gives it. It would give one form for REF-010, REF-011 and REF-016, but it is a string
   that the binding must parse and check at run time.
2. `ResolverError` is its own type, not `Error`. Source: AGENTS.md states that only crate code
   builds an `Error`. The type has only the two constructors of REF-001, so a resolver can report
   no other category.
3. The trait method takes `&mut self`, and the blanket implementation takes `FnMut`. A caller can
   then record or cache in the resolver with no `RefCell`. The operation takes `&mut R` with
   `R: ?Sized`, so `&mut dyn Resolver` also works.
4. REF-001 states that another failure of the resolver is a read error. The type of `resolve`
   permits only `Retrieved` or the two categories, so no other failure value exists. A panic of
   the resolver unwinds through `resolve_import` unchanged. Source: the Rust convention that a
   panic is a defect and not an error value. `catch_unwind` needs `UnwindSafe` and does nothing in
   a build with `panic = "abort"`, so it cannot give the guarantee.
5. `ImportReference` is `#[non_exhaustive]`, as `Category` is, so a later release can add a
   reference with no breaking change.
6. `document` is `&OscalDocument` only. The corpus and REF-010 need the generic document. Source:
   tenet "smallest durable change".

### 2. The pipeline of `resolve_import`

The steps run in this order. The first failure stops the operation.

1. Base URI (REF-002). When `base_uri` is `Some`, `uri::parse_uri` must accept it. Otherwise the
   operation gives `Category::Reference`. This step runs before the access check, because REF-002
   states "before any other step".
2. The reference (decision 1, item 1). The operation selects the `href` of `reference` in
   `document`. A variant of another document type, an index out of range, a plan of action and
   milestones with no `import_ssp`, and a profile import with no `href` give `Category::Access`.
   The last check runs before the base URI resolution of the `href` and before any resolver call.
3. The kind of the `href`. An `href` that starts with `#` is a fragment reference (REF-003). It
   goes to decision 4. Each other `href` goes to step 4.
4. The target URI (REF-003). `uri::parse_reference` parses the `href`, and `uri::resolve`
   (decision 3) gives the target URI. A relative `href` with no base URI gives
   `Category::Reference`. A parse failure also gives `Category::Reference`. A model value cannot
   have it (Context 3), so only a defect reaches that branch.
5. The read (decision 5) with no hash, and the check of the document type (decision 6).

For bytes of the resolver, the base URI of the result is the retrieval URI. For bytes of a
`base64` object, it is the base URI of the document that holds the resource (REF-010).

### 3. Reference resolution of RFC 3986, Section 5

`src/v1/datatype/uri.rs` gets two crate-private functions:

1. `resolve(base: Option<&Reference<'_>>, reference: &Reference<'_>) -> Option<String>`. It applies
   the algorithm of RFC 3986, Section 5.2.2, in its strict form: a reference with a scheme is
   absolute, also when the scheme equals the scheme of the base. It merges paths by Section 5.2.3,
   and recomposes by Section 5.3 with no fragment. It ignores the base fragment (REF-002). With
   `base` `None`, a reference with a scheme gives its own components with the dot segments
   removed (REF-003.02, REF-003.05), and a relative reference gives `None`. The function changes
   no case and no percent-encoding (REF-003.06).
2. `remove_dot_segments(path: &str) -> String`, by Section 5.2.4. The function removes a `..`
   segment above the root (REF-003.07).

The caller passes a base that `parse_uri` accepted, so `base.scheme` is `Some`. The function does
not recurse and does not panic for any input.

Alternative: the `url` crate. It applies the WHATWG URL standard, which normalizes the host case
and the percent-encoding. That breaks REF-003.06 and REF-003.08. #21 item 3 names the URI module
of #9.

### 4. Fragment references (REF-005, REF-013)

The text after `#` is the UUID. The search compares it with `&*resource.uuid`, byte for byte
(REF-005.05). An empty text matches no resource, because a `UuidDatatype` is never empty.

1. The search reads the resources of `back_matter` of the document that holds the `href`, in
   document order. The first match stops the search.
2. For `ImportReference::ComponentDefinition(i)` with no match in step 1, the search walks
   `j = 0..i`. It resolves import `j` with the same base URI and resolver, and searches the
   back matter of its target. The first match stops the walk (REF-013.01). An error of import `j`
   is the error of the operation (REF-013.02).
3. A cache of `Vec<Option<ResolvedImport>>` with one slot for each import holds each target that
   the walk resolves. A resolution of import `j` that needs step 2 reads only slots `0..j`. The
   walk reached `j` only after it filled each of those slots, so the inner search reads the cache
   and resolves nothing. Thus each earlier import resolves at most once (REF-013.04), and the walk
   is a loop with no recursion.
4. No match gives `Category::NotFound`, and the resolver gets no call (REF-005.02).
5. The match gives the resource and the base URI of the document that holds it. In step 1, that
   is the base URI of the caller. In step 2, it is the base URI of the target of import `j`
   (REF-013.03).

A profile import and each other reference search only step 1 (REF-005.03).

### 5. Candidates and the read (REF-006, REF-007, REF-008, REF-009, REF-014)

1. Media type (REF-014). The function `media_kind(&str) -> MediaKind` with the values `Json`,
   `Yaml` and `Other` takes the text before the first `;`, trims spaces and tabs, and compares it
   with ASCII case folding. `application/json` or a suffix `+json` is `Json`. `application/yaml`
   or a suffix `+yaml` is `Yaml`.
2. Candidates (REF-006). The first candidate is the first rlink with no media type or a `Json`
   type, in document order. When no such rlink exists, it is the `base64` object when it has no
   media type or a `Json` type. An rlink or a `base64` object with a `Yaml` type is not a
   candidate, because the binding offers no YAML (YML-001). No candidate gives
   `Category::Reference`, and the resolver gets no call. The operation reads only the first
   candidate (REF-006.03).
3. Bytes of an rlink (REF-007). `uri::resolve` resolves the rlink `href` against the base URI of
   the document that holds the resource (decision 4, item 5). An rlink `href` that starts with `#`
   is not a fragment reference and resolves as a relative reference (REF-007.05). A `None` result of
   `uri::resolve` (a relative `href` and no base URI) gives `Category::Reference` before
   `Resolver::resolve`, and the resolver gets no call.
4. Bytes of a `base64` object. The new crate-private `base64::decode(&str) -> Option<Vec<u8>>`
   decodes by RFC 4648, Section 4, and gives `None` for a text that `is_valid` rejects.
   `src/v1/datatype.rs` declares the module as `pub(crate) mod base64;`, so `resolve.rs` can call
   it. `None` gives `Category::Reference`. A `Base64Datatype` never holds such a text (Context 2),
   so only a defect reaches that branch. The resolver gets no call (REF-006.04).
5. The read of a URI. The operation calls `resolver.resolve(uri)` once. A `ResolverError` gives an
   `Error` in its category with the message of decision 7. Then `uri::parse_uri` must accept the
   retrieval URI, or the operation gives `Category::Read` (REF-010.03).
6. Hashes (REF-008). For bytes of an rlink, the operation checks each `hash` of the rlink in
   document order, after the read and before the parse. A listed algorithm gives the digest of
   the bytes from `sha2` or `sha3`, in lowercase hexadecimal digits. It must equal the value
   after ASCII lowercase conversion. `HashAlgorithm::Unlisted` is not supported. A digest that
   differs or an algorithm that is not supported gives `Category::Integrity`. The `HashAlgorithm` enum of the
   model holds the eight names, so the operation compares no text.
7. Format (REF-009). The operation skips leading bytes `EF BB BF`, space, tab, line feed and
   carriage return, in any order. When the next byte is `{`, `parse` reads the whole bytes, with
   the mark, and its error is the error of the operation (REF-009.05). Otherwise, also for empty
   bytes, the operation gives `Category::Parse` (REF-009.03, REF-009.04).

### 6. The document types of each reference (REF-004)

The allowed root keys, in the order of the message:

| Reference | Allowed root keys |
|---|---|
| `Profile(_)` | `catalog`, `profile` |
| `SystemSecurityPlan` | `catalog`, `profile` |
| `AssessmentPlan` | `system-security-plan` |
| `AssessmentResults` | `assessment-plan` |
| `PlanOfActionAndMilestones` | `system-security-plan` |
| `ComponentDefinition(_)` | `component-definition` |

The table is a constant in `src/v1/resolve.rs`, with a comment that cites the metaschema file of
each row (Context 4). The check runs after the parse. Another root key gives
`Category::DocumentTypeMismatch`. The module hard-codes the table, because `data/` does not vendor
the metaschema and a vendor step for four descriptions adds more than it proves.

### 7. Errors

No operation of the crate logs, and this one does not either. Each failure returns an `Error`.
Each failure is final for the call: the operation does not retry and does not try a second
candidate. `<uri>` is the URI that the operation gives to the resolver, and `<ref>` is the text of
decision 2, step 2, such as `import 0 of the profile`.

| Condition | Category | Message |
|---|---|---|
| The base URI is not a URI | `Reference` | `the base URI is not an absolute URI: <base>: <reason> at byte <offset>` |
| The reference does not fit the document | `Access` | `the document has no <ref>: it is a <root key>`, or `the profile has no import <i>: it has <n> imports` with the same form for a component definition |
| The `href` is not a URI reference | `Reference` | `the href is not a URI reference: <href>: <reason> at byte <offset>` |
| A profile import has no `href` | `Access` | `the profile import <i> has no href` |
| A relative `href` with no base URI | `Reference` | `the href <href> is relative, and the caller gives no base URI` |
| A relative rlink `href` with no base URI | `Reference` | `the rlink href <href> is relative, and the caller gives no base URI` |
| No resource has the UUID | `NotFound` | `no back-matter resource has the uuid <uuid>` |
| The resource has no candidate | `Reference` | `the resource <uuid> has no rlink or base64 object that the binding can read` |
| The `base64` value does not decode | `Reference` | `the base64 object of resource <uuid> is not valid base64` |
| The resolver reports not-found | `NotFound` | `the resolver cannot find <uri>: <message>` |
| The resolver reports a read error | `Read` | `the resolver cannot read <uri>: <message>` |
| The retrieval URI is not a URI | `Read` | `the retrieval URI of <uri> is not an absolute URI: <retrieval URI>` |
| An algorithm that is not supported | `Integrity` | `the binding does not support the hash algorithm <algorithm> of <uri>` |
| A digest that differs | `Integrity` | `the <algorithm> digest of <uri> differs from the hash value` |
| The first byte is not `{` | `Parse` | `the target <uri> is not JSON, and the binding offers no YAML` |
| The target is not valid JSON OSCAL | as `parse` | the error of `parse` |
| Another document type | `DocumentTypeMismatch` | `the target of <ref> is not a catalog or a profile: it is a <root key>`, with one or more allowed keys joined by `, ` and ` or ` |

For a target of a `base64` object, `<uri>` is `the base64 object of resource <uuid>`.

### 8. Validation and invariants

1. `base_uri`: optional, any `&str`, checked by `parse_uri` (decision 2, step 1).
2. `reference`: checked against `document` (decision 2, step 2).
3. `Retrieved::new` accepts each value. The operation checks the retrieval URI after the read,
   because REF-010 names the check as a step of the operation.
4. `ResolverError::not_found` and `ResolverError::read` accept each message.
5. The resolver gets only absolute URIs with no fragment. `resolve.rs` owns this invariant: one
   private function, `read`, is the only caller of `Resolver::resolve`, and its input is the output
   of `uri::resolve`, which has a scheme and no fragment.
6. Each earlier import resolves at most once. The cache of decision 4, item 3, owns this
   invariant.

### 9. Dependencies

`Cargo.toml` gets `sha2 = { version = "0.11", default-features = false }` and
`sha3 = { version = "0.12", default-features = false }`. The check needs neither `alloc` nor `oid`.
Source: #21 item 7 names the RustCrypto crates. Alternative: a SHA-2 and SHA-3 implementation in
the crate, as `uuid/sha1.rs` holds SHA-1. Eight algorithms need much more code than one, and #21
names the crates.

### 10. The corpus adapter

`src/v1/corpus/resolve_import.rs` has the adapter of `resolve-import`, with no input form and the
fields `expected`, `expected-category`, `expected-base-uri` and `expected-requests`. Its entry in
`ADAPTERS` comes after `facade`, in the order of `OPERATIONS`. It runs the steps of the corpus
README, operation 16:

1. It parses the input with `parse`.
2. It maps `reference` to an `ImportReference` by the six forms of Context 7. Another form gives
   `<id>: reference <path> names no import reference`.
3. It reads `base-uri` as a string when it is present.
4. It reads `resolver` as an object. It builds a closure that pushes each URI to a list of
   requests and looks it up. An entry with `input` gives the bytes of
   `corpus/1.2.3/<input>` and the retrieval URI `retrieval-uri`, or the URI. An entry with
   `category` gives `ResolverError::not_found` or `ResolverError::read`. A URI that is not in the
   table gives `ResolverError::not_found`. A malformed entry gives a case error after the call.
5. With `expected-category`, the error must pass `input::check_category`. Otherwise the canonical
   form of `serialize_bytes(result.document())` must equal the canonical form of `expected`, and
   `result.base_uri()` must equal `expected-base-uri`, where `null` is `None`.
6. In each case, the list of requests must equal `expected-requests`.

The messages are `<id>: the resolution returns a target`, `<id>: the resolution fails: <error>`,
`<id>: the target differs from <expected>`, `<id>: base URI <actual>, expected <expected>` and
`<id>: requests <actual>, expected <expected>`. The readers of `resolver` and of
`expected-base-uri` go to `src/v1/corpus/input.rs`.

The change removes the 49 lines of Context 7 from `conformance/expected-failures.txt`. The 3 lines
of the cases with `yaml` `true` stay. When a case fails, the build fixes the cause in `src/v1/`.
Source: AGENTS.md, rule 7.

### 11. The record and the documents

1. `openspec/traceability.json` gets six `operations` entries after
   `oscal_bindings::v1::DocumentIdInput`:
   1. `oscal_bindings::v1::resolve_import`: REF-002, REF-003, REF-004, REF-005, REF-006, REF-007,
      REF-008, REF-009, REF-010, REF-013 and REF-014.
   2. `oscal_bindings::v1::Resolver`: REF-001.
   3. `oscal_bindings::v1::Retrieved`: REF-001 and REF-010.
   4. `oscal_bindings::v1::ResolverError`: REF-001.
   5. `oscal_bindings::v1::ImportReference`: REF-004 and REF-010.
   6. `oscal_bindings::v1::ResolvedImport`: REF-010.
2. `cargo xtask requirements` sets REF-001 to REF-010, REF-013 and REF-014 to `implemented`. The
   binding checker with `--write` refreshes the corpus result, the badge and `docs/conformance.md`.
   The badge percentage is the floor of 103 × 100 / 157, which is 65.
3. `xtask/src/surface/tests.rs`: `PUBLIC_OPERATIONS` becomes `[&str; 47]` with the six names, and
   the listing of `current_operations_cover_their_items` gets one line for each of them:
   `pub fn oscal_bindings::v1::resolve_import`, `pub trait oscal_bindings::v1::Resolver`,
   `pub struct oscal_bindings::v1::Retrieved`, `pub struct oscal_bindings::v1::ResolverError`,
   `pub enum oscal_bindings::v1::ImportReference` and
   `pub struct oscal_bindings::v1::ResolvedImport`.
4. `src/lib.rs` and `src/v1.rs`: the module docs name `resolve_import` and `Resolver`.
5. `docs/limits.md`: the `max-depth` row names `resolve_import`, because its parse of a target
   uses the JSON reader. The last paragraph states that `resolve_import` applies no limit to the
   size of a target or to the number of earlier imports that a search resolves.
6. `README.md`:
   1. The note "Early development" names the resolution of import references.
   2. "What works today" gets the bullet "Import resolution", which names `resolve_import`,
      `Resolver`, `Retrieved`, `ResolverError`, `ImportReference` and `ResolvedImport`.
   3. The corpus paragraph names the `resolve-import` cases and states "186 expected failures".
   4. The sentence about dependencies states five dependencies: `getrandom`, `regex`, `ryu-js`,
      `sha2` and `sha3`.
   5. The sentence "The release does not offer profile resolution or reference resolution yet."
      stays, because the released crate 0.2.0 does not offer it.
7. `deny.toml`: the comment names `getrandom`, `ryu-js`, `regex`, `sha2` and `sha3`.
8. `.agents/summary/dependencies.md`: `[dependencies]` names `sha2` 0.11 and `sha3` 0.12 and
   their reason, REF-008.
9. `AGENTS.md`, outside the contract block: rows for `src/v1/resolve.rs`,
   `src/v1/resolve/tests.rs` and `src/v1/corpus/resolve_import.rs`. The row of `src/v1.rs` names
   the resolution items. The row of the datatype files names the reference resolution of RFC 3986
   and the base64 decoder.
10. `DEVELOPING.md`: lines for `src/v1/resolve.rs`, `src/v1/resolve/tests.rs` and
    `src/v1/corpus/resolve_import.rs` in the source layout. The lines of `datatype/uri.rs` and
    `datatype/base64.rs` name the resolution and the decoder.

### 12. The tests

`src/v1/resolve/tests.rs` holds the scenario tests. Each test cites its scenarios in a `/// spec:`
line. The tests read the files of `corpus/1.2.3/documents/` from the pinned archive with
`crate::v1::pattern::tests::pinned_archive()`, and parse the input documents with `parse`. Each
test that uses a corpus input gives the base URI and the resolver table of the corpus case with
the same input and reference. A test sets a model field only where the table says so.

1. `P` is `documents/resolution/profile-hrefs.json` and `F` is
   `documents/resolution/profile-fragments.json`.
2. `K` is the bytes of `documents/valid/catalog.json`, and `M` is the bytes of
   `documents/valid/minimal-catalog.json`.
3. `D2`, `D3`, `DM` and `DC` are `component-definition-two-imports.json`,
   `component-definition-three-imports.json`, `component-definition-missing-fragment.json` and
   `component-definition-chained-imports.json` in `documents/resolution/`.
4. A recording resolver pushes each URI to a list and gives the bytes of a table. "No request"
   means that the list is empty.

| # | Test | spec | Check |
|---|---|---|---|
| 1 | `resolver_reads_the_target` | REF-001.01, REF-003.02 | `P` import 0 with no base URI and `K` for `https://example.org/c/catalog.json` returns a catalog, and the requests are that URI. |
| 2 | `resolver_not_found` | REF-001.02 | `P` import 0 with a resolver that gives `not_found` gives `Category::NotFound`. |
| 3 | `resolver_read_error` | REF-001.03 | `P` import 0 with a resolver that gives `read` gives `Category::Read`. |
| 4 | `relative_base_uri` | REF-002.01 | `P` import 1 with the base `p/profile.json` gives `Category::Reference`. |
| 5 | `relative_base_uri_and_absolute_href` | REF-002.02 | `P` import 0 with the base `p/profile.json` gives `Category::Reference` and no request. |
| 6 | `base_uri_with_a_fragment` | REF-002.03 | `P` import 1 with the base `https://example.org/p/profile.json#top` requests `https://example.org/p/catalog.json`. |
| 7 | `relative_href` | REF-003.01, REF-004.03 | `P` import 2 with the base `https://example.org/a/b/ssp.json` requests `https://example.org/a/profiles/moderate.json`, and returns a profile for the bytes of `documents/valid/profile.json`. |
| 8 | `relative_href_with_no_base_uri` | REF-003.03, ERR-009.03 | `P` import 1 with no base gives `Category::Reference`, `is(Category::Parse)` and `is(Category::NotFound)` are false, and no request. |
| 9 | `href_with_a_fragment` | REF-003.04 | `P` import 3 with the base `https://example.org/p/profile.json` requests `https://example.org/p/catalog.json`. |
| 10 | `absolute_href_with_dot_segments` | REF-003.05 | `P` import 4 requests `https://example.org/c/catalog.json`. |
| 11 | `no_other_normalization` | REF-003.06 | `P` import 5 requests `https://EXAMPLE.org/c/catalog.json`. |
| 12 | `more_dot_segments_than_the_base_path` | REF-003.07 | `P` import 6 with the base `https://example.org/b/c/profile.json` requests `https://example.org/catalog.json`. |
| 13 | `strict_parser` | REF-003.08 | `P` import 7 with the base `http://example.org/b/c/profile.json` requests `http:catalog.json`. |
| 14 | `ssp_imports_a_catalog` | REF-004.01 | The `import-profile` of `documents/resolution/ssp-links.json`, resolved to `K`, returns a catalog. |
| 15 | `ap_imports_a_profile` | REF-004.02 | The `import-ssp` of `documents/valid/assessment-plan.json`, resolved to `documents/valid/profile.json`, gives `Category::DocumentTypeMismatch`, and the message holds `system-security-plan`. |
| 16 | `ar_imports_an_ssp` | REF-004.04 | The `import-ap` of `documents/valid/assessment-results.json`, resolved to `documents/valid/system-security-plan.json`, gives `Category::DocumentTypeMismatch`, and the message holds `assessment-plan`. |
| 17 | `component_definition_imports_a_component_definition` | REF-004.05 | `D2` import 0, resolved to `documents/valid/component-definition.json`, returns a component definition. |
| 18 | `profile_imports_an_ssp` | REF-004.06 | `P` import 0, resolved to `documents/valid/system-security-plan.json`, gives `Category::DocumentTypeMismatch`, and the message holds `catalog` and `profile`. |
| 19 | `fragment_names_a_resource` | REF-005.01, REF-006.01, REF-007.01 | Import 0 of `documents/resolution/profile-nist-sp800-53-rev5-low-baseline.json`, with the base URI of its corpus case, requests only the URI of the JSON rlink of the resource, resolved against that base URI. |
| 20 | `fragment_with_no_resource` | REF-005.02 | `F` import 1 gives `Category::NotFound` and no request. |
| 21 | `profile_import_does_not_search_another_import` | REF-005.03 | `F` import 2, with the table of its corpus case, gives `Category::NotFound` and no request. |
| 22 | `component_definition_searches_an_earlier_import` | REF-005.04, REF-013.03 | `D2` import 1 requests `https://example.org/d/first.json` and then `https://example.org/d/second.json`, and returns a component definition with the base URI `https://example.org/d/second.json`. |
| 23 | `uuid_in_another_case` | REF-005.05 | `F` import 3 gives `Category::NotFound`. |
| 24 | `media_types` | REF-014.01, REF-014.02 | `media_kind` gives `Json` for `Application/JSON; charset=utf-8` and `application/oscal.catalog+json`, `Yaml` for `application/oscal.catalog+yaml` and `application/yaml`, and `Other` for `application/oscal.catalog+zip` and `application/xml`. `F` import 13 requests `https://example.org/c/catalog.json`, and `F` import 14 gives `Category::Reference` and no request. |
| 25 | `no_candidate` | REF-006.02 | The `import-profile` of `documents/valid/system-security-plan.json` with no base URI gives `Category::Reference` and no request. |
| 26 | `first_candidate_fails` | REF-006.03 | `F` import 4, with a table that has no entry, gives `Category::NotFound`, and the requests are only `https://example.org/c/one.json`. |
| 27 | `base64_after_the_rlinks` | REF-006.04, REF-007.02, REF-010.02 | `F` import 5 with the base `https://example.org/p/profile.json` returns the catalog of `M`, the base URI `https://example.org/p/profile.json`, and no request. With no base URI, the base URI of the result is `None`. |
| 28 | `yaml_rlink_before_a_json_rlink` | REF-006.05 | `F` import 6 requests only `https://example.org/c/catalog.json`. |
| 29 | `only_a_yaml_rlink` | REF-006.06 | `F` import 7 gives `Category::Reference` and no request. |
| 30 | `yaml_rlink_and_base64` | REF-006.08 | `F` import 8 returns a catalog and makes no request. |
| 31 | `yaml_base64` | REF-006.09 | `F` import 9 gives `Category::Reference`. |
| 32 | `rlink_href_that_starts_with_a_hash` | REF-007.05 | `F` import 10 with the base `https://example.org/p/profile.json` requests `https://example.org/p/profile.json`. |
| 33 | `hash_matches` | REF-008.01 | `F` import 11, with `K` for `https://example.org/c/catalog.json`, returns a catalog. |
| 34 | `hash_differs` | REF-008.02 | `F` import 11, with `M` for that URI, gives `Category::Integrity`. |
| 35 | `hash_in_uppercase` | REF-008.03 | `F` import 12, with `K`, returns a catalog. |
| 36 | `hash_algorithm_not_supported` | REF-008.04, ERR-009.04 | `F` import 15, with `K`, requests `https://example.org/c/catalog.json`, then gives `Category::Integrity` with the name of the algorithm in the message. `is(Category::Parse)` and `is(Category::Reference)` are false. |
| 37 | `hash_matches_and_hash_not_supported` | REF-008.05 | `F` import 16, with `K`, gives `Category::Integrity`. |
| 38 | `json_after_a_line_feed` | REF-009.01 | `P` import 0, with `documents/resolution/catalog-after-line-feed.json`, returns a catalog. |
| 39 | `xml_target` | REF-009.03 | `P` import 0, with `documents/resolution/short.xml`, gives `Category::Parse`, and the message holds `offers no YAML`. |
| 40 | `yaml_target` | REF-009.04 | `P` import 0, with the bytes `catalog:\n`, gives `Category::Parse`. |
| 41 | `byte_order_mark_before_json` | REF-009.05 | `P` import 0, with `EF BB BF` and then `M`, gives `Category::Parse`, with the message of `parse` for the same bytes, and the message does not hold `offers no YAML`. |
| 42 | `retrieval_uri_is_the_base_uri` | REF-010.01 | `P` import 0, with `K` and the retrieval URI `https://example.org/v2/catalog.json`, gives that base URI. |
| 43 | `relative_retrieval_uri` | REF-010.03 | `P` import 0, with `K` and the retrieval URI `catalog.json`, gives `Category::Read`. |
| 44 | `search_stops_at_the_first_match` | REF-013.01 | `D3` import 2 requests only `https://example.org/d/first.json` and `https://example.org/d/second.json`. |
| 45 | `earlier_import_fails` | REF-013.02 | `DM` import 1, with `documents/valid/profile.json` for `https://example.org/d/first.json`, gives `Category::DocumentTypeMismatch`. |
| 46 | `earlier_import_resolves_once` | REF-013.04 | `DC` import 2 requests `https://example.org/d/first.json`, `https://example.org/d/second.json` and `https://example.org/d/third.json`, in that order and each once. |
| 47 | `resolver_is_not_called_before_a_read` | | `F` import 1 with the base `https://example.org/p/profile.json`, `P` import 1 with no base URI, and `P` import 0 with the base `p/profile.json` each give an error and no request. Also, `F` import 13 with the `href` of the rlink of its resource set to `catalog.json` and no base URI gives `Category::Reference`, the message `the rlink href catalog.json is relative, and the caller gives no base URI`, and no request. |
| 48 | `reference_that_does_not_fit` | | `ImportReference::Profile(8)` on `P`, `ImportReference::SystemSecurityPlan` on `P`, and `ImportReference::PlanOfActionAndMilestones` on `documents/valid/plan-of-action-and-milestones.json` with `import_ssp` set to `None` each give `Category::Access` and no request. Also, `ImportReference::Profile(0)` on `P` with the `href` of import 0 set to `None` gives `Category::Access`, the message `the profile import 0 has no href`, and no request. |
| 49 | `each_supported_algorithm` | | For each of the eight listed algorithms, the hash check of the bytes `abc` passes for the example digest of FIPS 180-4 or FIPS 202 on the NIST CSRC example page, and fails with `Category::Integrity` for that digest with its last digit changed. |
| 50 | `trait_object_resolver` | | A `&mut dyn Resolver` of a struct that implements `Resolver` gives the result of test 1. |

The tests cite 56 distinct scenarios: the 54 scenarios of REF-001 to REF-010, REF-013 and REF-014
that apply to a binding without YAML, and ERR-009.03 and ERR-009.04. The two scenarios that need
YAML, REF-006.07 and REF-009.02, have no test.

Other tests:

1. `src/v1/datatype/uri.rs`, in its `tests` module: `resolve_gives_the_rfc_3986_examples` checks
   each normal and abnormal example of RFC 3986, Sections 5.4.1 and 5.4.2, against the base
   `http://a/b/c/d;p?q`, with the fragment removed from the expected text.
   `resolve_without_a_base` checks that an absolute reference loses its dot segments and fragment,
   and that a relative reference gives `None`. `remove_dot_segments_of_section_5_2_4` checks the
   two examples of Section 5.2.4 and the paths `/..`, `/.`, `..` and `.`.
2. `src/v1/datatype/base64.rs`, in its `tests` module: `decode_gives_the_rfc_4648_vectors`
   checks the seven vectors of RFC 4648, Section 10, from `""` to `foobar`.
3. `src/v1/corpus/tests.rs`: `adapters_follow_the_operation_order` gets `resolve-import` after
   `facade`. The new test `resolve_import_adapter_reports_mismatches` runs the adapter on
   synthetic cases and checks the messages `the resolution returns a target`, `base URI`,
   `requests` and `names no import reference`.

The scenario tests read archive files, so they need `OSCAL_SPECS_ARCHIVE`, as the other archive
tests do (AGENTS.md, rule 1). The corpus run of `run_corpus` is the integration test.

## Risks / Trade-offs

1. [A corpus case gives another result than the corpus states.] → Tests 1 to 50 and the corpus run
   show the difference. The build fixes the cause in `src/v1/` and does not list the case as an
   expected failure.
2. [A test fixture of the archive changes in a later pin.] → The tests name the fixture files, and
   a pin move runs them again.
3. [Two new library dependencies.] → Both have the license and the Rust floor of the project.
   `cargo deny check` checks the licenses, and the `default-features = false` setting keeps the
   dependency set small.
4. [Six new public items increase the surface.] → Each item has a record entry, and
   `mise run surface` checks the entries (CRL-001).
5. [A search over many earlier imports calls the resolver many times.] → REF-013 requires the
   search. Each import resolves at most once, and `docs/limits.md` states that no limit applies.

## Migration Plan

No migration. The change adds items and changes no existing behavior.
