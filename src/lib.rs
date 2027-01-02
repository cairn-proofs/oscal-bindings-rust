// Copyright 2026 Always August, LLC
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! OSCAL library for Rust: typed models, parse, validate and serialize.
//!
//! The crate exposes one module per OSCAL major version. The module [`v1`] holds
//! the version constants, the error model, the typed model, and the public
//! parse, validity-check and serialize operations of the first OSCAL major
//! version. The report forms, such as [`v1::parse_report`] and
//! [`v1::parse_report_file`], return the document and the constraint failures.
//! [`v1::validate_element`] checks one standalone element against a named
//! element type, and [`v1::element_types`] lists the element-type names.
//! [`v1::HashBuilder`], [`v1::RlinkBuilder`] and [`v1::ResourceBuilder`]
//! build validated back-matter elements. [`v1::resolve_import`] resolves one
//! import reference of a document through the [`v1::Resolver`] of the caller.

#![forbid(unsafe_code)]

pub mod v1;

/// The entry points of the fuzz targets, present only in a build with
/// `--cfg fuzzing`.
#[cfg(fuzzing)]
#[doc(hidden)]
pub mod fuzzing;
