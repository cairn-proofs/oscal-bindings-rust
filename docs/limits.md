# Limits

Each limit of the binding is in this table. A limit that this file does not list does not exist.
Each issue that adds an operation adds the operation to the Operations column of each limit that
applies to it.

| Name | Value | Measure | Operations |
|---|---|---|---|
| `max-depth` | 128 | The number of arrays and objects that are open at one point of the input. `[[]]` has depth 2, and a scalar root has depth 0. | The JSON reader of the crate, which each JSON parse operation uses. No public operation exists yet. |

No limit counts the structured entries of a parse error. A parse error carries each entry, and it never states that
its list of entries is incomplete.
