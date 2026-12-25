# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. The vendored schema `schemas/1.2.3/oscal_complete_schema.json` has 10 `pattern` keywords with
   a string value. Each is in a datatype definition: `Base64Datatype`, `DateDatatype`,
   `DateTimeWithTimezoneDatatype`, `DecimalDatatype`, `EmailAddressDatatype` (item 1 of `allOf`),
   `MarkupLineDatatype`, `StringDatatype`, `TokenDatatype`, `URIDatatype` and `UUIDDatatype`. The
   text `"pattern"` occurs 11 times, because the definition
   `oscal-complete-oscal-control-common:matching` has a property with the name `pattern`. Its value
   is an object, not a pattern.
2. Each schema pattern starts with `^` and ends with `$`. The schema patterns use these constructs
   and no other: literals, `.`, `\S`, `\p{L}`, `\p{N}`, the escapes `\+`, `\.` and `\-`, classes
   with ranges and negation, groups, `|`, `*`, `+`, `?` and range quantifiers. The class of
   `MarkupLineDatatype` holds a literal LF.
3. The vendored manifest `manifest/1.2.3/constraints.json` has 320 entries. 24 of them have the
   kind `matches`, with 15 distinct `pattern` texts. The query strings of the manifest hold 14
   `match()` calls and no `search()` call. Each `match()` call has the same second argument: the
   RFC 9535 string literal `'#(.|\\n|\\r)*'`, which is the I-Regexp `#(.|\n|\r)*`.
4. PRS-007 defines the meaning of `\s`, `\S`, `.`, `\p{L}`, `\p{N}`, `^` and `$` in a vendored
   pattern. CNS-010 requires that the pattern of a `matches` entry matches the full value, as RFC
   9485 defines the match of an I-Regexp. RFC 9535 `match()` also matches the full value.
5. RFC 9485 has no `\s`, `\S`, `\d` or `\w`. In RFC 9485, `^` and `$` are literal characters, and
   `.` matches each character except LF and CR (RFC 9485, Section 5.3).
6. In the `regex` crate, `\s` and `\S` use the Unicode `White_Space` property, so `\S` rejects
   U+00A0, U+3000 and U+000B. `.` matches each character except LF. `&&`, `--` and `~~` in a
   class are set operators, and `[` in a class opens a nested class.
7. `src/v1.rs` declares crate-private modules with an `expect(dead_code)` attribute when no public
   operation uses them (rule 3 of the binding notes in `AGENTS.md`). `uuid` uses
   `cfg_attr(not(test), expect(dead_code, ...))`.
8. The archive tests read the pinned archive through `xtask::pinned_archive`, and a missing
   archive is a failure (rule 1 of the binding notes in `AGENTS.md`). The crate reads JSON with
   `json::read`, and `Value::visit` walks a tree.
9. The library depends only on `ryu-js`. `Cargo.lock` already holds `memchr` 2.8.4 for `xtask`.
10. `cargo xtask requirements` marks a requirement `implemented` when a test cites it or one of
    its scenarios, in the test name or in a `/// spec:` line. PRS-007 is `not-implemented` now,
    and it stays so in this change (decision 10).

## Goals / Non-Goals

**Goals:**

1. One crate-private function translates a pattern of each dialect to a pattern of the `regex`
   crate. For each string, the translated pattern gives the match result that PRS-007, RFC 9485
   and CNS-010 define.
2. The translator rejects each construct outside the grammar of its dialect, so that no construct
   gets a meaning that the contract does not define.
3. Each pattern compiles once, and later features share the compiled form.
4. Tests tie the code to the pinned archive: the patterns of the schema and of the manifest.

**Non-Goals:**

