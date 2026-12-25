# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `src/v1/json.rs` defines the crate-private tree `Value`. A number holds its input text
   (`Value::Number(String)`). An object holds its members in document order
   (`Value::Object(Vec<(String, Value)>)`). The reader `read` rejects a duplicate key and a lone
   surrogate escape, and it limits the depth to `MAX_DEPTH` (128). A Rust `String` cannot hold a
   lone surrogate.
2. `Value::visit` and the drop of a tree recurse. The depth limit of the reader bounds them
   (rule 2 of the binding notes in `AGENTS.md`).
3. `src/v1.rs` declares `json` with `expect(dead_code)` for a build that is not a test and not a
   fuzz build, and with `allow(dead_code)` for a fuzz build. Rule 3 of the binding notes requires
   such an attribute on code that no public operation uses.
4. The library has no dependency. `.agents/summary/dependencies.md` states: "Keep it so unless a
   requirement demands otherwise." The comment of `deny.toml` states: "The library has no
   dependency".
5. `docs/canonical-json.md` of the pinned archive defines the canonical form: parse, normalize
   each datetime value, write with RFC 8785 (JCS), encode as UTF-8. It gives four datetime
   examples and the example `0.50` → `0.5`.
6. `docs/back-matter-keys.md` and `docs/resolved-catalog-uuid.md` of the pinned archive give each
   namespace UUID, its URL, and the URL namespace `6ba7b811-9dad-11d1-80b4-00c04fd430c8` of RFC
   9562.
7. `src/v1/json/tests.rs` holds the tests that read the pinned archive through
   `xtask::pinned_archive`. It has eight `#[test]` functions: seven tests and the ignored
   benchmark `read_time_grows_linearly`.
8. The fuzz crate `fuzz/` depends on the root crate by path, and `fuzz/Cargo.lock` is committed.

## Goals / Non-Goals

**Goals:**

1. One crate-private function gives the canonical form of a tree, byte for byte as
   `docs/canonical-json.md` and RFC 8785 define it.
2. One crate-private function gives a UUID version 5 as RFC 9562, Section 5.5 defines it.
3. Tests tie the code to the pinned archive: the examples of `docs/canonical-json.md`, its list of
   datetime names, and the namespace URLs of the two namespace documents.

**Non-Goals:**

1. A corpus comparison runner, the back-matter builder and profile resolution. Later issues add
   them and call the two functions.
2. A function that parses bytes and gives the canonical form. A caller calls `read` and then the
   canonical form. `read` already does step 1 of `docs/canonical-json.md`.
3. A UUID parser, and a UUID of another version.
4. A time measurement or a benchmark of the canonical form.

## Decisions

### Decision 1: The files and their visibility

1. `src/v1/json/canonical.rs` holds the canonical form. `src/v1/json.rs` declares it with
   `pub(crate) mod canonical;` before `mod location;` (the order is `canonical`, `location`, `read`,
`tests`, as `cargo fmt` sorts it), and adds no re-export. The module path
   `json::canonical` names the canonical form, so a re-export adds no clarity. A re-export also
   needs an `expect(unused_imports)` attribute in each build that does not use it.
2. `src/v1/uuid.rs` holds `Uuid`, the UUID version 5 function and the two namespace constants.
   `src/v1/uuid/sha1.rs` holds SHA-1. `src/v1/uuid.rs` declares it with `mod sha1;`. The UUID is
   not a JSON part, so it is not in `json`.
3. `src/v1.rs` declares the UUID module after `pub(crate) mod json;`:

   ```rust
   #[cfg_attr(
       not(test),
       expect(
           dead_code,
           reason = "the back-matter builder and profile resolution of later issues derive identifiers"
       )
   )]
   pub(crate) mod uuid;
   ```

   In a fuzz build no code uses the module, so the expectation holds there too. In a test build
   the unit tests use each item. The existing attributes of `json` cover the new module
   `json::canonical`.

Source: rule 3 of the binding notes in `AGENTS.md`, and the pattern of `json` in `src/v1.rs`.

### Decision 2: The canonical form function

`src/v1/json/canonical.rs` has these items:

