# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach. Each count comes
from `data/manifest/1.2.3/names.json` and `data/schemas/1.2.3/oscal_complete_schema.json`.

1. `names.json` has `format` 1 and 244 entries: 177 `object`, 44 `enum` (20 with `closed` `true`,
   24 with `closed` `false`), 13 `union`, 8 `document`, 1 `single-or-many`
   (`MappingCollectionMappings`, item `Mapping`) and 1 `document-union` (`OscalDocument`, site
   `#`). Its member `schema` names `oscal_complete_schema.json` and the sha256 of that file.
2. Each entry has one or more `sites`, which are JSON pointers into the schema. Two `object`
   entries and eight `enum` entries have more than one site. The sites of one entry have the same
   property keys, the same `required` list and the same allowed values.
3. The first sites of the 185 entries of kind `object` and `document` hold 982 properties. Each
   property is one of these shapes:
   1. A site of a manifest entry, or an array whose `items` is a site.
   2. A `$ref` to a site of a manifest entry, or an array of such refs.
   3. A `$ref` to one of 15 datatype definitions: `Base64Datatype`, `BooleanDatatype`,
      `DateDatatype`, `DateTimeWithTimezoneDatatype`, `DecimalDatatype`, `EmailAddressDatatype`,
      `MarkupLineDatatype`, `MarkupMultilineDatatype`, `NonNegativeIntegerDatatype`,
      `PositiveIntegerDatatype`, `StringDatatype`, `TokenDatatype`, `URIDatatype`,
      `URIReferenceDatatype` and `UUIDDatatype`, or an array of such refs.
   4. A `$ref` to one of 20 definitions that hold only a `$ref` to a datatype definition, for
      example `oscal-complete-oscal-metadata:remarks`, or an array of such refs.
   5. A `$ref` to `oscal-complete-oscal-assessment-common:risk-status`, an `anyOf` whose branch 1
      is the site of the open enum `RiskStatus`.
   6. An `anyOf` of a datatype ref and an open enum site, or an `allOf` of a datatype ref and a
      closed enum site, or an array of such an `anyOf`.
4. Each of the 408 array properties has `minItems` 1 and no `maxItems`. 33 array properties are
   required. The `required` list of a site has at most 6 keys (`SystemCharacteristics`), and 29
   sites have none.
5. The only property key that is a Rust keyword is `type`. The only key with a character other
   than a lowercase letter, a digit or `-` is `$schema`, a property of each document site. Two
   manifest names are also names of the Rust prelude or of `std`: `Result` and `Hash`.
6. Each allowed value of an enum is a string. Three enums have the value `other`. No enum has the
   value `unlisted`.
7. Each reference cycle between manifest types passes through an array, so no type needs a `Box`.
8. The first site of 162 of the 244 entries has a `description`. All descriptions of the schema
   together hold one newline, one `[`, one `]`, two `*` and one `http` URL.
9. `src/v1.rs` declares the crate-private modules `json`, `datatype`, `pattern` and `uuid` with an
   `expect(dead_code)` attribute, because no public item reaches them yet (rule 3 of the binding
   notes in `AGENTS.md`). The `impl Error` block of the crate-private constructors in
   `src/v1/error.rs` has the same attribute.
10. `crate::v1::datatype::check(Datatype, &str) -> Result<(), Fault>` checks `DateDatatype`,
    `DateTimeWithTimezoneDatatype`, `URIDatatype`, `URIReferenceDatatype`, `EmailAddressDatatype`
    and `Base64Datatype` with all their rules. `Fault` implements `Display` as
    `the value is not a valid <definition>: <reasons>`. `crate::v1::pattern::Pattern::new(
    Dialect::Schema, source)` compiles a schema pattern. `is_json_number` in
    `src/v1/json/read.rs` is a private function that tests the JSON number grammar.
11. The surface check (`mise run surface`) needs no entry for an item below
    `oscal_bindings::v1::model` (CRL-004). The requirement scanner reads the tests below `src/`,
    `tests/`, `xtask/src/` and `xtask/tests/`.
12. `xtask` depends on `serde_json` with `preserve_order`, `sha2`, `flate2` and `tar`.
    `xtask::VENDORED` lists the schema first and `names.json` second.
