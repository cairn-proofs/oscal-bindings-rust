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

//! Compile-time checks of the public error-model paths.
//!
//! The unit tests in `src/v1/error.rs` build errors through the crate-private
//! constructors. This integration test uses only the public `v1` surface, so
//! it fails if a public type is no longer re-exported or if `Error` loses the
//! traits that a caller needs.

use oscal_bindings::v1::{Category, Entry, Error, Version};

/// Accepts only a type that is an error, is `Send + Sync`, and has a
/// `'static` lifetime.
fn require_error<T: std::error::Error + Send + Sync + 'static>() {}

/// The public paths of design decision 1 expose the error model from `v1`.
/// spec: VER-001
#[test]
fn public_error_model_is_available_from_v1() {
    require_error::<Error>();
    assert_eq!(std::mem::size_of::<Error>(), std::mem::size_of::<usize>());

    let categories = [
        Category::Parse,
        Category::DocumentTypeMismatch,
        Category::NotFound,
        Category::Access,
        Category::UnknownElementType,
        Category::LimitExceeded,
        Category::Read,
        Category::Builder,
        Category::Reference,
        Category::Integrity,
        Category::Resolution,
    ];
    for (index, category) in categories.into_iter().enumerate() {
        assert!(
            !categories[..index].contains(&category),
            "duplicate category {category:?}"
        );
    }

    let _: Option<Entry> = None;
    let _: Option<Version> = None;
}
