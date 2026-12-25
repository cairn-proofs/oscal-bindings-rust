# Design

## Context

See `proposal.md` for the motivation and
[#3](https://github.com/cairn-proofs/oscal-bindings-rust/issues/3) for the scope.

These facts constrain the design:

1. The library has no `[dependencies]`. `src/lib.rs` holds `#![forbid(unsafe_code)]`, a crate doc
   comment and `pub mod v1;`. `src/v1.rs` holds the constants `OSCAL_RELEASE` (`"1.2.3"`) and
   `SPEC_VERSION`.
2. `Cargo.toml` sets `edition = "2024"` and `rust-version = "1.85"`. CI runs
   `cargo clippy --workspace --all-targets --locked -- -D warnings`, so each warning fails CI.
3. The record has 179 statuses: 4 `implemented`, 22 `not-offered` and 153 `not-implemented`.
   `badge` is `0.14.0+oscal.1.2.3 | 2% implemented`. ERR-001, ERR-009, ERR-010 and ERR-017 are
   `not-implemented`. `operations` holds two entries, for `OSCAL_RELEASE` and `SPEC_VERSION`.
4. The naming manifest `data/manifest/1.2.3/names.json` holds 244 type names. None of them is
   `Category`, `Entry`, `Error` or `Version`.
5. No operation of the binding reports an error yet. Later issues add them.

## Goals / Non-Goals

**Goals:**

1. One error type that each later operation returns, with no change to its public shape.
2. The tree rule of ERR-009 and the departure form of ERR-017 in one place each.

**Non-Goals:**

1. The mapping of a failure situation to a category. Each later issue maps its own failures.
2. A source error (`std::error::Error::source`). No situation of this change has one.
3. A public constructor. No contract requirement defines one (SRF-001).

## Decisions

### 1. Module and names

`src/v1/error.rs` is a private module of `v1`. `src/v1.rs` gets `mod error;` and
`pub use error::{Category, Entry, Error, Version};`. The public paths are
`oscal_bindings::v1::Category`, `oscal_bindings::v1::Entry`, `oscal_bindings::v1::Error` and
`oscal_bindings::v1::Version`.

1. The types are in `v1`. VER-001 scopes the namespace of the binding to the OSCAL major version.
   The crate root exports only `v1` (decision 3 of the archived change `create-the-crate`).
2. The module `error` is private: each item then has one public path, as the crate root has no
   re-export for the same reason.
3. The type names are the contract terms: "category" (ERR-001), "structured entry" (PRS-006) and
   the "version" property (ERR-010). The naming manifest holds none of the four names.

### 2. `Category`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Category {
    Parse,
    DocumentTypeMismatch,
    NotFound,
    Access,
    UnknownElementType,
    LimitExceeded,
    Read,
    Builder,
    Reference,
    Integrity,
    Resolution,
}
```

The variants are in the order of the list of ERR-001. Each variant has a doc comment that names its
ERR-001 category. A private method `const fn parent(self) -> Option<Category>` gives
`Some(Category::Parse)` for `DocumentTypeMismatch` and `None` for each other variant. The `match`
names each of the eleven variants and has no wildcard arm. Reason: a new variant then fails to
compile until its parent is stated, so the tree of ERR-009 stays in one place.

`parent` is not public. Reason: the issue names `is(Category)` as the one test method, and ERR-009
requires only that test.

### 3. `Error`

```rust
#[derive(Debug)]
#[non_exhaustive]
pub struct Error {
    inner: Box<Inner>,
}

#[derive(Debug)]
struct Inner {
    category: Category,
    message: String,
    path: Option<PathBuf>,
    limit: Option<&'static str>,
    version: Option<Version>,
    entries: Vec<Entry>,
    entries_incomplete: bool,
}
```

Public methods, each with a doc comment:

1. `pub fn category(&self) -> Category`: the most specific category of the error.
2. `pub fn is(&self, category: Category) -> bool`: true when `category` is the category of the
   error or an ancestor of it, by the `parent` chain. False otherwise (ERR-009).
3. `pub fn message(&self) -> &str`.
4. `pub fn path(&self) -> Option<&Path>`.
5. `pub fn limit(&self) -> Option<&'static str>`: the name of the documented limit that stopped
   the operation. `None` when the error carries no limit property (ERR-010 item 1).
