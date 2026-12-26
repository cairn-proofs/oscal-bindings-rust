# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. The manifest `manifest/1.2.3/constraints.json` has 320 entries. Each entry holds queries in
   these members, with these numbers of query texts:
   1. `context.document`, an array: 438. Each of the 320 entries has it.
   2. `context.elements`, an object of arrays, one array for each element type: 4,825.
   3. `target`, an array: 342.
   4. `key-fields`, an array of objects, each with a `target` array: 97.
   5. `remote.link` and `remote.target`, two arrays: 1 and 1.
   6. `test`, one string: 5.
2. These are 5,709 query texts, and 555 of them are distinct. The manifest holds 5,709 strings
   that start with `$`, so no other member holds a query.
3. The 555 distinct queries use only this syntax:
   1. The root `$`, child segments in bracket notation, and descendant segments `..['name']`.
   2. Name selectors with single quotes, the wildcard `[*]`, and the index selector `[0]`, only
      as the first segment `$[0]`.
   3. Filter selectors with `==`, `&&`, `||`, `!`, parentheses, existence tests and `match()`.
      Each `==` compares a relative singular query with a string literal. An existence test uses
      `@['name']`, `@['name'][*]` or `@['name'][?filter]`.
   4. `match()` with a relative singular query and a string literal. 14 distinct queries use it.
   5. No segment with more than one selector. A comma occurs only between the two arguments of
      `match()`. No dot notation, `!=`, `<`, `<=`, `>`, `>=`, slice, number literal, `true`,
      `false`, `null`, absolute query in a filter, `count`, `length`, `search` or `value`.
   6. At most four nested brackets and parentheses, and at most 287 bytes in one query.
4. `v1::json` has the tree `Value`, which keeps the members of an object in document order. The
   reader rejects a duplicate member name. `Value::visit` gives each node with its location in
   document order, the parent first. The reader limits the depth of a tree to `MAX_DEPTH` (128).
5. `v1::json::Location<'a>` is a list of `Step<'a>`, where `Step::Name(&'a str)` borrows the
   member name from the tree and `Step::Index(usize)` is an array index. Its `Display` writes the
   RFC 9535 Normalized Path. Two locations are equal when their steps are equal. It has no order.
6. `v1::pattern::Pattern::new(Dialect::IRegexp, source)` compiles an I-Regexp that matches the
   full value, and `Pattern::is_match` matches it. A clone shares the compiled program. The test
   `manifest_match_patterns_are_i_regexps` proves that each `match()` pattern of the manifest
   compiles.
7. `src/v1.rs` declares each crate-private module that no public operation uses with an
   `expect(dead_code)` attribute (rule 3 of the binding notes in `AGENTS.md`). `pattern` has
   `cfg_attr(not(test), expect(dead_code, ...))`.
8. `src/v1/pattern/tests.rs` is `pub(crate) mod tests` and has the archive helpers
   `pinned_archive`, `archive_value` and `member`, each `pub(crate)`. `src/v1/json/tests.rs` is a
   private `mod tests` with the private constant `DOCUMENTS` (the eight valid corpus documents),
   the private function `build_documents` and the ignored benchmark `read_time_grows_linearly`.
9. `cargo xtask requirements` marks a requirement `implemented` when a test cites it or one of its
   scenarios, in the test name (for example `cns_026_01`) or in a `/// spec:` line. CNS-006 and
   CNS-026 are `not-implemented`. The badge is
   `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`.
10. `Cargo.toml` sets `rust-version` to 1.85, and CI builds and tests with 1.85. The library
    depends on `ryu-js` and `regex`.

## Goals / Non-Goals

**Goals:**

1. One crate-private engine selects the nodes of each query of the pinned manifest, as RFC 9535
   defines them. The constraint kinds of #16 call it and evaluate no query in another way.
2. Each selected node has its location, so #16 identifies a node by its location and never
   searches a list for it.
3. One comparison function gives the order of locations of CNS-026.

**Non-Goals:**

1. The constraint kinds, the context and target nodes of an entry, and the input that holds only
   one element or one context node (CNS-007, CNS-023, CNS-024). Issue #16 owns them. This change
   evaluates a query on a whole tree.
2. RFC 9535 syntax outside the productions of decision 3. The engine returns an error for it.
3. A public operation, a binding-local requirement or a change of the record.
4. A fuzz target. The queries come from the pinned archive, and no operation reads a query from a
   caller.

## Decisions

### Decision 1: The module and its items

The new module is `src/v1/query.rs`, with the submodules `parse` (`src/v1/query/parse.rs`) and
`eval` (`src/v1/query/eval.rs`), and `#[cfg(test)] mod tests;` in `src/v1/query/tests.rs`. Each
item is `pub(crate)` or private. `query.rs` holds the public items of the crate and the syntax
tree:

