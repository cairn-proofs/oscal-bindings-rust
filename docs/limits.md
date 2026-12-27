# Limits

Each limit of the binding is in this table. A limit that this file does not list does not exist.
Each issue that adds an operation adds the operation to the Operations column of each limit that
applies to it.

| Name | Value | Measure | Operations |
|---|---|---|---|
| `max-depth` | 128 | The number of arrays and objects that are open at one point of the input. `[[]]` has depth 2, and a scalar root has depth 0. | The JSON reader of the crate, used by `parse`, `is_valid`, `DocumentFacade::parse`, `parse_file`, `DocumentFacade::parse_file`, `parse_assessment_plan`, `parse_assessment_results`, `parse_catalog`, `parse_component_definition`, `parse_mapping_collection`, `parse_plan_of_action_and_milestones`, `parse_profile`, and `parse_system_security_plan`. |

No limit counts the structured entries of a parse error. A parse error carries each entry, and it never states that
its list of entries is incomplete. The constraint step of the parse operations and of `is_valid` adds no limit.
A parse error carries one entry for each constraint failure.

`serialize` and `serialize_bytes` apply no limit. A parse operation applies no limit to the size of its input.
