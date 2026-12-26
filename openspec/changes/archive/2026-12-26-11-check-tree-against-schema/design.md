# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. The vendored schema `data/schemas/1.2.3/oscal_complete_schema.json` (267764 bytes, draft-07)
   uses the validation keywords `type`, `$ref`, `properties`, `items`, `minItems`, `required`,
   `additionalProperties`, `anyOf`, `allOf`, `enum`, `pattern`, `minimum` and `oneOf`. It also
   holds the annotation keywords `title`, `description`, `$id`, `$schema`, `$comment`, `format` and
   `contentEncoding`, and `definitions` at the root. It nests at most 16 levels of objects and
   arrays.
2. In the vendored schema:
   1. Each `additionalProperties` is `false`. Each `items` is one schema object. Each `enum` holds
      only strings. Each `$ref` is `#/definitions/<name>` and has no validation keyword next to it.
      `oneOf` occurs only at the root, with one branch for each of the eight document types.
   2. The 10 `pattern` keywords are in the definitions `Base64Datatype`, `DateDatatype`,
      `DateTimeWithTimezoneDatatype`, `DecimalDatatype`, `EmailAddressDatatype` (in `allOf/1`),
      `MarkupLineDatatype`, `StringDatatype`, `TokenDatatype`, `URIDatatype` and `UUIDDatatype`.
      `DecimalDatatype` has `type` `number`, so its pattern applies to no value.
   3. The two `minimum` keywords are in `NonNegativeIntegerDatatype` and
      `PositiveIntegerDatatype`, each in an `allOf` with `IntegerDatatype` (`type` `integer`).
   4. Each of the 29 `allOf` keywords applies to a string or a number only.
   5. 41 `anyOf` keywords exist. 13 are the union sites of `names.json`. 27 are open enums of the
      form `$ref` to a string datatype or an `enum`. One, `mappings` of a mapping collection, is
      a `$ref` to an object or an array.
3. `data/manifest/1.2.3/names.json` has 8 `document` entries, each with `body-field` and the site
   `#/oneOf/<n>`, and 13 `union` entries, each with one site and `variants` of `property` and
   `type`. For each union site:
   1. Each branch has only `properties`, `required` and `additionalProperties` `false`.
   2. Each branch defines exactly one of the variant properties.
   3. A property that several branches define has the same schema in each of them.
4. The vendored schema requires none of the five flags of PRS-032. Each flag is a property of
   each branch of one union site: `AssessmentSubject` (`type`), `Parameter` (`id`),
   `MetadataParty` (`uuid`, `type`), `Import` (`href`) and `ModifySetParameter` (`param-id`).
5. `openspec/requirements.json` of the pinned archive (27797 bytes, `format` 1) gives
   `departures` to 26 requirements. Among them: PRS-007 `D-020`, PRS-016 `D-017`, PRS-017
   `D-008`, PRS-018 `D-013` and `D-017`, PRS-019 `D-012`, PRS-028 `D-012` and `D-029`, PRS-032
   `D-030`, PRS-033 `D-031`. PRS-030.03 states a premise in which PRS-018 has no `departures`, so
   its test needs an index other than the vendored one.
6. `v1::datatype::check` decides the six datatypes of issue #9. Its `Fault` names each rule that
   rejects the value. `Rule::VendoredPattern` tells that the vendored pattern rejects the value,
   and `Rule::requirement` gives the requirement of each other rule. `v1::pattern::Pattern`
   compiles a schema pattern as PRS-007 reads it.
7. `v1::json::read` gives a tree with at most `MAX_DEPTH` (128) open arrays and objects at one
   point. `Location` renders the RFC 9535 Normalized Path of a node, and its names borrow from
   the tree.
8. `Error` and `Entry` of `v1::error` have the crate-private constructors `Error::new`,
   `with_entries`, `Entry::new` and `with_departure`. `with_departure` panics for a value that is
   not `D-` and three digits.
9. `src/v1.rs` declares a crate-private module with an `expect(dead_code)` attribute until a
   public operation uses it (rule 3 of the binding notes in `AGENTS.md`). In `src/v1/json.rs`,
   the re-export `pub(crate) use read::read;` has `expect(unused_imports)` for builds that are not
   test or fuzz builds.
10. `xtask::VENDORED` lists the three files that `cargo xtask vendor` writes below `data/`, and
    `tests/pin.rs` compares each with the archive (VER-005). The CI job `lint` checks that the
    package list holds each of them.
11. `src/lib.rs` has `#![forbid(unsafe_code)]`. The crate `xtask` is a dev-dependency of the
    library and allows `unsafe`.
12. The nine requirements of the issue are `not-implemented` in `openspec/traceability.json`. The
    badge is `0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`.
13. The public parse operations are the scope of #13. Its corpus run covers the corpus cases of
    these requirements.

## Goals / Non-Goals

**Goals:**

1. One crate-private function decides whether a tree conforms to the vendored schema with the
   contract rules, and gives the structured entries and their departures. The parse operations of
   #13 call it and add no rule of their own.
2. The walk takes time and memory linear in the size of the tree, and its recursion depth is the
   depth of the tree.
3. A pin move that changes a schema form that the walk relies on fails the compile of the schema
   in the tests, and does not give wrong entries.

**Non-Goals:**

