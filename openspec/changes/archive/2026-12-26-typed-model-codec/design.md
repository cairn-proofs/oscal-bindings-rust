# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `src/v1/model/types.rs` holds the 244 manifest types: 185 structs (`object` and `document`),
   44 enums (20 closed, 24 open with the last variant `Unlisted(<Base>)`), 13 unions, 1
   `single-or-many` (`MappingCollectionMappings`) and 1 document union (`OscalDocument`).
   `src/v1/model/scalar.rs` holds the 15 scalar newtypes. Each newtype has a private field and a
   checked `new`, and `BooleanDatatype` is `bool`. A struct field is `T` (required), `Option<T>`
   (optional) or `Vec<T>` (each array, where empty means absent).
2. `src/v1/model/keys.rs` holds `KEYS`, 185 entries of (type name, list of (field name, OSCAL
   key)). `src/v1/model.rs` declares it with
   `cfg_attr(not(test), expect(dead_code, reason = "the codec of #12 reads the OSCAL keys"))`.
   Only `src/v1/model/tests.rs` reads it.
3. `IntegerDatatype` holds an `i64`, and `NonNegativeIntegerDatatype` and
   `PositiveIntegerDatatype` hold a `u64` and derive `Copy`. Only three fields use them:
   `PortRange::start`, `PortRange::end` and `TaskTimingAtFrequency::period`. `DecimalDatatype`,
   `DateTimeWithTimezoneDatatype` and each other scalar type hold a `String`.
4. The schema check of #11 gives `type` `integer` the meaning of draft-07, so it accepts `1.0`
   and `1e2` (`is_integer` in `src/v1/schema/number.rs`). The schema gives no maximum to an
   integer. `is_integer` and `compare` (an exact comparison of two number texts) are
   `pub(super)`.
5. The reader `v1::json::read` keeps a number as its text and a string as its decoded text, and
   it limits the depth of a tree to `MAX_DEPTH` (128). `v1::schema::check(&Value)` returns the
   `DocumentType` of a tree that conforms, or a parse error. `v1::json::canonical::canonical_form`
   gives the canonical form of `docs/canonical-json.md`. Its private `write_escaped` writes a
   string with the JCS escapes, which are valid JSON escapes.
6. Each object schema of `oscal_complete_schema.json` that has `properties` (183) also has
   `additionalProperties` `false`. Each union branch of `names.json` has its distinguishing
   property, and the other branches do not list that property. So a conforming object has at
   most one distinguishing property. It can have none, as
   `corpus/1.2.3/documents/valid/group-without-distinguishing-property.json` shows.
7. The pinned corpus has 39 `.json` files in `corpus/1.2.3/documents/valid/`. 33 `round-trip`
   cases use them. The `round-trip` adapter needs the public serialize operation of #13.
8. `Category` has eleven variants (ERR-001), and none of them is an internal error. ERR-001
   requires that each error situation maps to one most specific category.
9. `src/v1.rs` declares each crate-private module that no public operation uses with an
   `expect(dead_code)` attribute (rule 3 of the binding notes in `AGENTS.md`).
10. `cargo xtask requirements` marks a requirement `implemented` when a test cites it or one of
    its scenarios, in the test name or in a `/// spec:` line. PRS-009, SER-001 and SER-005 are
    `not-implemented`. The record has 21 `implemented`, 136 `not-implemented` and 22
    `not-offered` statuses, and the badge is
    `0.14.0+oscal.1.2.3 | 13% implemented | 100% pass (632 expected failures)`.
11. `xtask/src/generate.rs` has `OUTPUT = ["keys.rs", "scalar.rs", "types.rs"]`. `write` returns
    `wrote 3 files (259 types)`, and `check` returns `gen --check: ok (3 files)`.
    `xtask/tests/cli.rs` and `xtask/src/generate/tests.rs` assert these texts.
12. `Cargo.toml` sets `rust-version` 1.85 and edition 2024. The library depends on `ryu-js` and
    `regex` only.

## Goals / Non-Goals

**Goals:**

1. One generated decoder and one generated encoder for each model type. The parse and serialize
   operations of #13 call them and convert between the tree and the model in no other way.