1. `struct Query { segments: Vec<Segment> }`, with `Clone` and `Debug`.
   1. `fn parse(text: &str) -> Result<Query, QueryError>` calls `parse::parse`.
   2. `fn select<'a>(&self, root: &'a Value) -> Vec<Node<'a>>` calls `eval::select`. The result
      is the nodelist of RFC 9535, in its order, with each duplicate that RFC 9535 keeps.
2. `fn select_union<'a>(queries: &[Query], root: &'a Value) -> Vec<Node<'a>>` (decision 6).
3. `struct Node<'a> { location: Location<'a>, value: &'a Value }`, with `pub(crate)` fields and
   `Clone`, `Debug`, `PartialEq` and `Eq`.
4. `enum QueryError` and its `Display` (decision 4), and `const MAX_NESTING: usize = 32`
   (decision 5).
5. The private syntax tree, which `parse` builds and `eval` reads:
   1. `enum Segment { Child(Vec<Selector>), Descendant(Vec<Selector>) }`.
   2. `enum Selector { Name(String), Wildcard, Index(i64), Filter(Expr) }`.
   3. `enum Expr { Or(Vec<Expr>), And(Vec<Expr>), Not(Box<Expr>), Exists(Vec<Segment>),
      ExistsSingular(Vec<SingularStep>), Equal(Operand, Operand), Match(Vec<SingularStep>,
      Option<Pattern>) }`. `None` is a pattern that is not an I-Regexp (decision 3, item 7.5).
   4. `enum Operand { Literal(String), Query(Vec<SingularStep>) }`.
   5. `enum SingularStep { Name(String), Index(i64) }`.

Each enum of the syntax tree has `Clone` and `Debug`. `Pattern` has both. A `Name` holds the
decoded member name of the string literal.

`src/v1.rs` declares the module like `pattern`:

```rust
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the constraint kinds of a later issue evaluate the manifest queries"
    )
)]
pub(crate) mod query;
```

The fuzz build does not use the module, so `not(test)` is the correct condition. The module
`pattern` stays dead in a build that is not a test build, because only the dead module `query`
uses it, so its `expect` stays fulfilled.

The code uses no `let` chain in an `if` or a `while`. Rust stabilized `let` chains in 1.88, and
the MSRV is 1.85 (fact 10).

### Decision 2: The order of locations is one function of `Location`

`src/v1/json/location.rs` gets `impl Ord for Location<'_>` and
`impl PartialOrd for Location<'_>`. `partial_cmp` returns `Some(self.cmp(other))`. `cmp` is the
one function of CNS-026:

1. Compare the steps of the two locations in pairs, from the root.
2. For the first pair that is not equal, return the order of the pair:
   1. Two `Step::Index` compare as numbers (`usize::cmp`).
   2. Two `Step::Name` compare with `str::cmp`. A `str` is UTF-8, and the byte order of UTF-8 is
      the order of the Unicode code points. The function does not compare UTF-16 code units and
      does not compare the rendered Normalized Path.
   3. A `Step::Index` comes before a `Step::Name`. In one tree, the parent of the two steps is an
      array or an object, so this pair never decides the order of two nodes of one tree. The rule
      makes the order total.
3. When each pair is equal, the location with fewer steps comes first.

The order agrees with the derived `PartialEq`: `cmp` returns `Equal` only for equal steps. The
module doc comment of `location.rs` and the doc comment of `Location` name the order.

Alternative: derive `PartialOrd` and `Ord` on `Step` and `Location`. The derived order gives the
same result for two indexes, two names and a prefix. It hides the rule in the order of the
variants and in the derive of `Vec`, and the issue asks for one function. Rejected.

### Decision 3: The supported syntax

The parser in `parse.rs` is a recursive descent parser over the bytes of the text. It reads the
grammar of RFC 9535, Section 2, for the parts below, and returns an error for each other part.
Blank space `B` is SPACE, TAB, LF and CR, and the parser accepts it only where the grammar has
`S`. A text with a blank before `$` or after the last segment is invalid.

1. The query: `$` and then `*(S segment)`.
2. A child segment: `[` S selector `*(S "," S selector)` S `]`. A segment with more than one
   selector is supported. The pinned manifest has none (fact 3.5), but the issue lists unions and
   the RFC 9535 cases of decision 8 use them. The cost is one loop in the parser.
3. A descendant segment: `..` and then a bracketed selection as in item 2.
4. The name selector: a string literal in single or double quotes, with the escapes of RFC 9535,
   Section 2.3.1.1:
   1. `\b`, `\f`, `\n`, `\r`, `\t`, `\/`, `\\`, and the quote of the literal (`\'` in single
      quotes, `\"` in double quotes).
   2. `\uXXXX` with hexadecimal digits in either case, and a surrogate pair as two `\u` escapes.
      A lone high or low surrogate is invalid.
   3. Each other escape, and each unescaped character below U+0020, is invalid.
