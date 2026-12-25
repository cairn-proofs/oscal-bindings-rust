# Knowledge base index

Use this file first. It tells you which document answers which question. Each document stands alone, and the table
says where to look.

## How to use these documents

1. Read `codebase_info.md` for identity, tools and the generated files that you must not edit.
2. For a code question, go to `components.md` (where code lives) or `interfaces.md` (what is public).
3. For "why is it built this way", go to `architecture.md`.
4. For a task such as moving the pin or adding an operation, go to `workflows.md`.
5. Contract requirement ids (for example ERR-001, PRS-023, SRF-001) are defined in the pinned spec archive, not in this
   repository. This summary does not restate them.

## Documents

| File | Summary | Consult for |
|---|---|---|
| `codebase_info.md` | Identity of the binding, tools, directory map, files written by tools. | First orientation, "which file may I edit". |
| `architecture.md` | Relationship to the contract store, library layers, patterns that differ from Rust defaults, verification layers. | Design questions, why the reader has no recursion, why dead-code gates exist. |
| `components.md` | Each source file and crate with its responsibility, the reader state machine, `xtask`, tests, fuzz crate. | Finding code, understanding the reader. |
| `interfaces.md` | Public API, crate-private API, commands, environment variables, links to the contract store. | API shape, command usage, environment setup. |
| `data_models.md` | `Value`, `Location`, error model types, traceability record, archive paths. | Data shapes and rendering rules. |
| `workflows.md` | Setup, checks, commit hook, pin move, adding an operation, benchmark, fuzzing, CI, OpenSpec changes. | "How do I do X in this repository". |
| `dependencies.md` | Crates, tools, licence policy, external contract inputs. | Adding or reviewing a dependency. |
| `review_notes.md` | Inconsistencies and gaps found while writing these documents. | Knowing what is uncertain or stale. |

## Relationships

```mermaid
graph LR
    I[index.md] --> CI[codebase_info.md]
    CI --> A[architecture.md]
    A --> C[components.md]
    C --> IF[interfaces.md]
    IF --> D[data_models.md]
    A --> W[workflows.md]
    CI --> DEP[dependencies.md]
    R[review_notes.md] -. flags gaps in .-> A
    R -. flags gaps in .-> W
```

## Example questions

- "Where is a duplicate JSON key detected, and what location does the error carry?" See `components.md`, reader section.
- "What must I change when a public operation first calls `read`?" See `architecture.md` (dead-code gates) and
  `workflows.md` (adding a public operation).
- "How do I refresh `docs/conformance.md`?" See `workflows.md` (`mise run check-binding --write`).
- "Why do tests fail with an archive sha256 message?" See `interfaces.md` (environment) and `workflows.md` (setup).

## Scope note

The summary describes the repository at the time it was written. The code is early and changes with each OpenSpec
change. Check `openspec/changes/` and `openspec/changes/archive/` for the most recent intent.
