# Design

## Context

See `proposal.md` (Why) for the motivation. The facts below shape the approach.

1. `Schema::check` in `src/v1/schema/check.rs` checks a whole document. It selects the root
   `oneOf` branch by the root key, starts the location at `$`, and calls `walk`. A tree that names
   no document type gives `NO_DOCUMENT_TYPE` and no entry. A tree with two or more root keys gives
   one entry at `$`. `walk` follows `$ref` targets, applies the union rule of PRS-014 in
   `walk_union` (with the required flags of PRS-032), and records a departure for each fault. The
   PRS-026 rule applies only at a location with the steps `[Name, "metadata", "oscal-version"]`.
2. `Schema::compile` in `src/v1/schema/compile.rs` reads only the `document` and `union` entries of
   `names.json`. The builder keeps a map from each schema pointer to its `NodeId`
   (`Builder::pointers`), and `compile_documents` is the last step of the compile. The unit tests of
   the compiler use synthetic manifests with `document` and `union` entries only.
3. The pinned `names.json` has 244 types of six kinds: 177 `object`, 44 `enum`, 13 `union`, 8
   `document`, 1 `single-or-many` and 1 `document-union`. 234 types have one site, 8 types have two
   sites and 2 types have three sites. For each type with two or more sites, the schema objects at
   the sites are equal JSON values. The site of `OscalDocument` is `#`, and the site of each
   `document` type is `#/oneOf/<n>`.
4. The kebab-case rule is: insert `-` before each ASCII uppercase letter except the first
   character, then make each letter lowercase. For the 244 canonical names, the rule gives the list
   of `corpus/1.2.3/expected/element-types.json` item by item. No canonical name holds two
   consecutive uppercase letters.
5. The constraint check already supports an element. `constraint::Input::Element { type_name,
   value, items }` starts the element context queries on a virtual array that holds the element at
   `$[0]`. With `items` true and an array value, the queries start on each item at `$[0][i]`
   (CNS-023). `Input::Element` has `expect(dead_code)` with the reason
   `element validation of #19 checks a standalone element`. `Manifest::context_nodes` has
   `expect(dead_code)` with the reason `element validation of #19 evaluates the element context
   queries`, but only the tests call it, because `Manifest::check` calls `nodes::context_nodes`
   directly.
6. `constraint_entries` in `src/v1/parse.rs` maps each `constraint::Failure` to an `Entry` with the
   location, the message `the node does not meet the <kind> constraint <id>`, the `id` and the
   departure of the manifest entry.
7. `json::read` gives a `Category::Parse` error for invalid UTF-8, invalid JSON, a duplicate key
   and a lone surrogate. Over a depth of 128, it gives `Category::Parse` with the limit
   `max-depth` (`json::MAX_DEPTH_LIMIT`). No other error of the reader carries a limit.
8. `docs/limits.md` documents one limit, `max-depth`, and states that no limit counts the
   structured entries of a parse error.
9. The corpus has 17 `validate-element` cases and 1 `element-types` case. Each has the reason
   `not run: no adapter for <operation>` in `conformance/expected-failures.txt`, which has 271
   lines. A `validate-element` case has `element-type`, `input` and one of `expected-valid` or
   `expected-category`, and can have `expected-constraints` or `expected-locations`. The README
   compares the pairs of `id` and location, and the locations, as multisets, unless the result
   identifies a limit. The `element-types` case compares the list with `expected`, item by item.
10. `Error`, `Entry`, `Version`, `AssessmentPeriod` and `Report` have private fields and public
    accessors. Only crate code builds them. `Error::with_incomplete_entries` has
    `expect(dead_code)`, and only the error tests call it.

## Goals / Non-Goals

**Goals:**

1. One schema walk and one constraint check for a document and for an element. Thus an element in
   a document and the same standalone element give the same faults, at locations that differ only
   in their prefix. Two exceptions follow from validating against the definition of the named type
   (Decision 4): the required flags of PRS-032 belong to the union node, so the ten variant types of
   the five unions do not apply them, and an open `enum` type accepts only its listed values.
