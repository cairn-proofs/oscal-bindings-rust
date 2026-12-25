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
