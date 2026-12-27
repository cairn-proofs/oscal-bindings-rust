# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `data/manifest/1.2.3/constraints.json` is an object with the members `format` (the number 1),
   `oscal-release` (`"1.2.3"`) and `entries` (320 entries). `manifest/constraints.schema.json` of
   the archive defines the members of an entry:
   1. Each entry has `id` (a string, or null in 9 entries), `kind`, `reportable`, `context` with
      the members `document` (an array of queries) and `elements` (an object of arrays of
      queries, one array for each element type), and `target` (an array of queries). One entry
      has an empty `context.document`.
   2. The members of each kind: `allowed-values` has `values` and `allow-other`. `matches` has
      `pattern`. `has-cardinality` has `min-occurs` (6 entries) or `max-occurs` (3 entries) or
      both. `is-unique` has `key-fields`. `index` has `index-name`, `key-fields` and `partial`.
      `index-has-key` has `index-name`, `key-fields` and `partial`. `expect` has `test`, one
      query. A key field has `target` (an array of queries) and an optional `prefix`. 13
      entries have `departure`. One `index` entry has `remote` (CNS-027, issue #23).
2. 86 entries are not `reportable`: 79 `allowed-values` (58 of them have `allow-other` true), 4
   `matches`, 1 `is-unique`, 1 `expect` and 1 `index-has-key` (`oscal-by-component-uuid-index`, at
   position 319). Each `index` entry is reportable. Each entry with a null `id` is not reportable.
   `docs/constraint-manifest.md` of the archive states: "An entry is reportable unless no
   document can fail it", and "A reportable entry has an `id`".
3. The shipped JavaScript evaluator of the archive builds every entry and ignores `reportable`.
   On the 541 JSON documents of `corpus/1.2.3/documents/`, a run with only the reportable entries
   gives another result than a run with all entries for 3 documents. For example, for
   `documents/invalid/constraints/oscal-assesment-part-objective-name.json` it adds a false
   failure of `oscal-terms-and-conditions-part-name`. The open entry that lists the value is not
   reportable.
4. Two pairs of entries share an `id`: positions 214 (`index`) and 222 (`index-has-key`) have
   `oscal-index-metadata-party-uuid`, and positions 291 (`index`) and 292 (`index-has-key`) have
   `oscal-index-system-implementation-component-uuid-service`. Only position 292 has a
   `departure` (`D-007`) of these four.
5. The queries start with `$[0]`, `$..` or `$[?`, except the document context queries, which
   start with `$[` and a name, or with `$..`. A query that runs on an array that holds only one
   node selects that node with `$[0]`, `$[*]` or a filter `$[?...]`.
6. Only the `index` entry and the `index-has-key` entry of the name `by-component-uuid` have
   `partial` true. An entry with more than one key field has only key field queries without `*`, `..` or `?`.
   The 3 key fields that can select more than one value belong to `index-has-key` entries with
   one key field.
7. `names.json` has one type of kind `single-or-many`: `MappingCollectionMappings`, with items of
   type `Mapping`. 171 element types have element context queries in the manifest.
8. `v1::query` (#15) has `Query::parse`, `Query::select(&self, root)`, `select_union(queries,
   root)` and `Node { location, value }`. `select` starts at the root with `Location::root()`.
   `select_union` sorts by the order of locations of CNS-026 and removes duplicates. A
   `Location<'a>` borrows each name from the tree. `Location` has no `Hash`.
9. `v1::pattern::Pattern::new(Dialect::IRegexp, source)` compiles an I-Regexp that matches the
   full value. `v1::schema::vendored()` shows the load pattern of a vendored file: a `LazyLock`,
   `include_bytes!` of a file in `data/`, and a panic on a defect.
10. `src/v1.rs` declares `query` with
    `cfg_attr(not(test), expect(dead_code, reason = "the constraint kinds of a later issue
    evaluate the manifest queries"))`. Rule 3 of the binding notes in `AGENTS.md` keeps such an
    attribute until the first public use.
11. The corpus has 240 `parse` cases with `expected-constraints`. Each lists each failure of its
    input with `id`, `location` and, for 20 of the 341 failures, `departure`. All 240 are in
    `conformance/expected-failures.txt` until #17 adds the parse step. The shipped evaluator gives
    the listed failures for 233 of them. The other 7 differ only in the failures of the 6
    `matches` entries that the shipped evaluator does not check. The 33 `round-trip` cases have
    31 distinct inputs in `documents/valid/`.
12. `cargo xtask requirements` marks a requirement `implemented` when a test cites it or one of
    its scenarios, in the test name (`cns_008_01`) or in a `/// spec:` line. The record holds 58
    `implemented`, 99 `not-implemented` and 22 `not-offered` statuses. The badge is
    `0.14.0+oscal.1.2.3 | 36% implemented | 100% pass (521 expected failures)`. Each CNS
    requirement is `not-implemented`.
13. `v1::json::tests` has `pub(crate)` `DOCUMENTS` (8 valid corpus documents) and
    `build_documents`. `v1::pattern::tests` has `pinned_archive`, `archive_value` and `member`.
    `v1::query` has 33 tests and 1 ignored benchmark.

## Goals / Non-Goals

**Goals:**

1. One crate-private check gives the failures of the seven kinds for a document or an element.
   #17 and #19 call it and add no other constraint logic.
2. Each failure names its entry by position, so a caller reads the `id` and the `departure` of
   the right entry.

**Non-Goals:**

1. A public operation, the parse error entries of PRS-015 and PRS-029, and the validity check of
   ERR-002 (#17).
2. The element-type names, the kind of an element type, the schema check of an element and
   CNS-018 (#19). This change takes a flag that says that the element type is `single-or-many`.
3. The `remote` member and CNS-027 to CNS-030 (#23).
4. A schema check before the constraint check. CNS-017 gives a result only for a document that
   conforms to the schema. The caller (#17, #19) runs the schema check first.
5. A fuzz target. The manifest comes from the pinned archive, and the input is a tree of the
   reader, which has its fuzz target.

## Decisions

### Decision 1: The module and its items

The new module is `src/v1/constraint.rs`, with the private submodules `load`
(`constraint/load.rs`), `nodes` (`constraint/nodes.rs`), `key` (`constraint/key.rs`) and `kinds`
(`constraint/kinds.rs`), and `#[cfg(test)] mod tests;` in `constraint/tests.rs`. Each item is
`pub(crate)` or private. `constraint.rs` holds:

1. `struct Manifest { entries: Vec<Entry> }`, with `Debug`.
   1. `fn load(bytes: &[u8]) -> Result<Manifest, ManifestError>` calls `load::load`
      (decision 2).
   2. `fn entries(&self) -> &[Entry]` and `fn entry(&self, position: usize) -> &Entry`.
   3. `fn context_nodes<'a>(&self, position: usize, input: &Input<'a>) -> Vec<Node<'a>>`
      (decision 4).
   4. `fn check<'a>(&self, input: &Input<'a>) -> Vec<Failure<'a>>` (decisions 5 to 9).
2. `fn vendored() -> &'static Manifest`. A `static VENDORED: LazyLock<Manifest>` loads
   `include_bytes!("../../data/manifest/1.2.3/constraints.json")` on the first call. An error
   panics with `the vendored constraint manifest loads: {error}`, as `schema::vendored` does.
3. `struct Entry`, with `Debug`, and private fields: `id: Option<String>`,
   `departure: Option<String>`, `reportable: bool`, `document_context: Vec<Query>`,
   `element_context: BTreeMap<String, Vec<Query>>`, `target: Vec<Query>` and `rule: Rule`. Its
   methods are `id()`, `departure()` (each `Option<&str>`), `reportable()` and `kind()`.
4. `enum Kind { AllowedValues, Matches, HasCardinality, IsUnique, Index, IndexHasKey, Expect }`,
   with `Clone`, `Copy`, `Debug`, `PartialEq` and `Eq`.
5. The private `enum Rule`, which holds the members of each kind:
   1. `AllowedValues { values: HashSet<String>, allow_other: bool }`.
   2. `Matches { pattern: Pattern }`.
   3. `HasCardinality { min: Option<u64>, max: Option<u64> }`.
   4. `IsUnique { key_fields: Vec<KeyField> }`.
   5. `Index { name: String, key_fields: Vec<KeyField>, partial: bool }`.
   6. `IndexHasKey { name: String, key_fields: Vec<KeyField> }`. The flag of the index decides
      (CNS-015), so the loader does not keep `partial` of this kind.
   7. `Expect { test: Query }`.
6. `struct KeyField { target: Vec<Query>, prefix: Option<String> }`, with `Debug`.
7. `enum Input<'a>`, with `Clone`, `Copy` and `Debug`:
   1. `Document(&'a Value)`.
   2. `Element { type_name: &'a str, value: &'a Value, items: bool }`. `items` is true when the
      element type has the kind `single-or-many`. #19 reads the kind from `names.json`.
8. `struct Failure<'a> { entry: usize, location: Location<'a> }`, with `pub(crate)` fields and
   `Clone`, `Debug`, `PartialEq` and `Eq`. `entry` is the position of the entry in `entries` of
   the manifest, from 0.
9. `struct ManifestError` and its `Display` (decision 2).

`src/v1.rs` declares the module after `query`:

```rust
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the parse operations and element validation of later issues apply the manifest"
    )
)]
pub(crate) mod constraint;
```

The reason of the attribute of `query` becomes
`"only the constraint check, which no public operation uses yet, evaluates the manifest
queries"`. Only the dead module `constraint` uses `query`, so its `expect` stays fulfilled in a
build that is not a test build. In a test build the attributes do not apply, so the tests must
use each item of `constraint`, or `-D warnings` fails. The code uses no `let` chain, because the
MSRV is 1.85.

Alternative: a module for each kind. Rejected. Four kinds need fewer than 40 lines each, and the
two index kinds share one index, so one `kinds.rs` keeps the shared steps together.

### Decision 2: The load of the manifest and its errors

`load::load` reads the bytes with `v1::json::read`, then checks the root and each entry in
manifest order. It stops at the first problem. The manifest is a vendored file of the pinned
archive. A problem is a defect of the binding or of the pin, so each error is fatal. `load`
returns the error and no manifest, and `vendored` panics. The crate has no logging, so nothing
is logged.

`ManifestError { entry: Option<usize>, reason: &'static str, detail: String }` derives `Clone`,
`Debug`, `PartialEq` and `Eq`. `entry` is the position of the entry, or `None` for a problem of
the root. `Display` writes `constraint manifest: <reason>` for the root, and
`constraint manifest: entry <n>: <reason>` for an entry, and then `: <detail>` when `detail` is
not empty. `load.rs` holds the reasons as `pub(super)` constants:

| Constant | Text | Detail |
|---|---|---|
| `NOT_JSON` | `the manifest is not JSON` | the error of the reader |
| `FORMAT` | `the format is not 1` | empty |
| `RELEASE` | `the release is not the OSCAL release of the binding` | the value |
| `SHAPE` | `a required member is missing or has the wrong type` | the member name |
| `UNKNOWN_KIND` | `the kind is not a kind of the manifest` | the kind |
| `QUERY` | `a query does not parse` | the query text, `: ` and the `Display` of the `QueryError` |
| `PATTERN` | `the pattern does not compile` | the pattern, `: ` and the `Display` of the `PatternError` |
| `BOUND` | `a bound is not a non-negative integer` | the member name |
| `NO_ID` | `a reportable entry has no id` | empty |
| `UNREPORTABLE_INDEX` | `an index entry is not reportable` | empty |

The rules:

1. The root is an object. `format` is the number with the text `1`, and other text, a string or
   a missing member gives `FORMAT`. `oscal-release` is the string `OSCAL_RELEASE` of `v1`, and
   each other value gives `RELEASE`. `entries` is an array, else `SHAPE`.
2. Each entry is an object. `kind` is one of the seven kind names, else `UNKNOWN_KIND`. `id` is
   a string or null. `departure` is absent or a string. `reportable` is a boolean.
   `context.document`, each array of `context.elements` and `target` are arrays of strings. A
   wrong type gives `SHAPE` with the member name.
3. Each query text parses with `Query::parse`, else `QUERY`.
4. The members of the kind (context item 1.2) have their types. `values` is an array of
   strings. `min-occurs` and `max-occurs`, when present, are numbers of ASCII digits only that fit
   in a `u64`, else `BOUND`. `partial` of `index` is a boolean. `pattern` compiles with
   `Pattern::new(Dialect::IRegexp, ...)`, else `PATTERN`.
5. A reportable entry has a string `id`, else `NO_ID`. A caller reports a failure with its `id`
   (CNS-017), and context item 2 states the rule.
6. An `index` entry is reportable, else `UNREPORTABLE_INDEX` (decision 3).
7. The loader reads no other member. `level`, `module`, `definition` and `remote` decide no
   failure of this change. The contract store checks the manifest against its schema.

### Decision 3: An entry that is not reportable

Only a reportable entry gives a failure. A non-reportable `allowed-values` entry stays in the
applicable set of each node that it selects. Each non-reportable entry of the other six kinds
gives no failure and takes no other part in the check. Source: CNS-008 puts in the applicable set
each `allowed-values` entry whose target queries select the node, and the corpus run of context
item 3 shows false failures when the open entries leave the sets. This refines item 1 of #16,
"skip an entry that is not reportable".

An `index` entry adds the keys of its nodes to its index and sets the partial flag of the index
(CNS-014). If a non-reportable `index` entry gave no keys, the index would lose keys, and the
`index-has-key` entries of its name would give false failures. The pinned manifest has no such
entry (context item 2). For this reason the loader rejects a non-reportable `index` entry with
`UNREPORTABLE_INDEX`, and a pin move that adds one fails the test of decision 11 with a clear
message.

The loader keeps every entry, so a position in `entries` is the position in the manifest. `check`
skips a non-reportable entry of the kinds `matches`, `has-cardinality`, `is-unique`,
`index-has-key` and `expect`.

Alternative: run each entry and ignore `reportable`, as the shipped evaluator does. Rejected.
It runs entries that cannot fail, and a failure of a non-reportable entry with a null `id` has no
`id` to report.

### Decision 4: Queries on an array that holds only one node

`v1::query` gets two functions:

1. `Query::select_in<'a>(&self, node: &Node<'a>) -> Vec<Node<'a>>`. It evaluates the query on an
   array that holds only `node.value`, and gives each selected node the location of `node`
   followed by the part of its path after `$[0]` (CNS-024).
2. `select_union_in<'a>(queries: &[Query], node: &Node<'a>) -> Vec<Node<'a>>`. It is the union
   of `select_in` for each query, with the sort and the deduplication of `select_union`.

`eval.rs` builds no array and copies no value. The array is virtual. The first segment of the
query applies to the virtual array:

1. A child segment applies each selector: a name selector selects nothing. The wildcard selector,
   the index selector with 0 or -1, and a filter selector whose expression is true with `@` as
   `node.value` select `node`. Each other index selects nothing.
2. A descendant segment applies its selectors to the virtual array as item 1 states, then walks
   `node.value` and its descendants from `node.location`, as the existing `walk` does.

The other segments apply to the result as in `select`. A query with no segment selects the
virtual array, which is not a node of the input, so `select_in` gives nothing for it. Shared code:
`apply_segments` takes the start nodes as an argument, so `select` and `select_in` use one loop.

The context nodes of an entry, in `nodes.rs` (CNS-007, CNS-023):

1. For `Input::Document(root)`: `select_union(&entry.document_context, root)`. The locations
   start at `$`.
2. For `Input::Element { type_name, value, items }`: the queries are
   `entry.element_context.get(type_name)`. With no queries, the entry has no context node. When
   `items` is true and `value` is an array, the result is, for each item `i` in order,
   `select_union_in(queries, item)` with the item at the location `$[0][i]`. Else the result is
   `select_union_in(queries, element)` with the element at `$[0]`. The input is the array that
   holds only the element, so the element is at `$[0]` (CNS-024). The locations of the items are
   disjoint and in order, so the result is in the order of locations.

The target nodes of a context node are `select_union_in(&entry.target, context)`. The target
nodes of an entry are the target nodes of each context node, sorted by location, each location
once (CNS-006, CNS-017). The function `merge_unique(acc: &mut Vec<Node>, next: Vec<Node>)` of
`nodes.rs` builds this list without buffering a node twice. Both lists are sorted by location.
It finds with a binary search the first node of `acc` whose location is not below the first
location of `next`, and replaces that tail of `acc` with the linear merge of the tail and `next`,
which keeps one node for equal locations. When `next` starts after the last node of `acc`, the
merge appends `next`. The context nodes come in the order of locations, so only nested context
nodes overlap, and a node is merged once for each context node that holds it, at most 128 times.
`acc` then holds each target node of the entry once, and the peak memory is the unique target
nodes plus the result of one context node. The kinds that collect nodes over several context
nodes (`is-unique`, decision 7) use the same function.

Alternative: build a `Value::Array` that holds a clone of the context node. Rejected. The clone
of each context node costs its size, and nested context nodes make the total cost quadratic. The
locations would also borrow from the clone and not from the input.

### Decision 5: Keys

`key.rs` defines `type Key<'a> = Vec<Option<&'a str>>` and
`fn keys<'a>(fields: &[KeyField], target: &Node<'a>) -> Vec<Key<'a>>` (CNS-012):

1. The values of a key field are the nodes of `select_union_in(&field.target, target)`, in order.
   A node that is a JSON string gives its text. A node of another type gives `None`. With a
   prefix, a text that starts with the prefix gives the rest after the prefix, and each other
   text gives `None`. A field that selects no node gives one value `None`.
2. The keys are the product of the value lists of the fields, in field order. A field with one
   value adds that value to each key.
3. A key whose values are all `None` is no key, and `keys` removes it. `keys` then removes each
   key that equals an earlier key of the list.
4. Keys compare value by value with `==` on `Option<&str>`, character for character. A
   `HashMap` or `HashSet` with the key type holds keys.

Context item 6 bounds the product for the pinned manifest: an entry with more than one key field
gives at most one key for each node.

### Decision 6: `allowed-values`, `matches`, `expect` and `has-cardinality`

`kinds.rs` gives each kind one function. Each failure list of one entry is sorted by location
(decision 9).

1. `allowed-values` (CNS-008, CNS-025): one step for all `allowed-values` entries of the
   manifest, reportable or not. For each entry with context nodes, the step collects
   `(location, position, value)` for each target node of the entry, which `merge_unique` gave
   once for each location (decision 4). It sorts the list by location and then position. Each run of equal
   locations is the applicable set of that node. The value of the node is its text when it is a
   JSON string, and no value for another node. An entry lists the value when its `values` holds a
   string equal to the text. The node fails when an entry of the set has `allow_other` false and
   no entry of the set lists the value. It then gives one failure for each reportable entry of
   the set with `allow_other` false.
2. `matches` (CNS-010): each target node of the entry that is not a JSON string, or whose text
   `pattern.is_match` rejects, gives one failure.
3. `expect` (CNS-016): each target node `t` for which `test.select_in(t)` gives no node gives one
   failure.
4. `has-cardinality` (CNS-011): for each context node, the count is the number of its target
   nodes. The context node gives one failure at its location when `min` is present and the count
   is below it, or `max` is present and the count is above it.

### Decision 7: `is-unique`

For each context node `c` (CNS-013):

1. The step builds `HashMap<Key, Location>` with the least location of each key, in the order of
   CNS-026, over the target nodes of `c`.
2. A target node fails when the least location of one of its keys is not its own location. A
   target node without a key gives no failure.

The failing nodes of all context nodes are merged with `merge_unique` (decision 4), so they are
sorted by location, and each location stays once. The
first node of a key gives no failure, and each other node of that key gives one.

### Decision 8: `index` and `index-has-key`

The step runs once for each index name of the manifest, in the order of the first entry with that
name:

1. The members of the index are the target nodes of each `index` entry with the name, in manifest
   order. The step collects `(location, position, node)`, sorts it by location and then position,
   and keeps the first triple of each location. A node is in the index once, and the earliest
   entry owns it (CNS-014). The step computes the keys of each member with the key fields of its
   owner. A member without a key is not in the index.
2. A `HashMap<Key, Location>` holds the least location of each key over the members.
3. A member fails when the least location of one of its keys is not its own location. The
   failure belongs to the owner entry. The index is partial when an `index` entry with the name
   has `partial` true.
4. For each reportable `index-has-key` entry with the name (CNS-015): when the index is partial,
   the entry gives no failure. Else, for each target node of the entry, each key of the node that
   the map of item 2 does not hold gives one failure at the node. `keys` removed the repeated keys
   of a node, so the entry gives at most one failure for one location and one key (CNS-017).

An `index-has-key` entry whose name has no `index` entry has an empty index, so each of its keys
fails. The pinned manifest has an `index` entry for each name.

### Decision 9: The result of a check

`check` computes the failure list of each entry, then concatenates the lists in manifest order.
Each list of one entry is sorted by location with a stable sort, so the failures of one
`index-has-key` node keep the order of its keys. The result has the position of the entry and the
location of the target node, or of the context node for `has-cardinality` (CNS-017). A failure
gives the `id` and the `departure` through `manifest.entry(failure.entry)`, so two entries with
one `id` keep their own `departure` (context item 4). A document meets the manifest when the list
is empty.

PRS-015 sets no order for the entries of a parse error, so the order of this decision is a
choice of the binding. It is deterministic and it does not depend on a hash.

Alternative: keep a failure by `id`, as the shipped evaluator does. Rejected. It gives the
departure of position 292 to the failures of position 291, or none to both.

### Decision 10: The cost of a check

No step is quadratic in the size of the input:

1. One query costs time linear in the size of the input, or of the context node for
   `select_in`.
2. The target queries of a context node read only that node. Nested context nodes read a node
   once for each context node that holds it. The reader limits the depth to `MAX_DEPTH` (128), so
   this multiplies the size by at most 128. `merge_unique` (decision 4) drops a repeated node
   when it merges, so a node is buffered once. The peak memory of an entry is `O(n x l)`, where
   `n` is the number of unique target nodes and `l` the length of a location (at most about 125
   steps), plus the result of one context node. The time is `O(n x d x log n)`, where `d` is the
   nesting of context nodes.
3. Each union, applicable set and index sorts its list once, with `O(n log n)` comparisons. Each
   key lookup is a hash lookup. No step searches a list of nodes.

The check needs no work limit, because the time and the memory are bounded by these terms and
no input makes a step grow with the square of the size. It documents none, and `docs/limits.md`
does not change (PRS-010). Test 38 checks the nested shape, and test 37 runs it too. The check does not recurse beyond the walks of `v1::query`, which the depth limit
bounds.

### Decision 11: The tests

The scenario tests cite their scenario in the test name. Test 18 also cites CNS-024.01 in a
`/// spec:` line. A synthetic manifest is the JSON text
`{"format": 1, "oscal-release": "1.2.3", "entries": [...]}` that `Manifest::load` reads. A
synthetic entry has the members of decision 2 that its kind needs. The helper
`failures(manifest, input) -> Vec<(String, String)>` gives the `id` and the rendered location of
each failure, in order. A corpus test reads the input of the named case of
`corpus/1.2.3/cases.json` from the archive and compares the failures with the
`expected-constraints` of the case, as a sorted list of `(id, location)`.

Tests of `src/v1/query/tests.rs` (3 new tests, 36 in the module, no archive):

1. `select_in_maps_the_first_index_to_the_node`: on `{"a": [{"b": 1}, {"b": 2}]}` with the node
   `$['a'][1]`: `$[0]['b']` gives `$['a'][1]['b']`. `$[*]` and `$[-1]` give `$['a'][1]`. `$[1]`,
   `$['a']` and `$` give nothing.
2. `select_in_descendants_start_at_the_node`: on `{"a": {"b": {"b": 1}}, "b": 0}` with the node
   `$['a']`: `$..['b']` gives `$['a']['b']` and `$['a']['b']['b']`, and not `$['b']`.
3. `select_in_filters_test_the_node`: on `{"h": {"algorithm": "SHA-256", "value": "x"}}` with
   the node `$['h']`: `$[?@['algorithm'] == 'SHA-256']['value']` gives `$['h']['value']`, and the
   same query with `SHA-512` gives nothing. `select_union_in` of `$[0]['value']` and
   `$[*]['value']` gives `$['h']['value']` once.

Tests of `src/v1/constraint/tests.rs` (38 `#[test]` functions: 37 tests and 1 ignored
benchmark). The tests marked
"archive" read the pinned archive and fail when `OSCAL_SPECS_ARCHIVE` is missing (rule 1 of the
binding notes). The vendored manifest is in `data/`, so the other tests need no archive.

The load:

1. `vendored_manifest_loads`: `vendored()` has 320 entries: 194 `allowed-values`, 47 `is-unique`,
   24 `matches`, 23 `index-has-key`, 20 `index`, 7 `has-cardinality` and 5 `expect`, and 86 of
   them are not reportable. The entries 291 and 292 have the kinds `Index` and `IndexHasKey`, the
   same `id`, and the departures `None` and `Some("D-007")`.
2. `manifest_root_errors`: a root that is not JSON gives `NOT_JSON`. `format` 2, `format` `"1"`
   and a missing `format` give `FORMAT`. `oscal-release` `"1.2.4"` gives `RELEASE`. A root without
   `entries` gives `SHAPE`. Each error has `entry` `None`.
3. `manifest_entry_errors_name_the_entry`: a manifest with one valid entry and then one entry
   with the problem gives the reason with `entry` `Some(1)`: the kind `bogus` (`UNKNOWN_KIND`),
   a target `$.a` (`QUERY`), a pattern `[` (`PATTERN`), `min-occurs` `-1` (`BOUND`), a reportable
   entry with `id` null (`NO_ID`), a non-reportable `index` entry (`UNREPORTABLE_INDEX`), and an
   entry without `target` (`SHAPE`). The `Display` of the `QUERY` error is
   `constraint manifest: entry 1: a query does not parse: $.a: unsupported RFC 9535 syntax: the
   dot notation at byte 1`.

The scenarios:

4. `cns_006_01_two_target_queries_select_one_node`: a synthetic `matches` entry with the pattern
   `x`, the context `$['a'][*]` and the targets `$[0]['v']` and `$[*]['v']`, on
   `{"a": [{"v": "y"}]}`, gives one failure at `$['a'][0]['v']`.
5. `cns_007_02_element_context_queries_of_hash`: the vendored manifest and the element
   `{"algorithm": "SHA-256", "value": <63 hexadecimal digits>}` of the type `hash`. The context
   nodes of each of the 4 entries `oscal-check-hash-length-SHA2-3-224` to
   `oscal-check-hash-length-SHA2-3-512` are the one node `$[0]`. The failures are
   `(oscal-check-hash-length-SHA2-3-256, $[0]['value'])` and no other.
6. `cns_008_01_another_entry_of_the_set_lists_the_value`: a synthetic reportable closed entry
   that lists `assessment`, and a non-reportable open entry that lists `objective`, both on
   `$['parts'][*]` with the target `$[0]['name']`. The value `objective` gives no failure. The
   value `other` gives one failure, of the closed entry.
7. `cns_008_02_two_closed_entries_give_two_failures`: three synthetic entries select one node:
   two reportable closed entries that list `a` and `b`, and one open entry that lists `c`. The
   value `d` gives two failures at the node, one for each closed entry, in manifest order.
8. `cns_010_01_hash_value_with_the_wrong_length` (archive): the case
   `parse/constraint/oscal-check-hash-length-SHA2-3-256`.
9. `cns_011_01_context_node_without_target_node`: a synthetic `has-cardinality` entry with
   `min-occurs` 1, the context `$['a'][*]` and the target `$[0]['b']`, on
   `{"a": [{"b": 1}, {}]}`, gives one failure at `$['a'][1]`.
10. `cns_012_01_key_field_that_selects_nothing`: a synthetic `index` entry with the context `$`,
    the target `$[0]['parts'][*]` and the key field `$[0]['id']`, on
    `{"parts": [{"id": "p"}, {}, {}]}`, gives no failure. The two parts without `id` have no key.
11. `cns_012_02_key_field_with_a_prefix`: a synthetic `index` entry with the context
    `$['things'][*]`, the target `$[0]` and the key field `$[0]['uuid']`, and a reportable
    `index-has-key` entry of the same name with the context `$['links'][*]`, the target `$[0]` and
    the key field `$[0]['href']` with the prefix `#`. On
    `{"things": [{"uuid": "a1b2"}], "links": [{"href": "#a1b2"}, {"href": "a1b2"}, {"href": "#zz"}]}`
    the check gives one failure, at `$['links'][2]`. The href `a1b2` has no key.
12. `cns_013_01_three_nodes_with_the_same_key`: a synthetic `is-unique` entry with the context
    `$['a']`, the target `$[0][*]` and the key field `$[0]['k']`, on three items with the key `x`,
    gives two failures, at `$['a'][1]` and `$['a'][2]`.
13. `cns_014_01_two_parties_with_the_same_identifier` (archive): the case
    `parse/constraint/oscal-index-metadata-party-uuid-metadata`.
14. `cns_014_03_two_nodes_in_different_members` (archive): the case
    `parse/index-parts-in-two-members`.
15. `cns_014_04_node_inside_an_earlier_node` (archive): the case `parse/index-nested-control-id`.
16. `cns_015_01_reference_to_a_missing_party`: the vendored manifest on
    `{"catalog": {"metadata": {"parties": [{"uuid": "P1"}], "responsible-parties":
    [{"role-id": "r", "party-uuids": ["P1", "P2"]}]}}}`. The failures of the entry at position
    222 are one failure at
    `$['catalog']['metadata']['responsible-parties'][0]['party-uuids'][1]`.
17. `cns_015_02_partial_index_gives_no_failure`: a synthetic `index` entry with `partial` true,
    the context `$['things'][*]`, the target `$[0]` and the key field `$[0]['uuid']`, and a
    reportable `index-has-key` entry of its name with the context `$['refs'][*]`, the target `$[0]`
    and the key field `$[0]`. On `{"things": [{"uuid": "a"}], "refs": ["b"]}` the check gives no
    failure. The same manifest with `partial` false gives one failure, at `$['refs'][0]`.
18. `cns_017_03_target_node_of_two_context_nodes` (archive), with `/// spec: CNS-024.01`: the case
    `parse/nested-control-part-name`.
19. `cns_017_01_document_with_one_failure` (archive): the case `parse/allowed-value-case` gives
    one failure, so the document does not meet the manifest.
20. `cns_017_02_document_with_no_failure` (archive): the input of the case `round-trip/catalog`
    gives no failure.
21. `cns_023_01_list_of_items`: a synthetic entry with the element context
    `{"mapping-collection-mappings": ["$[0]['props'][*]"]}` and the element
    `[{"props": [{"name": "a"}]}, {"props": [{"name": "b"}]}]`. With `items` true, the context
    nodes are `$[0][0]['props'][0]` and `$[0][1]['props'][0]`. With `items` false, there is no
    context node.
22. `cns_023_02_failure_in_the_second_item` (archive): the case
    `element/mapping-collection-mappings-list`, with `Input::Element` of the type
    `mapping-collection-mappings` and `items` true, gives
    `(oscal-metadata-prop-name-values, $[0][1]['props'][0]['name'])` and no other failure.
23. `cns_025_01_value_that_differs_only_in_case`: a synthetic reportable closed entry that lists
    `TEST` gives one failure for the value `test`.
24. `cns_026_01_two_index_segments` (archive): the case `parse/index-control-ids-2-and-10`.
25. `cns_026_02_two_names`: a synthetic `is-unique` entry with the context `$['o']`, the target
    `$[0][*]` and the key field `$[0]['k']`, on `{"o": {"a": {"k": "x"}, "B": {"k": "x"}}}`, gives
    one failure at `$['o']['a']`.
26. `cns_026_03_two_names_outside_the_bmp`: the entry of test 25 on the members U+1F600 and
    U+FF5E, in this order, gives one failure at the member U+1F600.
27. `cns_026_04_a_location_that_is_a_prefix`: a synthetic `is-unique` entry with the context `$`,
    the target `$[0]..[?@['k'] == 'x']` and the key field `$[0]['k']`, on
    `{"a": {"k": "x", "b": {"k": "x"}}}`, gives one failure at `$['a']['b']`.

The behavior of the kinds:

28. `non_reportable_entries_give_no_failure`: a synthetic non-reportable `matches` entry and a
    non-reportable `is-unique` entry, on an input that each would fail, give no failure. A
    non-reportable closed `allowed-values` entry gives no failure for a value that no entry lists.
29. `shared_id_entries_keep_their_position` (archive): for the case
    `parse/constraint/oscal-index-system-implementation-component-uuid-service-system-implementation-index`
    the failure with the `id` `oscal-index-system-implementation-component-uuid-service` has `entry`
    291 and no departure. The case lists one more failure, at the same location, with `entry` 287
    (`oscal-system-implementation-component-uuid-index`). The test selects each failure by `id`
    and asserts no count. For the case
    `parse/constraint/oscal-index-system-implementation-component-uuid-service-system-implementation-index-has-key`
    the one failure has `entry` 292 and the departure `D-007`.
30. `index_has_key_gives_one_failure_for_each_missing_key`: a synthetic `index` entry with the
    context `$['things'][*]`, the target `$[0]` and the key field `$[0]['uuid']`, and a reportable `index-has-key` entry of its name with the context
    `$['refs'][*]`, the target `$[0]` and the key field `$[0][*]`. On
    `{"refs": [["x", "y", "x"]]}` the index is empty, and the check gives two failures at
    `$['refs'][0]`, one for the key `x` and one for the key `y`.
31. `matches_fails_for_a_target_that_is_not_a_string`: a synthetic `matches` entry with the
    pattern `[0-9]+` gives one failure for the string `"12a"`, one failure for the JSON number
    `12`, and no failure for the string `"12"`.
32. `cns_016_01_parameter_with_depends_on`: the vendored manifest and the element
    `{"id": "p1", "depends-on": "x"}` of the type `parameter` give one failure of the entry at
    position 140 (`oscal-parameter-depends-on-deprecated`), at `$[0]`. The element `{"id": "p1"}`
    gives no failure of that entry. A synthetic `expect` entry with the test `$[?@['title']]`
    gives no failure for `{"title": "t"}` and one failure for `{}`.
33. `has_cardinality_applies_each_bound`: a synthetic entry with `max-occurs` 1 gives a failure
    for a context node with two target nodes and none for one. An entry with `min-occurs` 1 and
    `max-occurs` 2 gives no failure for one and two target nodes.
34. `failures_are_in_entry_and_location_order`: two synthetic `matches` entries with the ids `m1`
    and `m2`, the pattern `[0-9]`, the context `$['a'][*]` and the target `$[0]`, on
    `{"a": ["0", "1", "x", "3", "4", "5", "6", "7", "8", "9", "x"]}`, give the failures
    `(m1, $['a'][2])`, `(m1, $['a'][10])`, `(m2, $['a'][2])` and `(m2, $['a'][10])`, in this
    order.

The corpus:

35. `corpus_constraint_cases_give_their_failures` (archive): for each of the 240 `parse` cases
    with `expected-constraints`, the check of the vendored manifest on the input gives the listed
    failures. The test compares sorted lists of `(id, location, departure)`, with the departure of
    `manifest.entry(failure.entry)`. It reports each case that differs, then fails once.
36. `corpus_valid_documents_give_no_failure` (archive): the 31 distinct inputs of the `round-trip`
    cases give no failure.

The benchmark:

37. `check_time_grows_linearly` (archive, ignored): the vendored manifest on
    `build_documents(DOCUMENTS)` of 10, 25 and 50 MiB, the generated input of the JSON reader
    benchmark. For each input it runs `check` three times and keeps the shortest time. It also runs on a generated document of 40 nested `controls` with the parts in the innermost
    control, for 10 and 50 MiB, with a synthetic `matches` entry as in test 38. It prints
    the size, the time, the MiB per second and the number of failures of each input. It fails when
    the time for each byte at 50 MiB is 2.0 times the time at 10 MiB or more. The ignore reason is
    `benchmark: cargo test --release -p oscal-bindings --lib -- --ignored check_time_grows_linearly --nocapture`.

The nested shape:

38. `nested_context_nodes_give_each_failure_once`: a synthetic `matches` entry with the pattern
    `[0-9]`, the context `$..['controls'][*]` and the target `$[0]..['parts'][*]['name']`, on a
    document of 55 nested controls (`controls` array of one control, in each control) with 20000
    parts named `x` in the innermost control. The check gives 20000 failures, and each location is
    in the list once. The test runs in the default run and needs no archive.

Tests 1 to 36 and 38 run in the default test run, and test 37 is ignored. So
`cargo test -p oscal-bindings --lib --locked v1::constraint` passes 37 tests and reports 1
ignored test.

### Decision 12: Documentation

1. `DEVELOPING.md`:
   1. The layout block gets these lines after the line of `src/v1/query/tests.rs`:
      `src/v1/constraint.rs  the constraint check: the manifest, the entries, the input and the
      failures`, `src/v1/constraint/load.rs  the load of the manifest and its errors`,
      `src/v1/constraint/nodes.rs  the context nodes and the target nodes of an entry`,
      `src/v1/constraint/key.rs  the keys of the key fields`,
      `src/v1/constraint/kinds.rs  the seven constraint kinds` and
      `src/v1/constraint/tests.rs  the scenario tests, the corpus tests and the benchmark of the
      check`. The line of `src/v1/query.rs` becomes `the RFC 9535 query engine: the compiled
      query, the nodes, the union and the queries on one node`.
   2. The command block gets
      `cargo test --release -p oscal-bindings --lib -- --ignored check_time_grows_linearly --nocapture`
      after the line of `select_time_grows_linearly`.
   3. After the sentences of `select_time_grows_linearly`, add:
      "`check_time_grows_linearly` is the benchmark of the constraint check. It is an ignored
      test. It checks the same generated inputs against the vendored manifest, and it prints the
      time, the MiB per second and the number of failures of each input."
2. `AGENTS.md`, binding notes, outside the contract store markers. The table "Where code lives"
   gets two rows after the rows of `src/v1/query/tests.rs`:
   1. `src/v1/constraint.rs`, `constraint/load.rs`, `constraint/nodes.rs`, `constraint/key.rs`,
      `constraint/kinds.rs`: "The constraint check of the seven kinds: the load of the vendored
      manifest, the context and target nodes, the keys, the kinds and the failures by entry
      position."
   2. `src/v1/constraint/tests.rs`: "The CNS scenario tests, the corpus tests of the constraint
      cases and the valid documents, and the ignored benchmark."
   3. The role of the row of `src/v1/query.rs` gets ", and the queries on an array that holds one
      node" before its final period.

### Decision 13: The record

The tests of decision 11 cite CNS-006.01, CNS-007.02, CNS-008.01, CNS-008.02, CNS-010.01,
CNS-011.01, CNS-012.01, CNS-012.02, CNS-013.01, CNS-014.01, CNS-014.03, CNS-014.04, CNS-015.01,
CNS-015.02, CNS-016.01, CNS-017.01 to CNS-017.03, CNS-023.01, CNS-023.02, CNS-024.01, CNS-025.01
and CNS-026.01 to CNS-026.04. `cargo xtask requirements` then marks 15 requirements
`implemented`: CNS-006, CNS-007, CNS-008, CNS-010 to CNS-017, and CNS-023 to CNS-026. The record
then has 73 `implemented`, 84 `not-implemented` and 22 `not-offered` statuses. SRF-017 rounds
73 / 157 down to 46, so `mise run check-binding --write` writes the badge
`0.14.0+oscal.1.2.3 | 46% implemented | 100% pass (521 expected failures)` and the sections
`implemented (73)` and `not-implemented (84)` of `docs/conformance.md`.

CNS-006, CNS-024 and CNS-026 are not in the contract list of #16. #4 and #15 left their citations
to the change that checks a document, and this change does. Source: the decision of #15, "the
operation that meets a scenario cites it", and the scenarios describe the selection and the order
of nodes in the check of a document.

The citations claim the scenarios although no public operation uses the check yet. Source:
#16 lists the scenarios in "Done when", and the check meets each of them. #17 and #19 cite the
scenarios of their operations (PRS-015, PRS-029, ERR-002, ELV and CNS-018).

`operations` does not change, because no public item changes. `corpus` and
`conformance/expected-failures.txt` do not change, because no adapter changes. Source: rule 8 of
the binding notes in `AGENTS.md`.

## Risks / Trade-offs

1. [A pin move adds a query with syntax that `v1::query` does not support, or a non-reportable
   `index` entry.] → `Manifest::load` fails, and test 1 fails with the entry position and the
   reason.
2. [The product of key values grows for an entry with several key fields that select several
   values.] → The pinned manifest has no such entry (context item 6). A pin move that adds one
   can make a check slower. The benchmark of test 37 runs on each pin move with the other
   benchmarks.
3. [The corpus test of the 240 cases fails for a case that needs a step outside this change.] →
   Context item 11 shows that the listed failures are the failures of the seven kinds. A
   difference is a defect of this change, and the task fixes it in `src/v1/constraint/`.
4. [Nested context nodes make a node a target of several context nodes.] → `merge_unique`
   keeps one copy of each node (decision 4), and test 38 and the nested input of test 37 check
   the shape.
5. [The benchmark input is an array of documents, so the document context queries that start
   with a root member select nothing.] → The issue names this input. 266 of the 438 document
   context queries start with `$..` and select nodes in it, and test 35 covers the other queries
   on the corpus documents.