1. The schema check (#11), the `matches` constraint kind (#16) and the query evaluator with
   `match()` (#15). They call the compiled pattern.
2. The correction of PRS-028 to the date patterns. Issue #9 owns PRS-028.
3. The document-level form of PRS-007.04 to PRS-007.06: parse a catalog and serialize it. The
   parse operation (#13) and the serializer (#12) do not exist yet. This change tests the
   patterns of the datatypes that those fields use.
4. `search()` of RFC 9535. The manifest has no `search()` call.
5. A public operation, a limit in `docs/limits.md` and a fuzz target.

## Decisions

### Decision 1: The files and their visibility

1. `src/v1/pattern.rs` holds `Dialect`, `Pattern`, `PatternError`, `Cache` and `SIZE_LIMIT`. It
   declares `mod translate;` and, with `#[cfg(test)]`, `mod tests;`.
2. `src/v1/pattern/translate.rs` holds the function `translate`, the reason constants of decision
   4, and its unit tests in an inline `#[cfg(test)] mod tests`.
3. `src/v1/pattern/tests.rs` holds the behavior tests, the scenario-vector tests and the archive tests.
4. `src/v1.rs` declares the module between `json` and `uuid`:

   ```rust
   #[cfg_attr(
       not(test),
       expect(
           dead_code,
           reason = "the schema check and the constraint manifest of later issues match patterns"
       )
   )]
   pub(crate) mod pattern;
   ```

   In a build that is not a test build, no code uses the module, so the expectation holds. This
   includes the fuzz build. In a test build, the tests use each item.

The module name is `pattern` and not `regex`, because a module `regex` hides the crate `regex`
in the paths of `src/v1.rs`. Source: rule 3 of the binding notes in `AGENTS.md`, and the pattern
of `uuid` in `src/v1.rs`.

### Decision 2: Two dialects, one translator

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    /// A `pattern` keyword of the vendored schema.
    Schema,
    /// An I-Regexp of RFC 9485: the `pattern` of a `matches` entry, or the second argument of
    /// `match()`.
    IRegexp,
}
```

The two dialects share one grammar, the grammar of RFC 9485. The schema dialect adds three
constructs, and only these: `\s` and `\S` (outside and inside a class), and `^` and `$` outside a
class as anchors. PRS-007 defines these constructs, and context item 2 shows that the schema uses
no other construct outside RFC 9485. The translator rejects other XML Schema constructs, such as
`\d`, `\w`, `\i`, `\c`, `\p{IsBasicLatin}` and class subtraction. A rejection is a test failure,
not a wrong match result.

The match of a schema pattern is a search, as for the JSON Schema `pattern` keyword. Each schema
pattern is anchored at both ends (context item 2), so a search and a full match give the same
result for each vendored pattern. The match of an I-Regexp is a full match: the translator wraps
the body as `\A(?:` body `)\z`. Source: CNS-010 and RFC 9535 `match()`. The `matches` entries use
the I-Regexp dialect, because CNS-010 defines their match by RFC 9485.

Alternative: one dialect for all patterns. It accepts `\s` and anchors in an I-Regexp, which RFC
9485 rejects or reads as literals. Rejected.

Alternative: build a `regex_syntax::hir::Hir` and compile it with `regex-automata`. It adds a
direct dependency on two lower-level crates, and the translated pattern is no longer a text that
`docs/regex.md` can show. Rejected.

### Decision 3: The translation rules

`translate(dialect: Dialect, source: &str) -> Result<String, PatternError>` reads `source` once,
character by character, with no recursion. It keeps the byte offset, the count of open groups,
and a flag that tells whether the last output was an atom. An atom is a literal, an escape, `.`,
a class or a closed group.

The function emits a literal as itself when it is an ASCII letter or digit, and as `\x{H}`
otherwise. `H` is the code point in uppercase hexadecimal with no leading zeros. This rule makes
each character of the source a literal in the `regex` crate, including `#`, `&`, `~`, `-` and a
literal LF. The rule also stops `&&`, `--` and `~~` in a class from becoming set operators.

Outside a class:

| Source | Output | Condition |
|---|---|---|
| `(` | `(?:` | Groups do not capture. |
| `)` | `)` | An open group exists. The group is an atom. |
| `\|` | `\|` | |
| `*`, `+`, `?` | the same | The last output is an atom. |
| `{n}`, `{n,}`, `{n,m}` | the same, with decimal digits | The last output is an atom. `n` and `m` are 1 or more ASCII digits, each fits in `u32`, and `n` ≤ `m`. |
| `.` | `[^\x{A}\x{D}]` | |
| `\s` | `[\x{9}\x{A}\x{D}\x{20}]` | Schema dialect only. |
| `\S` | `[^\x{9}\x{A}\x{D}\x{20}]` | Schema dialect only. |
| `\p{X}`, `\P{X}` | the same | `X` is one of `L Lu Ll Lt Lm Lo M Mn Mc Me N Nd Nl No P Pc Pd Ps Pe Pi Pf Po Z Zs Zl Zp S Sm Sc Sk So C Cc Cf Cn Co` (RFC 9485 `IsCategory`). |
| `\n`, `\r`, `\t` | the literal LF, CR, TAB | |
| `\` and one of `( ) * + - . ? [ \ ] ^ { \| }` | the literal of that character | RFC 9485 `SingleCharEsc`. |
| `^` | `\A` in the schema dialect, the literal `^` in the I-Regexp dialect | |
| `$` | `\z` in the schema dialect, the literal `$` in the I-Regexp dialect | |
| `]`, `{`, `}` | none: an error | `{` is valid only as a range quantifier. |
| another character | the literal | |

Inside a class, after `[` and an optional `^` for negation:

1. The class holds one item or more. `]` as the first item is an error.
2. A `-` is a literal when it is the first item or the last item before `]`. A leading `-` cannot
   start a range. Another `-` is valid only between the two ends of a range.
3. An item is one of these:
   1. A literal: each character except `[`, `]`, `\` and `-`, or a single-character escape
      (`\n`, `\r`, `\t` and `SingleCharEsc`).
   2. A category escape `\p{X}` or `\P{X}`, emitted unchanged.
   3. In the schema dialect, `\s`, emitted as `\x{9}\x{A}\x{D}\x{20}`, or `\S`, emitted as the
      nested class `[^\x{9}\x{A}\x{D}\x{20}]`. A nested class in the `regex` crate is a union, so
      `[a\S]` and `[^a\S]` keep their meaning.
   4. A range `x-y`, where `x` and `y` are literals and `x` ≤ `y` by code point.
4. An unescaped `[` in a class is an error. This rejects class subtraction.

At the end of the source, an open group or an open class is an error. The I-Regexp dialect
returns `\A(?:` output `)\z`. The schema dialect returns the output.

Source: RFC 9485 Sections 3 and 5.3 for the grammar and `.`, PRS-007 for the schema constructs.

### Decision 4: The errors

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PatternError {
    /// The source is not in the grammar of its dialect.
    Syntax { offset: usize, reason: &'static str },
    /// The `regex` crate rejects the translated pattern, for example over `SIZE_LIMIT`.
    Compile { message: String },
}
```

`Display` writes `{reason} at byte {offset}` for `Syntax`, and `{message}` for `Compile`.
`message` is the `Display` text of `regex::Error`. `offset` is a byte offset in the source.

The reasons are `pub(super)` constants of `translate.rs`. Each has one offset rule:

| Constant | Text | Offset |
|---|---|---|
| `UNBALANCED_PARENTHESIS` | `unbalanced parenthesis` | The `)`. |
| `UNCLOSED_GROUP` | `unclosed group` | The length of the source. |
| `QUANTIFIER_WITHOUT_ATOM` | `quantifier without an atom` | The `*`, `+`, `?` or `{`. |
| `INVALID_QUANTIFIER` | `invalid range quantifier` | The `{`. |
| `UNESCAPED_METACHARACTER` | `unescaped metacharacter` | The `]`, `{`, `}`, or the `[` in a class. |
| `INVALID_ESCAPE` | `invalid escape` | The `\`. |
| `INVALID_CATEGORY` | `invalid category escape` | The `\`. |
| `UNCLOSED_CLASS` | `unclosed character class` | The length of the source. |
| `EMPTY_CLASS` | `empty character class` | The `]`. |
| `MISPLACED_HYPHEN` | `misplaced hyphen in a character class` | The `-`. |
| `INVALID_RANGE` | `invalid range in a character class` | The `-` of the range. |

The translator checks the atom flag before it reads a range quantifier. So `{2}` at the start of
a source gives `QUANTIFIER_WITHOUT_ATOM`. A `\` at the end of the source gives `INVALID_ESCAPE`. A
`\p` with no closing `}` or with an unknown name gives `INVALID_CATEGORY`. A range whose end is
not a literal, or whose start is above its end, gives `INVALID_RANGE`.

Each error is fatal for its pattern and recoverable for the caller: the caller gets the `Err` and
no `Pattern`. The crate has no logger, so nothing is logged. The patterns are vendored, so an
error is a defect of the binding or of a pinned archive. The archive tests of decision 8 find such
a defect before a release. This change maps no `PatternError` to the public `Error`, because no
public operation compiles a pattern yet. The later caller that compiles the vendored patterns
decides that mapping.

### Decision 5: The compiled pattern and the size limit

```rust
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    regex: regex::Regex,
}

