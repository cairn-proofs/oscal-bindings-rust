# Regular expression patterns

The binding translates each pattern of the pinned archive to a pattern of the
`regex` crate. One translator gives the same meaning to the schema check, to
the `matches` entries of the constraint manifest, and to the `match()`
function of the manifest queries (PRS-007, CNS-010, RFC 9485 and RFC 9535).
The `regex` crate matches in linear time, so no pattern gives a backtracking
attack.

## Dialects

1. `Dialect::Schema` applies to each `pattern` keyword of the vendored schema.
   It adds `\s`, `\S` and the anchors `^` and `$` to the grammar of RFC 9485.
   A schema pattern is a search, as for the JSON Schema `pattern` keyword.
   Each schema pattern of the archive starts with `^` and ends with `$`, so a
   search and a full match give the same result for it.
2. `Dialect::IRegexp` applies to the `pattern` of a `matches` entry and to the
   second argument of `match()`. It accepts the grammar of RFC 9485 and no
   other syntax. The translator wraps the body as `\A(?:` body `)\z`, because
   CNS-010 and RFC 9535 `match()` match the full value.

The tests named below are in `src/v1/pattern/tests.rs`, and the unit tests are
in `src/v1/pattern/translate.rs`.

## Translation rules

A literal is an ASCII letter or digit as itself, and each other character as
`\x{H}`, where `H` is the code point in uppercase hexadecimal without leading
zeros. This rule keeps each character a literal in the `regex` crate. It also
keeps `&&`, `--` and `~~` in a class as literals.

### Outside a class

| Source | Output | Example |
|---|---|---|
| `(` | `(?:` | Unit test 3: `(a\|b)+` gives `\A(?:(?:a\|b)+)\z`. |
| `)` | `)` | Unit test 3 gives the closed group of `(a\|b)+`. |
| `\|` | `\|` | Unit test 3 keeps the alternation of `(a\|b)+`. |
| `*`, `+`, `?` | The same quantifier | Unit test 3 keeps the `+` of `(a\|b)+`. |
| `{n}`, `{n,}`, `{n,m}` | The same quantifier | Unit test 5: `a{2}b{1,}c{0,3}` gives `\A(?:a{2}b{1,}c{0,3})\z`. |
| `.` | `[^\x{A}\x{D}]` | Test 7: `^.$` matches U+2028, U+0085, U+0000 and `é`, and does not match LF or CR. |
| `\s` in the schema dialect | `[\x{9}\x{A}\x{D}\x{20}]` | Unit test 1: `\s` gives `[\x{9}\x{A}\x{D}\x{20}]`. |
| `\S` in the schema dialect | `[^\x{9}\x{A}\x{D}\x{20}]` | Unit test 1: `\S` gives `[^\x{9}\x{A}\x{D}\x{20}]`. Test 3: the pattern of `StringDatatype` matches U+00A0, U+FEFF, U+3000 and U+000B followed by `a`, and not TAB, LF, CR or SPACE followed by `a`. |
| `\p{X}`, `\P{X}` | The same escape | Test 2: `^\p{L}+$` matches `Ωé中` and not `a1`; `^\p{N}+$` matches `٣` and `Ⅻ` and not `a`. |
| `\n`, `\r`, `\t` | The literal LF, CR or TAB | Test 9: `#(.\|\n\|\r)*` matches `#a`, LF, `b`, CR. |
| `\` and one of `( ) * + - . ? [ \ ] ^ { \| }` | The literal of that character | Test 14: the `\+` and `\.` of `DecimalDatatype` compile as literals. |
| `^` in the schema dialect | `\A` | Test 6: `^a$` matches `a` and does not match `a` and LF. |
| `$` in the schema dialect | `\z` | Test 6: `^a$` matches `a` and does not match `a` and LF. |
| `^`, `$` in the I-Regexp dialect | The literals `^`, `$` | Unit test 2: `^a$` gives `\A(?:\x{5E}a\x{24})\z`. |
| An I-Regexp body | `\A(?:` body `)\z` | Test 9: `[A-Z]{2}` matches `US` and not `USA`; `#(.\|\n\|\r)*` does not match `x#a`. |
| `]`, `{`, `}` | An error | Test `syntax_errors_give_the_offset_and_the_reason`: `a}` gives `unescaped metacharacter` at byte 1. |
| Each other character | The literal | Test 10: `[&&~~a-]+` matches `&~a-`. |

