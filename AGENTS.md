Specs of the stores under `references:` in `openspec/config.yaml` are part of the requirements. Run `openspec context`
to list them and `openspec show <id> --type spec --store <store-id>` to read one.
<!-- BEGIN oscal-bindings-specs -->
## OSCAL bindings contract store

The contract store owns the text between the two marker lines of this block. The install script rewrites the block on
each run, so do not edit it. Write the notes of this binding outside the markers. The block comes from
`templates/binding/AGENTS.md` of the spec artifact that this binding pins.

A citation such as [PRS-001] names a requirement that this binding implements. It resolves in `openspec/specs/` of the
pinned spec artifact. The spec artifact holds the specs of the capabilities that a binding implements, and no other
spec. Do not cite a requirement that the contract store implements.

### The contract store and this binding

1. The contract store,
   [cairn-proofs/oscal-bindings-specs](https://github.com/cairn-proofs/oscal-bindings-specs), holds the
   language-neutral contract: the capability specs, the vendored NIST OSCAL JSON Schema, the naming manifest, the
   conformance corpus and the binding templates. It holds no binding code.
2. This binding implements the contract in one programming language. It holds its code, its binding-local
   requirements, its traceability record and its expected conformance failures.
3. Dependencies go from this binding to the contract store, never back. Do not put the state of this binding in the
   contract store: no defect, no expected failure, no supported version, and no link to an issue of this binding.

### How this binding reads the contract store

1. Builds, conformance runs and checks use only the release archive that this binding pins by its sha256 [VER-005].
   Do not read the `main` branch of the contract store. The archive file can be at any path, in this repository or
   outside it. `OSCAL_SPECS_ARCHIVE` names the file for the pre-commit hook, and `--archive` names it for the install
   script.
2. Do not copy a contract file of the contract store into this binding and edit it. The schemas, the manifest and the
   corpus come from the pinned archive without change.
3. No step of an install, of a pin move or of a build needs a clone of the contract store, and none needs a checkout
   of a tag.

### The contract rules that this binding follows

1. A contract requirement defines each public operation, or the operation is binding-local [SRF-001]. A
   binding-local operation adds no contract behavior [SRF-002].
2. A binding-local requirement is in `openspec/specs/` of this binding. Its identifier uses a prefix of this binding
   from `openspec/spec-ids.yaml`, never a prefix of the contract store [SRF-010].
3. The traceability record, `openspec/traceability.json` by default, holds one entry for each public operation
   [SRF-003]. Each contract identifier in it is in the requirement index of the pinned archive [SRF-016].
4. The record also holds `pin`, a status for each requirement in the index [SRF-016], the `badge` text [SRF-017], and
   optionally the result of the corpus [SRF-019]. `pin` is the only place that holds the pin of this binding.
   `pin.archive` is the URL of the release asset that holds the pinned archive [SRF-015], and `pin.sha256` fixes the
   content. The workflow `pin-move-check.yml` compares `pin.sha256` with the hashes that each release publishes.
5. This binding keeps its expected conformance failures in its own repository [VER-007].
6. This binding can run the evaluator that the pinned archive ships in `evaluator/<language>/`. A JavaScript or Python
   binding keeps the files of its copy with no change, and gives the `language` and the `path` of the copy in the member
   `evaluator` of the record. On each pin move, copy the directory again. Do not edit a file of the copy [SRF-020]. A Go
   binding requires the module `github.com/cairn-proofs/oscal-bindings-specs/evaluator/go` at the version of the pin, with
   no `replace` directive, and keeps no `go.work` file and no `vendor/` copy of the module at its root [SRF-024]. It
   commits `go.mod` and `go.sum`, and gives `language` `go` and the module `version` in the member `evaluator`, with no
   `path` [SRF-023].

### Where a change goes

1. A change to the code of this binding, or to a binding-local requirement that meets [SRF-002], is a change in this
   repository.
2. A change to the contract goes to the
   [contract store issue tracker](https://github.com/cairn-proofs/oscal-bindings-specs/issues). Examples: an
   operation that does not meet [SRF-002], a defect in a contract store spec, the corpus or the manifest, and a rule
   that this binding cannot meet. Do not work around the contract in this binding.
3. A binding-local operation that another binding also needs goes to the contract store issue tracker for promotion.
   When a pinned release defines it, follow [SRF-005].
4. A pin move has these steps:
   1. Edit `sha256` in `pin`.
   2. Run `templates/binding/bin/install.sh` of the new spec artifact. Give it `--archive <new file>`, or set
      `OSCAL_SPECS_ARCHIVE` to the new file. Give no `--sha256`. Give the same `--record`, `--hooks-dir` and
      `--openspec` options as the first install. When the first install gave `--store-dir`, give another directory,
      because a store directory holds the store of one release. The script writes the new `pin.archive` URL, this
      block, and the pre-commit hook.
   3. With `--openspec`, set the `id` of the `references` entry in `openspec/config.yaml` to the store id that the
      script prints.
   4. Give a status to each new requirement, and apply the requirements of the new release. Give `not-offered`, as
      [SRF-016] states, to each conditional requirement of a feature that this binding does not offer, also when the
      requirement is not new.
   5. Run the script again to refresh `badge` and to write the conformance report. Commit the report.

### Checks before each commit

The pre-commit hook reads `pin.sha256` from the staged record, and verifies the archive file that `OSCAL_SPECS_ARCHIVE`
names by that hash. The hook fails when the variable is not set or names no file. Its message holds the `pin.archive`
URL. Then it runs the binding checker of that archive on the staged files. When the staged files hold
`openspec/spec-ids.yaml`, it also runs `openspec validate --all --strict`. The binding checker checks the traceability
record: its contract identifiers, its statuses, its corpus result and its badge. It also checks the conformance report,
`docs/conformance.md` by default, which restates the record. For a binding that has `openspec/spec-ids.yaml`, it also
applies the identifier rules of the contract store to the specs of this binding. Each failure starts with the name of
its rule. Fix the cause. Run the checker with `--write` to refresh `badge` and to write the report, and commit the
report with the record. Do not skip the hook with `--no-verify`.

### When this binding uses OpenSpec

This section applies when this binding has `openspec/spec-ids.yaml`.

1. Setup: run the install script with `--openspec`. It writes `openspec/spec-ids.yaml` and a scaffold
   `openspec/config.yaml` when they do not exist. It also registers the pinned archive as an OpenSpec store.
2. Work against the pinned version: the `references` entry of `openspec/config.yaml` names the store id of the pinned
   archive. The install script prints the id. Do not use a git clone of the contract store for a released version.
3. Work against another released version, such as the planning of a pin move: register the archive of that release
   under its own store id, and reference that id for the planning. `README.md` of the templates gives the commands.
4. The binding checker enforces these authoring rules:
   1. Each requirement heading and each scenario heading holds its identifier.
   2. `next` in the ledger is above the number of each requirement of its prefix. A new requirement and a new scenario
      take the next numbers.
   3. Each capability has one prefix. A prefix of the contract store is not allowed [SRF-010].
   4. An identifier is never reused.
   5. A citation has the form `[PREFIX-NNN]`, or `[PREFIX-NNN.NN]` for a scenario.
   6. A citation names a requirement that is above it in its spec.
   7. A scenario is not renamed and not removed in place.
   8. A link to a spec heading resolves.
   9. A citation with a prefix of the contract store names a live or retired identifier of a capability that a binding
      implements.
   10. A new prefix enters the ledger in the commit that writes the first requirement of its capability, through
       `spec-ids prefix add`. Every other ledger change, such as `retire` and `sync`, is in the commit that syncs or
       archives a change. Each removed identifier gets a `retired` entry.
<!-- END oscal-bindings-specs -->

## Binding notes

This binding is in Rust. `DEVELOPING.md` states the tools, the commands and the spec pin. Detailed documentation is in
`.agents/summary/`; read `.agents/summary/index.md` first.

### Where code lives

| Path | Role |
|---|---|
| `src/v1.rs` | Public surface: `OSCAL_RELEASE`, `SPEC_VERSION`, the error model re-exports, the facade items, the parse operations, the report forms and `Report`, the validity check `is_valid`, the serialize operations, the element operations `ElementValidation`, `element_types` and `validate_element`, the back-matter builders `HashBuilder`, `RlinkBuilder`, `ResourceBuilder` and `DocumentIdInput`, and the resolution items `resolve_import`, `ImportReference`, `ResolvedImport`, `Resolver`, `ResolverError` and `Retrieved`. |
| `src/v1/builder.rs` | The back-matter builders `HashBuilder`, `RlinkBuilder`, `ResourceBuilder` and `DocumentIdInput`, and their shared check-and-decode pipeline. |
| `src/v1/builder/tests.rs` | The scenario tests and synthetic-element tests of the back-matter builders. |
| `src/v1/facade.rs` | `DocumentFacade`, `DocumentBody`, `AssessmentPeriod`, the common accessors and the assessment-period walk. |
| `src/v1/facade/tests.rs` | The scenario tests and the synthetic-document tests of the facade and the assessment period. |
| `src/v1/parse.rs` | `parse`, `is_valid`, `parse_file`, the eight typed parsers, and the parse pipeline. |
| `src/v1/parse/tests.rs` | The scenario tests, the corpus tests, the validity check tests and the 50 MiB test of the parse operations. |
| `src/v1/parse/report.rs` | `Report` and the ten report forms of PRS-031. |
| `src/v1/parse/report/tests.rs` | The scenario tests of the report forms. |
| `src/v1/serialize.rs` | The sealed `Document` trait, `serialize` and `serialize_bytes`. |
| `src/v1/serialize/tests.rs` | The canonical-form, key-order, null and output-path tests of serialization. |
| `src/v1/element.rs` | `ElementValidation`, `element_types`, `validate_element`, and the element-validation pipeline. |
| `src/v1/element/tests.rs` | The scenario tests of the element-type list and standalone element validation. |
| `src/v1/error.rs` | `Category`, `Error`, `Entry`, `Version`. Only crate code builds them. |
| `src/v1/json.rs`, `json/read.rs`, `json/location.rs` | Crate-private JSON tree, reader, and RFC 9535 location rendering and order. |
| `src/v1/json/canonical.rs` | Crate-private canonical form of `docs/canonical-json.md` of the pinned archive and RFC 8785. |
| `src/v1/json/tests.rs` | Corpus tests, canonical form tests, small-stack tests, the `docs/limits.md` test, and the ignored benchmark. |
| `src/v1/model.rs` | The module doc, the declarations and the re-exports of the generated typed model. |
| `src/v1/model/types.rs`, `model/scalar.rs`, `model/codec.rs`, `model/keys.rs` | The generated model files. `cargo xtask gen` writes them; never edit by hand. |
| `src/v1/model/tests.rs` | The tests of the generated model, with the GEN-005 and GEN-006 citations. |
| `src/v1/codec.rs` | The crate-private decoder and encoder of the typed model, and the one JSON writer. |
| `src/v1/codec/tests.rs` | The behavior tests, the scenario-vector tests and the corpus round trip of the codec. |
| `src/v1/pattern.rs`, `pattern/translate.rs` | The pattern translator, the compiled pattern and the cache of `docs/regex.md`. |
| `src/v1/pattern/tests.rs` | The PRS-007 scenario-vector tests and the archive tests of the patterns. |
| `src/v1/query.rs`, `query/parse.rs`, `query/eval.rs` | The RFC 9535 query engine of the manifest queries: the parser, the evaluation, the nodes with their locations and the union, and the queries on an array that holds one node. |
| `src/v1/query/tests.rs` | The RFC 9535 cases, the union and order tests, the archive tests of the manifest queries, and the ignored benchmark. |
| `src/v1/constraint.rs`, `constraint/load.rs`, `constraint/nodes.rs`, `constraint/key.rs`, `constraint/kinds.rs` | The constraint check of the seven kinds: the load of the vendored manifest, the context and target nodes, the keys, the kinds and the failures by entry position. |
| `src/v1/constraint/tests.rs` | The CNS scenario tests, the corpus tests of the constraint cases and the valid documents, and the ignored benchmark. |
| `src/v1/datatype.rs`, `datatype/datetime.rs`, `datatype/uri.rs`, `datatype/base64.rs` | The datatype checks of PRS-016 to PRS-019, PRS-028 and PRS-033, the datetime type of PRS-008, the RFC 3986 parser and reference resolution, and the base64 decoder. |
| `src/v1/datatype/tests.rs` | The scenario-vector tests and the archive tests of the datatype checks. |
| `src/v1/resolve.rs` | `Resolver`, `Retrieved`, `ResolverError`, `ImportReference`, `ResolvedImport` and `resolve_import`, and the pipeline of import reference resolution. |
| `src/v1/resolve/tests.rs` | The scenario tests and the digest tests of import reference resolution. |
| `src/v1/schema.rs`, `schema/compile.rs`, `schema/check.rs`, `schema/departure.rs`, `schema/number.rs` | The schema check of PRS-004, PRS-013, PRS-014, PRS-021, PRS-022, PRS-030 and PRS-032, the departure index and the number keywords. |
| `src/v1/schema/version.rs` | The declared version, its major number and the rule of PRS-026. |
| `src/v1/schema/tests.rs` | The scenario tests, the archive tests, the small-stack test and the ignored benchmark of the schema check. |
| `src/v1/corpus.rs` | The corpus runner: it selects the cases, runs the adapters and reconciles the run with the file and the record. |
| `src/v1/corpus/input.rs` | The shared readers of case inputs and expected values. |
| `src/v1/corpus/round_trip.rs`, `corpus/parse.rs`, `corpus/parse_typed.rs`, `corpus/parse_file.rs` | The adapters of the round-trip, parse, parse-typed and parse-file operations. |
| `src/v1/corpus/parse_report.rs`, `corpus/parse_report_file.rs`, `corpus/parse_report_typed.rs` | The adapters of the parse-report, parse-report-file and parse-report-typed operations. |
| `src/v1/corpus/assessment_period.rs` | The adapter of the assessment-period operation. |
| `src/v1/corpus/facade.rs` | The adapter of the facade operation. |
| `src/v1/corpus/resolve_import.rs` | The adapter of the resolve-import operation. |
| `src/v1/corpus/validate_element.rs` | The adapter of the validate-element operation. |
| `src/v1/corpus/element_types.rs` | The adapter of the element-types operation. |
| `src/v1/corpus/build_resource.rs` | The adapter of the build-resource operation. |
| `src/v1/corpus/build_hash.rs` | The adapter of the build-hash operation. |
| `src/v1/corpus/build_rlink.rs` | The adapter of the build-rlink operation. |
| `src/v1/corpus/tests.rs` | The unit tests of the runner and the archive-backed corpus run. |
| `src/v1/uuid.rs`, `uuid/sha1.rs` | UUID versions 4 and 5, the two namespace constants, and SHA-1. |
| `src/fuzzing.rs`, `fuzz/` | Fuzz entry points (`--cfg fuzzing` only) and the libFuzzer crate. `fuzz/` is its own workspace. |
| `xtask/` | Archive reader that the tests share, and `cargo xtask vendor`, which writes `data/`, and the counting allocator of the benchmarks. |
| `xtask/src/requirements.rs` | The test scanner, the derivation of `requirements`, and the record writer. |
| `xtask/src/surface.rs` | The reader of the public-api listing and the surface check. |
| `xtask/src/release.rs`, `release/tests.rs` | The tag and corpus-result checks of the release gate, and their tests. |
| `.github/workflows/release.yml` | The tag release workflow and the dry run on `main`. |
| `xtask/src/generate.rs`, `generate/tests.rs` | The generator of `src/v1/model/`, its unit tests and its archive tests. |
| `xtask/src/headers.rs` | The license header text, the path classes, the check and the fix mode. |
| `xtask/tests/record.rs` | The test that runs the binding checker of the pinned archive. |
| `data/` | Vendored files of the pinned archive. Never edit by hand; `cargo xtask vendor` writes them. |
| `conformance/expected-failures.txt` | The expected failures of this binding, one case identifier and a reason on each line (VER-007). |
| `conformance/not-offered.txt` | The conditional requirements that this binding does not offer, one identifier and a reason on each line. |
| `openspec/traceability.json`, `docs/conformance.md` | Record and its report. The checker with `--write` refreshes `badge` and the report. |
| `docs/provenance.md` | The consumer check of a released crate and the provenance statement of `0.0.0`. |
| `docs/limits.md` | Every documented limit. A limit that is not in this table does not exist. |

### Repo-specific rules

1. Tests that need the pinned archive fail when `OSCAL_SPECS_ARCHIVE` is missing and never skip. Run
   `mise run archive` in each clone and worktree, and run commands in a shell that loads the mise environment.
2. The reader keeps open containers on the heap and does not recurse. Keep it that way. The depth limit protects
   `Value::visit` and the drop of a tree, which do recurse.
3. Code that no public operation uses yet has `expect(dead_code)` or `expect(unused_imports)` attributes (`v1.rs`,
   `json.rs`, `error.rs`). The first public use makes the attribute unfulfilled, and `-D warnings` then fails. Remove the
   attribute in the same change.
4. A new public operation needs an `operations` entry in `openspec/traceability.json` and, for a limit it uses, a row
   update in `docs/limits.md`. `mise run surface` fails for a public item with no entry.
5. `.githooks/pre-commit` needs `core.hooksPath` set to `.githooks`, `node`, `openspec`, and `OSCAL_SPECS_ARCHIVE`.
6. The pin move is described in `DEVELOPING.md`. This binding runs the install script without `--openspec` and sets the
   store id in `openspec/config.yaml` by hand.
7. A new adapter is a module below `src/v1/corpus/` with an entry in `ADAPTERS`. The change removes the `not run:`
   line of each case that the adapter runs and that passes, and replaces the line of each case that runs and fails as
   an accepted defect with the reason for the failure. The first adapter removes the `expect(dead_code)` attribute of
   `Case::value`.
8. `cargo xtask requirements` writes `requirements` of `openspec/traceability.json`. A test cites a requirement in its
   name or in a `/// spec:` line. Never edit a status by hand. Run the command, then
   `mise run check-binding --write`, and commit the record and `docs/conformance.md`.

## Custom Instructions
<!-- This section is for human and agent-maintained operational knowledge.
     Add repo-specific conventions, gotchas, and workflow rules here.
     This section is preserved exactly as-is when re-running codebase-summary. -->

1. Run `mise run archive` before the first commit in a clone.