6. `pub fn version(&self) -> Option<&Version>`: the version property (ERR-010 item 2).
7. `pub fn entries(&self) -> &[Entry]`.
8. `pub fn entries_incomplete(&self) -> bool`: true when the list of entries holds only some of
   the failures (PRS-012).

`impl fmt::Display for Error` writes the message only. `impl std::error::Error for Error` uses the
default methods.

Decision reasons, one line each:

1. `Box<Inner>`: the fields of `Inner` take 136 bytes on a 64-bit target, and
   `clippy::result_large_err` warns on each function that returns `Result<_, Error>` when `Error`
   takes more than 128 bytes. CI denies warnings. With the box, `Error` takes the size of one
   pointer.
2. `Debug` only, no `Clone` or `PartialEq`: a later issue can add a source error, such as
   `std::io::Error`, that is neither. Removing a derive is a breaking change.
3. `limit()` returns `&'static str`: the issue defines the property as the name of a documented
   limit, and the binding documents each limit as a constant name.
4. `path()` returns `&Path`: the path is a file-system path of a file-path operation (ERR-012).
5. `Display` writes the message only: the producer of the error writes the full text, so the text
   has one source.
6. `#[non_exhaustive]` on `Error`: the issue requires it for each public struct. The private field
   already blocks construction outside the crate, so the attribute changes nothing today.

### 4. `Version`

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Version {
    declared: String,
    active: &'static str,
}
```

1. `pub fn declared(&self) -> &str`: the declared version of the input.
2. `pub fn active(&self) -> &'static str`: the active release.

The crate-private constructor `Version::new(declared: impl Into<String>) -> Version` sets `active`
to `super::OSCAL_RELEASE`. Reason: PRS-027 defines the active release as the release of VER-002,
and `OSCAL_RELEASE` holds it. A producer then cannot give another active release.

