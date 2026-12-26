# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. The vendored schema `schemas/1.2.3/oscal_complete_schema.json` defines the six datatypes of
   this change as follows:
   1. `DateDatatype`: `type` `string` and a `pattern`, with no `format`.
   2. `DateTimeWithTimezoneDatatype`: `type` `string`, `format` `date-time` and a `pattern`.
   3. `URIDatatype`: `type` `string`, `format` `uri` and the pattern
      `^[a-zA-Z][a-zA-Z0-9+\-.]+:.+$`.
   4. `URIReferenceDatatype`: `type` `string` and `format` `uri-reference`, with no `pattern`.
   5. `EmailAddressDatatype`: an `allOf` of `{"$ref": "#/definitions/StringDatatype"}` and
      `{"type": "string", "format": "email", "pattern": "^.+@.+$"}`. The pattern of
      `StringDatatype` is `^\S(.*\S)?$`.
   6. `Base64Datatype`: `type` `string`, the pattern `^[0-9A-Za-z+/]+={0,2}$` and
      `contentEncoding` `base64`.
2. These four definitions are the only definitions with a `format` keyword:
   `DateTimeWithTimezoneDatatype`, `EmailAddressDatatype`, `URIDatatype` and
   `URIReferenceDatatype`.
3. The two date patterns accept the leap day of each Gregorian leap year from 2000 to 2999. They
   accept no leap day of 1904 to 1996. Their leap-day branch starts
   with the alternative `19|2[0-9](...)`, so they accept the two-digit year `19-02-29`. The date
   pattern accepts `19-02-29` and `19-02-29Z`, and the datetime pattern accepts
   `19-02-29T00:00:00Z`. The offsets of the patterns are a fixed list, for example `-02:30` is not
   in it. The time part is `(2[0-3]|[01][0-9]):([0-5][0-9]):([0-5][0-9])`, so no value has the
   hour 24 or the second 60. The year is `(19|2[0-9])[0-9]{2}`, which is 1900 to 2999.
4. RFC 3339 `date-time` accepts `t` and `z` in lower case (Section 5.6, note on ABNF case). The
   datetime pattern accepts only `T` and `Z`. RFC 3986 `URI` accepts `http:`, because `hier-part`
   can be `path-empty`. The pattern of `URIDatatype` rejects `http:`, because it needs one
   character after the colon.
5. The index `openspec/requirements.json` of the pinned archive gives `departures` to PRS-016,
   PRS-017, PRS-018, PRS-019, PRS-028 and PRS-033, and none to PRS-008. Issue #11 owns PRS-030.
   PRS-030 gives a schema fault the departure of the requirements whose rules reject the value.
   It does so only when the vendored pattern as NIST writes it accepts the value.
6. `src/v1.rs` declares crate-private modules with an `expect(dead_code)` attribute when no
   public operation uses them (rule 3 of the binding notes in `AGENTS.md`). The module `json` has
   `cfg_attr(not(any(test, fuzzing)), expect(dead_code, ...))` and
   `cfg_attr(fuzzing, allow(dead_code))`, because the fuzz build uses only part of it.
7. `v1::pattern` compiles a schema pattern with `Pattern::new(Dialect::Schema, source)` and
   matches with `Pattern::is_match`. `src/v1/pattern/tests.rs` has the archive helpers
   `pinned_archive`, `archive_value`, `member` and `datatype_pattern`. Its module is a private
   `#[cfg(test)] mod tests;` of `src/v1/pattern.rs`.
8. The library depends only on `ryu-js` and `regex`. `Cargo.toml` sets `rust-version` to 1.85.
9. `cargo xtask requirements` marks a requirement `implemented` when a test cites it or one of
   its scenarios, in the test name or in a `/// spec:` line. PRS-008, PRS-016, PRS-017, PRS-018,
   PRS-019, PRS-028 and PRS-033 are `not-implemented`. The badge is
   `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`.
10. The fuzz crate `fuzz/` has one target, `read_json`, and `mise run fuzz` runs it. CI runs no
    fuzz target. The entry points of the targets are in `src/fuzzing.rs`, which exists only with
    `--cfg fuzzing`.
11. `src/v1/json/canonical.rs` normalizes datetime text for the corpus comparison. It accepts each
    text with the form of a datetime and checks no grammar. This change does not use or change
    it.

## Goals / Non-Goals

**Goals:**

