# Tasks

Each command runs in the repository root, in a shell that loads the mise environment, so the
shell has `OSCAL_SPECS_ARCHIVE`. Run `mise run archive` first when `.cache/` has no archive.
Decision numbers refer to `design.md`.

## 1. The canonical form

- [x] 1.1 Add `ryu-js = "1.0.4"` to a new `[dependencies]` table of `Cargo.toml` (decision 3).
  Write `src/v1/json/canonical.rs` with `DATETIME_KEYS`, `CanonicalError` and its `Display`, and
  `canonical_form` (decisions 2 to 6), and its ten unit tests of decision 10. Add
  `pub(crate) mod canonical;` to `src/v1/json.rs` (decision 1 item 1). Run
  `cargo build --workspace` to add `ryu-js` to `Cargo.lock`, and
  `cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1 > /dev/null` to add it to
  `fuzz/Cargo.lock` (decision 11). Verify that
  `cargo test -p oscal-bindings --lib --locked v1::json::canonical` passes with the ten tests of
  decision 10, that `cargo build --workspace --locked` exits 0 and prints no warning, and that
  `git diff fuzz/Cargo.lock` adds only the `ryu-js` package entry and a `dependencies` list with
  `"ryu-js"` to the `oscal-bindings` entry.
- [x] 1.2 Update the first comment of `deny.toml` and the section "Library crate" of
  `.agents/summary/dependencies.md` as decision 12 items 3 and 4 state. Verify that
  `cargo deny check` exits 0, and that
  `cargo tree -p oscal-bindings -e normal --depth 1` prints the line of `oscal-bindings` and one
  line for `ryu-js v1.0.4`, and no other line.

## 2. The archive tests of the canonical form

- [x] 2.1 Add the four tests of decision 10 for `src/v1/json/tests.rs`:
  `canonical_json_md_examples_normalize`, `canonical_json_md_lists_the_datetime_keys`,
  `corpus_documents_canonicalize` and `deepest_tree_canonicalizes_on_a_small_stack`. Update the
  module doc comment of the file to name the canonical form tests. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::json::tests` passes with eleven tests and one
  ignored test, and that `grep -c '#\[test\]' src/v1/json/tests.rs` prints 12.

## 3. SHA-1 and the UUID version 5 function

- [x] 3.1 Write `src/v1/uuid/sha1.rs` with `digest` (decision 9) and its four unit tests of
  decision 10. Write `src/v1/uuid.rs` with the module doc comment and `mod sha1;`, and add the
  declaration of decision 1 item 3 to `src/v1.rs`. Verify that
  `cargo test -p oscal-bindings --lib --locked v1::uuid::sha1` passes with the four tests, and
  that `cargo build --workspace --locked` exits 0 and prints no warning.
- [x] 3.2 Add `Uuid`, `Uuid::from_u128`, `Uuid::v5`, its `Display`,
  `BACK_MATTER_RESOURCE_NAMESPACE` and `RESOLVED_CATALOG_NAMESPACE` to `src/v1/uuid.rs`
  (decision 8), and its module `tests` with `URL_NAMESPACE` and the four tests of decision 10.
  Verify that `cargo test -p oscal-bindings --lib --locked v1::uuid` passes with eight tests:
  the four tests of `v1::uuid::tests` and the four tests of `v1::uuid::sha1::tests`.

## 4. Documentation and verification

- [x] 4.1 Update `DEVELOPING.md` and the table "Where code lives" in the binding notes of
  `AGENTS.md`, outside the contract store markers, as decision 12 items 1 and 2 state. Verify that
  each path in the layout block of `DEVELOPING.md` exists in the working tree, and that
  `git diff AGENTS.md` changes no line between `<!-- BEGIN oscal-bindings-specs -->` and
  `<!-- END oscal-bindings-specs -->`.
- [ ] 4.2 Verify that `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo deny check` each
  exit 0. Verify that `cargo +1.85 build --workspace --locked` exits 0 with no warning, and that
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::json::canonical` and
  `cargo +1.85 test -p oscal-bindings --lib --locked v1::uuid` pass. Verify that
  `RUSTFLAGS='--cfg fuzzing' cargo build -p oscal-bindings --locked --target-dir target/fuzzing-check`
  exits 0 and prints no warning, and that `cargo +nightly fuzz build --sanitizer none read_json`
  exits 0 and leaves `fuzz/Cargo.lock` as task 1.1 wrote it.
- [ ] 4.3 Verify that `mise run check-binding` prints `binding check: ok`, and that
  `git diff --exit-code openspec/traceability.json docs/conformance.md docs/limits.md` exits 0
  (decision 13).