### 5. `Entry`

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    location: String,
    message: String,
    id: Option<String>,
    departure: Option<String>,
}
```

1. `pub fn location(&self) -> &str`: the failing location as RFC 9535 Normalized Path text.
2. `pub fn message(&self) -> &str`.
3. `pub fn id(&self) -> Option<&str>`: the manifest `id` of a constraint failure, else `None`.
4. `pub fn departure(&self) -> Option<&str>`: the departure of the entry, else `None` (ERR-017).

### 6. Crate-private constructors

Each constructor is `pub(crate)` and takes `self` by value, so a producer chains them:

1. `Error::new(category: Category, message: impl Into<String>) -> Error`: no path, no property and
   no entry.
2. `Error::with_path(self, path: impl Into<PathBuf>) -> Error`.
3. `Error::with_limit(self, name: &'static str) -> Error`.
4. `Error::with_version(self, version: Version) -> Error`.
5. `Error::with_entries(self, entries: Vec<Entry>) -> Error`: sets the entries, and sets
   `entries_incomplete` to false.
6. `Error::with_incomplete_entries(self, entries: Vec<Entry>, limit: &'static str) -> Error`:
   sets the entries, sets `entries_incomplete` to true, and sets the limit property to `limit`.
7. `Entry::new(location: impl Into<String>, message: impl Into<String>) -> Entry`.
8. `Entry::with_id(self, id: impl Into<String>) -> Entry`.
9. `Entry::with_departure(self, departure: impl Into<String>) -> Entry`.
10. `Version::new(declared: impl Into<String>) -> Version`.

Each `impl` block that holds a constructor has the attribute
`#[cfg_attr(not(test), expect(dead_code, reason = "the operations of later issues build errors"))]`.
Reason: no operation calls a constructor yet, so a build that is not a test build warns
`dead_code`, and CI denies warnings. `expect` warns when the lint no longer fires, so the first
operation that builds an error also removes the attribute. Rust 1.81 made `expect` and `reason`
stable, and the MSRV is 1.85. A check with `rustc` and `clippy-driver` on a copy of this pattern
gave no warning, in the test build and in the other build.

Reason for crate-private constructors: SRF-001 allows a public operation only when a requirement
defines it, and no requirement defines a caller that builds an error. The unit tests are in the
crate, so they build each error by hand, as the issue requires.

### 7. Invariants and their owners

1. The tree of ERR-009: `Category::parent` owns it, because `is` and each later operation read the
   tree from there.
2. The departure form of ERR-017, `D-` and three ASCII digits: `Entry::with_departure` owns it. It
   panics with the message `departure must be D- and three digits: <value>` for another value.
   Reason: the departure comes from the contract data of the binding, not from a caller. A wrong
   value is a defect of the binding, and a panic stops it before it reaches a caller.
3. An incomplete list identifies a limit (PRS-012 items 2 and 3). `with_incomplete_entries` owns
   this rule. It is the one constructor that sets `entries_incomplete` to true, and it also sets
   the limit.
4. The form of `Entry::location`, RFC 9535 Normalized Path text (`$` followed by bracketed,
   single-quoted names and indexes, as in `$['catalog']['metadata']`): the producer of the entry
   owns it. `Entry::new` does not check it. Reason: the producer is the parser of a later issue,
   which knows the location. A check in this change would test only the hand-built values of the
   unit tests, and the type would keep a rule that a later issue can state with the parser.
5. The rest of PRS-012, PRS-027 and ERR-010: the producer of the error owns them. Examples:
   100 entries or more in an incomplete list, and no version property together with a limit
   property. Another example: no property that the contract does not define for the situation.
   Reason: each rule depends on the situation of the operation, which the error type does not
   know.

### 8. Errors and input validation

No public method of this change fails or panics. Each accessor reads a field. The one failure is
the panic of decision 7 item 2. It is fatal, the caller is crate code, and nothing logs it. The
change reads no external input: each value comes from crate code through a crate-private
constructor.

### 9. The tests

The unit tests are a `#[cfg(test)] mod tests` in `src/v1/error.rs`. Each test builds its errors
with the constructors of decision 6. A test-only `const ALL: [Category; 11]` holds each variant
once.

1. `err_009_01_subcategory_is_in_its_parent`: a `DocumentTypeMismatch` error. `category()` is
   `DocumentTypeMismatch`, and `is` is true for `DocumentTypeMismatch` and for `Parse`.
2. `err_009_02_parent_is_not_in_its_subcategory`: a `Parse` error. `is(Parse)` is true and
   `is(DocumentTypeMismatch)` is false.
3. `err_009_03_reference_error_is_not_parse_or_not_found`: a `Reference` error. `is(Reference)` is
   true, and `is(Parse)` and `is(NotFound)` are false.
4. `err_009_04_integrity_error_is_not_parse_or_reference`: an `Integrity` error. `is(Integrity)` is
   true, and `is(Parse)` and `is(Reference)` are false.
5. `err_009_05_resolution_error_is_not_parse_or_reference`: a `Resolution` error.
   `is(Resolution)` is true, and `is(Parse)` and `is(Reference)` are false.
6. `tree_has_one_edge`: for each pair `(a, b)` of `ALL`, an `a` error gives `is(b)` true exactly
   when `a == b` or `(a, b)` is `(DocumentTypeMismatch, Parse)`. The test also asserts that the 11
   items of `ALL` are distinct.
7. `err_010_01_limit_property_is_present`: a `Parse` error with the limit `max-bytes` and a
   `LimitExceeded` error with the same limit. For each, `limit()` is `Some("max-bytes")`. This test
   also shows that the property is independent of the category.
8. `err_010_02_error_within_each_limit_has_no_limit_property`: a `Parse` error with two entries
   from `with_entries`. `limit()` is `None` and `entries_incomplete()` is false.
9. `version_property_holds_declared_and_active`: a `Parse` error with `Version::new("2.0.0")`.
   `declared()` is `"2.0.0"` and `active()` equals `OSCAL_RELEASE`. An error with no version
   property gives `version()` `None`.
10. `incomplete_entries_identify_a_limit`: `with_incomplete_entries` with 100 entries and the limit
    `max-entries`. `entries().len()` is 100, `entries_incomplete()` is true and `limit()` is
    `Some("max-entries")`.
11. `err_017_entry_departure`: an entry with no departure gives `departure()` `None`. An entry
    with the departure `D-001` and the id `oscal-control-prop-name` gives `Some("D-001")` and
    `Some("oscal-control-prop-name")`. `location()` and `message()` give the values of `new`. The location of the test is the
    Normalized Path `$['catalog']['metadata']`.
12. Three `#[should_panic(expected = "departure must be")]` tests:
    `departure_rejects_two_digits` for `D-01`, `departure_rejects_four_digits` for `D-0001`, and
    `departure_rejects_another_prefix` for `X-001`.
13. `path_is_present_only_when_set`: `with_path("catalog.json")` gives
    `Some(Path::new("catalog.json"))`. An error with no path gives `None`.
14. `display_writes_the_message`: `to_string()` equals the message.
15. `error_is_send_sync_static`: a generic function with the bound
    `T: std::error::Error + Send + Sync + 'static` accepts `Error`. The test fails to compile when
    a later field breaks the bound.
16. `error_is_one_pointer`: `size_of::<Error>()` equals `size_of::<usize>()`.

Each test is a unit test. No test needs `OSCAL_SPECS_ARCHIVE`, a file or the network.

### 10. The record

1. `operations` gets four entries, in name order after the two current entries:
   1. `{"name": "oscal_bindings::v1::Category", "requirements": ["ERR-001", "ERR-009"]}`
   2. `{"name": "oscal_bindings::v1::Entry", "requirements": ["ERR-017"]}`
   3. `{"name": "oscal_bindings::v1::Error", "requirements": ["ERR-001", "ERR-009", "ERR-010"]}`
   4. `{"name": "oscal_bindings::v1::Version", "requirements": ["ERR-010"]}`
2. ERR-001, ERR-009, ERR-010 and ERR-017 get the status `implemented`. Reason: the issue names
   these four as its contract, and SRF-016 requires `implemented` for each cited identifier.
3. The public accessors `Error::message`, `path`, `entries` and `entries_incomplete`, and
   `Entry::location`, `message` and `id`, are members of the types of items 1.2 and 1.3. SRF-003
   says that the entry of a type covers the members of the type. They are public because issue 3
   items 2 and 4 require that `Error` holds a message, a path, the entries and the state of the
   list, and that `Entry` holds a location, a message and an `id`, and a caller can read each
   one (PRS-006). PRS-006, PRS-012 and ERR-012 define the content of these members. The record
   does not cite them and they stay `not-implemented`, because SRF-016 requires `implemented` for
   each cited identifier, and the operations that fill these members come from later issues.
   Making the accessors crate-private would drop what the issue requires.
4. `Entry` cites ERR-017 and not PRS-006. Reason: PRS-006 requires a parse operation that carries
   the entries, which a later issue adds. ERR-017 defines what a caller reads from an entry.
5. `mise run check-binding --write` refreshes `badge` and `docs/conformance.md`. The expected badge
   is `0.14.0+oscal.1.2.3 | 5% implemented`: 8 of 157 statuses that are not `not-offered`, rounded
   down (SRF-017).

### 11. Documentation

1. The crate doc comment of `src/lib.rs` states that `v1` holds the version constants and the error
   model of the first OSCAL major version.
2. The module doc comment of `src/v1.rs` states the same for the module.
3. The layout block of `DEVELOPING.md` changes the line of `src/v1.rs` to
   `src/v1.rs             OSCAL_RELEASE, SPEC_VERSION, re-exports of the error model`, and adds the
   line `src/v1/error.rs       Category, Error, Entry, Version and their unit tests` after it.

## Risks / Trade-offs

1. [A later issue needs a public constructor] → That issue adds it, together with the
   requirement that defines it. The crate-private constructors stay.
2. [A later contract release adds a category] → `Category` is `#[non_exhaustive]`, so the new
   variant is not a breaking change for a caller. The `match` of `parent` fails to compile until
   the new variant gets its parent.
3. [The panic of `with_departure` reaches a caller in a release build] → The departure values come
   from contract data that the pin fixes. The three panic tests of decision 9 item 12 prove the
   form check. A bad value is a defect of the binding and not of the input.
