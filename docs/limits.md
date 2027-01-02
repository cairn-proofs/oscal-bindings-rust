# Limits

Each limit of the binding is in this table. A limit that this file does not list does not exist.
Each issue that adds an operation adds the operation to the Operations column of each limit that
applies to it.

| Name | Value | Measure | Operations |
|---|---|---|---|
| `max-depth` | 128 | The number of arrays and objects that are open at one point of the input. `[[]]` has depth 2, and a scalar root has depth 0. | The JSON reader of the crate, used by `parse`, `is_valid`, `DocumentFacade::parse`, `parse_file`, `DocumentFacade::parse_file`, `parse_assessment_plan`, `parse_assessment_results`, `parse_catalog`, `parse_component_definition`, `parse_mapping_collection`, `parse_plan_of_action_and_milestones`, `parse_profile`, `parse_system_security_plan`, `parse_report`, `parse_report_file`, `parse_report_assessment_plan`, `parse_report_assessment_results`, `parse_report_catalog`, `parse_report_component_definition`, `parse_report_mapping_collection`, `parse_report_plan_of_action_and_milestones`, `parse_report_profile`, `parse_report_system_security_plan`, `resolve_import`, and `validate_element`. Over this limit, `validate_element` reports `Category::LimitExceeded` (ERR-011). |

No limit counts the structured entries of a parse error. A parse error carries each entry, and it never states that
its list of entries is incomplete. The constraint step of the parse operations, of `is_valid`, and of the report forms
adds no limit. A parse error carries one entry for each constraint failure. No limit counts the entries of a report.
A report form returns one entry for each constraint failure. No limit counts the failures of `validate_element`.
A result lists each failure, and it never states that its list is incomplete.

`serialize` and `serialize_bytes` apply no limit. A parse operation and a report form apply no limit to the size of
their input. `validate_element` and `element_types` apply no limit to the size of their input.
`HashBuilder`, `RlinkBuilder` and `ResourceBuilder` apply no limit.
`resolve_import` applies no limit to the size of a target or to the number of earlier imports that a search
resolves.