2. A round trip of a conforming tree gives the same canonical form as the input.
3. The decoder returns an error for each tree that it cannot map, and it has no panic path.

**Non-Goals:**

1. A public operation. The public parse, typed parse and serialize operations, their corpus
   adapters and SER-004 belong to #13.
2. A depth limit for a model that a caller builds in code. The encoder recurses once for each
   level of the model. A tree from the reader has at most 128 levels. The serialize operation
   of #13 decides the limit of a caller-built model.
3. A formatted (indented) output. The contract sets no whitespace (`docs/canonical-json.md`).
4. A `serde` trait on a model type. Decision 2 of issue #1 keeps `serde` out of the public API.

## Decisions

### Decision 1: The module `v1::codec` and its entry functions

The hand-written module is `src/v1/codec.rs`, with its tests in `src/v1/codec/tests.rs`
(`#[cfg(test)] mod tests;`). `src/v1.rs` declares it:

```rust
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the parse and serialize operations of #13 decode and encode the model")
)]
pub(crate) mod codec;
```

The module holds these items, each `pub(crate)`:

1. `trait Decode: Sized { fn decode<'a>(value: &'a Value, at: &mut Location<'a>) -> Result<Self, Error>; }`.
   `at` is the location of `value`. A decoder pushes a step before it decodes a child and pops
   it after a success.
2. `trait Encode { fn encode(&self, out: &mut Writer); }`.
3. `fn decode<T: Decode>(tree: &Value) -> Result<T, Error>`: it calls `T::decode` with
   `Location::root()`. The precondition is that `schema::check` accepted `tree`. The function
   does not check the schema again.
4. `fn encode_text<T: Encode>(value: &T) -> String` and
   `fn encode_bytes<T: Encode>(value: &T) -> Vec<u8>`. `encode_bytes` returns
   `encode_text(value).into_bytes()`. Reason: SER-001.02 requires that each path writes the same
   keys, and one writer gives that by construction.
5. `const INTERNAL: &str = "internal error: the tree does not decode into the model"`.
6. The writer of decision 3 and the decode helpers of decision 2.
7. `impl Decode for bool` and `impl Encode for bool`, because `BooleanDatatype` has no newtype.

The generated impls are in `src/v1/model/codec.rs`, which `src/v1/model.rs` declares as
`#[rustfmt::skip] mod codec;`. The file holds only `impl Decode` and `impl Encode` blocks, so it
needs no lint attribute. It imports the traits and helpers with `use crate::v1::codec::{...};`.

Alternative: a hand-written decoder that reads `KEYS` at run time. Rejected: Rust has no
reflection, so each type needs its own code to build its fields, and the generator already
knows each field, its key and its form.

### Decision 2: The generated code of each kind

`cargo xtask gen` writes `src/v1/model/codec.rs` from the same `TypeModel` list that writes
`types.rs`, in manifest order, with the scalar impls last. Each key is a string literal that the
generator takes from `Field::key`.

1. Struct (`object`, `document`). The decoder calls `codec::object(value, at)`, which returns the
   members or the error `the value is not an object`. It keeps one `Option` local for each
   field. For each member it pushes `Step::Name`, matches the name against the literal keys,
   and calls `codec::member(&mut slot, value, at)` (a second value for one slot gives the error
   `the member appears twice`). Each other name gives the error
   `the member is not in the model`. After the loop, `codec::required(slot, key, at)` gives the
   value of a required field or the error ``the required member `<key>` is absent``. An optional
   field keeps its `Option`, and an array field takes `slot.unwrap_or_default()`. An array value
   decodes with `codec::array`, which gives the error `the value is not an array` or decodes each
   item at `Step::Index`. The encoder calls `out.object()` and then, in field order,
   `required(key, &self.f)`, `optional(key, &self.f)` or `array(key, &self.f)`, and `end()`.
2. Closed enum. The decoder calls `codec::string(value, at)` and matches each allowed value to
   its variant. Each other text gives the error ``the value is not in the closed enum `<Name>` ``.
   The encoder writes `self.as_str()` as a string.