```rust
pub(crate) const DATETIME_KEYS: [&str; 8] = [
    "collected", "date", "deadline", "end", "expires", "last-modified", "published", "start",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CanonicalError {
    /// The text of a number has no finite IEEE 754 double value.
    Number { location: String, text: String },
    /// An object has two members with the same name.
    DuplicateKey { location: String },
}

impl fmt::Display for CanonicalError { /* the messages of decision 6 */ }

pub(crate) fn canonical_form(value: &Value) -> Result<String, CanonicalError>;
```

The function returns a `String`. A Rust `String` is UTF-8, so `into_bytes` gives the bytes of step
4 of `docs/canonical-json.md` with no further encoding. A caller that needs bytes, such as the UUID
version 5 function, calls `as_bytes`.

The function writes the tree into one `String` in one recursive walk. It does not copy the tree.
The walk carries a `Location` (push and pop of a `Step`, as `Value::visit` does) only to name the
node of an error. Each node writes as follows:

1. `Null`, `Bool(true)` and `Bool(false)` write `null`, `true` and `false`.
2. `Number(text)` writes the result of decision 3.
3. `String(text)` writes the escaped text of decision 4. When the string is the value of an object
   member whose name is in `DATETIME_KEYS`, the function first normalizes the text as decision 5
   states.
4. `Array(items)` writes `[`, the items in their order with `,` between them, and `]`. An array
   item is not the value of a member, so the datetime rule does not apply to it.
5. `Object(members)` collects references to the members, and sorts them with a stable sort by
   `a.0.encode_utf16().cmp(b.0.encode_utf16())`. This is the order of RFC 8785, Section 3.2.3: the
   UTF-16 code units as unsigned integers. When two neighbors in the sorted list have the same
   name, the function returns `DuplicateKey` with the location of the second neighbor. The stable
   sort makes the second neighbor the later member in document order. Then the function writes
   `{`, each member as escaped name, `:` and value, with `,` between members, and `}`.
6. The output has no whitespace between tokens.

`read` rejects a duplicate key, so a tree from `read` never gives `DuplicateKey`. A later caller
can build a tree in code, for example a resolved catalog. RFC 8785 gives no output for two equal
names, so the function reports the error instead of a form that two bindings can write
differently.

Source: `docs/canonical-json.md` (Rules) and RFC 8785, Section 3.2.

### Decision 3: Numbers

The function parses the text with `text.parse::<f64>()`. The Rust parser rounds correctly to the
nearest double, and it accepts each text of the JSON number grammar. A test of this design
confirmed `1E30`, `2e-3`, `1e+3` and `-0`. A text below the smallest double, such as `1E-400`,
gives `0`, which is the ECMAScript value. When the parse fails or the result is not finite, the
function returns `Number` with the location and the text. A text of the JSON number grammar does
not fail the parse, but the function handles the case with the same error and no panic. Then the
function writes `ryu_js::Buffer::new().format_finite(value)`. It gives `0` for `-0`.

Decision: add `ryu-js = "1.0.4"` to `[dependencies]` of `Cargo.toml`, with no features. Reason:
the std format gives `1424953923781206.3` for the RFC 8785 sample `43143ff3c1cb0959`, where RFC
8785 requires `1424953923781206.2`, and issue #5 names `ryu-js` for the ECMAScript conversion. So
the RFC requirement demands the dependency that `.agents/summary/dependencies.md` permits only on
a requirement. A test for this design confirmed that `ryu-js` 1.0.4 gives the RFC 8785 value for
each of the 24 finite samples of Appendix B. The crate has no dependency of its own, its license is
`Apache-2.0 OR BSL-1.0`, and its `rust-version` is 1.71, below the 1.85 of this crate.

An own implementation of the ECMAScript rule needs exact decimal arithmetic to choose between two
shortest digit strings. It was rejected: the crate gives the rule with tests of its own, and the
RFC samples check it here.

### Decision 4: String escapes

The function writes `"`, then each character of the text, then `"`. The rules of RFC 8785,
Section 3.2.2.2 apply to each character:

1. `"` writes `\"`, and `\` writes `\\`.
2. U+0008, U+0009, U+000A, U+000C and U+000D write `\b`, `\t`, `\n`, `\f` and `\r`.
3. Each other character from U+0000 to U+001F writes `\u00` and two lowercase hexadecimal digits.
4. Each other character writes as it is. This includes `/`, U+007F and U+2028.

A member name uses the same rules. RFC 8785 requires an error for a lone surrogate. A Rust `String`
cannot hold one, so the function has no such case.

### Decision 5: Datetime values

The function normalizes a string value of a member whose name is in `DATETIME_KEYS`. The text is a
datetime when it has this form, from start to end, with `D` an ASCII digit:

1. `DDDD-DD-DDTDD:DD:DD`, with an uppercase `T`.
2. Optionally, `.` and one or more `D`. This is the fraction.
3. Optionally, `Z`, or `+` or `-` followed by `DD:DD`. This is the offset.

The function checks the form character by character, with no regular expression crate. It does not
check the value of a field, such as a month of `13`. For a datetime, the result is the first part,
then the fraction, then the offset:

1. The function removes the trailing `0` digits of the fraction. When no digit stays, it also
   removes the `.`.
2. The offsets `+00:00` and `-00:00` write `Z`. Each other offset writes as it is. The form already
   is `+hh:mm` or `-hh:mm`.
3. The function keeps the date, the time and the offset. It does not convert to UTC, and it does
   not round a fraction digit.

A text that does not have the form stays as it is. Examples are a date with no time, such as
`2024-01-02`, a lowercase `t` or `z`, and an offset with no `:`. Decision: leave such a text
unchanged. Reason: `docs/canonical-json.md` defines the normalization only for `xs:dateTime`
values, and an unchanged text keeps the function total for documents that fail validation.

The form needs no rule for the hour `24`: the OSCAL 1.2.3 pattern of
`DateTimeWithTimezoneDatatype` allows only the hours `00` to `23` and four-digit years. The form
accepts a text with no offset, because `docs/canonical-json.md` (Datetimes) says that its list of
names is the set of property names that the OSCAL 1.2.3 schema gives the type
`DateTimeWithTimezoneDatatype` or `DateTimeDatatype`. The pinned JSON schema defines only the
first type, whose timezone is required. The document names the second type, and the form of this
decision does not depend on the schema, so it accepts both.

Source: `docs/canonical-json.md` (Datetimes).

### Decision 6: Errors

| Operation | Failure | Kind | The caller receives | Log |
|---|---|---|---|---|
| `canonical_form` | The text of a number has no finite double value, for example `1e400`. | Recoverable. The caller decides. | `Err(CanonicalError::Number { location, text })`, with the RFC 9535 Normalized Path of the number. | None. The crate has no logger. |
| `canonical_form` | Two members of one object have the same name. | Recoverable. A tree from `read` cannot give it. | `Err(CanonicalError::DuplicateKey { location })`, with the path of the later member. | None. |
| `Uuid::v5` | None. | | A `Uuid`. | None. |
| `sha1::digest` | None. | | 20 bytes. | None. |

`Display` of `CanonicalError` gives these messages:

1. `Number`: `the number {text} at {location} has no finite IEEE 754 double value`.
2. `DuplicateKey`: `the member at {location} has the same name as another member of its object`.

`CanonicalError` is not the public `Error`. The canonical form has no public operation. Each later
caller maps the error to its own category. A corpus test fails, and profile resolution
reports the error of its requirement. Decision: a crate-private error enum. Reason: no contract
requirement defines a canonical form operation, so the category of the failure belongs to the
requirement of each caller.

### Decision 7: Recursion

The walk of `canonical_form` recurses once for each level of the tree. `MAX_DEPTH` of the reader
bounds the depth of a tree from `read`, as it does for `Value::visit` and the drop of a tree. A
test runs the canonical form of a tree of depth `MAX_DEPTH` on a thread with a 256 KiB stack. The
canonical form adds no limit, so `docs/limits.md` does not change.

Source: rule 2 of the binding notes in `AGENTS.md`.

### Decision 8: The UUID type and the UUID version 5 function

`src/v1/uuid.rs` has these items:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Uuid([u8; 16]);

impl Uuid {
    pub(crate) const fn from_u128(value: u128) -> Uuid { Uuid(value.to_be_bytes()) }
    pub(crate) fn v5(namespace: Uuid, name: &str) -> Uuid;
}

impl fmt::Display for Uuid { /* 8-4-4-4-12 lowercase hexadecimal digits */ }

pub(crate) const BACK_MATTER_RESOURCE_NAMESPACE: Uuid =
    Uuid::from_u128(0x3942257f_e1cf_5e06_9c6f_eeb97ecabe77);
pub(crate) const RESOLVED_CATALOG_NAMESPACE: Uuid =
    Uuid::from_u128(0x97163b2a_fc30_5474_beff_01068438979c);
```