5. The wildcard selector `*`.
6. The index selector: `0`, or an optional `-` and a digit from 1 to 9 followed by digits. The
   value is in the range from -(2^53 - 1) to 2^53 - 1. `-0`, a leading zero and a value outside
   the range are invalid. A negative index is supported, because it is a value of the index
   selector, and the examples of RFC 9535, Section 2.3.3.3, use it.
7. The filter selector: `?` S and a logical expression:
   1. `||` and `&&`, with `&&` before `||`, and `!` before a parenthesized expression or a test.
   2. A parenthesized expression `(` S expression S `)`.
   3. A test: a relative query `@` with segments as in items 2 and 3, or a `match()` call. A
      relative query is singular when each of its segments is a child segment with one name or
      index selector and no blank inside its brackets. The parser builds `Expr::ExistsSingular`
      for a singular relative query, and `Expr::Exists` for each other relative query. The two
      give the same result, and the singular form needs no location.
   4. A comparison `operand S "==" S operand`. An operand is a string literal or a relative
      singular query. At most one operand is a query.
   5. `match(` S argument S `,` S argument S `)`. The first argument is a relative singular query,
      and the second is a string literal. The parser compiles the literal with
      `Pattern::new(Dialect::IRegexp, ...)` when it builds `Expr::Match`. A literal that is not
      an I-Regexp gives `None`, and the query parses. RFC 9535, Section 2.4.6, gives LogicalFalse
      for such a pattern, and CNS-006 requires the nodes that RFC 9535 defines.

The issue states the rule for the rest: support what the manifest uses, and fail with a clear
error on other syntax. A pin move can add a query with other syntax. The archive test of
decision 8 then fails, and the change of that pin move extends the parser.

### Decision 4: The errors of the parser

`QueryError` has two variants. Each holds the byte offset in the text of the first byte of the
construct that the reason names:

1. `Invalid { offset: usize, reason: &'static str }`: the text is not a valid RFC 9535 query.
2. `Unsupported { offset: usize, reason: &'static str }`: the text is a valid RFC 9535 query
   with syntax that the engine does not support, or with more nesting than `MAX_NESTING`.

`Display` writes `invalid RFC 9535 query: <reason> at byte <offset>`,
or
`unsupported RFC 9535 syntax: <reason> at byte <offset>`. `QueryError` derives `Clone`, `Debug`,
`PartialEq` and `Eq`.

`parse.rs` holds the reasons as `pub(super)` constants. The offset of each reason:

| Constant | Variant | Text | Offset |
|---|---|---|---|
| `NOT_A_QUERY` | `Invalid` | `the query does not start with $` | 0 |
| `UNEXPECTED` | `Invalid` | `unexpected character` | the character |
| `UNEXPECTED_END` | `Invalid` | `the query ends early` | the length of the text |
| `BAD_INDEX` | `Invalid` | `the index has a leading zero, is minus zero or is out of range` | the first byte of the index |
| `BAD_ESCAPE` | `Invalid` | `the string literal holds an invalid escape` | the backslash |
| `CONTROL_CHARACTER` | `Invalid` | `the string literal holds an unescaped control character` | the character |
| `LONE_SURROGATE` | `Invalid` | `the string literal holds a lone surrogate` | the backslash of the escape |
| `NOT_SINGULAR` | `Invalid` | `the operand is not a singular query` | the first byte of the operand or argument |
| `NOT_COMPARABLE` | `Invalid` | `the result of match() is not comparable` | the first byte of the function name |
| `NOT_A_TEST` | `Invalid` | `a literal is not a test` | the first byte of the literal |
| `UNKNOWN_FUNCTION` | `Invalid` | `the function is not a function of RFC 9535` | the first byte of the function name |
| `ARGUMENT_COUNT` | `Invalid` | `match() takes two arguments` | the first byte of the function name |
| `SHORTHAND` | `Unsupported` | `the dot notation` | the first `.` |
| `SLICE` | `Unsupported` | `the slice selector` | the first byte of the selector |
| `OPERATOR` | `Unsupported` | `a comparison operator other than ==` | the first byte of the operator |
| `LITERAL` | `Unsupported` | `a literal other than a string` | the first byte of the literal |
| `ABSOLUTE` | `Unsupported` | `an absolute query in a filter` | the `$` |
| `TWO_QUERIES` | `Unsupported` | `a comparison of two queries` | the first byte of the left operand |
| `FUNCTION` | `Unsupported` | `the functions count, length, search and value` | the first byte of the function name |
| `MATCH_ARGUMENT` | `Unsupported` | `a match() argument other than a singular query and a string literal` | the first byte of the argument |
| `NESTING` | `Unsupported` | `more than 32 nested brackets and parentheses` | the `[` or `(` of level 33 |