pub(crate) const SIZE_LIMIT: usize = 10 * (1 << 20);
```

1. `Pattern::new(dialect, source) -> Result<Pattern, PatternError>` calls `translate`, then
   `regex::RegexBuilder::new(&translated).unicode(true).size_limit(SIZE_LIMIT).build()`. It maps
   a `regex::Error` to `PatternError::Compile`.
2. `Pattern::is_match(&self, value: &str) -> bool` calls `Regex::is_match`. Matching cannot fail.
3. `unicode(true)` is the default of the `regex` crate. The call states it, because `\p{L}` and
   `\p{N}` need Unicode mode (PRS-007.03). The other builder options keep their defaults:
   `multi_line(false)`, `dot_matches_new_line(false)`, `crlf(false)` and
   `ignore_whitespace(false)`. The output of decision 3 does not depend on them, because it
   emits `\A`, `\z` and explicit classes in place of `^`, `$` and `.`.
4. `SIZE_LIMIT` is 10 MiB, the default of the `regex` crate. The value makes the limit explicit
   in the code and in `docs/regex.md`. The test `schema_and_manifest_patterns_compile` proves that
   the limit rejects no pattern of the pinned archive.
5. `docs/limits.md` gets no row. The limit applies to the vendored patterns and to no input of an
   operation, so it can reject no input (PRS-010). The issue asks to document the limit only if
   it can reject a pattern of the manifest, and the test shows that it cannot. `docs/regex.md`
   states the limit and this reason.

`regex::Regex` shares its compiled program through an `Arc`, so a clone of `Pattern` is cheap and
uses no new compiled program. `Regex` is `Send` and `Sync`. The `regex` crate matches in time
linear in the size of the pattern and of the value, so no pattern gives a backtracking attack.

### Decision 6: The cache

```rust
#[derive(Debug, Default)]
pub(crate) struct Cache {
    schema: HashMap<String, Pattern>,
    i_regexp: HashMap<String, Pattern>,
}
```

1. `Cache::get(&mut self, dialect, source) -> Result<Pattern, PatternError>` looks up `source` in
   the map of `dialect`. On a hit it returns a clone. On a miss it calls `Pattern::new`, inserts
   the result when it is `Ok`, and returns it. It does not keep an error, so it inserts nothing on
   `Err`.
2. One map for each dialect lets the lookup take `&str` with no allocation.
3. `#[cfg(test)] fn len(&self) -> usize` returns the sum of the two map sizes, for the test of
   decision 8.