1. A public operation, the typed model (#10, #12) and the corpus cases (#13).
2. Element validation against a named element type (#19).
3. The version rules of PRS-025 to PRS-027 and the constraint manifest (#13, #17).

## Decisions

### Decision 1: The module and its items

The new module is `src/v1/schema.rs` with the private submodules `compile`, `check`, `departure`
and `number` in `src/v1/schema/`, and `#[cfg(test)] mod tests;` in `src/v1/schema/tests.rs`. Each
item is `pub(crate)` or private. The items of `schema.rs`:

1. `struct Schema`: the compiled schema (decision 3). `fn compile(schema: &Value, names: &Value,
   flags: &[(&str, &[&str])]) -> Result<Schema, CompileError>` and `fn check(&self, tree: &Value,
   departures: &Departures) -> Result<&DocumentType, Error>` (decision 4).
2. `struct DocumentType { name: String, body_field: String }` with the accessors `name` (for
   example `CatalogDocument`) and `body_field` (for example `catalog`).
3. `struct CompileError { pointer: String, reason: String }`. Its `Display` writes
   `<reason> at <pointer>`.
4. `struct Departures` of `departure.rs`, re-exported with `pub(crate) use`, and its error type
   `IndexError` (decision 8).
5. `const NO_DOCUMENT_TYPE: &str = "the input names no OSCAL document type"`.
6. `const REQUIRED_FLAGS: [(&str, &[&str]); 5]`: `("AssessmentSubject", &["type"])`,
   `("Parameter", &["id"])`, `("MetadataParty", &["uuid", "type"])`, `("Import", &["href"])` and
   `("ModifySetParameter", &["param-id"])` (decision 7).
7. `fn vendored() -> &'static Schema` and `Departures::vendored() -> &'static Departures`
   (decision 2).
8. `fn check(tree: &Value) -> Result<&'static DocumentType, Error>`, which calls
   `vendored().check(tree, Departures::vendored())`. The parse operations of #13 call this
   function.

`src/v1.rs` declares the module like `pattern`:

```rust
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the parse operations of later issues check the tree against the schema"
    )
)]
pub(crate) mod schema;
```

The fuzz build does not reach `schema`, so the attribute stays fulfilled there too. `schema.rs`
calls `json::read` for the vendored files. This uses the re-export `read` in each build, so the
change removes its `cfg_attr(..., expect(unused_imports, ...))` attribute from `src/v1/json.rs`.
Otherwise `-D warnings` fails on the unfulfilled expectation. The `expect(dead_code)` attributes
of `json`, `datatype`, `pattern` and `error.rs` stay fulfilled, because `schema` is dead code in
a non-test build. In a test build each item has a test use (decision 13).

Alternative: a JSON Schema crate such as `jsonschema`. Rejected: it gives its own error count
and locations, it knows no union selection and no departure, and it is a large new dependency
(see `proposal.md`, Why).

### Decision 2: The source of the data

`schema.rs` reads the vendored copies with `include_bytes!` from the paths
`../../data/schemas/1.2.3/oscal_complete_schema.json`, `../../data/manifest/1.2.3/names.json` and
`../../data/openspec/requirements.json`, into three private constants that `departure.rs` can
read through `super`. `vendored()` is a `static std::sync::LazyLock<Schema>`
that reads the two files with `json::read` and calls `Schema::compile` with `REQUIRED_FLAGS`.
`Departures::vendored()` is a `LazyLock<Departures>` that reads `requirements.json` and calls
`Departures::from_index`. A failure panics with `the vendored schema compiles: <error>` or `the
vendored requirement index reads: <error>`. A failure is a defect of the binding or of the pin,
not an input failure, and each test of the vendored schema finds it.

`xtask::VENDORED` becomes `[&str; 4]` with `openspec/requirements.json` as the fourth path.
`cargo xtask vendor` writes `data/openspec/requirements.json`, and `tests/pin.rs` compares it
with the archive with no code change. This is the byte test of the scaffold issue. In
`xtask/src/lib.rs`, the test helper `archive_bytes` iterates `VERSION` and each path of
`VENDORED`, and the doc comments of `archive_bytes` and `mismatches` say "the vendored files" and
"the copies" in place of "three". The CI job `lint` checks `data/openspec/requirements.json` in
the package list as well.

Alternatives:

1. Generate Rust code from the schema in `build.rs`. Rejected: a build script adds a build-time
   step and a second copy of the data in generated form. The compile of decision 3 runs once and
   takes milliseconds.
2. Read the index from the archive at run time. Rejected: the crate gets no archive at run time.

`LazyLock` is stable since Rust 1.80, below the MSRV 1.85.

### Decision 3: The compiled schema (`compile.rs`)

`Schema::compile` walks the schema value once and builds an arena `Vec<Node>`, indexed by a
`NodeId(u32)`. Each schema object gets one node, keyed by its JSON pointer. The pointer is built
from the raw member names with the RFC 6901 escapes `~0` and `~1`, so it equals the `sites` of
`names.json`. A node holds:

1. `pointer: String` and `definition: Option<String>`, the name of the nearest definition that
   holds the node. Messages use it to name a pattern.
2. `types`: the set of `type` names, or each type when `type` is absent. `type` must be one of
   `object`, `array`, `string`, `number`, `integer`, `boolean` and `null`.
3. `target: Option<NodeId>` for `$ref`. A target must be a member of `definitions`.
4. `properties: HashMap<String, NodeId>` with the property index of each name, `required:
   Vec<String>` and `closed: bool` for `additionalProperties` `false`.
5. `items: Option<NodeId>` and `min_items: Option<usize>`.
6. `any_of`, `all_of` and `one_of`: `Vec<NodeId>`.
7. `enumeration: Option<Vec<String>>`, `pattern: Option<Pattern>` and `minimum: Option<String>`,
   the number text of `minimum`.
8. `datatype: Option<Datatype>` for a definition that `Datatype::from_definition` names. Such a
   node keeps only `type`. The compile does not compile its `pattern` or its `allOf`, because
   `datatype::check` applies them (decision 3 of #9). For `DateDatatype` and
   `DateTimeWithTimezoneDatatype` it keeps the compiled `pattern` as `vendored_pattern`
   (decision 8). Its `types` and `admits` are `{string}` whatever `type` the definition holds, so
   `EmailAddressDatatype`, which has no top-level `type` and holds it in an `allOf` item, admits
   no object and no array. The walk then never sends an object or an array to the structure
   branch at a datatype node, and the verdict reports it as a `type` fault.
9. `admits`: the set of JSON types that the node can accept. It is `types`, intersected with the
   `admits` of the target, of each `allOf` item and with `string` for an `enum`, and intersected
   with the union of the `admits` of the `anyOf` branches.
10. `union: Option<Union>` for a union site, and `dispatch: [Option<NodeId>; 2]` for each other
    `anyOf`: the one branch that admits an object, and the one branch that admits an array.
11. `flags: Vec<String>`: the members of `REQUIRED_FLAGS` for the union of the node.

A `Union` holds the `name` of `names.json`, the merged `properties` (each name of each branch, to
the node of the first branch that defines it), and one `Branch { variant, required, properties }`
for each branch. `Schema` also holds `documents: Vec<(DocumentType, NodeId)>`, in `oneOf` order.

The compile returns a `CompileError` with the pointer and a reason for each of these cases. Each
case is a form that the walk does not handle:

1. A member of a schema object that is not one of the 13 validation keywords or the 7 annotation
   keywords of context item 1, or `definitions` at the root. `format` and `contentEncoding` are
   annotations (PRS-016).
2. A value of a keyword with another JSON type than draft-07 gives it, an `additionalProperties`
   other than `false`, an `enum` item that is not a string, a `$ref` that is not
   `#/definitions/<name>` of an existing definition, or a `$ref` with a validation keyword next
   to it.
3. A `pattern` that `Pattern::new(Dialect::Schema, ...)` rejects.
4. A `oneOf` that is not at the root, or a root branch that is not `properties` with `$schema` and
   one body field of a `document` entry, `required` with that body field and `closed`.
5. An `anyOf` at a union site whose branches break context item 3, or whose variants do not map
   one to one to the branches.
6. An `anyOf` that is not at a union site and that has two branches that admit an object, or two
   that admit an array.
7. An `allOf` item that admits an object or an array.
8. A cycle of `$ref`, `allOf`, `anyOf` and `oneOf` edges. An edge through `properties` or
   `items` moves to a child node of the tree, so a cycle through it is a recursive type and is
   allowed.
9. A name of `flags` that is not a union of `names.json`, or a flag that is not a property of
   each branch of its union or that a branch requires.
10. A `names.json` without `types`, or a `document` or `union` entry without the members that this
    decision reads.

Alternative: a general evaluator that tries each branch of each `anyOf`. Rejected: a tree of
nested unions with no selection evaluates a subtree once for each branch at each level, so the
time is exponential in the depth. The checks of items 5 to 8 let the walk evaluate each node of
the tree against one schema node.

### Decision 4: The walk (`check.rs`)

`Schema::check` runs one recursive walk. The walk state holds the `Location`, the list of
pending entries and the counter `vendored_rejections` (decision 8). The root step follows
decision 6. Each other step is `node(value, schema)`:

1. Follow `target` until a node has no `$ref`. The compile proves that the chain ends.
2. When the value is an object or an array and `admits` holds its type, check its structure:
   1. A union site: decision 5.
   2. Another node with `anyOf`: walk the branch of `dispatch` for the type, with the same
      location.
   3. An object: one pass over the members marks each property index that is present. Then add
      a fault for each absent name of `required`, in `required` order, and, when the node is
      closed, a fault for each member that `properties` does not hold, in document order. Then
      walk each member that `properties` holds, in document order, with its name pushed on the
      location.
   4. An array: add a fault when the array has fewer items than `min_items`. Then walk each item
      with its index pushed on the location.
3. Otherwise compute the verdict of the value (decision 5) and add one fault at the location when
   the contract rejects the value.

The walk does not visit the members of an unknown member. One step makes one frame of
recursion for each level of the tree. The verdict of a value recurses only through the schema,
whose same-node edges have no cycle.

Faults of one object come before the faults of its children. Inside the faults of one object, the
order is: absent required members, absent flags, unknown members, the union fault. So the entries
are in document order of their nodes, with the parent first.

### Decision 5: The faults of a value and of a union

**The verdict of a value.** `verdict(value, schema)` gives `contract: bool`, `vendored: bool`,
`rules` (the `datatype::Rule` bits of the contract rules that reject the value) and `reasons`. It
applies each keyword that applies to the type of the value, as draft-07 states:

1. A `datatype` node: a value that is not a string fails `type`. For a string,
   `datatype::check` decides `contract`. A fault gives `vendored` as `!rejects(VendoredPattern)`,
   its other rules as `rules`, and its `Display` text as the reason. `Ok` gives `vendored` true,
   except for the two date datatypes, where `vendored_pattern` decides.
2. `type`, `enum`, `pattern` (strings only) and `minimum` (numbers only): a failure sets
   `contract` and `vendored` to false.
3. `allOf`: the conjunction of the verdicts of the items, with the union of their rules and their
   reasons.
4. `anyOf`: `contract` is true when the verdict of one branch has `contract` true, and `vendored`
   is true when one branch has `vendored` true. `rules` is the union of the rules of the
   branches. The reason is `the value matches no alternative: ` and the reasons of each branch,
   joined by ` or `.

So a value with several failing keywords gives one fault (PRS-021, item 1). The reasons of one
verdict are joined by `, and `. The reasons:

| Keyword | Reason |
|---|---|
| `type` | `the value is not of type <types>`, the names joined by ` or ` in the order of item 2 of decision 3 |
| `enum` | `the value is not one of <values>`, each value in Rust `{:?}` form, joined by `, ` |
| `pattern` | `the value does not match the pattern of <definition>` |
| `minimum` | `the value is less than <minimum>` |

**A union site.** The walk checks the type `object`, marks the members, and finds the branches
whose variant property is a member.

1. Exactly one branch: the object selects it (PRS-014, item 1). The faults are the absent names of
   its `required` and the members that its `properties` does not hold.
2. No branch or several branches: the object selects no branch (PRS-014, item 2). The faults are:
   1. Each name that some branch requires and that is absent. A name is listed once, in the
      order of the first branch that requires it, also when several branches require it.
   2. Each member that no branch defines.
   3. One union fault `the object matches no branch of the union <name>` when no branch accepts
      the object. A branch accepts it when its `properties` holds each member of the object that
      some branch defines. An absent required name is a fault of item 1 and does not decide the
      union fault, so an object with no member, or with only members that every branch defines,
      gets no union fault.
3. In each case: a fault for each absent flag (decision 7), and the walk of each member that the
   merged `properties` holds.

Reason: a member that several branches define has one schema (context item 3). So the faults
inside a member are the same in each branch, and they are faults of the value (PRS-021, item 1),
not of a branch. Only the member set of the object depends on the branch. With no selection, the
union fault is one fault of the object (PRS-021, item 4). This gives no branch failure for a group
that conforms to both branches (PRS-014.02). It also gives one entry at a party without `uuid`
that holds no variant property (PRS-032.01).

### Decision 6: The document type (PRS-013)

1. A tree that is not an object, or an object with no member whose name is a body field of
   `documents`, gives `Error::new(Category::Parse, NO_DOCUMENT_TYPE)` with no entry.
2. An object with exactly one such member walks the root as the object of the `oneOf` branch of
   that document type, at the location `$`. A member other than `$schema` and the body field is
   an unknown member at `$`. On no fault, `check` returns the `DocumentType`.
3. An object with two or more such members gives one fault at `$`:
   `the object names more than one OSCAL document type: <names>`, each name in `{:?}` form in
   document order, joined by `, `. The walk checks no member.

Reason for item 3: PRS-013 states no rule for two root keys. PRS-006 requires an entry for each
failure, so an error with no entry is wrong. No document type is selected, so the faults of a
document type do not apply. PRS-021, item 4 then gives one fault of the root node.

### Decision 7: The required flags (PRS-032)

At a union site with `flags`, the walk adds the fault `the object has no member <name:?>` for each
absent flag, in the order of `REQUIRED_FLAGS`, whichever branch the object selects. The fault has
no vendored keyword, so it does not count as a vendored rejection. The merged `properties` hold
each flag, so a present flag is walked as each other member. Compile case 9 proves that no branch
requires a flag, so an absent flag never gives two faults.

Alternative: add the flags to the `required` of each branch. Rejected: the fault then counts as a
vendored rejection, and the walk cannot give the departure of PRS-030.

### Decision 8: The departures (PRS-030, ERR-017)

**The index (`departure.rs`).** `Departures::from_index(index: &Value) -> Result<Departures,
IndexError>` reads a value of the form of `openspec/requirements.json`. The rules:

1. Required: the member `format` is the number `1`, and the member `requirements` is an array.
2. Each item is an object with the string member `id`. No two items have the same `id`.
3. Optional: the member `departures` is an array of strings, each `D-` and three ASCII digits.
4. Each other member is ignored.

A failure gives `IndexError { reason: String }` with the item index in the reason, and builds no
index. `fn first(&self, requirements: &[&str]) -> Option<&str>` gives the smallest departure in
byte order of the union of the `departures` of the named requirements, or `None`. Each departure
has three digits, so byte order is `id` order. An unknown requirement adds nothing.

**The vendored verdict.** PRS-030 compares with the vendored schema as NIST writes it, without
`format` and with each pattern read as PRS-007 states. The walk counts each vendored rejection
in `vendored_rejections`: each absent required member, unknown member, union fault, `minItems`
fault and root fault of decision 6, item 3, and each verdict with `vendored` false, also when
`contract` is true. Example: `1904-02-29` is valid, but the vendored pattern
rejects it.

**The departure of an entry.**

1. A value fault with `vendored` true gets `departures.first` of the `Rule::requirement` of its
   `rules`.
2. A flag fault gets `departures.first(&["PRS-032"])` when `vendored_rejections` did not change
   from the start of its object to the end of the walk of its children. The vendored schema
   then accepts the object and each node below it.
3. Each other fault gets no departure (ERR-017.01).

PRS-007 gets no entry departure: the vendored verdict reads each pattern as PRS-007 states, so
PRS-007 rejects no value that the vendored verdict accepts. PRS-016 rejects no value.

Item 2 reads "accepts the value" of PRS-030 as the acceptance of the object with its subtree.
Source: the text of PRS-030, and the rule of `AGENTS.md` that this binding follows the contract
text and does not work around it. A party with no `uuid` and an unknown member gives two entries
with no departure.

### Decision 9: The entries and the error

1. The walk keeps each pending entry as `(location: String, message: String, departure:
   Option<&str>)`. It renders the location with `Location`'s `Display` only for a fault.
2. No fault: `check` returns `Ok(&DocumentType)`.
3. One fault or more: `Error::new(Category::Parse, message).with_entries(entries)`, with each
   entry from `Entry::new(location, message)` and `with_departure` when it has one. The message
   is `the input does not conform to the OSCAL 1.2.3 schema: <n> fault` for one fault and
   `... <n> faults` for more. The release text comes from `OSCAL_RELEASE`.
4. The messages of the other faults: `the object has no member <name:?>` for an absent required
   member or flag, `the object holds the member <name:?>, which the schema does not define` for
   an unknown member, and `the array has <n> items, and the schema requires at least <min>` for
   `minItems`.

### Decision 10: The number keywords (`number.rs`)

`fn is_integer(text: &str) -> bool` and `fn compare(a: &str, b: &str) -> Ordering` read the text
of a JSON number. They split the sign, the digits without leading and trailing zeros, and a
decimal exponent. The exponent is parsed with saturating `i64` arithmetic.

1. `is_integer`: zero, or an exponent of 0 or more after the trailing zeros move into it. So
   `1.0` and `1e2` are integers, and `1.5` and `15e-1` are not. Source: draft-07 Validation,
   section 6.1.1 ("integer" matches any number with a zero fractional part).
2. `compare`: zero (with any sign) is equal to zero. Else the sign, then the magnitude (digit count
   plus exponent), then the digit texts in byte order. No floating point is used.

A saturated exponent is above 2^62 in size. The only schema minimums are 0 and 1, so a value with
such an exponent compares correctly.

### Decision 11: The entry limit (PRS-012)

The binding has no entry limit. A parse error carries each entry, and it never states that its
list is incomplete. `docs/limits.md` gets no row and gets one sentence that states this, because
the issue asks the change to document the choice. Reason: the walk is linear, so the entries are
at most linear in the input. PRS-012 allows a full list. A limit would add a documented limit and
an incomplete-list path with no benefit that the issue states. Tenet: the smallest durable change.

### Decision 12: Time, memory and recursion

1. Time: each node of the tree is walked once against one schema node. A member lookup is one
   `HashMap` lookup. The presence marks of an object cost its member count plus its property
   count. A verdict costs the schema nodes of one value and one match of each pattern, which the
   `regex` crate gives in linear time.
2. Memory: the walk allocates the `Location` (at most 128 steps), one presence vector for each
   open object, and the pending entries. With one fault, the memory of the walk does not grow
   with the input.
3. Recursion: one frame for each level of the tree, so at most 128 frames below the root.

### Decision 13: Tests

No test cites PRS-004, PRS-006, PRS-012, PRS-013, PRS-014, PRS-021, PRS-022, PRS-030 or PRS-032,
or a scenario of them, in a test name or in a `/// spec:` line. Each scenario describes a parse,
and the parse operation of #13 does not exist yet. Source: decision 10 of the change of #8 and
decision 8 of the change of #9. No test name holds a token of two to five lowercase letters that
is a prefix of the index, followed by three digits.

The trees are JSON text read with `json::read`. A test helper builds a minimal valid catalog,
profile or assessment plan with the uuid `74c8ba1e-5cd4-4ad1-bbfd-fc078a8c2dd9` and the metadata
`{"title": "T", "last-modified": "2026-01-01T00:00:00Z", "version": "1", "oscal-version":
"1.2.3"}`. The tests of the walk use `Departures::vendored()` unless they name another index. A
synthetic index is built with `Departures::from_index`.

Inline tests of `number.rs`:

1. `integer_test_follows_the_fraction_digits`: `0`, `-0`, `1`, `1.0`, `1e2`, `1.50e1` and `100e-2`
   are integers. `1.5`, `15e-1`, `0.1` and `1e-1` are not.
2. `comparison_is_exact_for_each_number_form`: `0` equals `-0` and `0.0e5`. `1e1` equals `10`.
   `0.99` is less than `1`. `-1` is less than `0`. `-2` is less than `-1.5`. `12` is less than
   `12.0001`.
3. `huge_exponents_saturate_and_keep_the_order`: `1e99999999999999999999` is greater than `1`,
   `1e-99999999999999999999` is less than `1` and greater than `0`, and both texts give no panic.

Inline tests of `departure.rs`:

4. `first_departure_in_id_order_of_the_union`: an index with `A` `["D-903", "D-904"]` and `B`
   `["D-901"]` gives `D-901` for `["A", "B"]`, `D-903` for `["A"]`, and `None` for `[]` and for
   `["C"]`.
5. `requirement_without_departures_gives_none`: an item with no `departures` gives `None`.
6. `malformed_index_is_an_error`: `format` 2, a departure `X-001`, a departure `D-1`, two items
   with one `id`, and `departures` that is a string each give an `IndexError`.

Inline tests of `compile.rs`, with small schemas and a `names.json` with one `document` entry:

7. `unknown_keyword_is_a_compile_error`: a schema with `uniqueItems` gives a `CompileError` with
   its pointer.
8. `reference_to_a_missing_definition_is_a_compile_error`.
9. `cycle_of_references_is_a_compile_error`: two definitions whose `$ref` names each other.

`src/v1/schema/tests.rs`, scenario vectors:

10. `root_key_selects_the_type_and_one_fault_gives_one_entry`: an rlink with `media_type` gives one
    entry at `$['catalog']['back-matter']['resources'][0]['rlinks'][0]` (PRS-013.01).
11. `input_without_a_root_key_names_no_document_type`: `{"not-an-oscal-document": {}}`, `{}`, `[]`
    and `"x"` each give the message `NO_DOCUMENT_TYPE`, category `Parse` and no entry
    (PRS-013.02).
12. `distinguishing_property_selects_the_parameter_branch`: the parameter `{"id": "p1", "select":
    {"how-many": "seven", "choice": ["a"]}}` gives one entry at
    `$['catalog']['params'][0]['select']['how-many']` (PRS-014.01).
13. `group_without_a_distinguishing_property_conforms`: the group `{"title": "G"}` gives `Ok` with
    the body field `catalog` (PRS-014.02).
14. `rejected_value_fails_at_the_value`: `last-modified` `2026-01-01T00:00:00z` gives one entry at
    `$['catalog']['metadata']['last-modified']` (PRS-021.01).
15. `undefined_member_fails_at_its_object`: a catalog member `undefined-member` gives one entry at
    `$['catalog']` with no departure (PRS-021.02).
16. `absent_required_member_fails_at_its_object`: metadata with no `title` gives one entry at
    `$['catalog']['metadata']` (PRS-021.03).
17. `value_that_fails_two_keywords_is_one_fault`: `last-modified` `2024-01-02T03:04:05` gives one
    entry (PRS-021.04).
18. `two_faults_of_one_object_give_two_entries`: metadata with no `title` and no `version` gives two
    entries at `$['catalog']['metadata']` (PRS-022.01).
19. `two_digit_year_carries_the_first_departure`: `19-02-29T00:00:00Z` gives `D-012`
    (PRS-030.01).
20. `reference_with_a_space_carries_its_departure`: the rlink `href` `a b` gives `D-008`
    (PRS-030.02).
21. `requirement_without_departures_gives_no_departure`: a party with a `uuid`, the `type`
    `person` and the email `a@b`, U+0001, `.org` gives no departure with an index in which
    `PRS-018` has no `departures`, and `D-013` with the vendored index (PRS-030.03).
22. `value_that_the_vendored_schema_rejects_has_no_departure`: `1997-02-29T00:00:00Z` gives one
    entry with no departure (PRS-030.04).
23. `three_faults_of_one_catalog`: the faults of PRS-030.05 give three entries, at `$['catalog']`
    with no departure, at the `last-modified` with `D-012` and at
    `$['catalog']['metadata']['links'][0]['href']` with `D-008`.
24. `first_departure_of_two_requirements`: an index with `PRS-019` `["D-902"]` and `PRS-028`
    `["D-901"]` gives `D-901` (PRS-030.06).
25. `first_departure_of_a_requirement_with_two`: `PRS-019` `["D-903", "D-904"]` and `PRS-028`
    `["D-905"]` give `D-903` (PRS-030.07).
26. `carriage_return_has_no_departure`: the metadata `version` `a`, U+000D, `b` gives one entry
    with no departure (PRS-030.08).
27. `party_without_uuid`: `{"type": "person"}` gives one entry at
    `$['catalog']['metadata']['parties'][0]` with `D-030` (PRS-032.01).
28. `party_without_type`: a party with a `uuid` and no `type` gives the same (PRS-032.02).
29. `parameter_without_id`: the parameter `{"label": "L"}` of a control gives one entry at
    `$['catalog']['controls'][0]['params'][0]` with `D-030` (PRS-032.03).
30. `import_without_href`: the import `{"include-all": {}}` gives one entry at
    `$['profile']['imports'][0]` with `D-030` (PRS-032.04).
31. `set_parameter_without_param_id`: the item `{"values": ["x"]}` gives one entry at
    `$['profile']['modify']['set-parameters'][0]` with `D-030` (PRS-032.05).
32. `assessment_subject_without_type`: the subject `{"include-all": {}}` gives one entry at
    `$['assessment-plan']['assessment-subjects'][0]` with `D-030` (PRS-032.06).

Behavior tests:

33. `two_root_keys_give_one_fault_at_the_root`: a catalog and a profile in one object give one
    entry at `$` that names `"catalog", "profile"`.
34. `two_distinguishing_properties_fail_at_the_object`: the parameter `{"id": "p1", "select":
    {"choice": ["a"]}, "values": ["v"]}` gives one entry at `$['catalog']['params'][0]` that names
    the union `Parameter`.
35. `union_without_a_selection_reports_member_faults`: the party `{"uuid": "x", "type": "person"}`
    gives one entry at `$['catalog']['metadata']['parties'][0]['uuid']`.
36. `flag_of_an_object_that_the_vendored_schema_rejects_has_no_departure`: the party `{"type":
    "person", "undefined-member": 1}` gives two entries at the party, each with no departure.
37. `corrected_leap_day_conforms`: `last-modified` `1904-02-29T00:00:00Z` gives `Ok`.
38. `wrong_type_is_one_fault_at_the_node`: `"metadata": "x"` gives one entry at
    `$['catalog']['metadata']` with the message `the value is not of type object`.
39. `numbers_follow_the_integer_and_minimum_keywords`: a small schema with the `allOf` of
    `{"type": "integer"}` and `{"type": "number", "minimum": 1}`. `1`, `1.0` and `1e0` conform.
    `0` gives `the value is less than 1`. `1.5`, `"1"` and `true` each give one entry.
40. `error_message_counts_the_faults`: one fault gives `...: 1 fault` and two faults give `...: 2
    faults`, with `limit()` `None` and `entries_incomplete()` false.

Archive and data tests:

41. `vendored_schema_has_the_document_types_of_names_json`: `vendored()` holds 8 document types,
    with the `body-field` and the `name` of each `document` entry of `names.json`. No archive is
    needed.
42. `valid_corpus_documents_conform`: the 8 documents `corpus/1.2.3/documents/valid/<type>.json`
    of the eight body fields, and `group-without-distinguishing-property.json`, each give `Ok` with
    their body field. This test needs the archive.
43. `vendored_index_gives_the_departures`: `Departures::vendored()` gives `D-012` for
    `["PRS-019", "PRS-028"]`, `D-030` for `["PRS-032"]` and `None` for `["PRS-008"]`.
44. `deepest_catalog_checks_on_a_small_stack`: in a thread with a stack of 256 KiB, a catalog with
    one control that nests 62 parts, so the innermost part is at depth `MAX_DEPTH`, reads and
    gives `Ok`. The test calls `vendored()` and `Departures::vendored()` before it starts the
    thread.

45. `non_string_at_a_datatype_is_one_fault`: `email-addresses` of a party set to `[{}]` and to
    `[[]]`, and `{}` as the `value` of the `base64` member of a resource (a `Base64Datatype`
    field), each give one entry at the value with the message `the value is not of type string`.
46. `union_fault_counts_for_merge`: the merge `{"combine": {}}` gives three entries at the merge,
    for the absent names `flat`, `as-is` and `custom` in that order, and no union fault. The
    merge `{}` gives the same three entries.
47. `absent_name_required_by_two_branches_is_one_fault`: the group `{}` of a catalog gives one
    entry at the group, for the absent member `title`.
48. `two_variant_properties_give_a_name_fault_and_a_union_fault`: the task timing with `on-date`
    and `at-frequency`, each with a valid value, gives two entries at the timing: the absent name
    `within-date-range`, then the union fault that names `TaskTiming`.

The module `v1::schema` has 48 tests that run by default: 3 in `number::tests`, 3 in
`departure::tests`, 3 in `compile::tests` and 39 in `tests`, plus the ignored benchmark of
decision 14 in `tests`. Only test 42 and the benchmark need the archive.

### Decision 14: The benchmark and the counting allocator

1. `xtask/src/alloc.rs` adds `pub struct Counting`, a `GlobalAlloc` that forwards to
   `std::alloc::System`. It keeps the live bytes and the peak live bytes in two `AtomicUsize`
   statics and gives `pub fn live() -> usize`, `pub fn peak() -> usize` and
   `pub fn reset_peak()`, which sets the peak to the live bytes. Each `unsafe` block has a
   `// SAFETY:` comment. `xtask/src/lib.rs` declares `pub mod alloc;`. The inline test
   `counting_tracks_live_and_peak_bytes` calls `alloc` and `dealloc` of `Counting` directly and
   checks both values.
2. `src/v1/schema/tests.rs` declares `#[global_allocator] static ALLOCATOR: xtask::alloc::Counting
   = xtask::alloc::Counting;` for the test build of the library.
3. The ignored test `check_time_and_memory_grow_linearly`, with
   `#[ignore = "benchmark: cargo test --release -p oscal-bindings --lib -- --ignored check_time_and_memory_grow_linearly --nocapture --test-threads=1"]`:
   1. For 10, 25 and 50 MiB, it builds a catalog of at least that size: the uuid and metadata of
      decision 13, and the controls `{"id": "c<k>", "title": "Control <k>", "props": [{"name":
      "label", "value": "<k>"}], "parts": [{"id": "c<k>_smt", "name": "statement", "prose":
      "Statement <k>."}]}`. The last control also holds `"undefined-member": true`.
   2. It reads the tree, then checks it three times. Before each check it calls `reset_peak` and
      reads `live()`. After the check it records the time and `peak()` minus that live value.
   3. Each check gives one entry at `$['catalog']['controls'][<last>]`.
   4. It prints the size, the best time and the peak bytes of each size. It fails when the time
      or the peak bytes for each input byte at 50 MiB is 2.0 times the value at 10 MiB or more.

Reason for the allocator in `xtask`: the library forbids `unsafe`, and a `GlobalAlloc` needs it.
`xtask` is the crate that the tests share, so no new dependency is needed. Each lib test then
allocates through `Counting`, which adds two atomic operations to each allocation. The benchmark
runs with `--test-threads=1`, so no other test changes the counts.

### Decision 15: Error handling and input rules

| Operation | Failure | Kind | Caller gets |
|---|---|---|---|
| `Schema::compile` | a case of decision 3 | recoverable | `Err(CompileError)` |
| `vendored()` | compile error of the vendored copy | fatal, binding defect | panic with the message of decision 2 |
| `Departures::from_index` | a rule of decision 8 | recoverable | `Err(IndexError)` |
| `Departures::vendored()` | error of the vendored copy | fatal, binding defect | panic with the message of decision 2 |
| `check` | the tree fails the schema | recoverable | `Err(Error)` of category `Parse` |

The input of `check` is a tree from `json::read`, so it has at most `MAX_DEPTH` levels. The check
applies no limit of its own (decision 11). The module logs nothing, because the crate has no
logging. `with_departure` cannot panic, because `from_index` accepts only `D-` and three digits.

Owners of the invariants:

1. One fault for each rejected value, and the location of each fault: `check.rs`, because the
   walk is the only place that knows the node.
2. The forms of the schema that the walk relies on: `compile.rs`. It rejects each other form, so a
   pin move fails at compile time and not as wrong entries.
3. A departure only when the vendored verdict accepts: `check.rs`. Well-formed departure ids:
   `departure.rs`.
4. The vendored copies are the archive files: `tests/pin.rs`.

### Decision 16: Documentation

1. `DEVELOPING.md`:
   1. The layout block gets these lines after the lines of `src/v1/datatype`:
      `src/v1/schema.rs` (the schema check, the vendored data and the required flags),
      `src/v1/schema/compile.rs` (the compiler of the schema and of names.json, and its unit
      tests), `src/v1/schema/check.rs` (the walk of the tree, the faults and their entries),
      `src/v1/schema/departure.rs` (the departure index and its unit tests),
      `src/v1/schema/number.rs` (the integer test and the exact comparison of JSON numbers, and
      their unit tests) and `src/v1/schema/tests.rs` (the scenario tests, the archive tests, the
      small-stack test and the benchmark). After `xtask/src/lib.rs` it gets `xtask/src/alloc.rs`
      (the counting allocator of the benchmarks).
   2. The command list gets the command of decision 14, item 3, after the reader benchmark.
   3. After the paragraph of the reader benchmark: `check_time_and_memory_grow_linearly` is the
      benchmark of the schema check. It checks generated catalogs of 10, 25 and 50 MiB with one
      invalid field, and prints the time and the peak memory of each check. It needs
      `--test-threads=1`, because the counting allocator counts the allocations of each thread.
   4. The pin move text "set `OSCAL_RELEASE` and `VENDORED` as well" names the paths of the
      vendored files in `src/v1/schema.rs` as well.
2. `AGENTS.md`, binding notes, outside the contract store markers, table "Where code lives":
   1. A new row `src/v1/schema.rs`, `schema/compile.rs`, `schema/check.rs`, `schema/departure.rs`,
      `schema/number.rs`: the schema check of PRS-004, PRS-013, PRS-014, PRS-021, PRS-022, PRS-030
      and PRS-032, the departure index and the number keywords.
   2. A new row `src/v1/schema/tests.rs`: the scenario tests, the archive tests, the small-stack
      test and the ignored benchmark of the schema check.
   3. The row of `xtask/` adds "and the counting allocator of the benchmarks".
3. `docs/limits.md` gets this text after the table: "No limit counts the structured entries of a
   parse error. A parse error carries each entry, and it never states that its list of entries
   is incomplete."
4. The knowledge base `.agents/summary/` does not change. Its scope note states that it describes
   the repository at the time it was written. The changes of #8 and #9 left it as it was.

### Decision 17: The record

This change does not move the traceability record. No test cites the nine requirements
(decision 13), so `cargo xtask requirements` sets no status. `openspec/traceability.json`,
`docs/conformance.md` and `conformance/` do not change, and the badge stays
`0.14.0+oscal.1.2.3 | 12% implemented | 100% pass (632 expected failures)`. `operations` does not
change, because no public item changes.

## Risks / Trade-offs

1. [A pin move can change a schema form, a union or a flag.] → The compile rejects each form that
   the walk does not handle, and tests 41 to 44 compile the vendored copy.
2. [The check can reject a valid document.] → Test 42 checks the NIST example documents and the
   corpus group document. The corpus run of #13 checks every parse case.
3. [The counting allocator runs in each lib test.] → It adds two atomic operations to each
   allocation, and it changes no result.
4. [The reading of "accepts the value" for a flag fault can differ from the intent of the contract
   for an object with another fault.] → Test 36 holds the result. A change of the contract text
   shows as a test change on the pin move.
