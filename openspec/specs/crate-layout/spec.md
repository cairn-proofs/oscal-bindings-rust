# crate-layout Specification

## Purpose

Defines the modules that hold the public items of the crate `oscal_bindings`. Defines how the
surface check compares the public API of the crate with the operation entries of the traceability
record.

## Requirements

### Requirement: CRL-001 The surface check covers each public item with a record entry

The surface check SHALL compare the public API of the crate `oscal_bindings` with `operations` of
the traceability record. An entry names a public item by its path from the crate root, such as
`oscal_bindings::v1::Error`. An entry covers the item that it names. The entry of a type also covers
the fields, the variants, the associated items and the implementations of the type. The check SHALL
fail for each public item that no entry covers. CI SHALL run the check.

#### Scenario: CRL-001.01 Method of a type

- **WHEN** the public API holds the method `oscal_bindings::v1::Error::category`, and an entry names
  `oscal_bindings::v1::Error`
- **THEN** the surface check reports no failure for the method

#### Scenario: CRL-001.02 Trait implementation of a type

- **WHEN** the public API holds the implementation
  `impl core::fmt::Display for oscal_bindings::v1::Error`, and an entry names
  `oscal_bindings::v1::Error`
- **THEN** the surface check reports no failure for the implementation

#### Scenario: CRL-001.03 New function without an entry

- **WHEN** the public API holds the function `oscal_bindings::v1::parse`, and no entry covers it
- **THEN** the surface check fails, and the failure names `oscal_bindings::v1::parse`

### Requirement: CRL-002 Each entry names one public item, and each name is in one entry

The surface check SHALL fail for each of these:

1. An entry name that is not the path of a public item.
2. A name that is in more than one entry.
3. A public item whose path the check cannot read.

#### Scenario: CRL-002.01 Entry of a removed item

- **WHEN** an entry names `oscal_bindings::v1::Removed`, and the public API holds no item with that
  path
- **THEN** the surface check fails, and the failure names `oscal_bindings::v1::Removed`

#### Scenario: CRL-002.02 Name in two entries

- **WHEN** two entries name `oscal_bindings::v1::Error`
- **THEN** the surface check fails, and the failure names `oscal_bindings::v1::Error`

#### Scenario: CRL-002.03 Item without a path of the crate

- **WHEN** the public API holds an item, and the text of the item holds no path that starts with
  `oscal_bindings`
- **THEN** the surface check fails, and the failure holds the text of the item

### Requirement: CRL-003 The public items of the crate are in the module oscal_bindings::v1

The crate SHALL expose each public item in the module `oscal_bindings::v1` or in a module below it.
The crate root SHALL expose no public item other than the module `v1`. The surface check ([CRL-001])
SHALL fail for a public item outside `oscal_bindings::v1`, and it SHALL require no entry for a
module.

#### Scenario: CRL-003.01 Function at the crate root

- **WHEN** the public API holds the function `oscal_bindings::parse`
- **THEN** the surface check fails, and the failure names `oscal_bindings::parse`

#### Scenario: CRL-003.02 Modules need no entry

- **WHEN** the public API holds the modules `oscal_bindings` and `oscal_bindings::v1`, and no entry
  names them
- **THEN** the surface check reports no failure for the modules

### Requirement: CRL-004 Generated model types are in the module oscal_bindings::v1::model

The generated model types and their members SHALL be in the module `oscal_bindings::v1::model`. That
module SHALL hold no other public item. The surface check ([CRL-001]) SHALL require no entry for an
item in that module. Reason: [SRF-001] and [SRF-003] give no entry to a generated model type and its
members.

#### Scenario: CRL-004.01 Generated type and its field

- **WHEN** the public API holds the struct `oscal_bindings::v1::model::Catalog` and its field
  `oscal_bindings::v1::model::Catalog::metadata`, and no entry names them
- **THEN** the surface check reports no failure for the struct and the field

#### Scenario: CRL-004.02 Implementation for a type outside the module

- **WHEN** the public API holds
  `impl core::convert::From<oscal_bindings::v1::model::Catalog> for oscal_bindings::v1::Error`, and
  no entry covers `oscal_bindings::v1::Error`
- **THEN** the surface check fails for the implementation, because the implementation belongs to
  `oscal_bindings::v1::Error`

[CRL-001]: #requirement-crl-001-the-surface-check-covers-each-public-item-with-a-record-entry
[SRF-001]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#requirement-srf-001-a-binding-exposes-only-operations-that-a-requirement-defines
[SRF-003]: https://github.com/cairn-proofs/oscal-bindings-specs/blob/v0.14.0%2Boscal.1.2.3/openspec/specs/binding-surface/spec.md#requirement-srf-003-a-binding-records-the-requirement-that-covers-each-public-operation