The parser stops at the first problem that it finds, from left to right. A name of a function is
a lowercase letter and then lowercase letters, digits and `_`. The names `true`, `false` and
`null` give `LITERAL`. The names `count`, `length`, `search` and `value` give `FUNCTION` before
the parser reads their arguments, in each position. A `.` that `*`, a letter, `_` or a non-ASCII
character follows gives `SHORTHAND`. A number literal starts with `-` or a digit in an operand.

A `match()` pattern that is not an I-Regexp is not an error. RFC 9535, Section 2.4.6, gives
LogicalFalse for it, and CNS-006 requires the nodes that RFC 9535 defines, so the parser keeps
`None` and `Match` is false. The test of fact 6 proves that no manifest pattern gives `None`, so a
pin move that adds a bad pattern fails that test with a clear message.

Each error is fatal for its query. The caller gets the error and no query. The engine writes no
log, because the crate has no logging. A query of the pinned archive that fails to parse is a
defect of the binding or of the archive, and the archive test of decision 8 finds it.

### Decision 5: The nesting limit

The nesting level of a point of the text is the number of brackets `[` and parentheses `(` that
are open at that point, outside string literals. The parser accepts a level up to
`MAX_NESTING` (32), and returns `Unsupported` with `NESTING` for the `[` or `(` that opens
level 33. The pinned manifest needs four (fact 3.6). The limit bounds the recursion of the
parser and of the evaluation of a filter, because a Rust program aborts on a stack overflow.

The limit applies to the vendored queries and to no input of an operation. For this reason
`docs/limits.md` gets no row, as #8 decided for the size limit of a pattern.

### Decision 6: The evaluation

`eval.rs` evaluates the syntax tree. The location of each node borrows the member name from the
tree, never from the query, so a `Node<'a>` borrows only the tree.

1. `select` starts with one node: the root with `Location::root()`. It applies each segment to
   the nodelist of the previous segment, in order.
2. A child segment applies its selectors to each input node, in the order of the input nodes,
   and for each input node in the order of the selectors. The results are concatenated.
3. A descendant segment visits each input node and its descendants in document order, the
   parent first, and applies the selectors to each visited node as a child segment does. The
   walk keeps one `Location` and pushes and pops its steps. It clones the location only for a
   selected node. The walk recurses once for each level of the tree, as `Value::visit` does, and
   the depth limit of the reader bounds it.
4. The name selector selects the member of an object with that name. When a tree that the reader
   did not build holds a duplicate name, the selector selects the first member with the name. It
   selects nothing from an array or a scalar.
5. The wildcard selector selects each item of an array in order and each member value of an
   object in document order.
6. The index selector selects the item `i` of an array of length `n` for `0 <= i < n`, and the
   item `n + i` for `-n <= i < 0`. The location holds the non-negative index. It selects nothing
   for each other index, from an object or from a scalar.
7. The filter selector tests each child of an array or an object, in the order of item 5, with
   `@` as the child, and selects each child for which the expression is true.
8. An expression:
   1. `Or`, `And` and `Not` are the logical operations, with short-circuit evaluation.
   2. `ExistsSingular` is true when the singular query finds a node. A singular query looks up
      each step on the current value, with the rules of items 4 and 6, and creates no location.
   3. `Exists` is true when `select` of its segments, from `@` with `Location::root()`, gives at
      least one node.
   4. `Equal` compares two operands. A literal gives its string. A singular query gives its
      node or nothing. Nothing equals nothing. A node equals a literal when it is a JSON string
      with the same text. Two literals are equal when their texts are equal.
   5. `Match` is true when the singular query finds a JSON string node and the pattern matches
      it in full. It is false for each other node, for no node, and always when the pattern is `None`.
9. `select_union` calls `select` for each query, concatenates the nodes, sorts them with
   `sort_unstable_by` on the location order of decision 2, and removes each node whose location
   equals the location of the node before it (`dedup_by`). The result holds each node once, in
   the order of locations. The order does not depend on the order of the queries.

The cost of a query without two descendant segments is linear in the size of the tree for each
segment. A union of `n` nodes costs `O(n log n)` comparisons, and a comparison reads at most the
steps of the shorter location. No step searches a list of nodes.

Alternative for the union: a `HashSet` of the locations, in the order of the first selection.
Rejected. The issue asks for the order of locations, so the union must sort, and the sort
already puts equal locations next to each other.

### Decision 7: Change `v1::json::tests` for the shared benchmark input

`src/v1/json.rs` declares `#[cfg(test)] pub(crate) mod tests;`. `DOCUMENTS` and
`build_documents` of `src/v1/json/tests.rs` become `pub(crate)`. The query benchmark then builds
the same input as `read_time_grows_linearly`, as the issue asks. No other item of the file
changes.

### Decision 8: The tests