### Inside a class

| Source | Output | Example |
|---|---|---|
| `[` and the optional `^` | `[` and the optional `^` | Unit test 4: `[&\s\S\p{L}a-z-]` starts with `[`. |
| A literal other than `[`, `]`, `\` and `-` | The literal | Unit test 4 keeps `a-z`. |
| `\n`, `\r`, `\t` and `\` with one of `( ) * + - . ? [ \ ] ^ { \| }` | The literal of that character | Test 1: the `\-` of `TokenDatatype` matches the `-` of `x.y-z_1`. |
| `\p{X}`, `\P{X}` | The same escape | Unit test 4: `\p{L}` stays `\p{L}`. |
| `\s` in the schema dialect | `\x{9}\x{A}\x{D}\x{20}` | Unit test 4 gives `\x{9}\x{A}\x{D}\x{20}`. |
| `\S` in the schema dialect | `[^\x{9}\x{A}\x{D}\x{20}]` | Unit test 4 gives the nested class `[^\x{9}\x{A}\x{D}\x{20}]`. |
| `x-y` of two literals with `x` at or below `y` | `x-y` | Unit test 4 keeps `a-z`. |
| `-` as the first item, or as the last item before `]` | The literal `-` | Unit test 4: the last `-` gives `\x{2D}`. |
| `]` after one item or more | `]` | Unit test 4 closes the class of `[&\s\S\p{L}a-z-]`. |

Unit test 4 gives the full result
`[\x{26}\x{9}\x{A}\x{D}\x{20}[^\x{9}\x{A}\x{D}\x{20}]\p{L}a-z\x{2D}]`.

A nested class of the `regex` crate is a union, so `[a\S]` and `[^a\S]` keep
their meaning. The translator emits no class set operator of the `regex`
crate.

## Rejected constructs

Each error is fatal for its pattern and recoverable for the caller: the caller
gets the error and no `Pattern`. `PatternError::Syntax` holds a byte offset and
one of these reason texts:

1. `unbalanced parenthesis`: a `)` has no open group.
2. `unclosed group`: the source ends inside a group.
3. `quantifier without an atom`: a quantifier follows no atom.
4. `invalid range quantifier`: a range quantifier has no digits, a number
   above `u32`, or a first bound above the second.
5. `unescaped metacharacter`: a `]`, `{` or `}` is outside a class, or a `[`
   is inside a class.
6. `invalid escape`: the escape is not in the grammar of the dialect. This
   rejects `\d`, `\w`, `\b`, `\i`, `\c` and `\s` in an I-Regexp.
7. `invalid category escape`: a category escape has no closing `}`, or its
   name is not one of the categories of RFC 9485 `IsCategory`, such as
   `\p{IsBasicLatin}`.
8. `unclosed character class`: the source ends inside a class.
9. `empty character class`: `]` is the first item of a class.
10. `misplaced hyphen in a character class`: a `-` is not a literal or the
    operator of a range.
11. `invalid range in a character class`: the start or the end of a range is
    not a literal, or the start is above the end.

The translator checks the atom before a range quantifier, so `{2}` at the start
of a source gives `quantifier without an atom`. A `\` at the end gives
`invalid escape`.

## Size limit

`Pattern::new` compiles the translated pattern with Unicode mode and with
`size_limit(SIZE_LIMIT)`. `SIZE_LIMIT` is `10 * (1 << 20)` bytes (10 MiB), the
default of the `regex` crate. The constant states the limit in the code and in
this file. `regex::Error` becomes `PatternError::Compile` with its message.

`docs/limits.md` has no row for this limit. The limit applies to the vendored
patterns and to no input of an operation, so it can reject no input. The test
`schema_and_manifest_patterns_compile` proves that each `pattern` keyword of
the schema and each `matches` pattern of the manifest compiles within the
limit. If a pin move adds a larger pattern, that test fails, and the change
must document the limit.