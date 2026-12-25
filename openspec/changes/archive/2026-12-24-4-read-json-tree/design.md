# Design

## Context

See `proposal.md` for the motivation and
[#4](https://github.com/cairn-proofs/oscal-bindings-rust/issues/4) for the scope.

These facts constrain the design:

1. The library has no `[dependencies]`. `src/lib.rs` holds `#![forbid(unsafe_code)]` and
   `pub mod v1;`. `src/v1.rs` holds `mod error;`, the re-exports of the error model and the
   constants `OSCAL_RELEASE` and `SPEC_VERSION`.
2. `src/v1/error.rs` gives the crate-private constructors `Error::new(Category, message)` and
   `Error::with_limit(self, &'static str)`. Each `impl` block of constructors has
   `#[cfg_attr(not(test), expect(dead_code, ...))]`, because no operation builds an error yet.
3. `Cargo.toml` sets `edition = "2024"` and `rust-version = "1.85"`. CI runs
   `cargo clippy --workspace --all-targets --locked -- -D warnings`, and builds and tests on stable
   and on 1.85. CI runs `cargo test --workspace --locked` with `OSCAL_SPECS_ARCHIVE` set.
4. `xtask` is a dev-dependency of the library. `xtask::pinned_archive(root)` opens the pinned
   archive, and `Archive::file(path)` gives the bytes of one file below the top directory.
5. The corpus of the pinned archive is in `corpus/1.2.3/`. The largest JSON document is
   `documents/valid/system-security-plan.json` with 22092 bytes. The deepest JSON document of the
   corpus nests 12 arrays and objects. `documents/invalid/` holds `duplicate-key.json`,
   `duplicate-key-escaped.json`, `lone-high-surrogate.json`, `lone-low-surrogate.json`,
   `not-json.json` and `invalid-utf8.json`. `documents/valid/` holds `surrogate-pair.json`, whose
   `title` is the escape pair `\ud83d\ude00`.
6. The record gives `not-implemented` to PRS-001, PRS-010, PRS-020, PRS-023 and CNS-024. No parse
   operation exists yet.
7. The machine has the toolchains `stable`, `1.85` and `1.100.1`, and no nightly toolchain.
   `cargo fuzz` is not installed. The current versions are `cargo-fuzz` 0.13.2 and
   `libfuzzer-sys` 0.4.13. The license of `libfuzzer-sys` is `(MIT OR Apache-2.0) AND NCSA`.

## Goals / Non-Goals

**Goals:**

1. One tree that each later phase reads: schema validation, the constraint evaluator and the
   typed decoder.
2. No malformed input, and no input whose allocations succeed, stops the process. The reader
   returns an error for each input that it does not accept. An allocation failure aborts the
   process (risk 4). No tree is deep enough to overflow the stack of a later phase or of `Drop`.
3. Time and memory that grow linearly with the size of the input.

**Non-Goals:**

1. A public operation. The parse operations of PRS-001 come from later issues.
2. A JSON writer, and a lookup of a node by its location.
3. The order of locations (CNS-026), and the location of a node that a query selects in an
   element input (CNS-024, second part). The constraint evaluator of a later issue adds them.

## Decisions

### 1. Module layout and visibility

1. `src/v1/json.rs` holds the module doc comment, the constants of the depth limit, `Value` and
   `Value::visit`. It declares `mod location;`, `mod read;` and `#[cfg(test)] mod tests;`, and
   re-exports `pub(crate) use location::{Location, Step};` and `pub(crate) use read::read;`. The
   `read` re-export has the attribute of item 6.
2. `src/v1/json/location.rs` holds `Step`, `Location` and the Normalized Path rendering, with
   their unit tests.
3. `src/v1/json/read.rs` holds `read` and the reader, with the unit tests of each rule.
4. `src/v1/json/tests.rs` holds the tests that read the pinned archive, the small-stack tests, the
   test of `docs/limits.md` and the benchmark.
5. `src/v1.rs` gets this declaration after `mod error;`:

   ```rust
   #[cfg_attr(
       not(any(test, fuzzing)),
       expect(dead_code, reason = "the parse operations of later issues read JSON")
   )]
   #[cfg_attr(fuzzing, allow(dead_code))]
   pub(crate) mod json;
   ```

6. The line above the `read` re-export in `src/v1/json.rs`:

   ```rust
   #[cfg_attr(
       not(any(test, fuzzing)),
       expect(unused_imports, reason = "the parse operations of later issues call read")
   )]
   ```

Decision reasons, one line each:

1. Each item is `pub(crate)`: SRF-001 allows a public operation only when a requirement defines
   it, and no contract requirement defines a public reader or tree.
2. The module is in `v1`: the reader returns `v1::Error`, and the crate root exports only `v1`.
3. `expect(dead_code)` follows the pattern of `src/v1/error.rs`: no operation reads JSON yet, and
   `expect` warns when the first operation makes the code live, so that operation removes it.
5. `expect(unused_imports)`: `expect(dead_code)` on the module does not cover the `unused_imports`
   lint, and in a normal build nothing outside `json` names `read` yet. `expect` warns when a
   later issue uses the import, so that issue removes the attribute. In the test build, the first
   use of the re-export is `tests.rs` (task 3.2). The fuzzing build uses it in `src/fuzzing.rs`.
4. `allow(dead_code)` in a fuzzing build: the fuzz entry point uses only a part of the module.
   With `allow`, the fuzzing build gives no warning, whether a part stays dead or not.

### 2. The tree

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}
```

1. `Number` holds the text of the number as the input gives it, for example `1.0`, `-0` or
   `1E+2`. The reader checks the grammar (decision 5 item 5). No later phase loses a digit.
2. `String` and the member names hold the decoded text, after the JSON escapes.
3. `Object` holds its members in document order, in a `Vec`. Reason: the issue requires document
   order, and a map type of `std` does not keep it.
4. The tree holds no location in a node. The location of a node is the path from the root to it
   (decision 3). Reason: a location in each node costs memory in proportion to the depth of the
   node. `Value::visit` gives the location of each node with no extra memory in the tree.

`pub(crate) fn visit(&self, f: &mut dyn FnMut(&Location<'_>, &Value))` calls `f` once for each
node of the tree, in document order, the parent before its children. The root has the location
`$`. The function is recursive. Its depth is the depth of the tree, which the depth limit bounds
(decision 6). Reason: each later phase walks the tree with its location, and this one function
gives them the locations. The fuzz target and the tests use it now.

### 3. The location

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step<'a> {
    Name(&'a str),
    Index(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Location<'a> {
    steps: Vec<Step<'a>>,
}
```

1. `Location::root()` gives the location with no step. `push(&mut self, Step<'a>)` adds a step at
   the end, and `pop(&mut self) -> Option<Step<'a>>` removes the last step.
2. Two locations are equal when their steps are equal. CNS-024 then holds: two selections are the
   same node when they have the same location.
3. `impl fmt::Display for Location<'_>` writes the RFC 9535 Normalized Path (RFC 9535, Section
   2.7). It writes `$`, then for each step:
   1. For `Index(i)`: `[`, the decimal digits of `i` with no leading zero, and `]`.
   2. For `Name(n)`: `['`, each character of `n` with the escapes of item 4, and `']`.
4. The escapes of a name character:
   1. U+0008, U+0009, U+000A, U+000C and U+000D: `\b`, `\t`, `\n`, `\f` and `\r`.
   2. Each other character from U+0000 to U+001F: `\u00` and two lowercase hex digits, for example
      `\u000b` and `\u001f`.
   3. `'` (U+0027): `\'`. `\` (U+005C): `\\`.
   4. Each other character, also `"`, U+007F and each character above U+007F: the character
      itself, with no escape.
5. A `Name` step borrows the name from the tree, so a walk makes no copy of a name. Reason: a
   later phase that must keep a location renders it to a `String`, as `Entry::location` holds.

### 4. The reader entry point

`pub(crate) fn read(input: &[u8]) -> Result<Value, Error>`.

1. The input is bytes. A later parse from text calls it with `text.as_bytes()`. Reason: PRS-001
   requires a parse from bytes with no decode step by the caller.
2. The reader first checks the whole input with `std::str::from_utf8`. On failure it returns the
   error of decision 7 item 1, which holds the offset `Utf8Error::valid_up_to()`. The reader keeps
   no `Utf8Error` and gives no source error. Reason: PRS-001.03 forbids a lower-level decoding
   error. After the check, each later step reads only valid UTF-8.
3. The reader allows only the four JSON white-space bytes: space, tab, line feed and carriage
   return. A byte order mark (U+FEFF) at the start is not white space, so it is an unexpected
   character. Reason: the issue requires that the reader rejects input that is not valid JSON.
   The RFC 8259 grammar has no byte order mark, and REF-009 lets the JSON parse accept or reject
   it.

### 5. The reader

The reader is a loop over the input with a stack of open arrays and objects in a `Vec`. It does
not call itself. Reason: the stack of the reader is then on the heap. Its use of the call stack
then does not depend on the depth of the input. The depth limit protects only the later phases and
`Drop`. The reader stays correct also when a later issue changes the limit.

1. A frame is an open array (its items so far) or an open object. An object frame holds its
   members so far and the byte offset of each member name. It also holds the name of the member
   whose value the reader reads now.
2. A value that the reader completes goes into the top frame, or it is the root when the stack is
   empty. When the root is complete, the reader skips white space. Any other byte after it is the
   error "trailing data".
3. Before the reader opens an array or an object, it compares the number of frames with
   `MAX_DEPTH`. When they are equal, it returns the depth error of decision 7 (decision 6).
4. A string: the reader copies each run of bytes that holds no `"`, `\` or control character.
   It decodes each escape: `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t` and `\u` with four
   hex digits of either case. A byte from 0x00 to 0x1F in a string is an error. For `\u`:
   1. A value from U+D800 to U+DBFF must have `\u` with a value from U+DC00 to U+DFFF directly
      after it. The two give one character. Anything else after it is the error "lone surrogate
      escape" (PRS-023.01).
   2. A value from U+DC00 to U+DFFF that is not the second half of a pair is the error "lone
      surrogate escape" (PRS-023.02).
5. A number matches `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?` (RFC 8259, Section 6), and
   the reader keeps its text. The reader reads the longest run of the bytes `-+.0123456789eE` and
   then checks the run against the grammar. A run that does not match is the error "invalid
   number". Reason: `01`, `1.` and `1e` then fail as one number, and not as a valid number that
   trailing data follows.
6. The literals are `null`, `true` and `false`, in lowercase. A literal that does not match is
   the error "unexpected character" at its first byte. Each other byte at the start of a value is
   the same error. The end of the input inside a value, also inside a literal, is the error
   "unexpected end of input".
7. Duplicate keys: when an object closes, the reader checks its member names. With 8 members or
   fewer, it compares each pair. With more, it inserts each name into a `HashSet<&str>` in
   document order. The first name that is already present is the duplicate. Names compare as the
   decoded text, so `name` and `\u006eame` are the same (PRS-020.02). Reasons: the pair test needs
   no allocation for a small object, and the hash set keeps the time linear for a large object.
   The `RandomState` hasher of `std` resists input with names that collide on purpose.
8. Time and memory grow linearly with the input. The UTF-8 check reads each byte once, and the
   reader reads each byte once. Each duplicate check is linear in the members of its object.

### 6. The depth limit

1. `pub(crate) const MAX_DEPTH: usize = 128;` and
   `pub(crate) const MAX_DEPTH_LIMIT: &str = "max-depth";` in `src/v1/json.rs`.
2. The measure: the number of arrays and objects that are open at one point of the input. The
   input `[[]]` has the depth 2, and a scalar root has the depth 0. The reader accepts an input
   with depth 128. An input that opens one more array or object is a parse error.
3. Reason for the value 128: the deepest corpus document has the depth 12. The value is more
   than ten times that depth. A prototype tree of depth 128, built in a
   debug build, completed `visit` and `Drop` on a thread with a 64 KiB stack. The same prototype
   with depth 2000 overflowed a 256 KiB stack. The value 128 is also the default recursion limit
   of `serde_json`.
4. Reason for the name `max-depth`: ERR-010 lets the binding choose the form of the limit
   property, and `docs/limits.md` gives the same name.
5. The reader adds no limit on the size of the input, the length of a string or the number of
   members. PRS-010.04 forbids a limit that a valid document of 50 MiB exceeds, and the benchmark
   reads 50 MiB.

### 7. Errors

Each failure of `read` is an `Error` of `Category::Parse`. Each failure is recoverable for the
caller: `read` returns `Err`, and the input is not changed. The crate logs nothing. The error has
no path, no version property and no entries. Only the depth error has the limit property
(ERR-010.02).

The message has the form `<problem>: byte <offset>, location <normalized path>`. The offset is the
0-based byte offset of the first byte of the problem in the input. The location is that of the
value that the reader reads at that point. For a problem in a member name, the location is that
of the object. The problems:

| Problem | Offset | Location |
|---|---|---|
| `input is not valid UTF-8` | `valid_up_to()` | none: the message ends after the offset |
| `unexpected end of input` | the input length | the value being read |
| `unexpected character` | the first byte of the token that is not valid there | the value being read |
| `trailing data` | the first byte after the root and white space | `$` |
| `invalid number` | the first byte of the number | the number |
| `control character in a string` | that byte | the string, or the object for a name |
| `invalid escape` | the `\` of the escape | the string, or the object for a name |
| `lone surrogate escape` | the `\` of the lone escape | the string, or the object for a name |
| `duplicate key` | the `"` of the second name | the second member |
| `nesting deeper than 128 (limit max-depth)` | the `[` or `{` that opens one level too many | the value that it opens |

1. Only the depth error calls `with_limit(MAX_DEPTH_LIMIT)`. Reason: PRS-010 requires a parse
   error that identifies the limit, and ERR-010 forbids the property on another error.
2. The depth error is `Category::Parse`, not `Category::LimitExceeded`. Reason: PRS-010 requires a
   parse error, and ERR-011 keeps limit-exceeded for element validation.
3. The reader stops at the first problem that it finds. The reader finds a duplicate key when its
   object closes, so a problem later in the same object comes first.
4. Each problem text is a constant of `read.rs`, so the tests compare it with no copy.

No function of the module panics on any input. The fuzz target (decision 9) tests this. Offsets
and indexes are `usize` values that the input length bounds, so no addition overflows.

### 8. Invariants and their owners

1. A tree from `read` has a depth of `MAX_DEPTH` or less: `read` owns this rule, because it is the
   only producer of a tree outside the tests. `visit`, `Drop` and each later phase rely on it.
2. An object from `read` has no two members with the same name: `read` owns this rule (PRS-020).
3. The text of a `Number` from `read` matches the grammar of decision 5 item 5: `read` owns this
   rule. A later phase reads the text and does not check it again.
4. The text of a `String` or a member name is valid Unicode with no lone surrogate. Rust `String`
   owns this rule. `read` decodes each pair to one character (PRS-023).
5. The rendering of a location: `Location`'s `Display` owns it, so a later `Entry` gets its text
   from one place (CNS-024).

### 9. The fuzz target

1. `src/lib.rs` gets:

   ```rust
   #[cfg(fuzzing)]
   #[doc(hidden)]
   pub mod fuzzing;
   ```

2. `src/fuzzing.rs` holds `pub fn read_json(data: &[u8])`. It calls `v1::json::read(data)`. On
   success it calls `visit` on the tree, renders each location with `to_string()`, and asserts that
   the text starts with `$`. The tree then drops.
3. `Cargo.toml` of the root package gets
   `[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ["cfg(fuzzing)"] }`. Reason:
   rustc warns on an unknown `cfg` name, and CI denies warnings.
4. `fuzz/Cargo.toml`:

   ```toml
   [package]
   name = "oscal-bindings-fuzz"
   version = "0.0.0"
   publish = false
   edition = "2024"

   [package.metadata]
   cargo-fuzz = true

   [dependencies]
   libfuzzer-sys = "0.4.13"
   oscal-bindings = { path = ".." }

   [[bin]]
   name = "read_json"
   path = "fuzz_targets/read_json.rs"
   test = false
   doc = false
   bench = false

   [workspace]
   ```

5. `fuzz/fuzz_targets/read_json.rs` holds `#![no_main]` and
   `fuzz_target!(|data: &[u8]| oscal_bindings::fuzzing::read_json(data));`.
6. `fuzz/.gitignore` lists `target`, `corpus`, `artifacts` and `coverage`. The change commits
   `fuzz/Cargo.lock`, as the repository commits the root `Cargo.lock`.
7. The mise task `fuzz` in `mise.toml` extracts `corpus/1.2.3/documents/valid` and
   `corpus/1.2.3/documents/invalid` of the archive of `OSCAL_SPECS_ARCHIVE` into
   `fuzz/corpus/read_json` with `tar --strip-components 5`, as seeds. Then it runs
   `cargo +nightly fuzz run --sanitizer none --debug-assertions read_json fuzz/corpus/read_json -- -max_total_time=300`.
   The task finds the top directory of the archive as the task `check-binding` does.

Decision reasons, one line each:

1. `cfg(fuzzing)`: `cargo fuzz` sets it for each crate that it builds, so no normal build has the
   module, and no caller of the published crate sees it. A cargo feature would be public.
2. `[workspace]` in `fuzz/Cargo.toml`: the fuzz crate is then not a member of the root workspace,
   so `cargo build --workspace`, `cargo clippy --workspace` and `cargo deny check` do not read it.
   `cargo deny` would reject the NCSA license of `libfuzzer-sys`, and no published file holds it.
3. `--sanitizer none`: the crate forbids `unsafe`, so the memory errors that AddressSanitizer
   finds cannot occur in it. The target looks for panics, and libFuzzer reports each panic as a
   crash.
4. `--debug-assertions`: an integer overflow then panics, so the fuzzer finds it.
5. 300 seconds: with a fixed time, each run of the task takes the same time. A step can then wait
   for the run.
6. The seeds from the corpus give the fuzzer the shape of OSCAL documents at the start.

### 10. The tests

The unit tests in `location.rs` and `read.rs` need no file and no network. The tests in
`tests.rs` read the pinned archive through `xtask::pinned_archive`, as `tests/pin.rs` does. A
missing archive is a failure, not a skip. A test reads the field of a `Value` variant with a
`match` or `if let`, not only with `assert_eq!` on whole values. Reason: the `dead_code` lint
ignores derived `PartialEq` impls, so a field that no code reads gives a warning in the test build.

`location.rs`:

1. `root_is_dollar`: the root renders as `$`.
2. `steps_render_in_order`: `Name("a")`, `Index(0)`, `Name("b")` render as `$['a'][0]['b']`.
3. `name_escapes`: one assertion for each of these characters, which cover each rule of
   decision 3 item 4: `'`, `\`, U+0008, U+0009, U+000A, U+000C, U+000D, U+0000, U+000B, U+001F,
   `"`, U+007F, `é` and U+1F600.
4. `equal_steps_are_the_same_node`: two locations with the same steps are equal. Locations that
   differ in one step are not equal.
5. `pop_removes_the_last_step`.

`read.rs`, each test for one rule:

1. `reads_each_scalar`: `null`, `true`, `false`, a number and a string, each with white space of
   the four kinds around it.
2. `keeps_member_order`: `{"b":1,"a":2}` gives the names `b` and `a`, in this order.
3. `keeps_number_text`: `1.0`, `-0`, `1E+2`, `0.5e-3` and `12345678901234567890123` keep their text.
4. `rejects_numbers_outside_the_grammar`: `01`, `-01`, `-`, `1.`, `.5`, `+1`, `1e`, `1e+`, `0x1`,
   `NaN` and `Infinity` each give a parse error.
5. `rejects_invalid_json`: the empty input, `{`, `[1,]`, `{"a":1,}`, `{"a" 1}`, `{1:2}`, `tru`,
   `'a'`, `"a` and `[1 2]` each give a parse error.
6. `rejects_trailing_data`: `{} {}`, `1 2` and `{}x` each give `trailing data`. `{} \n` reads.
7. `rejects_a_byte_order_mark`: the bytes `EF BB BF` and `{}` give `unexpected character` at byte 0.
8. `rejects_invalid_utf8`: the bytes `22 FF 22` give `input is not valid UTF-8: byte 1`, with
   `source()` `None` (PRS-001.03).
9. `rejects_control_characters_and_invalid_escapes`: a raw U+0001 in a string, `"\x"`, `"\u12"`
   and `"\u12G4"` each give a parse error.
10. `prs_020_01_duplicate_key`: `{"name":1,"name":2}` gives `duplicate key`, with the location
    `$['name']`.
11. `prs_020_02_duplicate_key_after_an_escape`: `{"name":1,"\u006eame":2}` gives `duplicate key`.
12. `duplicate_key_in_a_large_object`: an object with 100 distinct names and then a repeat of the
    first name gives `duplicate key`. The test covers the hash-set path of decision 5 item 7.
13. `same_key_in_two_objects_reads`: `[{"a":1},{"a":2}]` and `{"a":1,"A":2}` read.
14. `prs_023_01_lone_high_surrogate`: `"\ud800"`, `"\ud800x"`, `"\ud800\u0041"` and
    `"\ud800\ud800"` each give `lone surrogate escape`.
15. `prs_023_02_lone_low_surrogate`: `"\udc00"` and `"a\udc00"` each give `lone surrogate escape`.
16. `prs_023_03_surrogate_pair`: `"\ud83d\ude00"` and `"\uD83D\uDE00"` each give the one character
    U+1F600.
17. `depth_at_the_limit_reads`: 128 nested arrays read, and 64 levels of `{"a":[` read.
18. `prs_010_02_depth_over_the_limit`: 129 nested arrays give a parse error with `limit()`
    `Some("max-depth")` and `category()` `Category::Parse`.
19. `other_errors_carry_no_limit`: each error of tests 4 to 15 has `limit()` `None`.
20. `message_gives_offset_and_location`: `{"a":[1,tru]}` gives the message
    `unexpected character: byte 8, location $['a'][1]`. The input `tru` gives
    `unexpected end of input: byte 3, location $`.

`tests.rs`:

1. `corpus_documents_read`: each of the documents `catalog.json`, `profile.json`,
   `component-definition.json`, `system-security-plan.json`, `assessment-plan.json`,
   `assessment-results.json`, `plan-of-action-and-milestones.json` and `mapping-collection.json`
   of `documents/valid/` reads.
2. `corpus_invalid_documents_fail`: `duplicate-key.json` and `duplicate-key-escaped.json` give
   `duplicate key`. `lone-high-surrogate.json` and `lone-low-surrogate.json` give
   `lone surrogate escape`. `not-json.json` gives `unexpected end of input`. `invalid-utf8.json`
   gives `input is not valid UTF-8`.
3. `corpus_surrogate_pair_reads`: the `title` of `surrogate-pair.json` is U+1F600.
4. `deep_input_fails_on_a_small_stack`: on a thread with a 256 KiB stack, an input of 100 000
   `[` gives the depth error.
5. `deepest_tree_visits_and_drops_on_a_small_stack`: the test runs on a thread with a 256 KiB
   stack. The reader reads 128 nested arrays and 64 levels of `{"a":[`. `visit` gives the location
   of each node, and the tree drops.
6. `visit_gives_each_location_in_document_order`: `{"a":[1,{"b":null}]}` gives `$`, `$['a']`,
   `$['a'][0]`, `$['a'][1]` and `$['a'][1]['b']`, in this order.
7. `limits_md_lists_each_limit`: `docs/limits.md` holds the line prefix
   `` | `max-depth` | 128 | ``, made from `MAX_DEPTH_LIMIT` and `MAX_DEPTH`.
8. `read_time_grows_linearly`: the benchmark of decision 11.

Reason for the 256 KiB stack: the measurement of decision 6 item 3 shows two facts. The tree of
the maximum depth needs less than 64 KiB, and a tree of depth 2000 overflows 256 KiB. A missing
limit then fails the test by a stack overflow.

### 11. The benchmark

`read_time_grows_linearly` in `tests.rs` has
`#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored read_time_grows_linearly --nocapture"]`.

1. It reads the eight documents of test 1 from the archive. For each size of 10, 25 and 50 MiB,
   it builds two inputs. The first input ("documents") is one JSON array of the documents. The
   array repeats the documents in a fixed order until it has the size or more. The second input
   ("one object") is one object with the members `"k0":0`, `"k1":0` and so on, as many as fit in
   the size. Each object of the first input has few members, so only the second input uses the
   hash-set branch of decision 5 item 7 at a large size, and detects a quadratic duplicate check.
2. It reads each input three times and keeps the shortest time. It prints the name of the input,
   the size, the time and the MiB per second of each input.
3. For each of the two kinds of input, it fails when the time for each byte at 50 MiB is 2.0
   times the time for each byte at 10 MiB or more. Reason: linear time gives a ratio near 1.0, and quadratic time gives 5.0 for these
   sizes. The limit 2.0 separates the two with room for noise.
4. The test is a unit test and not a `cargo bench` target, because the reader is crate-private.
   A unit test also needs no dependency.
5. The 50 MiB inputs also show PRS-010.04 for the reader: it reads with no limit error.

### 12. Documentation

1. `docs/limits.md` has a title, one paragraph and one table with the columns Name, Value,
   Measure and Operations. The paragraph states two rules. A limit that the file does not list
   does not exist. Each issue that adds an operation adds it to the Operations column of each
   limit that applies to it. The one row holds `max-depth`, `128` and the measure of decision 6
   item 2. Its Operations cell names the JSON reader of the crate, which each JSON parse operation
   uses, and states that no public operation exists yet.
2. The crate doc comment of `src/lib.rs` and the module doc comment of `src/v1.rs` do not change:
   the module `json` is not public. The module doc comment of `src/v1/json.rs` states the rules
   of the tree, the depth limit and its reason.
3. The layout block of `DEVELOPING.md` gets one line for each new file of the proposal, and the
   section "Build and checks" gets the benchmark command and `mise run fuzz`. A new paragraph states
   that the task `fuzz` needs the nightly toolchain (`rustup toolchain install nightly --profile
   minimal`) and `cargo-fuzz` (`cargo install cargo-fuzz --locked --version 0.13.2`).

### 13. The record

The record and `docs/conformance.md` do not change. PRS-010, PRS-020, PRS-023 and CNS-024 stay
`not-implemented`. Reason: PRS-020 and PRS-023 apply to the parse operation of PRS-001, PRS-010
applies to each parse operation, and CNS-024 applies to the constraint check. None of these
operations exists yet, and SRF-003 gives no entry to a crate-private item.

## Risks / Trade-offs

1. [A real document is deeper than 128] → The parse error names the limit `max-depth`, and a
   later issue can raise `MAX_DEPTH` and the row of `docs/limits.md` together. The test of
   `docs/limits.md` keeps the two equal.
2. [A later phase uses more stack for each level than the prototype] → The limit leaves room. The
   prototype needed less than 64 KiB for depth 128. Each later phase adds its own small-stack test
   at `MAX_DEPTH`.
3. [The benchmark fails on a loaded machine] → It keeps the shortest of three runs, and the limit
   2.0 is well below the quadratic ratio 5.0. The default test run does not run it.
4. [Memory runs out for a very large input] → Rust aborts on an allocation failure. PRS-010.04
   forbids a size limit below 50 MiB, so the binding adds none.
5. [`cargo fuzz` needs nightly] → The task `fuzz` and the fuzz crate are outside the default build
   and CI. The library itself builds on stable and on 1.85.
