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

//! Serialization of the typed OSCAL document model to compact JSON.
//!
//! [`serialize`] writes a document as OSCAL JSON text, and
//! [`serialize_bytes`] writes the same text as UTF-8 bytes. The writer uses
//! the OSCAL member names, omits absent optional members and empty arrays,
//! and writes no `null`. It does not validate a document: a caller that builds
//! a model gets the JSON of that model. Serialization has no failure result
//! and no input limit.

use crate::v1::codec;
use crate::v1::model::{
    AssessmentPlanDocument, AssessmentResultsDocument, CatalogDocument,
    ComponentDefinitionDocument, MappingCollectionDocument, OscalDocument,
    PlanOfActionAndMilestonesDocument, ProfileDocument, SystemSecurityPlanDocument,
};

/// A typed OSCAL document that [`serialize`] and [`serialize_bytes`] accept.
///
/// This trait is sealed. Its implementations are [`OscalDocument`] and the
/// eight document wrappers of the typed model, such as [`CatalogDocument`].
/// Use the document value that a parse operation returns, or build one of
/// those public model types.
pub trait Document: sealed::Sealed {}

impl Document for OscalDocument {}
impl Document for AssessmentPlanDocument {}
impl Document for AssessmentResultsDocument {}
impl Document for CatalogDocument {}
impl Document for ComponentDefinitionDocument {}
impl Document for MappingCollectionDocument {}
impl Document for PlanOfActionAndMilestonesDocument {}
impl Document for ProfileDocument {}
impl Document for SystemSecurityPlanDocument {}

/// Writes `document` as compact OSCAL JSON text.
///
/// The output uses the OSCAL member names and the model field order. It omits
/// absent optional members and empty arrays, and never writes `null`. The
/// function does not validate the model, applies no limit, and cannot fail
/// (SER-001 and SER-004).
pub fn serialize<D: Document>(document: &D) -> String {
    document.text()
}

/// Writes `document` as the UTF-8 bytes of [`serialize`].
///
/// The bytes equal `serialize(document).into_bytes()`. The function does not
/// validate the model, applies no limit, and cannot fail (SER-001 and
/// SER-004).
pub fn serialize_bytes<D: Document>(document: &D) -> Vec<u8> {
    document.bytes()
}

/// The private implementation of the sealed [`Document`] bound.
///
/// The methods return owned values, so no crate-private writer type appears in
/// the public signature of an operation.
mod sealed {
    use super::*;

    /// The serialization operations that a document implementation provides.
    pub trait Sealed {
        /// Writes the document as JSON text.
        fn text(&self) -> String;

        /// Writes the document as JSON bytes.
        fn bytes(&self) -> Vec<u8>;
    }

    impl Sealed for OscalDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for AssessmentPlanDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for AssessmentResultsDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for CatalogDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for ComponentDefinitionDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for MappingCollectionDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for PlanOfActionAndMilestonesDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for ProfileDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }

    impl Sealed for SystemSecurityPlanDocument {
        fn text(&self) -> String {
            codec::encode_text(self)
        }

        fn bytes(&self) -> Vec<u8> {
            codec::encode_bytes(self)
        }
    }
}

#[cfg(test)]
mod tests;
