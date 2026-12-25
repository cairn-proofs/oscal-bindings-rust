# Data models

## JSON tree (`Value`)

| Variant | Holds | Rule |
|---|---|---|
| `Null` | nothing | Literal `null`. |
| `Bool` | `bool` | Literals `true` and `false`. |
| `Number` | `String` | The input text, which matches the JSON number grammar. The reader never converts it. |
| `String` | `String` | Decoded text, after JSON escapes. |
| `Array` | `Vec<Value>` | Items in document order. |
| `Object` | `Vec<(String, Value)>` | Members in document order, with decoded names. Duplicate names are rejected by the reader. |

Depth is the number of arrays and objects open at one point. `[[]]` has depth 2 and a scalar root has depth 0. The
reader accepts `MAX_DEPTH` (128) and rejects one more level with the limit property `max-depth`.

## Location

`Location` is a list of `Step` values (`Name(&str)` or `Index(usize)`). The root has no step and renders as `$`.
`Display` writes an RFC 9535 Normalized Path:

- index: `[n]` with no leading zero;
- name: `['` + escaped name + `']`;
- escapes: `\b \t \n \f \r` for U+0008, U+0009, U+000A, U+000C and U+000D, `\u00xx` (lowercase hex) for other characters below
  U+0020, `\'` for a single quote, `\\` for a reverse solidus. All other characters, including `"` and U+007F, render as
  themselves.

Two locations are equal when their steps are equal.

## Error model

```mermaid
classDiagram
    class Error {
        -inner: Box~Inner~
        +category() Category
        +is(Category) bool
        +message() &str
        +path() Option~&Path~
        +limit() Option~&'static str~
        +version() Option~&Version~
        +entries() &[Entry]
        +entries_incomplete() bool
    }
    class Inner {
        category
        message
        path
        limit
        version
        entries
        entries_incomplete
    }
    class Entry {
        location: String
        message: String
        id: Option~String~
        departure: Option~String~
    }
    class Version {
        declared: String
        active: &'static str
    }
    Error *-- Inner
    Inner o-- Entry
    Inner o-- Version
```

- `limit` is independent of the category. It names a limit documented in `docs/limits.md`.
- `entries_incomplete` is true only through `with_incomplete_entries`, which also sets the limit that stopped the
  collection.
- `Version.active` is always `OSCAL_RELEASE`.
- `Entry.location` is Normalized Path text. `Entry.departure` is `D-` and three digits, or `None`.
- Category tree: `Parse` has the child `DocumentTypeMismatch`. The other nine categories are roots with no children.

## Traceability record (`openspec/traceability.json`)

| Field | Content |
|---|---|
| `format` | Record format number. |
| `pin.archive`, `pin.sha256` | URL of the release asset and the content hash of the pinned archive. |
| `operations` | One entry for each public operation: `name` (Rust path) and `requirements` (contract ids). |
| `requirements` | A status for each requirement of the pinned index: `implemented`, `not-implemented` or `not-offered`. `cargo xtask requirements` derives it from the tests and `conformance/not-offered.txt`. |
| `corpus` | `cases`, `failed` and `expected` of the pinned corpus (SRF-019). The checker writes it from the results file. |
| `badge` | Text for the README badge. The checker rewrites it. |

## Archive layout used by this repository

The pinned archive has one top directory. The paths below it that this repository reads: `VERSION`,
`schemas/1.2.3/oscal_complete_schema.json`, `manifest/1.2.3/names.json`, `manifest/1.2.3/constraints.json`,
`corpus/1.2.3/documents/{valid,invalid}/*.json`, `templates/binding/**`, `evaluator/**`.