3. Open enum. The decoder matches each allowed value as in item 2. For each other value it
   returns `Unlisted(<Base>::decode(value, at)?)`. So `Unlisted` never holds a listed value. The
   encoder writes `self.as_str()`.
4. Union. The decoder calls `codec::object`. It takes the first variant, in manifest order,
   whose distinguishing property is a member name, and decodes the branch struct from the same
   `value` and `at`. With no such member it takes the first variant. Reason: fact 6 shows that a
   conforming object has at most one such member, and with none each branch writes the same
   JSON. The encoder calls the encoder of the branch struct.
5. `single-or-many`. An array decodes to `Many` with `codec::array`, and each other value decodes
   to `One`. The encoder writes `Many` as an array, also with one item, and `One` as the item.
   So the round trip keeps the form.
6. Document union. The decoder calls `codec::object`. It takes the first member type whose
   `body-field` is a member name and decodes that document struct from the same `value`. With no
   such member it gives the error `the value names no document type`. The encoder calls the
   encoder of the document struct.
7. Scalar newtype. A type whose schema `type` is `string` decodes with `codec::string` and an
   encoder that calls `out.string(self)`. A type whose schema `type` is `number` or `integer`
   (`DecimalDatatype` and the three integer types) decodes with `codec::number` and an encoder
   that calls `out.number(self)`. The decoder calls `<Type>::new(text)`. A builder error becomes
   the error of decision 5 with the builder message as its reason. Reason: the private field
   makes `new` the only constructor, so the decoder keeps each datatype rule in one place.

The two helpers `codec::string` and `codec::number` give the errors `the value is not a string`
and `the value is not a number`. `impl Decode for bool` gives `the value is not a boolean`. A
`null` value fails with one of these errors, so the decoder accepts no `null`.

Each line of generated code that clippy reports is fixed in the generator output, as decision 2
of #10 requires.

### Decision 3: The writer

`pub(crate) struct Writer` holds the output `String`. Its methods:

1. `string(&mut self, text: &str)`: calls `canonical::write_escaped`, which this change makes
   `pub(crate)`. Reason: one escape function for the canonical form and the output. The JCS
   escapes are valid JSON, and they write each character above U+001F, except `"` and `\`, as
   itself.
2. `number(&mut self, text: &str)`: writes the text as it is. Each number text comes from a
   scalar `new` that checked the JSON number grammar.
3. `boolean(&mut self, value: bool)`: writes `true` or `false`.
4. `object(&mut self) -> Object<'_>`: writes `{`. `Object` writes a `,` before each member but
   the first, then the key with `string`, then `:`, then the value. `required` writes the value.
   `optional` writes nothing for `None`. `array` writes nothing for an empty slice and else
   `[`, the items separated by `,`, and `]`. `end(self)` writes `}`.
5. `array<T: Encode>(&mut self, items: &[T])`: writes `[`, the items separated by `,`, and `]`,
   also when `items` is empty. Only `MappingCollectionMappings::Many` calls it directly.

The output has no whitespace, and its members come in field order, which is the property order
of the schema. The writer cannot fail, and it logs nothing.

Alternative: indented output. Rejected: non-goal 3, and the comparison of SER-004 uses the
canonical form, which removes whitespace.

### Decision 4: The number types