4. The cache is a value, not a global. The later feature that compiles the schema or the manifest
   keeps one `Cache` while it compiles, and keeps the `Pattern` values. For the pinned archive the
   24 `matches` entries give 15 compiled patterns, and the 14 `match()` calls give 1.

Alternative: a process-wide cache in a `static` with a `Mutex`. It adds a lock to each lookup and
state that a test cannot reset. Rejected.

### Decision 7: The dependency

`Cargo.toml` gets `regex = "1.13.2"` in `[dependencies]`, with the default features. The default
features hold the Unicode tables that `\p{...}` needs (`unicode-gencat`) and the faster matchers
(`perf`). A smaller feature set saves build size, and this binding has no size requirement.
`regex` 1.13.2 has `rust-version` 1.65, and the workspace has 1.85. The licenses are
`MIT OR Apache-2.0` (`regex`, `regex-syntax`, `regex-automata`) and `Unlicense OR MIT`
(`aho-corasick`, `memchr`). `deny.toml` allows `MIT`, `Apache-2.0` and `Unlicense`.

Cargo warns about a dependency that no code uses, so the change adds `regex` to `Cargo.toml` in
the same task as `src/v1/pattern.rs`. `cargo build --workspace` adds the packages to
`Cargo.lock`, and keeps `memchr` 2.8.4. `cargo metadata --manifest-path fuzz/Cargo.toml
--format-version 1` adds them to `fuzz/Cargo.lock`. The fuzz target does not change.