2. One source of the element-type names: `names.json` through the compiled schema.
3. No change to the behavior of an existing operation.

**Non-Goals:**

1. A limit that counts the failures of element validation.
2. A non-raising validity check of an element. No contract requirement defines one.
3. A YAML form of element validation. The binding offers no YAML.

## Decisions

### 1. The names and the signatures of the operations

```rust
pub fn element_types() -> &'static [&'static str];
pub fn validate_element(
    input: impl AsRef<[u8]>,
    element_type: &str,
) -> Result<ElementValidation, Error>;
```

Source of the names: the corpus operation names `validate-element` and `element-types`, with the
mapping that this binding already uses for `parse-file` to `parse_file`. Source of the argument
order: ELV-001 names the element value first and the element-type name second. `input` takes
`impl AsRef<[u8]>`, as `parse` does. Thus a caller gives JSON text or bytes, as #19 requires.

`element_types` returns a slice of `'static` strings. A `LazyLock<Vec<&'static str>>` in
`src/v1/element.rs` holds the names of `schema::vendored().elements()`, in their order. The
alternative, a constant array that `cargo xtask gen` writes, adds a second source of the names
and a generator change. The chosen form reads the one compiled source (Goal 2).

### 2. `ElementValidation` holds the failures

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementValidation {
    failures: Vec<Entry>,
    limit: Option<&'static str>,
}