1. One crate-private function decides each value of the six datatypes. The schema check (#11),
   element validation (#19) and the builders (#20) call it and apply no other rule to these
   datatypes.
2. The fault names each rule that rejects the value, so that #11 can compute the departure of
   PRS-030 with no second evaluation.
3. One crate-private datetime type holds a datetime value as PRS-008 states.
4. One crate-private RFC 3986 parser gives the five components of a reference to the reference
   resolution of later issues.

**Non-Goals:**

1. The schema check and its structured entries (#11), the model types (#10), and the parse and
   serialize operations (#12 and #13). This change adds no public item.
2. A value type for `DateDatatype`. PRS-008 applies to a datetime only.
3. Reference resolution of RFC 3986, Section 5 (#21 and #22). The parser gives the components
   that it needs.
4. A text form of the datetime type. Serialization (#12) owns SER-005.

## Decisions

### Decision 1: The module and its items

The new module is `src/v1/datatype.rs`, with the submodules `datetime`, `uri` and `base64` in
`src/v1/datatype/`, and `#[cfg(test)] mod tests;` in `src/v1/datatype/tests.rs`. Each item is
`pub(crate)` or private. The items of `datatype.rs`:

1. `enum Datatype { Date, DateTimeWithTimezone, Uri, UriReference, EmailAddress, Base64 }`, with
   `Clone`, `Copy`, `Debug`, `PartialEq` and `Eq`. `Datatype::ALL: [Datatype; 6]` lists them in
   this order. `fn definition(self) -> &'static str` gives the schema definition name, for example
   `URIReferenceDatatype`. `fn from_definition(name: &str) -> Option<Datatype>` is its inverse and
   gives `None` for each other name.
2. `enum Rule { VendoredPattern, CorrectedDatePattern, DateTimeGrammar, UriGrammar, EmailControl,
   Base64Encoding }`, with the same derives. `Rule::ALL: [Rule; 6]` lists them in this order.
   `fn requirement(self) -> Option<&'static str>` gives `None`, `PRS-028`, `PRS-019`, `PRS-017`,
   `PRS-018` and `PRS-033`, in this order. `fn reason(self) -> &'static str` gives:
   1. `VendoredPattern`: `it does not match the pattern of the vendored schema`
   2. `CorrectedDatePattern`: `it does not match the date pattern with the correction of PRS-028`
   3. `DateTimeGrammar`: `it does not match the production date-time of RFC 3339`
   4. `UriGrammar`: `it does not match the grammar of RFC 3986`
   5. `EmailControl`: `it holds an ASCII control character`
   6. `Base64Encoding`: `it is not a base64 encoding of RFC 4648 with padding and zero pad bits`
3. `struct Fault { datatype: Datatype, rules: u8 }`, with `Clone`, `Copy`, `Debug`, `PartialEq`
   and `Eq`. Bit `n` of `rules` is set when `Rule::ALL[n]` rejects the value. A fault has at
   least one bit set. `fn datatype(&self) -> Datatype`, `fn rejects(&self, rule: Rule) -> bool`
   and `fn rules(&self) -> impl Iterator<Item = Rule> + '_` (in `Rule::ALL` order) read it.
   `impl fmt::Display for Fault` writes `the value is not a valid `, the definition name, `: `,
   and the reasons of `rules()` joined by `, and `. Example for `QQ`:
   `the value is not a valid Base64Datatype: it is not a base64 encoding of RFC 4648 with padding
   and zero pad bits`.
4. `fn check(datatype: Datatype, value: &str) -> Result<(), Fault>` (decision 3).
5. `fn parse_date_time(value: &str) -> Result<DateTime, Fault>` (decision 4).
6. `pub(crate) use datetime::DateTime;`. The modules `datetime` and `uri` are `pub(crate)`, and
   `base64` is private.

`src/v1.rs` declares the module like `json`, because the fuzz build uses only `uri`:

```rust
#[cfg_attr(
    not(any(test, fuzzing)),
    expect(
        dead_code,
        reason = "the schema check, element validation and the builders of later issues check datatypes"
    )
)]
#[cfg_attr(fuzzing, allow(dead_code))]
pub(crate) mod datatype;
```

The `expect(dead_code)` of `pattern` stays fulfilled. A non-test build reaches `pattern` only
through `datatype`, which is dead, and the fuzz build does not reach it. In a test build each item
has a test use (decision 8), so `-D warnings` gives no `dead_code` warning.

Alternative: one public type for each datatype. Rejected: no contract requirement defines a public
operation for a datatype check, and the generated model (#10) decides the public field types
(SRF-001).

### Decision 2: The source of the vendored patterns

`datatype.rs` holds six vendored patterns as private constants, as raw strings, byte for byte:
`DATE_PATTERN`, `DATE_TIME_PATTERN`, `URI_PATTERN`, `STRING_PATTERN` (of `StringDatatype`),
`EMAIL_PATTERN` and `BASE64_PATTERN`. The email datatype has two patterns, and
`URIReferenceDatatype` has none. Each constant has a private
`static ...: std::sync::LazyLock<Pattern>`, which compiles the constant once with
`Pattern::new(Dialect::Schema, ...)` and calls `expect("a vendored pattern compiles")`. Archive
test 29 of decision 8 proves that each constant is the `pattern` of its definition in the pinned
archive. A pin move that changes a pattern fails that test.

Alternatives:

1. Read the schema in the check at run time. Rejected: the check needs six strings, and the
   schema reader with its cache belongs to #11. The copy is a value, not a file. The test ties it
   to the pin, so the schema still comes from the archive without change.
2. Give the compiled pattern to the check as an argument. Rejected: the builders (#20) would then
   need the schema to check one `href`.

`LazyLock` is stable since Rust 1.80, below the MSRV 1.85. A compile failure is a defect of this
binding, not an input failure. The behavior tests compile each static, so a defect fails the
tests before a release.

### Decision 3: The rules of each datatype

`check` evaluates each rule of the datatype, not only up to the first failure, and returns
`Err(Fault)` with every rule that rejects the value. It never changes the value. It reads no
`format` keyword and no `contentEncoding` keyword (PRS-016).

| Datatype | Valid when | Rules that the fault can hold |
|---|---|---|
| `Date` | `CorrectedDatePattern` accepts | `VendoredPattern`, `CorrectedDatePattern` |
| `DateTimeWithTimezone` | `CorrectedDatePattern` and `DateTimeGrammar` accept | `VendoredPattern`, `CorrectedDatePattern`, `DateTimeGrammar` |
| `Uri` | `VendoredPattern` and `UriGrammar` (production `URI`) accept | `VendoredPattern`, `UriGrammar` |
| `UriReference` | `UriGrammar` (production `URI-reference`) accepts | `UriGrammar` |
| `EmailAddress` | `VendoredPattern` (both patterns) and `EmailControl` accept | `VendoredPattern`, `EmailControl` |
| `Base64` | `VendoredPattern` and `Base64Encoding` accept | `VendoredPattern`, `Base64Encoding` |

The rules:

1. `VendoredPattern`: the vendored pattern as NIST writes it, read as PRS-007 states, accepts the
   value. For `EmailAddress` both `STRING_PATTERN` and `EMAIL_PATTERN` must accept. For the two
   date datatypes the rule decides no validity. The fault holds it so that #11 can see that the
   vendored schema also rejects the value (PRS-030).
2. `CorrectedDatePattern` (PRS-028): the value is not `19-02-29` and not `19-02-29T00:00:00Z`, and
   the vendored pattern of the datatype accepts the value or `datetime::correct(value)` (decision
   4, item 4). Source: the text of PRS-028. It accepts a value that the pattern accepts after the
   replacements. It rejects the two named values, and it keeps the result of each other value.
3. `DateTimeGrammar` (PRS-019): `datetime::parse_rfc3339(value)` gives a value.
4. `UriGrammar` (PRS-017): `uri::parse_uri(value)` for `Uri`, and `uri::parse_reference(value)`
   for `UriReference`, gives `Ok`.
5. `EmailControl` (PRS-018): the value holds no character from U+0000 to U+001F and no U+007F.
   The check is a private function in `datatype.rs`. No other email rule applies.
6. `Base64Encoding` (PRS-033): `base64::is_valid(value)` is true.

PRS-028 names the two rejected values. Read with the clause "keep the result of each other
value", the date pattern still accepts `19-02-29Z` and `19-02-29+05:00`, and each other `19-02-29`
followed by an offset that the pattern or `correct` accepts, such as `+13:45` and `-14:00`. The check follows the
text of the contract, because the binding notes of `AGENTS.md` forbid a work-around of the
contract in this binding. Behavior test 24 of decision 8 holds this result. For a datetime,
`DateTimeGrammar` rejects each two-digit year, so the residue affects only `DateDatatype`.

The schema check (#11) calls `check` for a value at a definition that `Datatype::from_definition`
names. It does not apply the `pattern` keywords of that definition or of its `allOf` items
itself, so a value gives one fault. The type check of `type` `string` stays with the schema
check, because `check` takes a `&str`. Archive test 31 proves that the six definitions hold no
other validation keyword.

### Decision 4: The datetime type (`src/v1/datatype/datetime.rs`)

1. `struct DateTime { year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8, fraction:
   String, offset: i16 }`, with `Clone`, `Debug`, `PartialEq` and `Eq`. The fields are private.
   `fraction` holds the fraction digits up to the last digit that is not zero. It is empty when
   the value has no fraction or only zeros. This is the set of significant digits of
   PRS-008. `offset` is the offset in minutes, east positive. `Z`, `+00:00` and `-00:00` all give
   0, as rule 2 of the datetime section of `docs/canonical-json.md` in the pinned archive writes
   each of them as `Z`. `PartialEq` compares the kept fields, so two values with the same instant
   and other offsets are not equal.
2. Accessors: `year`, `month`, `day`, `hour`, `minute`, `second`, `fraction() -> &str`,
   `offset_minutes() -> i16`, `unix_seconds() -> i64`, and
   `instant_cmp(&self, other: &DateTime) -> Ordering`.
   1. `unix_seconds` is `days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 +
      second - offset * 60`, in `i64`. `days_from_civil` is the proleptic Gregorian day count from
      1970-01-01 of Howard Hinnant, in integer arithmetic. A second 60, which only
      `parse_rfc3339` can give, counts as the second after 59.
   2. `instant_cmp` compares `unix_seconds`, then the `fraction` texts byte by byte. The digits
      have no trailing zero, so the byte order of the texts is the numeric order of the fractions.
      No floating point is used. The type has no `Ord`, because `Ord` must agree with `Eq`.
3. `pub(crate) fn parse_rfc3339(text: &str) -> Option<DateTime>` parses the production
   `date-time` of RFC 3339, Section 5.6, on ASCII bytes. `date-fullyear` is 4 digits,
   `date-month` 01 to 12, and `date-mday` 01 to the last day of the month in the Gregorian
   calendar (Section 5.7). `time-hour` is 00 to 23, `time-minute` 00 to 59, and `time-second`
   00 to 60. `time-secfrac` is `.` and one or more digits. `time-offset` is `Z`, or `+` or `-`
   with `time-hour` `:` `time-minute`. `T` and `Z` match in either case. Each other byte, a
   missing part or a byte after the offset gives `None`.
4. `pub(super) fn correct(text: &str) -> Cow<'_, str>` applies the two replacements of PRS-028:
   1. When bytes 0 to 9 are `YYYY-02-29` with four ASCII digits `YYYY` from 1904 to 1996 that 4
      divides, bytes 8 and 9 become `28`.
   2. When the last six bytes are `+` or `-`, two digits `hh`, `:` and two digits `mm`, with `hh`
      from 00 to 13 and `mm` from 00 to 59, or with `hh:mm` `14:00`, the six bytes become `Z`.
   No replacement turns a match of the vendored pattern into a mismatch. A 19xx leap day matches
   no branch of the pattern. The pattern accepts `Z` wherever it accepts an offset. So one
   corrected text with both replacements gives the result of PRS-028.
5. `datatype::parse_date_time(value)` runs the three rules of `DateTimeWithTimezone`. When all
   accept, it returns the value of `parse_rfc3339`. Else it returns the fault that `check` gives.
   `check` for `DateTimeWithTimezone` is `parse_date_time(value).map(|_| ())`. So each `DateTime`
   outside this module comes from a valid text.

Alternative: the crates `chrono`, `time` or `jiff`. Rejected: they keep at most nine fraction
digits, and PRS-008 keeps each significant digit. They are also a new dependency for one struct.

### Decision 5: The URI parser (`src/v1/datatype/uri.rs`)

1. `struct Reference<'a> { scheme: Option<&'a str>, authority: Option<&'a str>, path: &'a str,
   query: Option<&'a str>, fragment: Option<&'a str> }`, with `pub(crate)` fields and `Clone`,
   `Copy`, `Debug`, `PartialEq` and `Eq`. Each component is a slice of the input without its
   delimiter. `impl fmt::Display for Reference` writes `scheme ":"`, `"//" authority`, `path`,
   `"?" query` and `"#" fragment`, each when present, so the text of a parsed value is its input.
2. `struct UriError { offset: usize, reason: &'static str }`, with `pub(crate)` fields and the
   derives `Clone`, `Copy`, `Debug`, `PartialEq` and `Eq`. `offset` is the byte offset of the
   first byte that the grammar does not allow, a char boundary of the input.
3. `pub(crate) fn parse_reference(text: &str) -> Result<Reference<'_>, UriError>` parses the
   production `URI-reference`. `pub(crate) fn parse_uri(text: &str) -> Result<Reference<'_>,
   UriError>` parses the production `URI`. It gives `SCHEME` at offset 0 when the text has no
   scheme, and else the result of `parse_reference`.
4. The steps, in one pass of the input with no recursion and no allocation:
   1. Scheme: when byte 0 is `ALPHA`, scan `ALPHA`, `DIGIT`, `+`, `-` and `.`. When the next byte
      is `:`, the scan is the scheme, and the rest follows the colon. Else the text is a
      `relative-ref`.
   2. Fragment and query: the fragment follows the first `#` of the rest. The query follows the
      first `?` before it. No other component holds `?` or `#`, so this split is exact.
   3. Authority: when the remainder starts with `//`, the authority runs to the next `/` or to
      the end, and the path is the rest (`path-abempty`). Else the path is the remainder.
   4. Authority grammar: the `userinfo` precedes the first `@`, when an `@` exists, and holds
      `unreserved`, `pct-encoded`, `sub-delims` and `:`. The host is an `IP-literal` when it
      starts with `[`, else a `reg-name` of `unreserved`, `pct-encoded` and `sub-delims`. An
      `IPv4address` is a `reg-name`, so it needs no own branch. After the host, `:` starts the
      `port`, which holds only `DIGIT`.
   5. `IP-literal`: the content to the first `]`. `v` or `V` starts an `IPvFuture`: one or more
      `HEXDIG`, `.`, then one or more of `unreserved`, `sub-delims` and `:`. Else it is an
      `IPv6address`: pieces of one to four `HEXDIG` between `:`, at most one `::`, and a last
      piece that can be an `IPv4address` of four `dec-octet` (0 to 255, no leading zero) that
      counts as two pieces. Without `::` the count is 8, and with `::` it is 7 or less. A single
      `:` at the start or the end is invalid. This rule is equal to the nine forms of the ABNF.
   6. Path: each byte is a `pchar` (`unreserved`, `pct-encoded`, `sub-delims`, `:`, `@`) or `/`.
      In a `relative-ref` without an authority, a path that does not start with `/` must have no
      `:` in its first segment (`path-noscheme`).
   7. Query and fragment: each byte is a `pchar`, `/` or `?`.
   8. `pct-encoded` is `%` and two `HEXDIG`. Each byte above 0x7F, each control character, the
      space, `\`, `"`, `<`, `>`, `^`, `` ` ``, `{`, `|`, `}`, and `[` or `]` outside an
      `IP-literal`, is a byte that the grammar does not allow.
5. The reason constants, each a `pub(crate) const &str`:
   1. `CHARACTER`: `a character that RFC 3986 does not allow at this point`
   2. `PERCENT`: `a percent sign that two hexadecimal digits do not follow`
   3. `BRACKET`: `an IP literal without a closing bracket`
   4. `IP_LITERAL`: `an IP literal that is not an IPv6 address or an IPvFuture address`
   5. `PORT`: `a port with a character that is not a digit`
   6. `COLON`: `a colon in the first segment of a relative path`
   7. `SCHEME`: `a URI without a scheme`

   The offset of `BRACKET` is the offset of `[`. The offset of `IP_LITERAL` is the offset of the
   first byte after `[`. Each other offset is the offset of the byte that fails.

Alternatives:

1. The crate `url`. Rejected: it applies the WHATWG URL standard and normalizes the value, which
   PRS-017 forbids.
2. The crates `fluent-uri` or `iri-string`. Rejected: a new dependency and a license review for a
   grammar of about 300 lines that the fuzz target and the RFC examples test.

### Decision 6: Base64 (`src/v1/datatype/base64.rs`)

`pub(super) fn is_valid(text: &str) -> bool` applies RFC 4648, Section 4:

1. The byte length is a multiple of 4. The empty text is valid, as RFC 4648 encodes empty data.
2. Each byte is in `A` to `Z`, `a` to `z`, `0` to `9`, `+` or `/`, except the pad `=`.
3. Only the last one or two bytes can be `=`.
4. With one `=`, the value of the third byte of the last quantum has its two low bits zero. With
   two `=`, the value of the second byte has its four low bits zero.

The function decodes no data. Alternative: the crate `base64`. Rejected: the rule is 30 lines,
and the check needs no decoded bytes.

### Decision 7: The fuzz target

1. `src/fuzzing.rs` gets `pub fn parse_uri(data: &[u8])`. For an input that is UTF-8 it calls
   `parse_reference` and `parse_uri`. It asserts:
   1. On `Ok`, the `Display` text of the reference is the input.
   2. On `Err`, the offset is at most the input length and a char boundary.
   3. When `parse_uri` gives `Ok`, `parse_reference` gives the same reference.
   The module doc changes from one target to the entry points of the targets.
2. `fuzz/fuzz_targets/parse_uri.rs` calls `oscal_bindings::fuzzing::parse_uri(data)`, like
   `read_json.rs`. `fuzz/Cargo.toml` gets a `[[bin]]` entry `parse_uri` with the same keys as the
   entry `read_json`. `fuzz/Cargo.lock` does not change, because no dependency changes.
3. `mise.toml` gets the task `fuzz-uri`:

   ```toml
   [tasks.fuzz-uri]
   description = "Fuzz the URI parser for 300 seconds with URI vectors as seeds"
   run = '''
   set -eu
   mkdir -p fuzz/corpus/parse_uri
   n=0
   for value in '#a' '../x' 'a%20b' './a:b' '//h/p' '?q' 'https://example.org/a' \
     'ftp://u:pw@h:21/x' 'http://[::1]/' 'urn:example:ns' 'http://[v1.x]:8/p?q#f' 'a b' '%zz' \
     'http://[x'
   do
     n=$((n + 1))
     printf '%s' "$value" > "fuzz/corpus/parse_uri/seed-$n"
   done
   cargo +nightly fuzz run --sanitizer none --debug-assertions parse_uri fuzz/corpus/parse_uri -- -max_total_time=300
   '''
   ```

   `fuzz/.gitignore` already ignores `corpus`. The task `fuzz` does not change. A separate task
   keeps the run time of `mise run fuzz` at 300 seconds.

### Decision 8: Tests

No test cites PRS-008, PRS-016, PRS-017, PRS-018, PRS-019, PRS-028, PRS-033 or a scenario of
them, in a test name or in a `/// spec:` line. Each scenario describes a parse, a serialization,
element validation or a builder, and none of these operations exists. A citation would mark the
requirement `implemented` before the binding meets it. Source: decision 10 of the change of #8,
which kept PRS-007 `not-implemented` for the same reason, and rule 8 of the binding notes in
`AGENTS.md`. The tests use the vectors of the scenarios that issue #9 lists. The operation that
meets a scenario adds its citation: parse and serialize (#12, #13), element validation (#19) and
the builders (#20). No test name holds a token of two to five lowercase letters that is a prefix
of the index, followed by three digits.

`datatype::datetime::tests` (inline, no archive):

1. `grammar_accepts_the_rfc_3339_forms`: `2026-07-01T12:00:00Z`, `2026-07-01t12:00:00z`,
   `2026-07-01T12:00:00.5+05:30`, `2026-07-01T23:59:60Z` and `1996-02-29T00:00:00Z` give a value.
2. `grammar_rejects_other_forms`: `19-02-29T00:00:00Z`, `2026-13-01T00:00:00Z`,
   `2026-02-30T00:00:00Z`, `1997-02-29T00:00:00Z`, `2026-07-01T24:00:00Z`, `2026-07-01T12:00:00`,
   `2026-07-01T12:00:00.Z`, `2026-07-01T12:00:00+24:00`, `2026-07-01 12:00:00Z` and
   `2026-07-01T12:00:00Z ` give `None`.
3. `fraction_keeps_the_significant_digits`: `.1234567Z` gives `1234567`, `.10Z` gives `1`,
   `.000Z` and no fraction give the empty text.
4. `offset_is_kept_in_minutes`: `Z`, `+00:00` and `-00:00` give 0, `-02:30` gives -150 and
   `+14:00` gives 840.
5. `unix_seconds_of_the_instant`: `1970-01-01T00:00:00Z` gives 0, `2024-01-02T03:04:05Z` gives
   1704164645, `1970-01-01T00:00:00+01:00` gives -3600 and `1900-01-01T00:00:00Z` gives
   -2208988800.
6. `instants_compare_across_offsets_and_fraction_digits`: `2026-03-01T23:00:00-05:00` is after
   `2026-03-02T01:00:00Z`. `2026-03-01T12:00:00Z` equals `2026-03-01T07:00:00-05:00` by instant
   and differs by `==`. `2026-03-01T05:00:00.1234567-05:00` is before
   `2026-03-01T10:00:00.1234568Z`. `.5Z` equals `.50Z`.
7. `correction_replaces_the_leap_day_and_the_offset`: `1904-02-29` gives `1904-02-28`.
   `1900-02-29`, `2000-02-29` and `1997-02-29` stay. `1996-02-29T00:00:00-02:30` gives
   `1996-02-28T00:00:00Z`. `2026-07-01+13:45` and `2026-07-01T12:00:00+14:00` end with `Z`.
   `2026-07-01T12:00:00+14:30` and `2026-07-01T12:00:00+13:60` stay.

`datatype::uri::tests` (inline, no archive):

8. `rfc_3986_example_uris_give_their_components`: the eight URIs of RFC 3986, Section 1.1.2, give
   the components of that section through `parse_uri`. Example:
   `ldap://[2001:db8::7]/c=GB?objectClass?one` gives the scheme `ldap`, the authority
   `[2001:db8::7]`, the path `/c=GB`, the query `objectClass?one` and no fragment.
9. `rfc_3986_relative_references_are_accepted`: each reference of RFC 3986, Sections 5.4.1 and
   5.4.2, and the empty text give `Ok` through `parse_reference`. `parse_uri` gives `SCHEME` at
   offset 0 for each of them without a scheme.
10. `ip_literals_and_ports`: `http://[::1]/`, `http://[2001:db8::7]`, `http://[::ffff:192.0.2.1]`,
    `http://[1:2:3:4:5:6:7:8]`, `http://[v1.x]`, `http://h:` and `http://h:8080` give `Ok`.
    `http://[1:2:3:4:5:6:7:8:9]`, `http://[1::2::3]`, `http://[:1]`, `http://[1:]`,
    `http://[::256.0.0.1]`, `http://[::01.0.0.1]` and `http://[v.x]` give `IP_LITERAL` at offset 8.
    `http://h:8a` gives `PORT` at offset 10.
11. `rejections_give_the_offset_and_the_reason`: through `parse_reference`, `a b` gives
    `CHARACTER` at 1, `%zz` gives `PERCENT` at 0, `http://[x` gives `BRACKET` at 7, `#a ` gives
    `CHARACTER` at 2, `java`, TAB, `script:alert(1)` gives `CHARACTER` at 4, `http://é.example/`
    gives `CHARACTER` at 7, `/a\b` gives `CHARACTER` at 2, `#a`, LF gives `CHARACTER` at 2,
    `1a:b` gives `COLON` at 2 and `http://[::1]x` gives `CHARACTER` at 12. Through `parse_uri`,
    `a b` gives `SCHEME` at 0.
12. `components_rebuild_the_text`: the `Display` text of each reference of tests 8 to 10 that
    gives `Ok` is its input.

`datatype::base64::tests` (inline, no archive):

13. `valid_encodings`: the empty text, `QQ==`, `QUI=`, `QUJD` and `QUJDRA==`.
14. `invalid_encodings`: `QQ`, `QUJ`, `QR==`, `QUJ=`, `Q===`, `=QQ=`, `QQ=Q`, `QQ==QQ==`, `QQ ==`,
    and `QQ`, LF, `==`.

`datatype::tests` (`src/v1/datatype/tests.rs`). Tests 15 to 28 need no archive:

15. `datetime_keeps_seven_fraction_digits`: `parse_date_time("2024-01-02T03:04:05.1234567Z")`
    gives 2024, 1, 2, 3, 4, 5, the fraction `1234567`, the offset 0 and `unix_seconds`
    1704164645 (vector of PRS-008.02).
16. `short_email_address_is_accepted`: `check(EmailAddress, "a@b")` is `Ok` (PRS-016.01).
17. `invalid_references_are_rejected`: `check(UriReference, ...)` gives a fault whose only rule is
    `UriGrammar` for `a b`, `%zz`, `http://[x`, `#a ` with a space, `java`, TAB,
    `script:alert(1)`, `http://é.example/`, `/a\b` and `#a`, LF (PRS-017.01 to PRS-017.05,
    PRS-017.08 to PRS-017.12).
18. `invalid_uris_are_rejected`: `check(Uri, "http://exa mple.org")` gives the only rule
    `UriGrammar` (PRS-017.06). `check(Uri, "http:")` gives the only rule `VendoredPattern`
    (PRS-017.13).
19. `valid_references_and_uris_are_accepted`: `check(UriReference, ...)` is `Ok` for `#a`, `../x`,
    `a%20b`, `./a:b`, `//h/p`, `?q`, `https://example.org/a`, `ftp://u:pw@h:21/x`,
    `http://[::1]/` and the empty text. `check(Uri, ...)` is `Ok` for `https://example.org/ns` and
    `urn:example:ns` (PRS-017.07).
20. `email_addresses_with_a_control_character_are_rejected`: `a@b`, U+0001, `.org` and `a@b`,
    U+007F, `.org` give the only rule `EmailControl` (PRS-018.01, PRS-018.03).
21. `international_email_address_is_accepted`: `用户@例子.广告` is `Ok` (PRS-018.02).
22. `two_digit_year_datetime_is_rejected`: `check(DateTimeWithTimezone, "19-02-29T00:00:00Z")`
    gives the rules `CorrectedDatePattern` and `DateTimeGrammar`, and not `VendoredPattern`
    (PRS-019.01).
23. `corrected_date_patterns_decide_the_vectors`: the vectors of PRS-028.01 to PRS-028.13, with
    `DateTimeWithTimezone` for a `last-modified` and `Date` for a `date-authorized`. `Ok` for
    .01, .02, .05, .09, .10, .11 and .13. A fault for .03, .04, .06, .07, .08 and .12.
24. `two_digit_year_date_with_an_offset_keeps_the_vendored_result`: `check(Date, "19-02-29Z")`,
    `check(Date, "19-02-29+05:00")`, `check(Date, "19-02-29+13:45")` and
    `check(Date, "19-02-29-14:00")` are `Ok` (decision 3).
25. `lowercase_offset_letter_is_rejected`:
    `check(DateTimeWithTimezone, "2026-01-01T00:00:00z")` gives the rules `VendoredPattern` and
    `CorrectedDatePattern`, and not `DateTimeGrammar`.
26. `base64_vectors`: `QQ` and `QR==` give the only rule `Base64Encoding`. `QQ==` is `Ok`
    (PRS-033.01 to PRS-033.03).
27. `fault_names_the_definition_and_the_rules`: the `Display` text of the fault of `QQ` is the
    example of decision 1. The `Display` text of the fault of `19-02-29T00:00:00Z` names
    `DateTimeWithTimezoneDatatype` and the two reasons in `Rule::ALL` order. `Rule::requirement`
    gives the six values of decision 1, and `Fault::datatype` gives the datatype of the check.
28. `definition_names_map_to_datatypes`: `from_definition(d.definition())` gives `d` for each `d`
    of `Datatype::ALL`. `StringDatatype` and `MarkupLineDatatype` give `None`.

Archive tests, through the helpers of `v1::pattern::tests`:

29. `vendored_pattern_constants_are_the_schema_patterns`: each of the six constants of decision 2
    equals `datatype_pattern(schema, definition)` of its definition. `URIReferenceDatatype` has
    no `pattern` member and no `allOf` member.
30. `format_keywords_belong_to_checked_datatypes`: the definitions with a `format` member,
    directly or in an `allOf` item, are the four of context item 2, and each gives a `Datatype`.
31. `checked_definitions_hold_no_other_rule`: each definition of `Datatype::ALL` has only the
    members `description`, `type`, `pattern`, `format`, `contentEncoding` and `allOf`. Each
    `type` member is `string`. Each `allOf` item is
    `{"$ref": "#/definitions/StringDatatype"}` or has only the members `type`, `pattern` and
    `format`. A pin move that adds a rule fails this test.

The module `v1::datatype` has 31 tests: 7 in `datetime::tests`, 5 in `uri::tests`, 2 in
`base64::tests` and 17 in `tests`. Tests 29 to 31 need the archive.

To share the archive helpers, `src/v1/pattern.rs` declares `#[cfg(test)] pub(crate) mod tests;`,
and `pinned_archive`, `archive_value`, `member` and `datatype_pattern` of
`src/v1/pattern/tests.rs` become `pub(crate)`. No pattern test changes.

### Decision 9: Error handling and input rules

1. `check` and `parse_date_time` accept each `&str`, of each length and content. A failure is a
   recoverable `Err(Fault)` that the caller turns into its own error, for example a structured
   entry of ERR-017 in #11. The module logs nothing, because the crate has no logging.
2. `parse_reference` and `parse_uri` give a recoverable `Err(UriError)`. `parse_rfc3339` gives
   `None`. `check` maps both to the rule of the fault.
3. The compile of a vendored pattern panics on failure (decision 2). This is a binding defect, and
   tests 15 to 31 find it.
4. No check has a limit. Each check runs in time linear in the length of the value. The parsers
   make one pass, `correct` copies the value once, and the `regex` crate matches in linear time. The
   `fraction` of a `DateTime` is at most the length of the value. So `docs/limits.md` gets no
   row.
5. Owners of the invariants:
   1. A value of the six datatypes is valid only when `check` gives `Ok`. `v1::datatype` owns this
      rule, and its callers apply no own rule to these datatypes (decision 3).
   2. A `DateTime` outside `datetime.rs` comes from a valid text. The private fields and
      `parse_date_time` enforce this.
   3. The constants are the vendored patterns. Test 29 enforces this on each pin.

### Decision 10: Documentation

1. `DEVELOPING.md`:
   1. The layout block gets the lines `src/v1/datatype.rs`, `src/v1/datatype/datetime.rs`,
      `src/v1/datatype/uri.rs`, `src/v1/datatype/base64.rs`, `src/v1/datatype/tests.rs` and
      `fuzz/fuzz_targets/parse_uri.rs`. The line of `src/fuzzing.rs` says "the entry points of
      the fuzz targets".
   2. The command list of "Build and checks" gets `mise run fuzz-uri` after `mise run fuzz`.
   3. The paragraph of `mise run fuzz` gets one sentence: `mise run fuzz-uri` runs the fuzz
      target `parse_uri` for 300 seconds, with URI vectors as seeds, and needs the same tools.
2. `AGENTS.md`, binding notes, outside the contract store markers: the table "Where code lives"
   gets the rows `src/v1/datatype.rs`, `datatype/datetime.rs`, `datatype/uri.rs`,
   `datatype/base64.rs` (the datatype checks of PRS-016 to PRS-019, PRS-028 and PRS-033, the
   datetime type of PRS-008 and the RFC 3986 parser) and `src/v1/datatype/tests.rs` (the
   scenario-vector tests and the archive tests of the datatype checks). The row of
   `src/fuzzing.rs`, `fuzz/` says "Fuzz entry points" instead of "Fuzz entry point".
3. The knowledge base `.agents/summary/` does not change. Its scope note states that it describes
   the repository at the time it was written, and the change of #8 left it as it was.

### Decision 11: The record

This change does not move the traceability record. No test cites the seven requirements
(decision 8), so `cargo xtask requirements` sets no status. `openspec/traceability.json`,
`docs/conformance.md`, `docs/limits.md` and `conformance/` do not change. The badge stays
`0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. `operations` does not
change, because no public item changes, and `mise run surface` passes.

## Risks / Trade-offs

1. [A pin move can change a vendored pattern or add a rule to a checked definition.] → Archive
   tests 29 to 31 fail on the pin move and name the definition.
2. [The RFC 3986 parser can disagree with the ABNF for an input that no test holds.] → The fuzz
   target checks the round trip and the offset, and the unit tests hold the examples of RFC 3986.
   The fuzzer finds a panic or a broken invariant, but not a wrong accept that keeps both.
3. [The schema check of #11 can apply a pattern of a checked definition a second time.] → Decision
   3 states the delegation, and test 31 lists the keywords that `check` covers.
4. [The date pattern accepts `19-02-29Z` as the text of PRS-028 states.] → Test 24 holds the
   result, so a change of the contract text shows as a test change on the pin move.