Source: `.agents/summary/dependencies.md` keeps the library dependency set unchanged unless a
requirement demands otherwise. PRS-007 and CNS-010 demand a regex engine, and the issue names the
`regex` crate.

### Decision 8: The tests

Unit tests in `src/v1/pattern/translate.rs` (module `v1::pattern::translate::tests`):

1. `schema_escapes_map_to_explicit_classes`: `translate(Schema, r"^\s\S.$")` gives
   `\A[\x{9}\x{A}\x{D}\x{20}][^\x{9}\x{A}\x{D}\x{20}][^\x{A}\x{D}]\z`.
2. `i_regexp_matches_the_full_value_and_keeps_anchors_as_literals`: `translate(IRegexp, "^a$")`
   gives `\A(?:\x{5E}a\x{24})\z`.
3. `groups_do_not_capture`: `translate(IRegexp, "(a|b)+")` gives `\A(?:(?:a|b)+)\z`.
4. `class_items_are_escaped`: `translate(Schema, r"[&\s\S\p{L}a-z-]")` gives
   `[\x{26}\x{9}\x{A}\x{D}\x{20}[^\x{9}\x{A}\x{D}\x{20}]\p{L}a-z\x{2D}]`.
5. `range_quantifiers_are_kept`: `translate(IRegexp, "a{2}b{1,}c{0,3}")` gives
   `\A(?:a{2}b{1,}c{0,3})\z`.