`Uuid::v5` follows RFC 9562, Section 5.5:

1. The hash is SHA-1 of the 16 bytes of the namespace, followed by the UTF-8 bytes of the name.
2. The UUID is the first 16 bytes of the hash.
3. Byte 6 becomes `(byte & 0x0f) | 0x50`, the version 5.
4. Byte 8 becomes `(byte & 0x3f) | 0x80`, the variant `10`.

Decision: the name is a `&str`. Reason: BMB-004 and PRR-026 both hash the UTF-8 bytes of a text,
and the type then makes the UTF-8 rule hold with no check. The key of BMB-004 is a text, and the
canonical form is a `String`.

`Display` writes lowercase digits. RFC 9562, Section 4 allows either case, and the identifiers of
BMB-004.01 and BMB-004.03 are lowercase. The constants hold the values that BMB-004 and PRR-026
state. The binding does not derive them at run time, because the two namespace documents state:
"A binding does not derive it again." Only a test derives them.

### Decision 9: SHA-1

`src/v1/uuid/sha1.rs` has one function:

```rust
pub(super) fn digest(parts: &[&[u8]]) -> [u8; 20];
```

The function hashes the concatenation of `parts`, as FIPS 180-4, Section 6.1 defines SHA-1. It
keeps one 64-byte block buffer and the total length in bytes, so it copies no part. `Uuid::v5`
calls it with `&[&namespace.0, name.as_bytes()]`. A name can be the canonical form of a large
catalog, so no copy of the name is made.

Decision: write SHA-1 in the crate, with no dependency. Reason: `.agents/summary/dependencies.md`
permits a library dependency only on a requirement. SHA-1 is a short, fixed algorithm, and the
FIPS 180-4 samples check it fully. The ECMAScript number rule of decision 3 is not short, so that
case differs. SHA-1 is not a security control here: RFC 9562 uses it only to spread the bits of a
name.

### Decision 10: Tests

Each test name below is a function name. The tests that read the pinned archive use
`xtask::pinned_archive`, and fail when the archive is missing.

`src/v1/json/canonical.rs`, module `tests`, ten tests:

1. `rfc8785_number_samples`: for each of the 24 finite samples of RFC 8785, Appendix B, the
   canonical form of `Value::Number(format!("{:e}", f64::from_bits(bits)))` is the JSON text of
   the sample. The Rust `{:e}` text round-trips to the same double, so the test uses the path of a
   real tree.
2. `number_without_finite_double_fails`: `read` of `[1e400]` gives `Number` with the location
   `$[0]` and the text `1e400`. `read` of `{"a":-1e400}` gives the location `$['a']`. The test
   checks the `Display` text of the first error.
3. `rfc8785_sample_gives_its_bytes`: `read` of the input of RFC 8785, Section 3.2.2 gives a tree.
   The bytes of its canonical form are the 118 bytes of Section 3.2.4. The test holds the
   hexadecimal text of Section 3.2.4.
4. `rfc8785_sort_sample_gives_its_order`: the canonical form of the object of RFC 8785, Section
   3.2.3 gives its values in the order of the RFC: `Carriage Return`, `One`, `Control`,
   `Latin Small Letter O With Diaeresis`, `Euro Sign`, `Emoji: Grinning Face`,
   `Hebrew Letter Dalet With Dagesh`.