No test cites CNS-006, CNS-026 or a scenario of them, in its name or in a `/// spec:` line. Each
scenario describes the selection or the order of nodes in the constraint check of a document,
and no operation of this change checks a document. This follows the decision of #8 for PRS-007
and of #9 for the datatype requirements: the operation that meets a scenario cites it. No test
name holds the token `cns` followed by digits.

The cases of RFC 9535 use the example documents of its example sections, and the expected
nodelists that its semantics give. A query of RFC 9535 in dot notation is in bracket notation
here, because the engine does not support the dot notation. Each expected nodelist lists the
Normalized Paths in this order.

Inline tests of `src/v1/json/location.rs` (5 new tests, 10 in the module):

1. `index_segments_compare_as_numbers`: `$[2]` is before `$[10]` (the vector of CNS-026.01).
2. `names_compare_by_code_point`: `$['B']` is before `$['a']` (CNS-026.02).
3. `names_outside_the_bmp_compare_by_code_point`: `$['\u{FF5E}']` is before `$['\u{1F600}']`
   (CNS-026.03). UTF-16 order gives the reverse order.
4. `a_prefix_comes_first`: `$['a']` is before `$['a']['b']` (CNS-026.04), and `$` is before
   `$['a']`.
5. `order_agrees_with_equality`: two locations with equal steps compare `Equal`.
   `$['a'][10]['z']` is before `$['b'][2]['a']`, because the first pair decides. `$[0]` is before
   `$['0']`. `partial_cmp` gives `Some` of `cmp` for each pair of this test.

Inline tests of `src/v1/query/parse.rs` (7 tests). Each query of these tests has one problem:

1. `supported_queries_parse`: each of these texts parses: `$`, `$[0]`, `$[-1]`, `$['a']`,
   `$["a"]`, `$[*]`, `$..['a']`, `$..[*]`, `$['a', 0, *]`, `$ ['a'] [0]`, `$[ 'a' , 'b' ]`,
   `$[?@['a']]`, `$[?@]`, `$[?@['a'] == 'x']`, `$[?'x' == @['a']]`, `$[?@[0]['a']=='x']`,
   `$[?!@['a'] || @['b'] == 'x' && (@['c'])]`, `$[?@['a'][?@['b']]]`,
   `$[?match(@['a'], 'x')]`, `$[?!match(@['a'], '#(.|\\n|\\r)*')]`, and the text of 32 nested
   levels of decision 5.
2. `invalid_queries_fail`: each of these texts gives `Invalid` with the reason and offset in
   parentheses: `` (`NOT_A_QUERY`, 0), `a` (`NOT_A_QUERY`, 0), ` $` (`NOT_A_QUERY`, 0), `$ `
   (`UNEXPECTED`, 1), `$[` (`UNEXPECTED_END`, 2), `$['a'` (`UNEXPECTED_END`, 5), `$[]`
   (`UNEXPECTED`, 2), `$[01]` (`BAD_INDEX`, 2), `$[-0]` (`BAD_INDEX`, 2), `$[9007199254740992]`
   (`BAD_INDEX`, 2), `$['\x']` (`BAD_ESCAPE`, 3), `$["\'"]` (`BAD_ESCAPE`, 3), `$['\uD800']`
   (`LONE_SURROGATE`, 3), `$['\uDC00']` (`LONE_SURROGATE`, 3), `$['` U+0001 `']`
   (`CONTROL_CHARACTER`, 3), `$[?]` (`UNEXPECTED`, 3), `$[?@[*] == 'x']` (`NOT_SINGULAR`, 3),
   `$[?@[ 'a' ] == 'x']` (`NOT_SINGULAR`, 3), `$[?match(@['a'], 'x') == 'x']`
   (`NOT_COMPARABLE`, 3), `$[?'x']` (`NOT_A_TEST`, 3), `$[?foo(@)]` (`UNKNOWN_FUNCTION`, 3),
   `$[?match(@['a'])]` (`ARGUMENT_COUNT`, 3), `$[?@['a'] == 'x' == 'y']` (`UNEXPECTED`, 17).