13. The CI job `test` installs the toolchain with `--profile minimal`, so it has no `rustfmt`.
    `#[rustfmt::skip]` on an out-of-line `mod x;` declaration makes `cargo fmt` skip the file
    `x.rs` (checked with `cargo fmt --check` on a scratch crate).
14. `RUSTDOCFLAGS='-D warnings' cargo doc -p oscal-bindings --no-deps` fails on the current tree
    for `rustdoc::private_intra_doc_links`, so CI cannot gate on it.
15. The record has 179 statuses: 19 `implemented`, 22 `not-offered` and 138 `not-implemented`.
    GEN-005 and GEN-006 are `not-implemented`. The badge is
    `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`.

## Goals / Non-Goals

**Goals:**

1. The generator gives each manifest type its canonical name and the Rust form of its kind
   (GEN-005), and collapses each scalar wrapper to a constrained scalar type (GEN-006).
2. The generator fails with a message for each schema shape that it does not map, so a pin move
   cannot produce a silently wrong model.
3. The public types under `oscal_bindings::v1::model` are the 244 manifest types and the 15 scalar
   types, and no other type.

**Non-Goals:**

1. Decoding a JSON tree into the model and encoding the model to JSON (#12). This change writes no
   `From`, `TryFrom` or parse function between `json::Value` and a model type.
2. The schema rules that the type system does not hold: `minItems`, a required array, the
   distinguishing property of a union branch, and `additionalProperties`. The schema check of #11
   and the serialize operation of #13 own them (decision 9).
3. A `serde` trait on any model type. Decision 2 of issue #1 keeps `serde` out of the public API.

## Decisions

### Decision 1: The generator module and the command

The generator is the module `xtask/src/generate.rs` (`pub mod generate;` in `xtask/src/lib.rs`),
with its tests in `xtask/src/generate/tests.rs`. The name is `generate`, not `gen`, because `gen`
is a reserved keyword in edition 2024. Its public items:

1. `pub const MODEL_DIR: &str = "src/v1/model";`
2. `pub const OUTPUT: [&str; 3] = ["keys.rs", "scalar.rs", "types.rs"];`
3. `pub fn generate(names: &str, schema: &[u8]) -> Result<Vec<(&'static str, String)>, String>`.
   It returns the three files in `OUTPUT` order, with their content. It reads no file.
4. `pub fn write(root: &Path) -> Result<String, String>`. It reads `data/` + `VENDORED[1]` and
   `data/` + `VENDORED[0]` below `root`, calls `generate`, and writes each file to
   `root/MODEL_DIR`. It returns `wrote 3 files (259 types)` with the actual counts.
5. `pub fn check(root: &Path) -> Result<String, String>`. It generates as `write` does, writes no
   file, and compares each output with the committed file. It returns `gen --check: ok (3 files)`,
   or an error with one line for each file that is missing or differs:
   `src/v1/model/types.rs differs from the output of cargo xtask gen`, and a last line
   `run cargo xtask gen and commit the files`.

`xtask/src/main.rs` adds two arms: `(Some("gen"), [])` calls `generate::write`, and
`(Some("gen"), [flag]) if flag == "--check"` calls `generate::check`. `USAGE` gets the lines
`cargo xtask gen` and `cargo xtask gen --check`. Each other argument list prints the usage and
exits with code 2, as today.

The generator reads `data/`, not the archive, so `cargo xtask gen --check` needs no
`OSCAL_SPECS_ARCHIVE`. `tests/pin.rs` already holds `data/` equal to the archive. CI runs
`cargo +stable xtask gen --check` in the job `lint`.

Alternative: a build script that generates the model at each build. Rejected: item 1 of the issue
scope commits the output, and a build script would make each build read the 268 KB schema.

### Decision 2: The output files and the module `v1::model`

The hand-written `src/v1/model.rs` holds the module doc, the declarations and the re-exports:

```rust
#[rustfmt::skip]
#[allow(
    clippy::large_enum_variant,
    clippy::enum_variant_names,
    reason = "the variants and their names come from the manifest and the allowed values of OSCAL"
)]
mod types;
#[rustfmt::skip]
mod scalar;
#[rustfmt::skip]
#[cfg_attr(not(test), expect(dead_code, reason = "the codec of #12 reads the OSCAL keys"))]
mod keys;
#[cfg(test)]
mod tests;

pub use scalar::*;
pub use types::*;
```

`src/v1.rs` declares `pub mod model;` and its module doc names the model. The three generated
files are below `src/v1/model/` with `src/v1/model/tests.rs`:

1. `types.rs`: the 244 manifest types, in manifest order.
2. `scalar.rs`: the 15 scalar types (decision 4), in the order of decision 4.
3. `keys.rs`: the table of decision 6.

Each generated file starts with the line
`// @generated by cargo xtask gen from names.json and oscal_complete_schema.json. Do not edit.`
and a `//!` module doc. Each top-level item starts in column 0, and each other line is indented.

`#[rustfmt::skip]` keeps `cargo fmt` away from the generated files. Reason: the CI job `test`
has no `rustfmt` (fact 13), so the generator cannot call it, and two tools that write one file
make `gen --check` fail after each `cargo fmt`. The generator writes 4-space indentation and one
item for each line group, so the output is readable without `rustfmt`.

The `allow` on `types` has two lints. `clippy::large_enum_variant` fires for a union, for
`MappingCollectionMappings` and for `OscalDocument`, whose variants differ in size.
`clippy::enum_variant_names` fires for a union such as `Import` (`IncludeAll`,
`IncludeControls`) and for an enum whose values share a prefix. The lint is `allow`, not
`expect`, because a later release can remove the case. Each other lint that clippy reports for a
generated file is fixed in the generator output.

### Decision 3: The Rust form of each manifest kind

The generator emits these forms. `#[non_exhaustive]` is on each struct and enum of `types.rs`
(decision 7). `Option`, `Vec` and `String` are written as such. `Result` is always written
`::core::result::Result`, because the manifest type `Result` shadows the prelude name in
`types.rs`.

1. `object` and `document`: `pub struct <Name>` with one public field for each property of the
   first site, in schema property order. The field type is decision 5. Derives: `Clone`, `Debug`,
   `PartialEq`, `Eq`, and also `Default` when the site has no required property. An inherent
   `pub fn new(<required fields>) -> Self` takes the required fields in property order, with the
   field names as parameter names, and sets each other field to `None` or an empty `Vec`. With
   no required field, `new` takes no parameter, and `Default` avoids `clippy::new_without_default`.
   A `document` site has the members `$schema` and the `body-field`, so it gets the fields
   `schema: Option<UriReferenceDatatype>` and, for example, `catalog: Catalog`.
2. `enum` with `closed` `true`: `pub enum <Name>` with one unit variant for each allowed value, in
   schema order. Derives: `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`. `pub fn as_str(&self) ->
   &str` gives the value text.
3. `enum` with `closed` `false`: the variants of item 2, and the last variant
   `Unlisted(<Base>)`. `<Base>` is the scalar type of the datatype ref in the other branch of the
   `anyOf` of the first site, for example `StringDatatype` for `HashAlgorithm`. Derives: `Clone`,
   `Debug`, `PartialEq`, `Eq`. `as_str` gives the text of the base value for `Unlisted`. The doc
   of `Unlisted` states that a value in the list has its own variant. The name `Unlisted` is not
   `Other`, because three enums have the value `other` (fact 6).
4. `union`: `pub enum <Name>` with one tuple variant for each manifest variant, in manifest order.
   The variant name is the upper camel case of `property` (decision 8), and it holds the
   `type` of the manifest variant, for example `Import::IncludeAll(ImportWithIncludeAll)`.
   Derives: `Clone`, `Debug`, `PartialEq`, `Eq`.
5. `single-or-many`: `pub enum <Name> { One(<Item>), Many(Vec<<Item>>) }`. Derives: `Clone`,
   `Debug`, `PartialEq`, `Eq`.
6. `document-union`: `pub enum OscalDocument` with one tuple variant for each member, in manifest
   order. The variant name is the upper camel case of the `body-field` of the member, for example
   `OscalDocument::PlanOfActionAndMilestones(PlanOfActionAndMilestonesDocument)`. Derives:
   `Clone`, `Debug`, `PartialEq`, `Eq`.

The struct of a union branch has the properties of its branch site, and the union site gives no
field. Fact 3 holds for each branch, because each branch site lists all its properties.

Alternative for item 3: `Unlisted(String)`. Rejected: an open enum accepts an unlisted value only
when the value meets the datatype of the other branch, and the scalar type carries that rule.

### Decision 4: The scalar types (GEN-006)

`scalar.rs` holds one newtype for each datatype definition that a field reaches through shapes 3,
4 or 6 of fact 3, and one for `IntegerDatatype`, which no field reaches. Reason: GEN-006 has no
reachability exception, so each schema definition that wraps one scalar value gets a type. Fact 3
lists the 15 definitions that fields reach, and `IntegerDatatype` (`type` `integer`, only the
base of the two integer definitions) is the 16th scalar definition of the schema. The generator
has a fixed table of these 16 definitions. A reached
definition that is not in the table, a table entry whose schema `type` differs, and a `pattern`
entry whose definition has no `pattern` are errors (decision 10).

| Definition | Rust type | Inner | Check of `new` |
|---|---|---|---|
| `Base64Datatype` | `Base64Datatype` | `String` | `datatype::check(Datatype::Base64, ..)` |
| `BooleanDatatype` | `bool` (no newtype) | | |
| `DateDatatype` | `DateDatatype` | `String` | `datatype::check(Datatype::Date, ..)` |
| `DateTimeWithTimezoneDatatype` | `DateTimeWithTimezoneDatatype` | `String` | `datatype::check(Datatype::DateTimeWithTimezone, ..)` |
| `DecimalDatatype` | `DecimalDatatype` | `String` | `json::is_json_number` |
| `EmailAddressDatatype` | `EmailAddressDatatype` | `String` | `datatype::check(Datatype::EmailAddress, ..)` |
| `MarkupLineDatatype` | `MarkupLineDatatype` | `String` | the schema `pattern` |
| `IntegerDatatype` | `IntegerDatatype` | `i64` | none |
| `MarkupMultilineDatatype` | `MarkupMultilineDatatype` | `String` | none |
| `NonNegativeIntegerDatatype` | `NonNegativeIntegerDatatype` | `u64` | none |
| `PositiveIntegerDatatype` | `PositiveIntegerDatatype` | `u64` | value at least 1 |
| `StringDatatype` | `StringDatatype` | `String` | the schema `pattern` |
| `TokenDatatype` | `TokenDatatype` | `String` | the schema `pattern` |
| `URIDatatype` | `UriDatatype` | `String` | `datatype::check(Datatype::Uri, ..)` |
| `URIReferenceDatatype` | `UriReferenceDatatype` | `String` | `datatype::check(Datatype::UriReference, ..)` |
| `UUIDDatatype` | `UuidDatatype` | `String` | the schema `pattern` |

Each newtype is `pub struct <Name>(<Inner>);` with a private field, so `new` is the only way to
build one. It has:

1. `pub fn new(value: impl Into<String>) -> ::core::result::Result<Self, Error>`, or
   `new(value: u64)` for the two integer types of `u64` and `new(value: i64)` for `IntegerDatatype`. Each type has `new` with a `Result`, also the
   types whose check never fails, so the codec of #12 builds each scalar the same way.
2. `impl ::core::ops::Deref` with `Target = str`, or `Target = u64` or `Target = i64` for the integer types.
3. Derives: `Clone`, `Debug`, `PartialEq`, `Eq`, and also `Copy` for the integer types.
4. The doc comment from the `description` of the definition.

A pattern check compiles the pattern text of the schema, which the generator writes as a raw
string literal, in a `static <NAME>_PATTERN: LazyLock<Pattern>` with
`Pattern::new(Dialect::Schema, ..).expect("a vendored pattern compiles")`. A failure of that
`expect` is a defect of the binding, because `gen --check` holds the text equal to the schema.

The failure of `new` is `Error::new(Category::Builder, message)`. Reason: ERR-001 maps each error
situation to one category, and ERR-013.01 puts a value that a caller builds with input that the
schema rejects in the builder-error category. The message is the `Display` of the `Fault` for a
`datatype::check` type, and `the value is not a valid <definition>: <reason>` for the others,
with the reasons `it does not match the pattern of the vendored schema`, `it is not a JSON number`
and `it is 0`. The error carries no path, no limit, no version and no entry.

`DecimalDatatype` keeps the number text, because no Rust float keeps the decimal digits and the
JSON reader keeps a number as its text. `DateTimeWithTimezoneDatatype` keeps the text, which holds
the instant, the offset and each fraction digit (PRS-008). `NonNegativeIntegerDatatype` and `PositiveIntegerDatatype` use `u64`, because their schema range
starts at 0 or 1. `IntegerDatatype` uses `i64`, because its schema range has negative values. An integer of the schema can be larger than `u64::MAX`, so
the decoder of #12 documents that range as a limit in `docs/limits.md` when it decodes into these
types. This change adds no limit, because it decodes nothing.

To reach `is_json_number`, `src/v1/json/read.rs` makes it `pub(crate)`, and `src/v1/json.rs`
re-exports it with `pub(crate) use read::is_json_number;`.

Alternative: plain `pub type UuidDatatype = String;`. Rejected: a type alias holds no constraint,
and GEN-006 requires the constraint on the value (item 4 of the issue scope).

### Decision 5: The field type of a property

The generator maps the property node `P` at the pointer `p` of a site to a type `T`. The first
rule that applies decides:

1. `p` is a site of a manifest entry: the name of that entry.
2. `P` has `type` `array`: `Vec<T>`, where `T` is the type of `P.items` at `p/items`.
3. `P` has a `$ref` to a site: the name of that entry. A `$ref` to a datatype definition: the type
   of decision 4. A `$ref` to any other definition: the type of that definition node by these
   rules, at its pointer. This covers shapes 4 and 5 of fact 3.
4. `P` has an `anyOf` or an `allOf` with exactly one branch that is the site of an `enum` entry:
   the name of that entry.
5. Any other node is an error (decision 10).

A required property that is not an array has the type `T`. An optional property that is not an
array has `Option<T>`. Each array property has `Vec<T>`, required or not, and an empty `Vec`
means that an optional array is absent. Reason: each array has `minItems` 1 (fact 4), so an empty
array is never valid and absent needs no second form. The field doc states which array is
required.

### Decision 6: Field names and the key table

The field name is the OSCAL key with the leading `$` removed and each `-` replaced by `_`, for
example `addr-lines` gives `addr_lines` and `$schema` gives `schema`. A Rust strict or reserved
keyword of edition 2024 gets the raw prefix, so `type` gives `r#type`. The keys `self`, `super`,
`crate` and `Self` have no raw identifier, and the generator fails for them. Two keys of one site
that give the same field name are an error.

`keys.rs` holds
`pub(crate) const KEYS: [(&str, &[(&str, &str)]); N]`, with one entry for each `object` and
`document` type in manifest order (185 for OSCAL 1.2.3). An entry is the type name and the list of
(field name without `r#`, OSCAL key) in field order, for example
`("Address", &[("type", "type"), ("addr_lines", "addr-lines"), ...])`. The codec of #12 reads it.

### Decision 7: How a caller builds a value

A caller builds a struct with `new` and the required fields, and then sets optional fields through
the public fields. A caller builds a scalar with its checked `new`, and an enum, a union or a
document union with its variant. Each struct and enum of `types.rs` is `#[non_exhaustive]`.

Reason: VER-001.01 keeps the namespace `v1` for a later OSCAL 1.x release, and OSCAL adds only
backward-compatible changes in a minor release. A new optional field or a new allowed value then
does not break a caller, because `#[non_exhaustive]` forbids a struct literal and an exhaustive
`match` outside the crate. `new` takes only required fields, and a minor release adds no required
field.

Alternatives:

1. A builder for each struct. Rejected: it adds 185 builder types, which are public types under
   `v1::model` that no manifest entry names, and they double the compile time cost for the same
   result as `new` and the public fields.
2. Private fields with accessors. Rejected: a caller then needs a setter for each of 982 fields,
   and the public field gives the same reading and writing with no code.

### Decision 8: Names of variants and doc comments

The upper camel case of a text splits the text at each character that is not an ASCII letter or
digit, writes each part with an upper-case first character and lower-case others, and joins the
parts. When a part ends with a digit and the next part starts with a digit, a `_` joins them. A
result that starts with a digit gets the prefix `V`. Examples: `include-all` gives `IncludeAll`,
`SHA3-224` gives `Sha3_224`, `http://fedramp.gov/ns/oscal` gives `HttpFedrampGovNsOscal`, and
`https://www.first.org/cvss/v4-0` gives `HttpsWwwFirstOrgCvssV4_0`. Two values of one enum with
the same name, and a value that gives `Unlisted` in an open enum, are errors.

The doc comment of a type is the `description` of its first site. A site with no description
uses the `description` of the node that holds its `anyOf` or `allOf`, and else the line
``The `<kind>` type `<Name>` of the naming manifest.``. The doc comment of a field is the
`description` of the property, then the `description` of its `$ref` target, and else
``The member `<key>`.``. A variant of an enum gets ``The value `<value>`.``, and a union variant
gets ``The branch with the member `<property>`.``. The generator writes each line of a
description as one `///` line, escapes `[`, `]`, `<`, `>` and `*` with `\`, and writes each
`http://` or `https://` URL as `<URL>`, so rustdoc reads the text as text.

### Decision 9: The owner of each invariant

1. The canonical name of each type: the generator, checked by `gen --check` in CI and by the
   tests of decision 11.
2. The datatype of a scalar value: the `new` of the scalar type, because the private field makes
   it the only constructor.
3. The allowed values of a closed enum: the Rust enum.
4. The datatype of an unlisted open enum value: the base scalar type of `Unlisted`.
5. `minItems`, the required arrays, `additionalProperties` and the distinguishing property of a
   union branch: the schema check of #11 and the serialize operation of #13 (SER-001). The model
   cannot hold them with public fields, and #13 checks its output.
6. That `Unlisted` holds no value of the list: the codec of #12, which maps each listed value to
   its variant. A caller that writes a listed value into `Unlisted` gets the same JSON text.

### Decision 10: Error handling and input rules of the generator

The generator inputs are the two files below `data/`. Each failure is fatal: the command prints
one message to stderr and exits with code 1, and `write` writes no file before `generate`
succeeds. The generator logs nothing else.

1. A file cannot be read: `<path> cannot be read: <error>`.
2. A file is not JSON: `<path> is not JSON: <error>`.
3. `names.json` is not `format` 1, its `schema.file` is not `oscal_complete_schema.json`, or
   `schema.sha256` is not the sha256 of the schema bytes: a message that names the member and both
   values.
4. A site pointer does not resolve: `<Name>: the site <pointer> is not in the schema`.
5. The sites of one entry differ in property keys, `required` or allowed values: a message with the
   name and both pointers.
6. A property shape of decision 5 rule 5, a datatype outside the table of decision 4, a schema
   `type` that differs from the table, or an open enum with no datatype branch: a message with the
   type name, the key and the pointer.
7. A name collision of decision 6 or decision 8, or a manifest name that is also one of the 15
   scalar names: a message with both texts.
8. A reference cycle between `object` types through fields that are not arrays: a message with the
   cycle, because the struct would have infinite size.
9. A file cannot be written: `<path> cannot be written: <error>`. The command stops at the first
   such file. A second run writes all files.
10. `--check` with a missing or different file: the message of decision 1, item 5.

The usage errors of `cargo xtask` keep exit code 2.

### Decision 11: Tests

The tests of the model are in `src/v1/model/tests.rs`. They read the archive with the helpers
`pinned_archive` and `archive_value` of `src/v1/pattern/tests.rs`, so they fail when
`OSCAL_SPECS_ARCHIVE` is missing.

1. `gen_005_each_manifest_type_has_its_name` (`/// spec: GEN-005, GEN-006.02`). It reads the
   names of `names.json` from the archive. It scans `src/v1/model/types.rs` and
   `src/v1/model/scalar.rs` for the lines `pub struct <Name>` and `pub enum <Name>` at column 0,
   and fails for any other line at column 0 that starts with `pub ` and not with `pub(crate)`.
   It checks that `src/v1/model.rs` has no line that starts with `pub ` other than
   `pub use scalar::*;` and `pub use types::*;`. The set of scanned names must be the 244 manifest
   names and the 15 scalar names of decision 4, and the kind of each manifest name must give its
   Rust item (`struct` for `object` and `document`, else `enum`).
2. `gen_005_01_control_implementation_names`: it uses the two types
   `ComponentDefinitionControlImplementation` and `SspControlImplementation` in a function
   signature, so the test compiles only when both exist, and it checks that the scan of test 1
   holds no `ControlImplementation`.
3. `gen_006_01_scalar_wrapper_is_constrained`: `UuidDatatype::new` accepts
   `f47ac10b-58cc-4372-a567-0e02b2c3d479` and `Deref` gives the same text. It rejects `not-a-uuid`
   with an error in `Category::Builder`. `Hash::new(HashAlgorithm::Sha256, StringDatatype::new("ab").expect(..))`
   compiles, so the field `value` is a `StringDatatype` and not a struct with one field.
4. `scalar_constructors_apply_the_datatype_rules` (`/// spec: GEN-006.01`): for each of the 15
   scalar types, one valid value and, for each type whose check can fail, one invalid value:
   `Base64Datatype` `QQ==` and `QQ`, `DateDatatype` `2024-01-02` and `2024-13-01`,
   `DateTimeWithTimezoneDatatype` `2024-01-02T03:04:05Z` and `2024-01-02T03:04:05`,
   `DecimalDatatype` `0.5` and `.5`, `EmailAddressDatatype` `a@example.org` and `a`,
   `MarkupLineDatatype` `a` and `a\nb`, `MarkupMultilineDatatype` `a\nb`,
   `IntegerDatatype` `-1`, `NonNegativeIntegerDatatype` `0`, `PositiveIntegerDatatype` `1` and `0`, `StringDatatype` `a b`
   and ` a`, `TokenDatatype` `a-b` and `a b`, `UriDatatype` `https://example.org` and `a`,
   `UriReferenceDatatype` `../a` and `a b`, `UuidDatatype` as test 3.
5. `gen_006_02_preserved_wrappers_stay_types`: it holds two local functions that compile only
   with the preserved forms. The first matches `MappingCollectionMappings::One(Mapping)` and
   `MappingCollectionMappings::Many(Vec<Mapping>)`. The second matches `OscalDocument` with one arm
   for each of the eight variants and binds each document type by name. The test then checks that
   the scan of test 1 gives `enum` for `MappingCollectionMappings` and `OscalDocument`.
6. `open_enum_keeps_an_unlisted_value`: `HashAlgorithm::Unlisted(StringDatatype::new("MD5").expect(..))`
   gives `as_str()` `MD5`, and `HashAlgorithm::Sha256.as_str()` is `SHA-256`. It cites nothing,
   because PRS-009 is the parse rule of #12.
7. `keys_map_fields_to_oscal_keys`: `KEYS` has 185 entries in manifest order, the entry of
   `Address` maps `type` to `type`, and the entry of `CatalogDocument` maps `schema` to `$schema`.

The tests of the generator are in `xtask/src/generate/tests.rs`, with small inline manifests and
schemas:

8. `field_names_follow_the_keys`: `type` gives `r#type`, `$schema` gives `schema`, and
   `addr-lines` gives `addr_lines`.
9. `variant_names_follow_the_values`: the four examples of decision 8 and `4x` giving `V4x`.
10. `collisions_are_errors`: two enum values with one variant name, and the keys `$schema` and
    `schema` in one site, each give an error that names both texts.
11. `unknown_shapes_are_errors`: a `$ref` to a definition `FooDatatype` of `type` `string` that is not in the
    table of decision 4, and a property with only
    `type` `object` each give an error that names the type, the key and the pointer.
12. `schema_hash_mismatch_is_an_error`: a manifest whose `schema.sha256` differs from the schema
    bytes gives the error of decision 10, item 3.
13. `cycle_without_array_is_an_error`: two objects that hold each other through required fields
    give the error of decision 10, item 8.
14. `small_manifest_gives_the_expected_text`: one object, one open enum and one union give the
    exact expected text of `types.rs`.
15. `archive_output_is_deterministic_and_committed`: it calls `generate` twice on the
    `names.json` and the schema of the pinned archive, checks that both results are equal byte
    for byte, and checks that each file equals the committed file below `src/v1/model/`.
16. `archive_fields_match_the_schema` (`/// spec: GEN-005`): it reads `names.json` and the schema from
    the pinned archive and parses the committed `src/v1/model/types.rs` with a small line scanner
    (the generator writes one field or variant for each line). For each `object` and `document`
    entry it asserts that the field list equals the properties of the first site, in order, with
    the names of decision 6, and that the cardinality of each field is `T` for a required property
    that is not an array, `Option<T>` for an optional one, and `Vec<T>` for each array property.
    For each `enum` entry it asserts that the variant list equals the allowed values of the first
    site, in schema order, with `Unlisted` last for an open enum. For each `union` entry it asserts
    that the variant list equals the `variants` of the manifest, in order. It also asserts that the
    sum of the fields is 982. The test reads the schema, so a mapping bug of decision 5 that the
    generator and `gen --check` both repeat fails here.

Tests 1 to 7 are unit tests of the crate. Tests 8 to 14 are unit tests of `xtask`. Tests 15 and 16
are archive-backed tests of `xtask`. The tests cite GEN-005 and GEN-006, so `cargo xtask requirements`
marks them `implemented`.

### Decision 12: The dead-code attributes

`scalar.rs` calls `datatype::check`, `Pattern::new`, `Pattern::is_match`, `is_json_number` and
`Error::new` from a public item, so these are live in a non-test build. The modules keep other
items that no public item reaches, so their `expect(dead_code)` attributes are expected to stay
fulfilled. When `cargo build --workspace` reports `unfulfilled_lint_expectations` for an attribute
of `src/v1.rs` or `src/v1/error.rs`, the change removes that attribute, as rule 3 of the binding
notes in `AGENTS.md` states.

### Decision 13: Documentation and the record

1. `DEVELOPING.md`: the layout lines of `src/v1/model.rs`, the three generated files,
   `src/v1/model/tests.rs`, `xtask/src/generate.rs` and `xtask/src/generate/tests.rs`; the
   commands `cargo xtask gen` and `cargo xtask gen --check` in "Build and checks"; a section "The
   typed model" that states the generator, the check, the 259 types and the compile time; and the
   step `cargo xtask gen` after `cargo xtask vendor` in "The spec pin".
2. The compile time: the wall time of `cargo build -p oscal-bindings --locked` and of
   `cargo build -p oscal-bindings --release --locked` after `cargo clean -p oscal-bindings`, before
   and after the change, with the `rustc --version` and the CPU of the machine.
3. `AGENTS.md`: rows of the table "Where code lives" for `src/v1/model.rs`, the generated files,
   `src/v1/model/tests.rs` and `xtask/src/generate.rs`. No line between the markers changes.
4. `README.md`: the important note and "What works today" name the typed model.
5. The record: `cargo xtask requirements` and `mise run check-binding --write` give GEN-005 and
   GEN-006 the status `implemented`, and the badge
   `0.14.0+oscal.1.2.3 | 13% implemented | 100% pass (632 expected failures)` (21 of 157).
   `operations` does not change (CRL-004).

## Risks / Trade-offs

1. [A pin move brings a schema shape that the generator does not map] → The generator fails with
   the type, the key and the pointer (decision 10), and the pin move extends the generator.
2. [The generated `types.rs` is large and slows the build] → `DEVELOPING.md` records the compile
   time before and after the change. No derive beyond `Clone`, `Debug`, `PartialEq`, `Eq` and
   `Default` is generated.
3. [A caller writes a listed value into `Unlisted`] → The JSON text is the same, and the doc of
   `Unlisted` names the variant to use. The codec of #12 never produces it.
4. [`#[non_exhaustive]` makes tests outside the crate use `new` and field writes] → That is the
   API of decision 7. The tests of decision 11 are in the crate.
5. [The `u64` and `i64` of the integer types are smaller than the schema range] → #12 documents the range as a
   limit when it decodes into these types (decision 4).

## Responses to the design review

1. `IntegerDatatype` has no scalar type (MEDIUM): fixed. GEN-006 has no reachability exception, so
   decision 4 adds `IntegerDatatype` (`i64`) as the 15th scalar type, and the totals are 15 scalar
   types and 259 types. The inner type is `i64`, because the schema `integer` has negative values.
2. No test compares the field mapping with the schema (MEDIUM): fixed. Test 16 of decision 11
   checks the fields, their cardinality, the enum variants and the union variants of the committed
   `types.rs` against the schema and the manifest of the archive.
3. Nits from reviewer A (the `u64` wording, a minor release adding no required field, the category
   of ERR-013.01, a tab in a description): not changed. Risk 5 covers the integer range, and
   task 3.2 sends each clippy lint of a generated file back to the generator.