`DecimalDatatype` keeps its `String` (decision 4 of #10). `IntegerDatatype`,
`NonNegativeIntegerDatatype` and `PositiveIntegerDatatype` change from `i64` and `u64` to
`String`. Reason: item 5 of the issue scope requires that numbers keep their text through a
round trip. A `u64` writes `1` for the input `1.0`, and it cannot hold an integer above
`u64::MAX`, which the schema accepts (fact 4). The text form needs no new limit in
`docs/limits.md`, so the limit that #10 planned for the integer range is not added.

Each of the three types gets `new(value: impl Into<String>)` and `Deref<Target = str>`, and loses
`Copy`. `new` checks, in this order, and returns the first failure as a builder error:

1. `json::is_json_number`: else `the value is not a valid <Definition>: it is not a JSON number`.
2. `schema::is_integer`: else `the value is not a valid <Definition>: it is not an integer`.
3. For `NonNegativeIntegerDatatype` and `PositiveIntegerDatatype`, `schema::compare(&value, "0")`
   or `schema::compare(&value, "1")` is not `Less`: else
   `the value is not a valid <Definition>: it is less than 0` or `... it is less than 1`.

`src/v1/schema/number.rs` makes `is_integer` and `compare` `pub(crate)`, and `src/v1/schema.rs`
adds `pub(crate) use number::{compare, is_integer};`.

The generator table changes: `Inner` keeps only `String` and `Bool`. `Check::None` (for the
integer types) and `Check::Positive` give way to `Check::Integer(Option<&'static str>)` with
`None`, `Some("0")` and `Some("1")`. `MarkupMultilineDatatype` keeps `Check::None`. The generator
fails with `<Definition>: the minimum of the schema is <x>, and the table has <y>` when the
`minimum` of the `allOf` branch of the definition differs from the table, or when one of them is
absent. Reason: decision 10 of #10 makes the generator fail for each schema shape that it does
not map, so a pin move cannot produce a wrong check.

Alternative: keep `u64` and `i64`, add a limit row, and write the normalized value. Rejected:
it does not keep the text, so it does not meet item 5 of the issue scope.

### Decision 5: Errors

Each decode failure is `Error::new(Category::Parse, format!("{INTERNAL}: {reason}, location {at}"))`.
`at` is the Normalized Path of the failing value. For an absent required member it is the
location of the object. For an unknown member it is the location of that member. The error has
no path, no limit, no version and no entry. Each failure is fatal for the decode, and the caller
gets the error. The crate logs nothing.

Reason for the category: ERR-001 maps each error situation to one of its eleven categories
(fact 8). The decoder runs inside the parse operations of #13, so parse error is the most
specific category. The message prefix tells a reader that the failure is a defect of the binding
and not of the input, because the schema check accepted the tree.

The decoder has no `unwrap`, `expect`, index operator or `unreachable!`. Each helper returns an
error instead. A tree that the schema check rejects can also reach the decoder in a test, and it
also gets an error and no panic.

The encoder cannot fail, because each model value is valid by construction for its Rust type.

### Decision 6: `keys.rs` becomes test-only

`src/v1/model.rs` declares `#[cfg(test)] #[rustfmt::skip] mod keys;` and removes the `expect`
attribute. The generator still writes `keys.rs`, and `gen --check` still compares it. Reason:
the generated codec holds each key as a literal (decision 2), so no production code reads
`KEYS`. The tests use `KEYS` as an independent list of the OSCAL keys (test 14 of decision 8).
This refines decision 6 of #10, which planned that the codec reads `KEYS`.

`OUTPUT` becomes `["codec.rs", "keys.rs", "scalar.rs", "types.rs"]`. `write` returns
`wrote 4 files (259 types)`, and `check` returns `gen --check: ok (4 files)`. The count of types
does not change, because `codec.rs` holds no `pub struct` and no `pub enum` line. The header
summary of `codec.rs` is `The decoder and the encoder of each type of the generated model.`

### Decision 7: The owner of each invariant

1. The OSCAL key of each member: the generator, from `Field::key`. `gen --check` in CI keeps the
   committed file equal to the output, and test 14 checks each output key against `KEYS`.
2. No null and no absent optional member in the output: `Object::optional` and `Object::array`,
   the only writers of an `Option` or a `Vec` field.
3. The text of a datetime and of a number: the scalar types, which hold the text, and
   `Writer::number`, which writes it unchanged.
4. That `Unlisted` holds no listed value after a decode: the generated open enum decoder
   (decision 2, item 3). A caller that builds `Unlisted` with a listed value gets the same JSON.
5. The datatype of each decoded scalar: the scalar `new`, which the decoder calls.
6. Schema conformance of the input: the caller, which runs `schema::check` first (#13).

### Decision 8: Tests

The tests of the codec are in `src/v1/codec/tests.rs`. The archive tests read the archive with
`pinned_archive` of `src/v1/pattern/tests.rs`, so they fail when `OSCAL_SPECS_ARCHIVE` is
missing. A test document is a minimal catalog that `schema::check` accepts.

1. `output_uses_the_oscal_keys`: a `Link` with `href` `https://example.org` and `media_type`
   `text/html` gives `{"href":"https://example.org","media-type":"text/html"}`. An `Address` with
   `r#type` `work` gives `{"type":"work"}`. Vectors of SER-001.01.
2. `text_and_bytes_come_from_one_writer`: for each valid corpus document, `encode_bytes` equals
   the bytes of `encode_text`. Vectors of SER-001.02.
3. `absent_optional_members_are_omitted`: `Link::new(href)` gives `{"href":"https://example.org"}`.
   Vectors of SER-001.03.
4. `output_holds_no_null`: for each valid corpus document, the read output has no `Value::Null`
   (`Value::visit`). Vectors of SER-001.04.
5. `datetime_keeps_its_offset`: a catalog with `last-modified` `2024-01-02T03:04:05-05:00`
   writes that text. Vectors of SER-005.01.
6. `zero_offset_and_trailing_zeros_stay_equivalent`: a catalog with `last-modified`
   `2024-01-02T03:04:05.120+00:00` writes that text, and the canonical form of the output equals
   the canonical form of the same catalog with `2024-01-02T03:04:05.12Z`. Vectors of SER-005.02.
7. `significant_fraction_digits_are_kept`: `2024-01-02T03:04:05.1234567Z` keeps its seven
   fraction digits. Vectors of SER-005.03.
8. `open_enum_keeps_an_unlisted_value_at_depth`: a catalog with a back-matter resource whose
   rlink has the hash algorithm `MD5` decodes to `HashAlgorithm::Unlisted` with `as_str()` `MD5`
   at `back_matter.resources[0].rlinks[0].hashes[0].algorithm`, and the output holds
   `"algorithm":"MD5"`. A hash with `SHA-256` decodes to `HashAlgorithm::Sha256`. Vectors of
   PRS-009.02.
9. `numbers_keep_their_text`: `decode::<PositiveIntegerDatatype>` of the number `1.0`,
   `decode::<NonNegativeIntegerDatatype>` of `1e2` and `decode::<DecimalDatatype>` of `0.50`
   each encode to the same text. `PositiveIntegerDatatype::new("0")` and
   `NonNegativeIntegerDatatype::new("-1")` fail with the messages of decision 4, and
   `IntegerDatatype::new("1.5")` fails with `it is not an integer`.
10. `union_branch_follows_the_distinguishing_property`: `decode::<Parameter>` of
    `{"id":"p","values":["a"]}` gives `Parameter::Values`, and of `{"id":"p"}` gives
    `Parameter::Select`, the first variant. Each encodes to its input text.
11. `single_or_many_keeps_its_form`: `decode::<MappingCollectionMappings>` of one mapping object
    gives `One`, and of an array with one mapping gives `Many`. Each encodes to its input text.
12. `decode_failures_are_internal_errors`: one tree for each error of decisions 2 and 5: a string
    for a struct, an unknown member, an absent required member, a member that appears twice (a
    tree built in code), a closed enum value outside the list, a scalar that `new` rejects, a
    `null` for an optional member, a string for an array, and a root with no document type. Each
    gives `Category::Parse`, a message that starts with `INTERNAL`, and the location of decision
    5.
13. `invalid_corpus_documents_decode_without_a_panic`: each `.json` file below
    `corpus/1.2.3/documents/invalid/` that `read` accepts goes to `decode::<OscalDocument>`
    without the schema check. The test asserts that at least one file decodes, and a panic fails
    the test.
14. `valid_corpus_documents_round_trip`: for each of the 39 `.json` files of
    `corpus/1.2.3/documents/valid/`, the test reads the file, runs `schema::check`, decodes an
    `OscalDocument` whose variant has the `body_field` of the check, encodes it with
    `encode_text`, reads the output, and runs `schema::check` on it (SER-001). The canonical form
    of the output equals the canonical form of the input. Each member name of the output is an
    OSCAL key of `KEYS`. The test asserts that it saw 39 files.
15. `deepest_catalog_round_trips_on_a_small_stack`: the catalog of
    `deepest_catalog_checks_on_a_small_stack` in `src/v1/schema/tests.rs` (62 levels of parts)
    reads, decodes, encodes and has the canonical form of its input on a thread with a stack of
    1 MiB.
16. `strings_use_the_json_escapes`: `Writer::string` writes `"`, `\`, U+0008, U+001F, U+2028 and
    U+1F600 as `\"`, `\\`, `\b`, `\u001f`, the character and the character.

The test that builds a catalog uses one helper `catalog(metadata_extra, back_matter)` that
returns the JSON text, so tests 5 to 8 share one minimal document.

No test cites PRS-009, SER-001, SER-005 or a scenario of them, in its name or in a `/// spec:`
line, and no test name holds a token of two to five lowercase letters followed by three digits.
Each scenario describes a parse or a serialization, and no public operation parses or
serializes. A citation would mark the requirement `implemented` before the binding offers the
operation. Source: decision 8 of #8 states that the citations of parse and serialization
scenarios arrive with the change that meets them, and #9, #11 and #15 follow the same rule.
The operations of #13 add the citations.

The tests of the generator change:

17. `small_manifest_gives_the_expected_codec_text` (new, in `xtask/src/generate/tests.rs`): the
    small manifest of `small_manifest_gives_the_expected_text` gives the exact expected text of
    `codec.rs`.
18. The tests that assert the three texts of fact 11 assert the texts of decision 6.
19. A test `integer_minimum_mismatch_is_an_error`: a schema whose `PositiveIntegerDatatype` has
    `minimum` 2 gives the error of decision 4.

The tests of the model change: `scalar_constructors_apply_the_datatype_rules` and
`scalar_constructor_errors_name_the_definition_and_reason` use the text form of decision 4.
`PositiveIntegerDatatype::new("0")` gives `... it is less than 1`.

### Decision 9: Documentation

1. `DEVELOPING.md`, layout block: add `src/v1/codec.rs` (the decode and encode traits, the
   helpers, the writer and the entry functions), `src/v1/codec/tests.rs` (the scenario-vector
   tests and the corpus round trip of the codec) and `src/v1/model/codec.rs` (the decoder and
   the encoder of each model type, generated). Change the line of `src/v1/model/keys.rs` to
   `the OSCAL key of each field, generated, for the tests only`.
2. `DEVELOPING.md`, section "The typed model": the command also writes `src/v1/model/codec.rs`.
3. `AGENTS.md`, binding notes, outside the contract store markers, table "Where code lives": the
   row of the generated model files names `model/codec.rs` too. Add a row for `src/v1/codec.rs`
   (the crate-private decoder and encoder of the typed model, and the one JSON writer) and a row
   for `src/v1/codec/tests.rs`.

### Decision 10: The record

This change does not move the traceability record. No test cites a requirement of this change
(decision 8), so `cargo xtask requirements` sets no new status. `openspec/traceability.json`,
`docs/conformance.md`, `docs/limits.md` and `conformance/` do not change. `operations` does not
change, because no public operation is added, and items below `oscal_bindings::v1::model` need no
entry (CRL-004).

## Risks / Trade-offs

1. [The generated `codec.rs` adds about as much code as `types.rs`, so the build takes longer.]
   → The code has no generics beyond the helpers, and the CI jobs build it once.
2. [The decoder calls each scalar `new`, so it runs each pattern and datatype check a second
   time after the schema check.] → The checks run in linear time (PRS-007). The cost is a
   constant factor, and one owner for each datatype rule is worth it (decision 7, item 5).
3. [A valid corpus document that the schema check of #11 rejects stops test 14.] → The schema
   test `valid_corpus_documents_conform` already accepts nine of the documents. A rejection is a
   defect of the schema check, and the build fixes it in this change, because the round trip
   needs it.
4. [The breaking change of the integer types affects a caller of #10.] → No release contains the
   model, and three fields use these types.
5. [The encoder recurses once for each model level, and a caller can build a model deeper than
   the reader allows.] → The encoder is crate-private. Non-goal 2 leaves that limit to the
   serialize operation of #13.