3. `unsupported_queries_fail`: each of these texts gives `Unsupported` with the reason and offset
   in parentheses: `$.a` (`SHORTHAND`, 1), `$.*` (`SHORTHAND`, 1), `$..a` (`SHORTHAND`, 1),
   `$..*` (`SHORTHAND`, 1), `$[?@.a]` (`SHORTHAND`, 4), `$[1:2]` (`SLICE`, 2), `$[:]`
   (`SLICE`, 2), `$[?@['a'] != 'x']` (`OPERATOR`, 10), `$[?@['a'] < 'x']` (`OPERATOR`, 10),
   `$[?@['a'] <= 'x']`, `$[?@['a'] > 'x']` and `$[?@['a'] >= 'x']` (`OPERATOR`, 10),
   `$[?@['a'] == 1]` (`LITERAL`, 13), `$[?@['a'] == -1]` (`LITERAL`, 13),
   `$[?@['a'] == true]`, `$[?@['a'] == false]` and `$[?@['a'] == null]` (`LITERAL`, 13),
   `$[?$['a']]` (`ABSOLUTE`, 3), `$[?@['a'] == $['b']]` (`ABSOLUTE`, 13),
   `$[?@['a'] == @['b']]` (`TWO_QUERIES`, 3), `$[?length(@['a']) == 1]` (`FUNCTION`, 3),
   `$[?count(@[*]) == 1]` (`FUNCTION`, 3), `$[?value(@['a']) == 'x']` (`FUNCTION`, 3),
   `$[?search(@['a'], 'x')]` (`FUNCTION`, 3), `$[?match('x', 'x')]` (`MATCH_ARGUMENT`, 9),
   `$[?match(@['a'], @['b'])]` (`MATCH_ARGUMENT`, 17).
4. `nesting_beyond_the_limit_fails`: the text `$[?` + 31 × `(` + `@` + 31 × `)` + `]` has 32
   levels and parses. The text with 32 × `(` and 32 × `)` gives `Unsupported` with `NESTING` at
   offset 34, the 32nd `(`.
5. `invalid_match_pattern_parses_and_selects_nothing`: `$[?match(@['a'], '[')]` parses, and its
   `Expr::Match` holds `None`. Its evaluation on `[{"a": "["}]` selects nothing, and
   `$[?!match(@['a'], '[')]` selects `$[0]`.
6. `error_display_names_the_kind_the_reason_and_the_offset`: `$.a` displays as
   `unsupported RFC 9535 syntax: the dot notation at byte 1`, `a` as
   `invalid RFC 9535 query: the query does not start with $ at byte 0`.
7. `string_literals_decode_their_escapes`: the parsed `Selector::Name` of `$['\b\f\n\r\t\/\\\'']`
   is U+0008, U+000C, LF, CR, TAB, `/`, `\` and `'`. `$["\""]` gives `"`, `$['"']` gives `"`,
   `$["'"]` gives `'`, `$['\u0041']` and `$['\u0061']` give `A` and `a`, and `$['\uD83D\uDE00']`
   and `$['\ud83d\ude00']` give U+1F600.

Tests of `src/v1/query/tests.rs` that need no archive (11 tests). Each reads its document with
`v1::json::read`:

1. `name_selector_cases_of_rfc_9535`: the example document of RFC 9535, Section 2.3.1.3,
   `{"o": {"j j": {"k.k": 3}}, "'": {"@": 2}}`. `$['o']['j j']` gives `$['o']['j j']`.
   `$['o']['j j']['k.k']` and `$["o"]["j j"]["k.k"]` give `$['o']['j j']['k.k']` with the value
   `3`. `$["'"]["@"]` gives `$['\'']['@']` with the value `2`. `$['x']` gives nothing.
2. `wildcard_selector_cases_of_rfc_9535`: the example document of Section 2.3.2.3,
   `{"o": {"j": 1, "k": 2}, "a": [5, 3]}`. `$[*]` gives `$['o']`, `$['a']`. `$['o'][*]` gives
   `$['o']['j']`, `$['o']['k']`. `$['o'][*, *]` gives `$['o']['j']`, `$['o']['k']`,
   `$['o']['j']`, `$['o']['k']`. `$['a'][*]` gives `$['a'][0]`, `$['a'][1]`. `$['a'][0][*]` gives
   nothing.
3. `index_selector_cases_of_rfc_9535`: the example document of Section 2.3.3.3, `["a", "b"]`.
   `$[1]` gives `$[1]` with the value `"b"`. `$[-2]` gives `$[0]` with the value `"a"`. `$[2]`,
   `$[-3]` and `$['a']` give nothing. On `{"0": 1}`, `$[0]` gives nothing.
4. `descendant_segment_cases_of_rfc_9535`: the example document of Section 2.5.2.3,
   `{"o": {"j": 1, "k": 2}, "a": [5, 3, [{"j": 4}, {"k": 6}]]}`. `$..['j']` gives
   `$['o']['j']`, `$['a'][2][0]['j']`. `$..[0]` gives `$['a'][0]`, `$['a'][2][0]`. `$..[*]` gives
   `$['o']`, `$['a']`, `$['o']['j']`, `$['o']['k']`, `$['a'][0]`, `$['a'][1]`, `$['a'][2]`,
   `$['a'][2][0]`, `$['a'][2][1]`, `$['a'][2][0]['j']`, `$['a'][2][1]['k']`. `$..['o']` gives
   `$['o']`. `$['o']..[*, *]` gives `$['o']['j']`, `$['o']['k']`, `$['o']['j']`, `$['o']['k']`.
   `$['a']..[0, 1]` gives `$['a'][0]`, `$['a'][1]`, `$['a'][2][0]`, `$['a'][2][1]`.