6. `syntax_errors_give_the_offset_and_the_reason`: each row gives
   `Err(PatternError::Syntax { offset, reason })`:

   | Dialect | Source | Offset | Reason |
   |---|---|---|---|
   | IRegexp | `a**` | 2 | `QUANTIFIER_WITHOUT_ATOM` |
   | IRegexp | `a*?` | 2 | `QUANTIFIER_WITHOUT_ATOM` |
   | IRegexp | `(?:a)` | 1 | `QUANTIFIER_WITHOUT_ATOM` |
   | IRegexp | `{2}` | 0 | `QUANTIFIER_WITHOUT_ATOM` |
   | Schema | `^*` | 1 | `QUANTIFIER_WITHOUT_ATOM` |
   | IRegexp | `(a` | 2 | `UNCLOSED_GROUP` |
   | IRegexp | `a)` | 1 | `UNBALANCED_PARENTHESIS` |
   | IRegexp | `a{3,1}` | 1 | `INVALID_QUANTIFIER` |
   | IRegexp | `a{` | 1 | `INVALID_QUANTIFIER` |
   | IRegexp | `a{,2}` | 1 | `INVALID_QUANTIFIER` |
   | IRegexp | `a{99999999999}` | 1 | `INVALID_QUANTIFIER` |
   | IRegexp | `a}` | 1 | `UNESCAPED_METACHARACTER` |
   | IRegexp | `a]` | 1 | `UNESCAPED_METACHARACTER` |
   | IRegexp | `[[a]]` | 1 | `UNESCAPED_METACHARACTER` |
   | IRegexp | `\s` | 0 | `INVALID_ESCAPE` |
   | Schema | `\d` | 0 | `INVALID_ESCAPE` |
   | Schema | `\w` | 0 | `INVALID_ESCAPE` |
   | IRegexp | `\b` | 0 | `INVALID_ESCAPE` |
   | IRegexp | `a\` | 1 | `INVALID_ESCAPE` |
   | IRegexp | `\p{Xx}` | 0 | `INVALID_CATEGORY` |
   | Schema | `\p{IsBasicLatin}` | 0 | `INVALID_CATEGORY` |
   | IRegexp | `\p{L` | 0 | `INVALID_CATEGORY` |
   | IRegexp | `[a` | 2 | `UNCLOSED_CLASS` |
   | IRegexp | `[]` | 1 | `EMPTY_CLASS` |
   | IRegexp | `[^]` | 2 | `EMPTY_CLASS` |
   | IRegexp | `[a-b-c]` | 4 | `MISPLACED_HYPHEN` |
   | IRegexp | `[--a]` | 2 | `MISPLACED_HYPHEN` |
   | Schema | `[a-z-[aeiou]]` | 4 | `MISPLACED_HYPHEN` |
   | IRegexp | `[b-a]` | 2 | `INVALID_RANGE` |
   | IRegexp | `[a-\p{L}]` | 2 | `INVALID_RANGE` |

Tests in `src/v1/pattern/tests.rs` (module `v1::pattern::tests`). The archive tests open the
pinned archive with `xtask::pinned_archive`, read the schema and the manifest with `json::read`,
and stop with a panic when the archive is missing. A helper returns the string values of the
members with the name `pattern` below `definitions/<name>` of the schema, including the items of
`allOf`.

1. `token_pattern_keeps_the_unicode_categories`: the pattern of `TokenDatatype`
   matches `é`, `中文`, `_x`, `a٣` (U+0663) and `x.y-z_1`. It does not match `1a`, `٣a`, `-a`,
   `a b`, the empty string or `a` and LF.
2. `unicode_categories_match_without_a_flag_in_the_pattern`: the schema pattern
   `^\p{L}+$` matches `Ωé中` and does not match `a1`. The schema pattern `^\p{N}+$` matches `٣`
   and `Ⅻ` (U+216B) and does not match `a`.
3. `leading_character_that_is_not_xml_schema_white_space`: the pattern of
   `StringDatatype` matches U+00A0, U+FEFF, U+3000 and U+000B, each followed by `a`. It does not
   match TAB, LF, CR or SPACE followed by `a`.
4. `line_separator_inside_a_value`: the pattern of `StringDatatype` matches `a`,
   U+2028, `b`. The patterns of `StringDatatype` and `EmailAddressDatatype` each match `a`,
   U+2028, `b@example.org`.
5. `carriage_return_inside_a_value`: the pattern of `StringDatatype` does not match
   `a`, U+000D, `b`.
6. `dollar_does_not_match_before_a_final_line_feed`: the schema pattern `^a$` and the I-Regexp
   `a` each match `a` and do not match `a` and LF.
7. `dot_matches_each_character_except_line_feed_and_carriage_return`: the schema pattern `^.$`
   matches U+2028, U+0085, U+0000 and `é`, and does not match LF or CR.
8. `schema_pattern_searches_the_value`: the schema pattern `b` matches `abc`, and the schema
   pattern `^b` does not.
9. `i_regexp_matches_the_full_value`: the I-Regexp `[A-Z]{2}` matches `US` and does not match
   `USA`. The I-Regexp `#(.|\n|\r)*` matches `#a`, LF, `b`, CR, and does not match `x#a`.
10. `class_set_operators_are_literals`: the I-Regexp `[&&~~a-]+` matches `&~a-`.
11. `size_limit_rejects_a_large_program`: `Pattern::new(Schema, r"(\p{L}{100}){100}")` gives
    `Err(PatternError::Compile { .. })`.
12. `error_display_names_the_reason_and_the_offset`: the `Display` text of
    `Pattern::new(IRegexp, "a**")`'s error is `quantifier without an atom at byte 2`.
13. `cache_compiles_each_source_once`: two `get(IRegexp, "[A-Z]{2}")` calls and one
    `get(Schema, "[A-Z]{2}")` call leave `len()` at 2, and each result matches `US`. Then
    `get(IRegexp, "a**")` gives `Err(PatternError::Syntax { .. })`, and `len()` stays 2.
14. `schema_and_manifest_patterns_compile`: each `pattern` member with a
    string value in the schema compiles with the schema dialect. Each entry of the kind `matches`
    has a string `pattern`, and it compiles with the I-Regexp dialect through one `Cache`. The
    test asserts that each list is not empty. It does not assert a count, so a pin move does not
    change the test.
15. `manifest_match_patterns_are_i_regexps`: for each string value of the
    manifest, a helper reads the second argument of each `match(` call. The helper skips the
    first argument up to the `,` that is outside brackets, parentheses and string literals. Then
    it skips blanks and reads one RFC 9535 string literal in `'` or `"`. It decodes the escapes
    `\b`, `\f`, `\n`, `\r`, `\t`, `\/`, `\\`, the escaped quote and `\uXXXX` with surrogate
    pairs, and panics on another escape. The test asserts that the helper gives one argument for
    each occurrence of `match(` and that the total is not 0. Each argument compiles with the
    I-Regexp dialect.

Tests 1 to 5 use the vectors of PRS-007.01 and PRS-007.03 to PRS-007.06. They do not cite
PRS-007 or a scenario of it, in a test name or in a `/// spec:` line, so `cargo xtask requirements`
keeps PRS-007 `not-implemented`. A citation would claim scenarios that are not met: PRS-007.04 to
PRS-007.06 describe a parse and a serialization. Context item 1
shows that the property `value` and the metadata `version` refer to `StringDatatype`, and that an
email address refers to `EmailAddressDatatype`. So the pattern tests check the part of each
scenario that PRS-007 defines. The parse and serialization part waits for #12 and #13, and the correction of PRS-028 waits for #9.
The citations of the scenarios arrive with #12 and #13. This differs from the wording "tests for
PRS-007.01 and PRS-007.03 to PRS-007.06" of issue #8, which asks for cited scenario tests. The
tests and their vectors stay, and only the citation moves to the change that can meet the scenario.

The module `v1::pattern` has 21 tests: 6 in `translate::tests` and 15 in `tests`. The unit tests
need no archive. Tests 1, 3, 4, 5, 14 and 15 need the archive.

### Decision 9: Documentation

1. `docs/regex.md` (new): the two dialects and where each applies. A table with one row for each
   rule of decision 3, with the source, the output and one example match result. The examples are
   the assertions of decision 8. A "unit test" is a test of `translate::tests`, and a "test" is a
   test of `tests`. The rows are `\s` and `\S` (unit tests 1 and 4, test 3), `.` (test 7),
   `\p{L}` and `\p{N}` (test 2), `^` and `$` (test 6), the full match of an I-Regexp (test 9),
   `^` and `$` as I-Regexp literals (unit test 2), groups (unit test 3), literals and class
   operators (test 10), and range quantifiers (unit test 5). A list of the
   rejected constructs with their reasons of decision 4. The size limit of decision 5 and why
   `docs/limits.md` has no row for it.
2. `DEVELOPING.md`: the layout block gets the lines `src/v1/pattern.rs`,
   `src/v1/pattern/translate.rs`, `src/v1/pattern/tests.rs` and `docs/regex.md`.
3. `AGENTS.md`, binding notes, outside the contract store markers: the table "Where code lives"
   gets the rows `src/v1/pattern.rs`, `pattern/translate.rs` (the pattern translator, the
   compiled pattern and the cache of `docs/regex.md`) and `src/v1/pattern/tests.rs` (the PRS-007
   scenario-vector tests and the archive tests of the patterns).
4. `.agents/summary/dependencies.md`, section "Library crate": the library also depends on
   `regex` for the patterns of PRS-007 and CNS-010. The text keeps the rule that a new dependency
   needs a requirement.
5. `deny.toml`: the first comment states that the library depends on `ryu-js` and `regex`.

### Decision 10: The record

This change does not move the traceability record. No test cites PRS-007 or one of its scenarios
(decision 8), so `cargo xtask requirements` sets no status, and PRS-007 stays `not-implemented`.
`openspec/traceability.json`, `docs/conformance.md`, `docs/limits.md` and
`conformance/expected-failures.txt` do not change: `implemented (19)`, `not-implemented (138)` and
`not-offered (22)` stay, and so does the badge `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass
(632 expected failures)`. `operations` does not change, because no public item changes. PRS-007
becomes `implemented` in the change that adds the parse and serialize operations (#12 and #13) and
the PRS-028 correction (#9) and cites its scenarios. Source: rule 8 of the binding notes in
`AGENTS.md`.

## Risks / Trade-offs

1. [The Unicode tables of `regex-syntax` can differ from the tables of another engine for a new
   character.] → PRS-007 names the categories and no Unicode version. A pin move or a crate update
   that changes a test result shows the difference in tests 1 and 2.
2. [A later pin can add a pattern construct that the translator rejects.] → The archive tests
   fail on the pin move with the offset and the reason. The fix extends the translator after a
   check of the contract.
3. [The test helper of `match()` arguments is not the query parser of #15.] → It asserts one
   argument for each `match(` occurrence. When #15 adds the query parser, the test can use it.
4. [The size limit can reject a later vendored pattern.] → Test 14 fails on the pin move. The fix
   then documents the limit, as the issue states.