5. `strings_use_the_jcs_escapes`: a string with each character from U+0000 to U+001F, `"`, `\`,
   `/`, U+007F, U+2028 and `€` writes the escapes of decision 4.
6. `datetime_members_normalize`: for each name of `DATETIME_KEYS`, the member with the value
   `2024-01-02T03:04:05.120000+00:00` writes `2024-01-02T03:04:05.12Z`.
7. `other_values_stay_as_they_are`: these values stay as they are: the value
   `2024-01-02T03:04:05.0Z` of the member `title`, the number `5` of the member `start`, the text
   `2024-01-02` of the member `date`, the text `2024-01-02t03:04:05z` of the member `date`, and an
   array item `2024-01-02T03:04:05.0Z` of the member `date`.
8. `datetime_offsets_and_fractions`: `-00:00` writes `Z`, `+14:00` and `-05:00` stay, `.500` with
   no offset writes `.5`, `.0Z` writes `Z`, and `.1234567Z` stays.
9. `objects_sort_and_arrays_keep_order`: `{"b":[3,1,2],"a":{"d":true,"c":null},"n":0.50}` writes
   `{"a":{"c":null,"d":true},"b":[3,1,2],"n":0.5}`.
10. `duplicate_member_fails`: a tree built in code, `{"x":{"a":1,"a":2}}`, gives `DuplicateKey`
    with the location `$['x']['a']`. The test checks the `Display` text.

`src/v1/json/tests.rs`, four new tests:

1. `canonical_json_md_examples_normalize`: the test reads `docs/canonical-json.md` from the
   archive. It takes each table row that starts with ``| ` `` after the line `Examples:`. It
   requires four rows. For each row with the input `i` and the canonical text `c`, the canonical
   form of `{"date":"i"}` is `{"date":"c"}`.
2. `canonical_json_md_lists_the_datetime_keys`: the test reads `docs/canonical-json.md` from the
   archive. It takes the text after `one of these names:` up to the first `. `, and collects each
   text between backticks. The list equals `DATETIME_KEYS`, in order.
3. `corpus_documents_canonicalize`: for each of the eight `DOCUMENTS`, the canonical form of the
   tree succeeds. The canonical form of `read` of that form is the same text.
4. `deepest_tree_canonicalizes_on_a_small_stack`: on a thread with a 256 KiB stack, the canonical
   form of 128 nested arrays is the input text, and the canonical form of the 128 alternating
   levels of `deepest_tree_visits_and_drops_on_a_small_stack` succeeds.

After this change, `src/v1/json/tests.rs` has twelve `#[test]` functions: eleven tests and the
ignored benchmark.

`src/v1/uuid.rs`, module `tests`, four tests. The module defines
`URL_NAMESPACE = Uuid::from_u128(0x6ba7b811_9dad_11d1_80b4_00c04fd430c8)`, which only the test
needs.

1. `display_writes_lowercase_hyphenated`: `URL_NAMESPACE` writes
   `6ba7b811-9dad-11d1-80b4-00c04fd430c8`.
2. `rfc9562_example_gives_its_uuid`: `Uuid::v5` of the DNS namespace
   `6ba7b810-9dad-11d1-80b4-00c04fd430c8` and `www.example.com` gives
   `2ed6657d-e927-568b-95e1-2665a8aea6a2` (RFC 9562, Appendix A.4).
3. `bmb_004_keys_give_their_identifiers`: `Uuid::v5` of `BACK_MATTER_RESOURCE_NAMESPACE` gives
   `51beb3e9-30bb-535f-ba49-e68d4661aaa9` for `https://example.org/policies/access-control`
   (BMB-004.01), and `daa01937-2576-5dc8-9fb0-4da240946a5e` for
   `https://example.org/policies/données` (BMB-004.03).
4. `namespaces_are_the_uuids_of_their_urls`: for `docs/back-matter-keys.md` with
   `BACK_MATTER_RESOURCE_NAMESPACE`, and `docs/resolved-catalog-uuid.md` with
   `RESOLVED_CATALOG_NAMESPACE`, the test reads the document from the archive. It requires exactly
   one text between backticks that starts with `https://oscalregistry.org/`. `Uuid::v5` of
   `URL_NAMESPACE` and that URL equals the constant. The document contains the `Display` text of
   the constant and of `URL_NAMESPACE`.