5. `filter_selector_cases_of_rfc_9535`: the example document of Section 2.3.5.3, named `F` below:
   `{"a": [3, 5, 1, 2, 4, 6, {"b": "j"}, {"b": "k"}, {"b": {}}, {"b": "kilo"}], "o": {"p": 1,
   "q": 2, "r": 3, "s": 5, "t": {"u": 6}}, "e": "f"}`. `$['a'][?@['b'] == 'kilo']` and
   `$['a'][?(@['b'] == 'kilo')]` give `$['a'][9]`. `$['a'][?@['b']]` gives `$['a'][6]` to
   `$['a'][9]`. `$[?@[*]]` gives `$['a']`, `$['o']`. `$[?@[?@['b']]]` gives `$['a']`.
   `$['o'][?@['u'] || @['x']]` gives `$['o']['t']`. `$['o'][?@['u'], ?@['u']]` gives
   `$['o']['t']`, `$['o']['t']`. `$[?@ == 'f']` gives `$['e']`.
6. `filter_operators`: on `F`. `$['a'][?@['b'] == 'j' || @['b'] == 'k']` gives `$['a'][6]`,
   `$['a'][7]`. `$['a'][?@['b'] == 'j' && @['b'] == 'k']` gives nothing.
   `$['a'][?@['b'] == 'kilo' || @['b'] == 'j' && @['b'] == 'k']` gives `$['a'][9]`.
   `$['a'][?(@['b'] == 'kilo' || @['b'] == 'j') && @['b'] == 'j']` gives `$['a'][6]`.
   `$['a'][?!@['b']]` gives `$['a'][0]` to `$['a'][5]`. `$['a'][?!(@['b'] == 'j')]` gives each
   item except `$['a'][6]`. `$['a'][?@['x'] == 'kilo']` gives nothing. `$['a'][?'x' == 'x']`
   gives the 10 items, and `$['a'][?'x' == 'y']` gives nothing.
7. `match_function`: on `F`. `$['a'][?match(@['b'], '[jk]')]` gives `$['a'][6]`, `$['a'][7]`.
   `$['a'][?match(@['b'], 'k.*')]` gives `$['a'][7]`, `$['a'][9]`.
   `$['a'][?!match(@['b'], '[jk]')]` gives `$['a'][0]` to `$['a'][5]`, `$['a'][8]`, `$['a'][9]`.
   On `[{"href": "#a\nb"}, {"href": "a#"}, {"href": 1}]`,
   `$[?match(@['href'], '#(.|\\n|\\r)*')]` gives `$[0]`.
8. `string_literal_escapes_select_the_member`: on the object with these 8 members, in this
   order: `'`, `"`, `\`, `/`, `A`, `a`, U+1F600 and the name `E8` of eight characters (U+0008,
   U+000C, LF, CR, TAB, `/`, `\`, `'`). Each query of parse test 7 selects one node with this
   Normalized Path:
   1. `$['\b\f\n\r\t\/\\\'']` gives `$['\b\f\n\r\t/\\\'']` (member `E8`).
   2. `$["\""]` and `$['"']` give `$['"']`.
   3. `$["'"]` gives `$['\'']`.
   4. `$['\u0041']` gives `$['A']`, and `$['\u0061']` gives `$['a']`.
   5. `$['\uD83D\uDE00']` and `$['\ud83d\ude00']` give `$['😀']`.
   The test fails when the evaluator looks up the source text and not the decoded name.
9. `locations_are_normalized_paths`: on `{"a": [{"b": 1}], "it's": {"b": 2}, "c": [7, 8, 9]}`,
   the `Display` of the locations of `$..['b']` is `$['a'][0]['b']`, `$['it\'s']['b']`, and that
   of `$['c'][-1]` is `$['c'][2]`.
10. `union_gives_each_node_once`: on `{"a": [1, 2]}`, `select_union` of `$['a'][0]` and
    `$['a'][*]` gives `$['a'][0]`, `$['a'][1]` (the vector of CNS-006.01). `select` of
    `$['a'][0, 0]` gives `$['a'][0]` twice, and `select_union` of it gives `$['a'][0]` once.
11. `union_is_in_location_order`: on `{"a": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "B": 0}`,
    `select_union` of `$['a'][10]`, `$['a'][2]`, `$['a']` and `$['B']`, in this order, gives
    `$['B']`, `$['a']`, `$['a'][2]`, `$['a'][10]`. A sort of the rendered text gives
    `$['a'][10]` before `$['a'][2]`.

Archive tests of `src/v1/query/tests.rs` (2 tests). They use `pinned_archive`, `archive_value`
and `member` of `v1::pattern::tests`, and `DOCUMENTS` of `v1::json::tests`. A missing archive
is a failure, never a skip:

1. `manifest_queries_parse`: a helper collects the query texts of the members of fact 1. The
   test asserts 5,709 texts and 555 distinct texts. It asserts that the manifest holds 5,709
   strings that start with `$`, with `Value::visit`. It parses each distinct text and panics with
   the text and the error for the first failure. A pin move that changes the manifest updates the
   two numbers.
2. `manifest_queries_select_in_the_corpus_documents`: for each of the eight documents of
   `DOCUMENTS`, the test calls `select_union` with the parsed `context.document` queries of each
   entry. It asserts at least one selected node in each document. Each document has `metadata`,
   and `$..['metadata']` is a document context query.

The ignored benchmark `select_time_grows_linearly` of `src/v1/query/tests.rs`, with the ignore
reason
`benchmark: cargo test --release -p oscal-bindings --lib -- --ignored select_time_grows_linearly --nocapture`:

1. It parses the `context.document` queries of each of the 320 entries.
2. For 10, 25 and 50 MiB, it builds the input with `build_documents` and reads it with `read`.
3. It runs `select_union` for each entry three times, and keeps the shortest of the three total
   times. It passes each result to `std::hint::black_box`.
4. It prints the size in MiB, the bytes, the time, the MiB per second and the number of selected
   nodes of each input.
5. It fails when the time for each byte at 50 MiB is 2.0 times the time at 10 MiB or more, as
   `read_time_grows_linearly` does.

The number of tests of `v1::query` is 20, and one more is ignored.

### Decision 9: The documentation

1. `DEVELOPING.md`:
   1. In the layout block, after `src/v1/pattern/tests.rs`, add these lines:
      ```text
      src/v1/query.rs       the RFC 9535 query engine: the compiled query, the nodes and the union
      src/v1/query/parse.rs  the parser of the supported RFC 9535 syntax and its unit tests
      src/v1/query/eval.rs  the evaluation of a compiled query on a JSON tree
      src/v1/query/tests.rs  the RFC 9535 cases, the archive tests and the benchmark of the queries
      ```
   2. Change the line of `src/v1/json/location.rs` to
      `Step, Location, the RFC 9535 Normalized Path rendering and the order of locations`.
   3. In the command block, after the line of `read_time_grows_linearly`, add
      `cargo test --release -p oscal-bindings --lib -- --ignored select_time_grows_linearly --nocapture`.
   4. After the sentences on `read_time_grows_linearly`, add: "`select_time_grows_linearly` is
      the benchmark of the query engine. It is an ignored test. It evaluates the document context
      queries of each manifest entry on the same generated inputs, and it prints the time and the
      MiB per second of each input."
2. `AGENTS.md`, outside the contract store markers, in the table "Where code lives":
   1. Change the role of `src/v1/json.rs`, `json/read.rs`, `json/location.rs` to
      `Crate-private JSON tree, reader, and RFC 9535 location rendering and order. No public
      operation calls them yet.`
   2. After the row of `src/v1/pattern/tests.rs`, add the row
      `| src/v1/query.rs, query/parse.rs, query/eval.rs | The RFC 9535 query engine of the
      manifest queries: the parser, the evaluation, the nodes with their locations and the
      union. |` and the row `| src/v1/query/tests.rs | The RFC 9535 cases, the union and order
      tests, the archive tests of the manifest queries, and the ignored benchmark. |`, with each
      path in backticks as in the other rows.

### Decision 10: The record does not change

`cargo xtask requirements` and `mise run check-binding --write` give no change to
`openspec/traceability.json` and `docs/conformance.md`, because no test cites a requirement
(decision 8). The change adds no public item, so `mise run surface` needs no `operations` entry.
`docs/limits.md` does not change (decision 5).

## Risks / Trade-offs

1. [A pin move adds a query with syntax that the parser does not support] → The archive test
   `manifest_queries_parse` fails with the text and the error. The change of the pin move extends
   the parser and its tests.
2. [The two numbers of `manifest_queries_parse` change on a pin move] → The failure message gives
   the new numbers. The numbers stay, because they prove that the collector finds each query.
3. [A query with two descendant segments re-reads nested subtrees] → RFC 9535 defines the
   duplicates that this gives, and `select_union` removes them. The pinned manifest has six such
   queries, for example `$..['controls'][*]['parts'][*]..['parts'][*]`. The benchmark measures
   them with the other document context queries.
4. [A tree that the reader did not build is deeper than `MAX_DEPTH`] → Only tests build such a
   tree. The evaluation recurses as `Value::visit` does, and each operation reads its tree with
   `read`.
5. [The order of an index step and a name step is a fixed choice] → It never decides the order of
   two nodes of one tree (decision 2), and test 5 of `location.rs` states it.
