# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `validate_element` in `src/v1/element.rs` reads JSON, finds the `ElementType` with
   `schema::vendored().element(name)`, runs `Schema::check_element(element, &tree)`, and, when that
   gives no failure, runs `constraint::vendored().check(&Input::Element { .. })` and maps each
   failure with `parse::failure_entry`. Each location starts with `$[0]`. The element-type names of
   the three back-matter values are `hash`, `back-matter-resource-rlink` and
   `back-matter-resource`.
2. The schema check applies the datatype rules of #9 (PRS-016 to PRS-019, PRS-028, PRS-033). The
   schema gives `minItems: 1` to `hashes` of an rlink and to `rlinks` and `document-ids` of a
   resource. `uuid` is the only required member of a resource, `href` of an rlink, and `algorithm`
   and `value` of a hash. The `algorithm` of a hash is `anyOf` `StringDatatype` or the list of eight
   names.
3. The constraint manifest gives element context queries for these types. For example,
   `oscal-check-hash-length-SHA2-3-256` has `$[0]['hashes'][*]` for `back-matter-resource-rlink`,
   and `oscal-unique-resource-rlink-href` has `$[0]` for `back-matter-resource`. The entries for the
   hash algorithm and the document-id scheme have `allow-other: true`.
4. The generated model has `Hash`, `HashAlgorithm` (eight listed variants and
   `Unlisted(StringDatatype)`), `BackMatterResourceRlink`, `BackMatterResource` and `DocumentId`,
   each with `#[non_exhaustive]`, public fields and a `new` that takes the required fields. Each
   scalar type has a private field, so `<Scalar>::new` is its only constructor. A failure of `new`
   is an error in `Category::Builder` (decision 4 of #10, which cites ERR-013.01).
5. `src/v1/model/codec.rs` implements `Decode` and `Encode` for each model type.
   `codec::decode::<T>(&tree)` builds a value from a tree that the schema check accepted. A failure
   is a `Category::Parse` error whose message starts with `codec::INTERNAL`. The encoder writes no
   empty array and no absent member (`Object::array`, `Object::optional`).
6. `src/v1/uuid.rs` has `Uuid::v5`, `Display` in lowercase, and the namespace constant
   `BACK_MATTER_RESOURCE_NAMESPACE`. Its tests check the two keys of BMB-004.01 and BMB-004.03.
   `mod uuid` in `src/v1.rs` has `expect(dead_code)` with the reason
   `the back-matter builder and profile resolution of later issues derive identifiers`. The module
   has no UUID version 4 and the crate has no random source.
7. `[dependencies]` holds `ryu-js` and `regex`. `.agents/summary/dependencies.md` states: keep the
   dependency set unchanged unless a requirement demands otherwise. `getrandom` 0.4.4 is in
   `fuzz/Cargo.lock`. Its license is `MIT OR Apache-2.0` and its `rust-version` is 1.85.
8. The corpus has 5 `build-hash`, 4 `build-rlink` and 9 `build-resource` cases. Each has the reason
   `not run: no adapter for <operation>` in `conformance/expected-failures.txt`, which has 253
   expected failures. A builder case has `arguments` and one of `expected-element`,
   `expected-uuid` or `expected-category`, and can have `expected-constraints`. For an item of
   `hashes`, `rlinks` or `document-ids`, the README states: "the runner gives the builder the
   element of the binding with the same JSON. The runner does not validate the item."
9. `build-resource/invalid-document-id` gives the item `{"identifier": ""}`.
   `StringDatatype::new("")` fails, so no `DocumentId` of the model holds this JSON.

## Goals / Non-Goals

**Goals:**

1. One element check for `validate_element` and the three builders. Thus a built element and the
   same standalone element give the same failures.
2. Each error of a builder is in `Category::Builder` (ERR-013).
3. No change to the behavior of an existing operation.

**Non-Goals:**

1. A builder for `props`, `citation`, `base64` or `remarks` of a resource. BMB-003 names none of
   them. A caller sets these public fields on the result.
2. A YAML form or a non-raising form of a builder. No contract requirement defines one.

## Decisions

### 1. Builder structs, not functions with `Option` arguments

```rust
#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug)]
pub struct HashBuilder { /* private */ }
impl HashBuilder {
    pub fn new(value: impl Into<String>) -> HashBuilder;
    pub fn algorithm(self, algorithm: impl Into<String>) -> HashBuilder;
    pub fn build(&self) -> Result<Hash, Error>;
}

#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug)]
pub struct RlinkBuilder { /* private */ }
impl RlinkBuilder {
    pub fn new(href: impl Into<String>) -> RlinkBuilder;
    pub fn media_type(self, media_type: impl Into<String>) -> RlinkBuilder;
    pub fn hashes(self, hashes: impl IntoIterator<Item = Hash>) -> RlinkBuilder;
    pub fn build(&self) -> Result<BackMatterResourceRlink, Error>;
}

#[must_use = "a builder makes no element until build is called"]
#[derive(Clone, Debug, Default)]
pub struct ResourceBuilder { /* private */ }
impl ResourceBuilder {
    pub fn new() -> ResourceBuilder;
    pub fn title(self, title: impl Into<String>) -> ResourceBuilder;
    pub fn description(self, description: impl Into<String>) -> ResourceBuilder;
    pub fn rlinks(self, rlinks: impl IntoIterator<Item = BackMatterResourceRlink>) -> ResourceBuilder;
    pub fn identifier(self, identifier: impl Into<String>) -> ResourceBuilder;
    pub fn key(self, key: impl Into<String>) -> ResourceBuilder;
    pub fn document_ids(self, document_ids: impl IntoIterator<Item = DocumentIdInput>) -> ResourceBuilder;
    pub fn build(&self) -> Result<BackMatterResource, Error>;
}

#[derive(Clone, Debug)]
pub struct DocumentIdInput { /* private */ }
impl DocumentIdInput {
    pub fn new(identifier: impl Into<String>) -> DocumentIdInput;
    pub fn scheme(self, scheme: impl Into<String>) -> DocumentIdInput;
}
```

The four types are in `src/v1/builder.rs`. `src/v1.rs` declares `mod builder;` and adds
`pub use builder::{DocumentIdInput, HashBuilder, ResourceBuilder, RlinkBuilder};`. The model types
of the signatures are `crate::v1::model::{Hash, BackMatterResourceRlink, BackMatterResource}`.

Reason: the resource builder has six optional inputs. With `Option` arguments, a call is
`build_resource(None, None, None, None, Some(key), None)`. A reader cannot check that call, and a
call that swaps the title and the description compiles. A setter names each input, and an omitted
input is the start state of the builder. The standard library uses this form for the same
problem (`std::thread::Builder`, `std::fs::OpenOptions`). The generated model rejected builders
in decision 7 of #10 because they added 185 public types. Here the contract defines three.

Rules of the form:

1. `new` takes the required input of BMB-001 and BMB-002. A resource has no required input.
2. Each setter stores its input and returns the builder. A second call of one setter replaces the
   first value. A setter does no check.
3. A list setter collects its items into a `Vec`. A call with no items stores an empty list, and
   an empty list is an error of `build` (decision 4).
4. `build` takes `&self`, so one builder can build more than one element. Two calls of `build` on
   one `ResourceBuilder` with no key and no identifier give two different identifiers.
5. `ResourceBuilder` implements `Default`, which gives the value of `new`. Reason: clippy
   `new_without_default` fails for a `new` with no arguments under `-D warnings`.

`DocumentIdInput` is the raw item of `ResourceBuilder::document_ids` (decision 2). It has private
fields, so a later field breaks no caller.

Rejected alternative: an input struct with `..Default::default()`. A struct literal outside the
crate needs public fields with no `#[non_exhaustive]`. Thus a later input breaks each caller.

### 2. A scalar input is a string, and a list item is a model value

A scalar input is `impl Into<String>`. Source: BMB-001.02 passes the algorithm "as a string", and
BMB-001.03 and PRS-017.09 require the builder to reject ` SHA-256` and `a b`. A typed scalar input
such as `StringDatatype` would reject these values before the builder runs.

A list item of `hashes` and `rlinks` is the model value: `Hash` or `BackMatterResourceRlink`.
Source: the corpus README gives the builder "the element of the binding with the same JSON". Thus
a caller gives the result of `HashBuilder::build` to `RlinkBuilder::hashes`, and the result of
`RlinkBuilder::build` to `ResourceBuilder::rlinks`.

A list item of `document-ids` is the raw `DocumentIdInput` (identifier and optional scheme, both
strings). Source: BMB-003.03 requires the builder to report an invalid list item, and the corpus
README (case field 6) states "The builder must report the error of an invalid item". The item of
`build-resource/invalid-document-id` is `{"identifier": ""}`. `StringDatatype::new("")` fails, so
no `DocumentId` of the model can hold it (Context 9). With a `DocumentId` as the item, the
constructor would fail before `ResourceBuilder::build` runs. With a raw item, `build` reports the
error of the item at `$[0]['document-ids'][<n>]`. The other two item types need no raw form: no
corpus case gives them an item with an invalid scalar, and a `Hash` or an rlink that the element
check rejects still reaches `build`.

A model value holds only scalars that passed their datatype check (Context 4). An item can still
fail the element check, for example a SHA-256 hash with 63 digits or two rlinks with one `href`.
The builder checks each item in its place in the element (decision 3), so it reports these
errors (BMB-003, corpus README).

The `build-resource` adapter builds each `document-ids` item with `DocumentIdInput`, so a corpus
case with an invalid document identifier reaches `build`. The adapter builds `hashes` and
`rlinks` items with the public constructors of the model, as a caller does, and reports a
constructor error as the error of the case (decision 7). Source: decision 4 of #10 puts each
constructor failure in the builder-error category.

### 3. The pipeline of `build`

Each `build` makes a JSON tree of the element, checks it, and decodes it:

1. The builder makes a `json::Value::Object` with one member for each input that the caller gave.
   The members are in the order of the model. A hash has `algorithm` and `value`. An rlink has
   `href`, `media-type` and `hashes`. A resource has `uuid`, `title`, `description`,
   `document-ids` and `rlinks`. A scalar input is a `Value::String`. A list is a `Value::Array`, also when it is empty. An
   omitted input gives no member, so it is absent from the result (BMB-002, BMB-003).
2. A hash with no algorithm gets the member `"algorithm": "SHA-256"` (BMB-001).
3. Each `Hash` or rlink item becomes a `Value` with `json::read(&codec::encode_bytes(item))`. Each
   `DocumentIdInput` becomes a `Value::Object` with `identifier` and, when given, `scheme`, both
   `Value::String`.
4. The new crate-private function `element::check(element, &tree) -> Vec<Entry>` runs the schema
   check and, with no schema failure, the constraint check. `validate_element` calls the same
   function after it reads the input (Goal 1).
5. With one or more failures, `build` returns the builder error of decision 4 with the failures as
   its entries.
6. With no failure, `build` returns `codec::decode::<T>(&tree)`. `T` is `Hash`,
   `BackMatterResourceRlink` or `BackMatterResource`. The decoder maps an algorithm string to its
   listed variant or to `HashAlgorithm::Unlisted` (BMB-001.04).

The private function `builder::finish::<T: Decode>(type_name: &str, tree: &Value)` holds steps 4
to 6 for the three builders. It gets the `ElementType` with
`schema::vendored().element(type_name).expect("names.json has the element type")`. The three
names are constants of `builder.rs`, and test 24 of decision 9 checks each one, so the `expect`
cannot fail for the vendored data.

Rejected alternative: build the model value first, and then encode it for the check. The encoder
writes no empty array (Context 5), so the check cannot see an empty list. Also, a string such as
` SHA-256` cannot become a model value.

### 4. The identifier of a resource and the errors of `build`

`ResourceBuilder::build` sets `uuid` before step 1 of decision 3:

1. A key and an identifier: the error `the resource has a key and an identifier` (BMB-004.04).
2. An empty key: the error `the key of the resource is empty` (BMB-004.05).
3. An identifier: `uuid` is the identifier text. The schema check decides its validity, for
   example `x` fails at `$[0]['uuid']`.
4. A key: `uuid` is `Uuid::v5(BACK_MATTER_RESOURCE_NAMESPACE, key).to_string()` (BMB-004). The
   name is the UTF-8 bytes of the key. A key has no other rule (`docs/back-matter-keys.md` of the
   archive).
5. Neither: `uuid` is a fresh UUID version 4 (decision 5).

Each error of the three builders:

| Condition | Message | Entries | Recoverable |
|---|---|---|---|
| Key and identifier | `the resource has a key and an identifier` | none | yes, the caller removes one input |
| Empty key | `the key of the resource is empty` | none | yes |
| The schema or the constraint check fails | `the <element type> element is not valid` | one for each failure, at `$[0]..`, an `id` for a constraint failure | yes, the caller corrects the input that the location names |
| The operating system gives no random bytes | `the operating system gives no random bytes for the resource identifier: <getrandom error>` | none | yes, the caller can retry or give a key or an identifier |
| `json::read` of an encoded item, or `codec::decode` after a check with no failure, fails | the message of the reader or the decoder, which starts with `internal error` for the decoder | none | no, a defect of the crate |

Each error is `Error::new(Category::Builder, message)`, and the error carries no path, no limit
and no version. `build` returns the first error in the order of the table. Source of the category
of each row: ERR-013 for the input errors. ERR-001 requires one category for each error
situation. The builder is the operation that fails in the last two rows, so they are builder
errors too.
The crate writes no log, and the builders add none.

A builder error carries the failures of the element check as its entries. ERR-010 limits the
properties of an error to the limit and the version, and an entry is not a property. Reason: the
location and the `id` of an entry tell the caller which input to correct, and the corpus compares
them for a case with `expected-constraints` (decision 7).

### 5. A fresh identifier is a UUID version 4 from `getrandom`

`src/v1/uuid.rs` gets `Uuid::v4(random: [u8; 16]) -> Uuid`. It keeps the bytes, and sets the
version bits (`bytes[6] = (bytes[6] & 0x0f) | 0x40`) and the variant bits
(`bytes[8] = (bytes[8] & 0x3f) | 0x80`) of RFC 9562, Section 5.4. The function is pure, so a test
gives it fixed bytes. The builder fills the 16 bytes with `getrandom::fill`.

`Cargo.toml` gets `getrandom = "0.4.4"` in `[dependencies]`. Source: BMB-003.01 requires a fresh
unique identifier, RFC 9562, Section 6.9 recommends a cryptographically secure random source, and
the standard library documents none. The project rule of Context 7 allows a dependency that a
requirement demands. `getrandom` 0.4.4 meets `deny.toml` and the Rust 1.85 floor. The rejected
alternative, the hash keys of `std::collections::hash_map::RandomState`, has no documented
randomness.

`mod uuid` in `src/v1.rs` loses its `expect(dead_code)` attribute. `RESOLVED_CATALOG_NAMESPACE`
gets the attribute
`#[cfg_attr(not(test), expect(dead_code, reason = "profile resolution of a later issue derives the identifier of a resolved catalog"))]`,
because only the tests use it after this change. Source: AGENTS.md, rule 3.

### 6. Validation of the inputs

The element check owns each rule of an input, so the builders and `validate_element` apply the
same rules (PRS-016). No input has a length limit.

| Builder | Input | Required | Rule | Failure location |
|---|---|---|---|---|
| hash | value | yes | `StringDatatype`, and the hash-length entries of the manifest for the algorithm | `$[0]['value']` |
| hash | algorithm | no, `SHA-256` | `StringDatatype` or a listed name | `$[0]['algorithm']` |
| rlink | href | yes | `URIReferenceDatatype` with the RFC 3986 check of PRS-017 | `$[0]['href']` |
| rlink | media type | no | `StringDatatype` | `$[0]['media-type']` |
| rlink | hashes | no | one or more items, each a valid hash in place | `$[0]['hashes']..` |
| resource | title | no | `MarkupLineDatatype` | `$[0]['title']` |
| resource | description | no | `MarkupMultilineDatatype` | `$[0]['description']` |
| resource | identifier | no | `UUIDDatatype`, not with a key | `$[0]['uuid']` |
| resource | key | no | not empty, not with an identifier | no entry |
| resource | rlinks | no | one or more items, each valid in place, no two with the same `href` and media type | `$[0]['rlinks']..` |
| resource | document identifiers | no | one or more `DocumentIdInput` items, each valid in place (identifier `StringDatatype`, scheme `URIDatatype`) | `$[0]['document-ids']..` |

The builders apply no limit. They read no JSON of the caller. The tree of an item has a depth of
three or less, so the `max-depth` limit of the reader in step 3 of decision 3 cannot apply.

Ownership of the invariants:

1. Each error of a builder is in `Category::Builder`. `builder.rs` owns this invariant, because
   it makes each error of the three `build` methods, also from an error of the reader or the
   decoder.
2. A built element passes the element check. `builder::finish` owns this invariant, because it is
   the one function that checks and decodes.
3. A schema failure hides the constraint failures. `element::check` owns this invariant for
   `validate_element` and the builders.
4. An omitted input is absent. Step 1 of decision 3 owns this invariant, because it adds a member
   only for a given input.
5. A key gives one identifier. `Uuid::v5` and `BACK_MATTER_RESOURCE_NAMESPACE` own this invariant.

### 7. The corpus adapters

Three new modules below `src/v1/corpus/` get entries in `ADAPTERS`, in the order of `OPERATIONS`:
`build-resource`, `build-hash` and `build-rlink`, after `element-types` and before `facade`.

| Module | `input_forms` | `expected` |
|---|---|---|
| `build_resource.rs` | `[]` | `["expected-uuid", "expected-element", "expected-category", "expected-constraints"]` |
| `build_hash.rs` | `[]` | `["expected-element", "expected-category", "expected-constraints"]` |
| `build_rlink.rs` | `[]` | `["expected-element", "expected-category", "expected-constraints"]` |

`src/v1/corpus/input.rs` gets these shared readers:

1. `arguments(case, names: &[&str]) -> Result<&[(String, Value)], String>`. A missing or
   non-object `arguments` gives `<id>: arguments is not an object`. A member that is not in
   `names` gives `<id>: unknown argument <name>`.
2. `argument_string(case, name) -> Result<Option<&str>, String>`. A non-string value gives
   `<id>: argument <name> is not a string`.
3. `hash_item`, `rlink_item` and `document_id_item`. `hash_item` and `rlink_item` each have the
   type `(case, &Value) -> Result<Result<T, Error>, String>`. `document_id_item` has the type
   `(case, &Value) -> Result<DocumentIdInput, String>` and has no inner error, because the
   constructors of `DocumentIdInput` do not fail. The outer error is a malformed case: an
   item that is not an object, a member that the README does not name, or a non-string scalar. The
   inner error is the error of a model constructor. A hash item has `algorithm` and `value`. Its
   algorithm is the listed variant whose `as_str` equals the text, or
   `HashAlgorithm::Unlisted(StringDatatype::new(text)?)`. An rlink item has `href`, `media-type`
   and `hashes`. A document-id item has `identifier` and `scheme`. Its scheme is
   given to `DocumentIdInput::scheme` as the text. No item reader runs a builder, so the
   runner does not validate the item (corpus README).
4. `element_canonical(value: &Value, drop: Option<&str>) -> Result<String, String>`. It gives the
   canonical form of an object without the member `drop`.

Each adapter reads the arguments, builds the items, sets each given input and calls `build`:

1. With `expected-category`: an item error or a `build` error goes to `check_category`. A result
   gives `<id>: the builder returns an element`. After `check_category` succeeds, an adapter
   with `expected-constraints` compares `error.entries()` with
   `input::constraints(case, "expected-constraints")` as multisets of `(id, location)` pairs
   (corpus README, item 7.6). The adapter gives `<id>: missing constraint failure <id> at
   <location>` for an expected pair that no entry has, and `<id>: unexpected constraint failure
   <id> at <location>` for an entry that no expected pair has. An entry with no `id` gives the
   second message. Three enabled cases have the field: `build-hash/wrong-length`,
   `build-resource/duplicate-rlink-href` and `build-rlink/hash-wrong-length`.
2. Otherwise: an error gives `<id>: the builder fails: <error>`.
3. With `expected-element`: the canonical form of `codec::encode_bytes(&result)` must equal the
   canonical form of `expected-element`, or the adapter gives
   `<id>: element <actual> differs from <expected>`. For a `build-resource` case with no `key` and
   no `identifier`, the adapter first checks `UuidDatatype::new(&*result.uuid)` and then removes
   `uuid` before the comparison.
4. With `expected-uuid`: `&*result.uuid` must equal the text, or the adapter gives
   `<id>: uuid <actual>, expected <expected>`.

The `build-resource` adapter accepts the arguments `key`, `title`, `identifier`, `rlinks` and
`document-ids`. The `build-hash` adapter accepts `value` (required) and `algorithm`. The
`build-rlink` adapter accepts `href` (required), `media-type` and `hashes`. Source: the corpus
README, item 6 of the case fields.

The change removes the 18 lines of Context 8 from `conformance/expected-failures.txt`. When a case
fails, the build fixes the cause in `src/v1/`. Source: AGENTS.md, rule 7.

### 8. The record and the documents

1. `openspec/traceability.json` gets four `operations` entries after
   `oscal_bindings::v1::element_types`: `oscal_bindings::v1::HashBuilder` with `BMB-001` and
   `ERR-013`, `oscal_bindings::v1::RlinkBuilder` with `BMB-002` and `ERR-013`,
   `oscal_bindings::v1::ResourceBuilder` with `BMB-003`, `BMB-004` and `ERR-013`, and
   `oscal_bindings::v1::DocumentIdInput` with `BMB-003` and `ERR-013`.
2. `cargo xtask requirements` sets BMB-001 to BMB-004 and ERR-013 to `implemented`. The binding
   checker with `--write` refreshes the corpus result, the badge and `docs/conformance.md`. The
   badge percentage is the floor of 91 × 100 / 157, which is 57.
3. `xtask/src/surface/tests.rs`: `PUBLIC_OPERATIONS` becomes `[&str; 41]` with the four names,
   and the listing of `current_operations_cover_their_items` gets the lines
   `pub struct oscal_bindings::v1::HashBuilder`, `pub struct oscal_bindings::v1::RlinkBuilder`,
   `pub struct oscal_bindings::v1::ResourceBuilder` and
   `pub struct oscal_bindings::v1::DocumentIdInput`.
4. `src/lib.rs` and `src/v1.rs`: the module docs name the three builders.
5. `docs/limits.md`: the last paragraph states that `HashBuilder`, `RlinkBuilder` and
   `ResourceBuilder` apply no limit.
6. `README.md`:
   1. The note "Early development" names the back-matter builders.
   2. "What works today" gets the bullet "Back-matter builders".
   3. The crate-private list states UUID versions 4 and 5.
   4. The corpus paragraph names the `build-resource`, `build-hash` and `build-rlink` cases, and
      states "235 expected failures".
   5. The sentence about dependencies states three dependencies: `getrandom`, `regex` and
      `ryu-js`.
   6. The sentence about the 0.1 release stays, because the released crate does not offer the
      builders.
7. `deny.toml`: the comment names `getrandom` with `ryu-js` and `regex`.
8. `.agents/summary/dependencies.md`: `[dependencies]` names `getrandom` 0.4.4 and its reason,
   BMB-003.01.
9. `AGENTS.md`, outside the contract block: rows for `src/v1/builder.rs`,
   `src/v1/builder/tests.rs` and the three adapters. The row of `src/v1.rs` names the builders.
   The row of `src/v1/uuid.rs` names UUID version 4.
10. `DEVELOPING.md`: lines for the two new files below `src/v1/builder` and the three new adapters
    in the source layout. The line of `src/v1/uuid.rs` names UUID version 4.

### 9. The tests

`src/v1/builder/tests.rs` has these tests. Each test cites its scenarios in a `/// spec:` line.
`H64` is the 64-digit value `9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08`,
and `H63` is `H64` without its last digit.

| # | Test | spec | Check |
|---|---|---|---|
| 1 | `hash_with_the_default_algorithm` | BMB-001.01 | `HashBuilder::new(H64).build()` gives `HashAlgorithm::Sha256` and the value `H64`. |
| 2 | `hash_with_an_algorithm_string` | BMB-001.02 | `algorithm("SHA-512")` with `H64` twice gives `HashAlgorithm::Sha512`. |
| 3 | `algorithm_that_the_schema_rejects` | BMB-001.03, ERR-013.01 | `algorithm(" SHA-256")` gives `Category::Builder`, `is(Category::Parse)` is false, and the error has one or more entries, each at a location that starts with `$[0]['algorithm']`. |
| 4 | `algorithm_that_is_not_listed` | BMB-001.04 | `algorithm("SHA-999")` gives `HashAlgorithm::Unlisted` with `as_str` `SHA-999`. |
| 5 | `hash_value_with_the_wrong_length` | BMB-001.05 | `HashBuilder::new(H63).build()` gives `Category::Builder` with one entry, `id` `oscal-check-hash-length-SHA2-3-256`, at `$[0]['value']`. |
| 6 | `rlink_with_only_a_reference` | BMB-002.01 | The rlink of `https://example.org/a.pdf` has no media type and no hash, and `codec::encode_text` gives `{"href":"https://example.org/a.pdf"}`. |
| 7 | `rlink_with_a_media_type_and_hashes` | BMB-002.02 | `media_type("application/pdf")` and the hash of test 1 give all three fields. |
| 8 | `rlink_reference_with_a_space` | PRS-017.09 | `RlinkBuilder::new("a b").build()` gives `Category::Builder` with an entry at `$[0]['href']`. |
| 9 | `rlink_with_a_hash_of_the_wrong_length` | BMB-002 | `Hash::new(HashAlgorithm::Sha256, StringDatatype::new(H63).expect(..))` as the hash gives one entry, `id` `oscal-check-hash-length-SHA2-3-256`, at `$[0]['hashes'][0]['value']`. |
| 10 | `empty_lists_are_errors` | BMB-003 | `hashes([])` gives an entry at `$[0]['hashes']`. `rlinks([])` and `document_ids([])` give entries at `$[0]['rlinks']` and `$[0]['document-ids']`. Each error is in `Category::Builder`. |
| 11 | `resource_gets_a_fresh_identifier` | BMB-003.01 | Two calls of `build` on one builder with the title `T` give two different `uuid` values. Each passes `UuidDatatype::new`, has `4` at index 14 and one of `89ab` at index 19. |
| 12 | `omitted_inputs_are_absent` | BMB-003.02 | The identifier `0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c` and the title `T` give `{"uuid":"0c6b8f1e-4a2d-4b7e-9c3f-5d6e7f8a9b0c","title":"T"}` from `codec::encode_text`. |
| 13 | `invalid_document_identifier` | BMB-003.03 | `ResourceBuilder::new().document_ids([DocumentIdInput::new("")]).build()` gives `Category::Builder`, `is(Category::Parse)` is false, and an entry at `$[0]['document-ids'][0]`. A resource with `DocumentIdInput::new("doc-1")` keeps the item. |
| 14 | `two_rlinks_with_one_reference` | BMB-003.04 | Two rlinks of `https://example.com/a` give one entry, `id` `oscal-unique-resource-rlink-href`, at `$[0]['rlinks'][1]`. |
| 15 | `key_gives_the_identifier` | BMB-004.01 | The key `https://example.org/policies/access-control` gives `51beb3e9-30bb-535f-ba49-e68d4661aaa9`. |
| 16 | `other_inputs_do_not_change_the_identifier` | BMB-004.02 | The key of test 15 with the titles `A` and `B` gives one `uuid`. |
| 17 | `key_name_is_utf8` | BMB-004.03 | The key `https://example.org/policies/données` gives `daa01937-2576-5dc8-9fb0-4da240946a5e`. |
| 18 | `key_with_an_identifier` | BMB-004.04, ERR-013.02 | The key of test 15 and the identifier of test 12 give `Category::Builder` with no entry, and `is(Category::Parse)` is false. |
| 19 | `empty_key` | BMB-004.05 | The key `""` gives `Category::Builder` with no entry. |
| 20 | `invalid_identifier` | BMB-003 | The identifier `x` gives an entry at `$[0]['uuid']`. |
| 21 | `invalid_title` | BMB-003 | The title `a\nb` gives an entry at `$[0]['title']`. |
| 22 | `second_setter_call_replaces_the_first` | | `algorithm("SHA-384")` then `algorithm("SHA-512")` with `H64` twice gives `HashAlgorithm::Sha512`. |
| 23 | `built_resource_is_a_valid_element` | | The resource of tests 7 and 15 with the title `T` and one `DocumentIdInput` passes `validate_element` of its `codec::encode_text` as `back-matter-resource`. |
| 24 | `element_type_names_are_vendored` | | `schema::vendored().element(name)` is `Some` for the three element-type names of `builder.rs`. |

The tests cite 19 distinct scenarios: the 18 scenarios of the prefixes BMB and ERR in #20, and
PRS-017.09.

Other tests:

1. `src/v1/uuid.rs`, in its `tests` module: `v4_sets_the_version_and_the_variant` checks that
   `Uuid::v4([0; 16])` is `00000000-0000-4000-8000-000000000000` and `Uuid::v4([0xff; 16])` is
   `ffffffff-ffff-4fff-bfff-ffffffffffff`.
2. `src/v1/element/tests.rs` keeps its 28 tests unchanged. They cover the extraction of
   `element::check`.
3. `src/v1/corpus/tests.rs`: `adapters_follow_the_operation_order` gets the three new names after
   `element-types`. `builder_adapters_report_mismatches` runs the three adapters on synthetic
   cases, and checks the messages `the builder returns an element`, `differs from`, `uuid`,
   `unknown argument`, `arguments is not an object`, `missing constraint failure` and
   `unexpected constraint failure`. Two synthetic `build-hash` cases with `expected-category` and
   `expected-constraints` cover the comparison. One has the right category and a pair that the
   error does not have. The other has the right category and a pair with another `id` or
   location than the entry. Both must fail.

The builder tests are unit tests of the crate and read no archive file. The corpus run of
`run_corpus` is the integration test. The OS failure of `getrandom` has no test, because no test
can make the operating system fail. Test 1 of "Other tests" covers the bits that `Uuid::v4` sets.

## Risks / Trade-offs

1. [A corpus case gives another result than the corpus states.] → Tests 1 to 24 and the corpus run
   show the difference. The build fixes the cause in `src/v1/` and does not list the case as an
   expected failure.
2. [The location or the number of the entries of test 3 differs from the expectation, because the
   union rule of PRS-014 decides the faults of `anyOf`.] → Test 3 checks only the prefix of each
   location. BMB-001.03 requires only the error.
3. [A `Hash` or rlink item with an invalid scalar fails at its constructor before `build` runs.] → The
   error is in the builder-error category (ERR-013). The corpus has no such case for these two
   item types. `document-ids` takes a raw item (decision 2) because its corpus case needs it.
4. [A new library dependency.] → `getrandom` has the license and the Rust floor of the project, and
   `cargo deny check` checks the license.
5. [Four new public types increase the surface.] → Each type has a record entry, and
   `mise run surface` checks the entries (CRL-001).

## Migration Plan

No migration. The change adds items and changes no existing behavior.