`src/v1/uuid/sha1.rs`, module `tests`, four tests:

1. `fips_180_samples`: the empty input gives `da39a3ee5e6b4b0d3255bfef95601890afd80709`, `abc`
   gives `a9993e364706816aba3e25717850c26c9cd0d89d`, and
   `abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq` gives
   `84983e441c3bd26ebaae4aa1f95129e5e54670f1`.
2. `one_million_a`: one million `a` give `34aa973cd4c4daa4f61eeb2bdbad27316534016f`.
3. `block_boundaries`: 55, 56, 63, 64 and 65 `a` give
   `c1c8bbdc22796e28c0e15163d20899b65621d65a`, `c2db330f6083854c99d4b5bfb6e8f29f201be699`,
   `03f09f5b158a7a8cdad920bddc29b81c18a551f5`, `0098ba824b5c16427bd7a1122a5a442a25ec644d` and
   `11655326c708d70319be2610e8a57d9a5b959d3b`.
4. `parts_give_the_digest_of_their_concatenation`: `digest(&[b"ab", b"c"])` equals
   `digest(&[b"abc"])`, and 100 `a` split into parts of 30 and 70 bytes equal 100 `a` in one part.

All tests are unit tests. No test needs a network or a file other than the pinned archive and
`docs/limits.md`.

### Decision 11: Lock files

Cargo 1.100 warns about a dependency that no code of the crate uses (`cargo::unused_dependencies`).
So the change adds `ryu-js` to `Cargo.toml` in the same step as `src/v1/json/canonical.rs`, which
calls it. `cargo build --workspace` without `--locked` adds `ryu-js` to `Cargo.lock`.
`cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1` adds `ryu-js` to
`fuzz/Cargo.lock` and changes no other version. The fuzz target `read_json` does not change.

### Decision 12: Documentation

1. `DEVELOPING.md`: the layout block gets one line for each new file:
   `src/v1/json/canonical.rs`, `src/v1/uuid.rs` and `src/v1/uuid/sha1.rs`.
2. `AGENTS.md`, binding notes (outside the contract store markers): the table "Where code lives"
   gets the rows `src/v1/json/canonical.rs` (the canonical form of `docs/canonical-json.md`) and
   `src/v1/uuid.rs`, `uuid/sha1.rs` (UUID version 5, the two namespace constants, SHA-1). The row
   of `src/v1/json/tests.rs` adds the canonical form tests.
3. `.agents/summary/dependencies.md`, section "Library crate": the library depends on `ryu-js`
   for the ECMAScript number format of RFC 8785. The text names the RFC 8785 sample that the
   standard library fails, and keeps the rule that a new dependency needs a requirement.
4. `deny.toml`: the first comment states that the library depends only on `ryu-js`.

### Decision 13: The record

The change adds no public operation. `openspec/traceability.json`, `docs/conformance.md` and
`docs/limits.md` do not change. BMB-004 and PRR-026 stay `not-implemented`, because no builder and
no resolver exist yet. Source: rule 4 of the binding notes in `AGENTS.md`, which adds an
`operations` entry only for a public operation.

## Risks / Trade-offs

1. [`ryu-js` gives a wrong digit for a double that no sample covers] → The 24 samples of RFC 8785
   include the edge cases of the RFC. The crate has tests of its own against the ECMAScript rule.
   A pin move does not change the crate.
2. [The canonical form of a number with more than 15 significant digits differs from its text] →
   This is the JCS rule, and `docs/canonical-json.md` (Numbers) states it. The corpus uses only
   values with 15 or fewer significant digits.
3. [A later OSCAL release changes the list of datetime names] → The test
   `canonical_json_md_lists_the_datetime_keys` fails on the pin move that brings the new list.
4. [A hand-written SHA-1 has a padding defect] → The block boundary samples cover each padding
   case: one block, a length field in a second block, and an exact block.
5. [The sort calls `encode_utf16` in each comparison] → The cost is linear in the length of the
   two names. OSCAL names are short. No measurement is a goal of this change.

## Migration Plan

None. The change adds crate-private code and one dependency. A revert removes them.