impl ElementValidation {
    pub(crate) fn new(failures: Vec<Entry>) -> ElementValidation;
    #[cfg_attr(not(test), expect(dead_code, reason = "the element tests cover the failure limit"))]
    pub(crate) fn incomplete(failures: Vec<Entry>, limit: &'static str) -> ElementValidation;
    pub fn is_valid(&self) -> bool;
    pub fn failures(&self) -> &[Entry];
    pub fn failures_incomplete(&self) -> bool;
    pub fn limit(&self) -> Option<&'static str>;
}
```

1. `is_valid` is true when `failures` is empty and `limit` is `None`.
2. `failures` returns one `Entry` for each failure: first the schema failures in walk order, or
   else the constraint failures in the order of `Manifest::check`.
3. `failures_incomplete` is true when `limit` is `Some`. `limit` names the limit that stopped the
   list. Thus an incomplete list always identifies its limit (ELV-004 item 1, PRS-012 item 2).
4. `new` gives `limit` `None`. `incomplete` is the one constructor that sets a limit. No public
   operation calls it, because no limit counts the failures (Decision 7). The ELV-004.01 test
   calls it, as `incomplete_entries_identify_a_limit` calls `Error::with_incomplete_entries`.

The type reuses `Entry`, because a failure has a location, a message and, for a constraint, the
`id` (ELV-001, ELV-005). A new failure type would repeat `Entry`. The type follows the convention
of Context 10: private fields, public accessors, and only crate code builds it. With the named
type, a later release can add a member with no break of the callers.

Each failure carries no departure. Source: ERR-017 allows a departure only where the contract
states it. PRS-029 and PRS-030 state departures only for the entries of a parse error. The corpus
README states that an object of a `validate-element` case has no `departure`.

### 3. The element types are part of the compiled schema

`src/v1/schema.rs` gets this type, and `Schema` gets the field `elements: Vec<ElementType>`:

```rust
pub(crate) struct ElementType {
    name: String,   // the element-type name, for example "back-matter"
    node: NodeId,   // the node of the first site
    items: bool,    // true for the kind "single-or-many"
}
```

`Schema` gets `elements(&self) -> &[ElementType]` and `element(&self, name: &str) ->
Option<&ElementType>`, which does a binary search. `ElementType` gets `name`, `node` and `items`
accessors.

`src/v1/schema/compile.rs` changes as follows:

1. `Manifest::parse` keeps one `ElementSpec { name, kind, sites }` for each type entry with a
   string `kind`, in addition to the document and union entries. It reads `name` and `sites` with
   `required_string` and `required_strings`, so a missing member gives the current messages. An
   entry with no `kind` stays skipped, as now.
2. The new function `element_type_name(name: &str) -> String` applies the rule of Context 4.
3. The new function `compile_elements` runs after `compile_documents`, as the last step of
   `Schema::compile`. Thus each current error test reaches its current error first. For each
   `ElementSpec`, it takes the first site and finds its node in `Builder::pointers`. It sorts the
   element types by name, in byte order, which is code-point order for UTF-8. It gives these
   compile errors:
   1. `the type <name> has no site`, for an empty `sites` array.
   2. `the site of the type <name> is not a schema object`, at the site, for a pointer with no node.
   3. `two types have the element-type name <name>`, for two types with one kebab-case name.

Source of the first site: the sites of each type in the pinned `names.json` hold equal schema
objects (Context 3). Thus the first site gives the same faults as each other site. A test of the
vendored files guards this fact on a pin move (Decision 10).

Source of the rule of Context 4: ELV-002 requires the kebab-case form of the canonical name. The
rule gives the expected list of the corpus for the pinned release.

### 4. The schema check of an element

`src/v1/schema/check.rs` gets:

```rust
impl Schema {
    pub(crate) fn check_element(&self, element: &ElementType, value: &Value) -> Vec<Entry>;
}
```

1. The location starts at `$[0]`: `Location::root()` with `Step::Index(0)`. Thus each location is
   the Normalized Path in an array that holds only the element (ELV-006).
2. For a node other than the root, the function calls `walk` with `Departures::vendored()` at
   `element.node`. PRS-014 and PRS-032 apply, because `walk` applies them at each union node.
3. For the root node (`OscalDocument`, site `#`), the function applies the root-key selection of
   `Schema::check` at `$[0]`:
   1. A value that is not an object, or an object that names no document type, gives one failure
      at `$[0]` with the message `NO_DOCUMENT_TYPE`. A failure of a result must have a location
      (ELV-001), so the failure is at the failing node (PRS-021 item 4).
   2. Two or more root keys give one failure at `$[0]` with the current message.
   3. One root key gives the walk of its branch at `$[0]`.
4. The new private function `select_document(&self, members) -> Result<(&DocumentType, NodeId),
   RootFault>` holds the root-key selection. `Schema::check` and `check_element` both call it.
   `Schema::check` keeps its results.
5. The function returns one `Entry` for each fault, with its location and message, and with no
   departure (Decision 2).

The PRS-026 rule does not apply to an element. Source: PRS-026 applies to a parse operation of
PRS-001 or an operation that the contract defines through one. Element validation is neither. The
location rule of Context 1 does not match a location that starts with `$[0]`, so the walk needs no
change for this.

An `enum` type with `closed` `false` has the enum branch as its site, for example
`.../hash/properties/algorithm/anyOf/1` for `hash-algorithm`. Thus a `hash-algorithm` element
accepts only the listed values, and `"FOO"` is valid in a hash and invalid as a `hash-algorithm`
element. Source: #19 requires the schema check against the definition that `names.json` gives for
the type (`sites`). The rustdoc of `validate_element` states this rule.

The required flags of PRS-032 are on the union node of `Schema`, not on its branches. The site of
each of the ten variant types (for example `ParameterWithValues`, site
`.../oscal-control-common:parameter/anyOf/0`, and `ModifySetParameterWithValues`) is a branch. So
`walk` at a variant type applies no flag: `{"values":["x"]}` as `parameter-with-values` is valid,
and the same object as `parameter` fails (PRS-032.03). The design keeps this result, because the
named type is the variant type and its own definition holds no flag. The alternative, a `flags`
member on `ElementType` that copies the flags of the owning union, would make a variant type
stricter than its definition and would add a rule that the contract does not state. The rustdoc of
`validate_element` states this rule, and test 26 pins it.

### 5. The constraint check of an element

1. `src/v1/parse.rs` gets `pub(crate) fn failure_entry(manifest: &Manifest, failure: &Failure<'_>)
   -> Entry`. It builds the entry of Context 6 without the departure. `constraint_entries` calls it
   and adds the departure. Thus the parse error and the result give one message for one failure.
2. `validate_element` calls `constraint::vendored().check(&Input::Element { type_name:
   element.name(), value: &tree, items: element.items() })` and maps each failure with
   `failure_entry`.
3. The `expect(dead_code)` attribute of `Input::Element` goes, because a public operation uses it
   (AGENTS.md, rule 3). The reason of `Manifest::context_nodes` becomes
   `the tests read the context nodes of an entry`, because no public operation calls it
   (Context 5).

CNS-018 needs no change to the check. An entry with no element context queries for the type gives
no node (`nodes::context_nodes`). The index of an element holds only the keys of the target nodes
that its context nodes select.

### 6. The pipeline of `validate_element`

`src/v1/element.rs` holds `validate_element`, `element_types` and `ElementValidation`. `src/v1.rs`
declares `mod element;` and re-exports the three items. The steps, in this order:

1. `schema::vendored().element(element_type)`. No match gives the unknown-element-type error. This
   step is first, so an unknown type gives this error for each input. Source: ELV-003 requires the
   error whenever the binding does not recognize the type.
2. `json::read(input.as_ref())`. An error with a limit becomes a limit-exceeded error with the
   same message and limit (ERR-011). Each other reader error stays the parse error of the reader.
   Source: ERR-001.08 maps an input that is not valid JSON to the parse-error category.
3. `Schema::check_element`. One or more failures give `Ok(ElementValidation::new(failures))`, with
   no constraint check (ELV-005).
4. The constraint check of Decision 5 gives `Ok(ElementValidation::new(failures))`. No failure
   gives a valid result.

The errors and results:

| Condition | Caller receives | Source |
|---|---|---|
| An element-type name that `element_types` does not list, compared byte for byte, including `""` and a canonical PascalCase name | `Err`, `Category::UnknownElementType`, message `the element type "<name>" is not an element type of OSCAL 1.2.3`, no limit, no entry | ELV-003 |
| Invalid UTF-8, invalid JSON, a duplicate key, a lone surrogate | `Err`, the `Category::Parse` error of the reader, no limit | ERR-001.08 |
| Nesting depth over 128 | `Err`, `Category::LimitExceeded`, the message of the reader, limit `max-depth` | ELV-004 item 2, ERR-011 |
| A schema fault | `Ok`, invalid, one failure for each fault | ELV-001, ELV-006 |
| A constraint failure of an element that conforms to the schema | `Ok`, invalid, one failure for each failure, with the `id` | ELV-005, CNS-018 |

Each error is fatal for the call, and the caller can correct the input and call again. The
function logs nothing, as the crate logs nothing. The format `{name:?}` writes the type name in
the message, so a control character in the name shows as an escape. A defect of the vendored
schema or manifest panics in `schema::vendored()` or `constraint::vendored()`, as now.

The input rules:

1. `input`: required. Any JSON value is an element: an object, an array or a scalar. The schema
   check decides it. No limit applies to the size.
2. `element_type`: required. It must equal one listed name, byte for byte and with the same case.

Edge cases:

1. A `single-or-many` element (`mapping-collection-mappings`) can be one item or a list. The
   schema walk takes the `anyOf` branch of the value type. The constraint check with `items` true
   starts on each item of a list, and on the element at `$[0]` for one item (Context 5).
2. A scalar or an array for an object type gives one schema fault at `$[0]`.
3. A `document` type, for example `catalog-document`, walks the root branch, so the element must
   hold the root key, for example `catalog`.

### 7. The limits of element validation

`validate_element` uses the JSON reader, so `max-depth` applies to it. The depth counts the
containers of the input, not the virtual array of the location. No limit counts the failures, so
a result lists each failure (ELV-004.03). `element_types` applies no limit. `docs/limits.md`
changes as follows:

1. The Operations cell of `max-depth` names `validate_element` after
   `parse_report_system_security_plan`, and states that over the limit `validate_element` reports
   `Category::LimitExceeded` (ERR-011).
2. The paragraph below the table gets the sentences: `No limit counts the failures of
   validate_element. A result lists each failure, and it never states that its list is
   incomplete.`
3. The last paragraph states that `validate_element` and `element_types` apply no limit to the
   size of their input.

### 8. Ownership of the invariants

1. The element-type names equal the kebab-case names of `names.json`, in code-point order.
   `compile_elements` owns this invariant, because `element_types` and `validate_element` both
   read its list.
2. A result with a schema failure has no constraint failure. `validate_element` owns this
   invariant, because it is the one function that orders the two checks.
3. Each location starts with `$[0]`. `check_element` and `Input::Element` own this invariant,
   because each builds the first step of its locations.
4. One failure has one message in a parse error and in a result. `failure_entry` owns this
   invariant.
5. An incomplete list identifies its limit, and only crate code builds a result. The private
   fields of `ElementValidation` and its two constructors own this invariant.

### 9. The corpus adapters

Two new modules below `src/v1/corpus/` get entries in `ADAPTERS`, in the order of `OPERATIONS`:
`validate-element` after `assessment-period`, and `element-types` after `validate-element`.

| Module | `input_forms` | `expected` |
|---|---|---|
| `validate_element.rs` | `[]` | `["expected-valid", "expected-category", "expected-constraints", "expected-locations"]` |
| `element_types.rs` | `[]` | `["expected"]` |

`src/v1/corpus/input.rs` gets `boolean(case, name) -> Result<bool, String>`. A missing or
non-boolean member gives `<id>: <name> is not a boolean`.

The `validate-element` adapter calls `validate_element` with `input::bytes` and
`input::string(case, "element-type")`:

1. With `expected-category`: an `Ok` gives `<id>: the validation returns a result`. An `Err` goes
   to `check_category`.
2. Otherwise: an `Err` gives `<id>: the validation fails: <error>`. A different `is_valid` gives
   `<id>: valid is <actual>, expected <expected>`.
3. With `expected-constraints` and no limit on the result, the adapter compares pairs of `id`
   and location. The sorted pairs of the failures with an `id` must equal the sorted pairs of
   `input::constraints(case, "expected-constraints")`. Otherwise the adapter gives
   `<id>: constraints <actual> differ from <expected>`.
4. With `expected-locations` and no limit on the result: the sorted locations of the failures must
   equal the sorted `input::strings(case, "expected-locations")`, or the adapter gives
   `<id>: locations <actual> differ from <expected>`.

The `element-types` adapter reads `corpus/1.2.3/<expected>` from the archive as a JSON array of
strings. A missing file or another shape gives an adapter error that names the path. A different
length gives `<id>: <actual> element types, expected <expected>`. The first different item gives
`<id>: element type <index> is <actual>, expected <expected>`.

The change removes the 18 lines of Context 9 from `conformance/expected-failures.txt`. When a case
fails, the build fixes the cause in `src/v1/`. Source: AGENTS.md, rule 7.

### 10. The tests

`src/v1/element/tests.rs` has these tests. Each test cites its scenarios in a `/// spec:` line.
The tests read the inputs from `corpus/1.2.3/elements/` of the pinned archive with
`crate::v1::pattern::tests::pinned_archive`.

| # | Test | spec | Check |
|---|---|---|---|
| 1 | `valid_observation` | ELV-001.01 | `observation-valid.json` as `observation` gives a valid result with no failure and no limit. |
| 2 | `invalid_observation` | ELV-001.02, ELV-006.02 | `observation-missing-collected.json` gives an invalid result with one failure at `$[0]` with a message that is not empty. |
| 3 | `text_and_bytes_give_one_result` | | A `&str`, a `&[u8]` and a `Vec<u8>` of test 2 give equal results. |
| 4 | `lists_the_element_types` | ELV-002.01 | `element_types()` equals `expected/element-types.json` of the archive item by item. It has 244 items in ascending order with no repeat. |
| 5 | `element_types_are_kebab_case` | ELV-002.02 | The list holds `back-matter`, `parameter`, `hash-algorithm` and `back-matter-resource-base64`, and the kebab-case form of each canonical name of the vendored `names.json`. |
| 6 | `each_element_type_gives_a_result` | | Each listed type with the inputs `{}`, `[]` and `1` gives `Ok`. |
| 7 | `unknown_element_type` | ELV-003.01 | `no-such-element`, `Observation`, `observation ` and `""` give `Category::UnknownElementType`, also with the input `{`. The error is not in `Category::Parse`. |
| 8 | `incomplete_failures_identify_a_limit` | ELV-004.01 | `ElementValidation::incomplete` with 100 failures and the limit `max-failures` is invalid, has 100 failures, states the list is incomplete and gives the limit. |
| 9 | `depth_over_the_limit` | ELV-004.02, ERR-011.01, ERR-011.02 | 129 nested arrays as `property` give `Category::LimitExceeded` with the limit `max-depth`, and `is(Category::Parse)` is false. 128 nested arrays give `Ok`. |
| 10 | `lists_each_of_10000_failures` | ELV-004.03 | A `back-matter` element with 10,000 resources, each with one rlink with the `href` `a b`, gives 10,000 failures, no limit and a complete list. |
| 11 | `hash_with_the_wrong_length` | ELV-005.01, ELV-005.03, CNS-018.02 | `hash-wrong-length.json` gives one failure with the `id` `oscal-check-hash-length-SHA2-3-256`, the location `$[0]['value']` and no departure. |
| 12 | `reference_that_the_element_cannot_decide` | ELV-005.02, CNS-018.01 | `responsible-party-unknown-party.json` gives a valid result. |
| 13 | `failure_in_a_list_element` | ELV-005.04 | `mapping-collection-mappings-list.json` gives one failure with the `id` `oscal-metadata-prop-name-values` at `$[0][1]['props'][0]['name']`. |
| 14 | `schema_failure_lists_no_constraint_failure` | ELV-005 | The element of test 11 with the extra member `"x":1` gives one failure, at `$[0]`, with no `id`. |
| 15 | `value_that_the_schema_rejects` | ELV-006.01 | `parameter-selection-out-of-set.json` gives one failure at `$[0]['how-many']`. |
| 16 | `array_with_too_few_items` | ELV-006.03 | `back-matter-empty-resources.json` gives one failure at `$[0]['resources']`. |
| 17 | `failure_in_a_selected_union_branch` | ELV-006.04 | `parameter-select-out-of-set.json` gives exactly one failure, at `$[0]['select']['how-many']`. |
| 18 | `property_name_of_a_parent_entry` | CNS-018.03 | `property-name-of-parent-entry.json` gives a valid result. |
| 19 | `duplicate_component_uuid` | CNS-018.04 | `system-implementation-duplicate-component-uuid.json` gives one failure with the `id` `oscal-system-implementation-component-uuid-index` at `$[0]['components'][1]`. |
| 20 | `dangling_depends_on_link` | CNS-018.05 | `system-implementation-dangling-depends-on.json` gives one failure with the `id` `oscal-system-implementation-component-depends-on-link-index` at `$[0]['components'][0]['links'][0]`, with no departure. |
| 21 | `reader_errors_are_parse_errors` | | The input `{` and the input `{"a":1,"a":2}` as `property` give `Category::Parse` with no limit. |
| 22 | `document_elements` | | `documents/valid/catalog.json` is valid as `oscal-document` and as `catalog-document`, and invalid as `catalog`. `{}` as `oscal-document` gives one failure at `$[0]` with the message `NO_DOCUMENT_TYPE`. |
| 23 | `declared_major_version_is_not_checked` | | `documents/valid/catalog.json` with the `oscal-version` `2.0.0`, as `oscal-document`, gives a valid result (Decision 4). |
| 24 | `schema_failure_carries_no_departure` | | `back-matter-rlink-href-space.json` gives one failure at `$[0]['resources'][0]['rlinks'][0]['href']` with no departure (Decision 2). |
| 25 | `open_enum_accepts_only_listed_values` | | `"SHA-256"` as `hash-algorithm` is valid. `"FOO"` as `hash-algorithm` gives one failure at `$[0]` (Decision 4). |
| 26 | `variant_type_applies_no_union_flag` | | `{"values":["x"]}` as `parameter-with-values` is valid, and the same input as `parameter` gives one failure (Decision 4). |

The tests cite 23 distinct scenarios of the prefixes ELV, ERR and CNS, and no other scenario of
these prefixes.

Other tests:

1. `src/v1/schema/compile.rs`, in its `tests` module: `element_type_names_are_kebab_case` checks
   `Parameter`, `HashAlgorithm`, `BackMatterResourceBase64` and `OscalDocument`.
   `element_types_follow_the_manifest` compiles a synthetic manifest and checks the sorted names,
   the nodes and `items`. `malformed_element_types_are_compile_errors` checks the three errors of
   Decision 3.
2. `src/v1/schema/tests.rs`: `sites_of_one_type_are_equal` reads the vendored `names.json` and the
   vendored schema, resolves each site as a JSON pointer, and checks that the sites of each type
   are equal values. `vendored_element_types` checks 244 element types in ascending order, and
   that the node of each is the node of its first site.
3. `src/v1/corpus/tests.rs`: `adapters_follow_the_operation_order` gets the two new names.
   `element_adapters_report_mismatches` runs the two adapters on synthetic cases, and checks the
   messages `the validation returns a result`, `valid is`, `constraints`, `locations` and `is not
   an array of strings`.

The element tests and the schema tests are unit tests of the crate. Tests 1, 2, 4, 11 to 13 and 15
to 20 read the pinned archive. The corpus run of `run_corpus` is the integration test.

### 11. The record and the documents

1. `openspec/traceability.json` gets three `operations` entries, after
   `oscal_bindings::v1::serialize_bytes`: `oscal_bindings::v1::ElementValidation` with `ELV-001` and
   `ELV-004`, `oscal_bindings::v1::validate_element` with `ELV-001`, `ELV-003`, `ELV-004` and
   `ERR-011`, and `oscal_bindings::v1::element_types` with `ELV-002`.
2. `cargo xtask requirements` sets CNS-018, ELV-001 to ELV-006 and ERR-011 to `implemented`. The
   binding checker with `--write` refreshes the corpus result, the badge and
   `docs/conformance.md`.
3. `xtask/src/surface/tests.rs`: `PUBLIC_OPERATIONS` becomes `[&str; 37]` with the three names, and
   the listing of `current_operations_cover_their_items` gets the lines
   `pub struct oscal_bindings::v1::ElementValidation`, `pub fn oscal_bindings::v1::validate_element`
   and `pub fn oscal_bindings::v1::element_types`.
4. `src/lib.rs`: the module doc names `v1::validate_element` and `v1::element_types`. `src/v1.rs`:
   the module doc names `validate_element`, `element_types` and `ElementValidation`.
5. `README.md`: the note "Early development" names element validation in the public API and drops
   the sentence `It does not validate a standalone element yet.` "What works today" gets the bullet
   "Element validation". The corpus paragraph names the `validate-element` and `element-types`
   cases, and states "253 expected failures". The sentence about the 0.1 release stays, because
   the released crate does not offer element validation.
6. `AGENTS.md`, outside the contract block: rows for `src/v1/element.rs`, `src/v1/element/tests.rs`
   and the two adapters. The row of `src/v1.rs` names the element operations.
7. `DEVELOPING.md`: lines for the two new files below `src/v1/element` and the two new adapters in
   the source layout.

## Risks / Trade-offs

1. [A corpus case gives other failures than the corpus states, because no test runs an element
   through the schema walk now.] → Tests 1 to 26 and the corpus run show the difference. The build
   fixes the cause in `src/v1/` and does not list the case as an expected failure.
2. [A later release of `names.json` has sites with different schema objects for one type, or a
   name with two consecutive uppercase letters.] → `sites_of_one_type_are_equal` fails for the
   first. Test 4 fails for the second when the rule of Context 4 gives another list than the
   corpus. Each failure occurs on the pin move, before a wrong result reaches a caller.
3. [The first call of `element_types` compiles the whole schema.] → The compile runs once for each
   process, and the first `validate_element` or `parse` needs it too.
4. [Three new public items increase the surface.] → Each item has a record entry, and
   `mise run surface` checks the entries (CRL-001).

## Migration Plan

No migration. The change adds items and changes no existing behavior.
