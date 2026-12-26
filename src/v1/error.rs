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

//! The error model of the OSCAL 1.x binding.
//!
//! Each operation of the binding reports its failures through one type,
//! [`Error`]. The category of an error is one of the eleven categories of
//! ERR-001, and the tree of ERR-009 states which categories an error is also
//! in. The portable properties of ERR-010 and the structured entries of
//! PRS-006 are independent of the category.
//!
//! Only crate code builds an error, through the crate-private constructors of
//! this module. A caller reads an error with the public accessors of
//! [`Error`] and [`Entry`].

use std::fmt;
use std::path::{Path, PathBuf};

/// The category of an error, one of the eleven categories of ERR-001.
///
/// The categories form the tree of ERR-009: [`Category::DocumentTypeMismatch`]
/// has [`Category::Parse`] as its parent, and each other category has no
/// parent. An error in a category is also in each ancestor of that category, so
/// a caller tests the category of an error with [`Error::is`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Category {
    /// Parse error (ERR-001 item 1).
    Parse,
    /// Document-type mismatch (ERR-001 item 2), a subcategory of parse error.
    DocumentTypeMismatch,
    /// Not-found (ERR-001 item 3).
    NotFound,
    /// Access error (ERR-001 item 4).
    Access,
    /// Unknown element type (ERR-001 item 5).
    UnknownElementType,
    /// Limit exceeded (ERR-001 item 6).
    LimitExceeded,
    /// Read error (ERR-001 item 7).
    Read,
    /// Builder error (ERR-001 item 8).
    Builder,
    /// Reference error (ERR-001 item 9).
    Reference,
    /// Integrity error (ERR-001 item 10).
    Integrity,
    /// Resolution error (ERR-001 item 11).
    Resolution,
}

impl Category {
    /// Returns the parent of this category in the tree of ERR-009.
    ///
    /// The result is `Some(Category::Parse)` for
    /// [`Category::DocumentTypeMismatch`] and `None` for each other category.
    /// The `match` names each variant and has no wildcard arm, so a new
    /// variant fails to compile until its parent is stated.
    const fn parent(self) -> Option<Category> {
        match self {
            Category::DocumentTypeMismatch => Some(Category::Parse),
            Category::Parse
            | Category::NotFound
            | Category::Access
            | Category::UnknownElementType
            | Category::LimitExceeded
            | Category::Read
            | Category::Builder
            | Category::Reference
            | Category::Integrity
            | Category::Resolution => None,
        }
    }
}

/// One failure that an operation of the binding reports.
///
/// An error holds the most specific [`Category`] of the failure, a message,
/// the file-system path when a path is involved, the portable properties of
/// ERR-010, and the structured entries of PRS-006. Only crate code builds an
/// error; a caller reads it with the accessors of this type.
///
/// `Error` is `Send + Sync + 'static`, so a caller can move it to another
/// thread or keep it as a source of a later error.
#[derive(Debug)]
#[non_exhaustive]
pub struct Error {
    /// The contents of the error, boxed to keep `Error` one pointer in size.
    inner: Box<Inner>,
}

/// The contents of an [`Error`].
///
/// The box in [`Error`] keeps an error the size of one pointer: `Inner` is
/// larger than the 128 bytes that `clippy::result_large_err` allows for an
/// error type, and the box keeps each returned `Result` small.
#[derive(Debug)]
struct Inner {
    /// The most specific category of the failure (ERR-001).
    category: Category,
    /// The full text of the failure, which [`fmt::Display`] writes.
    message: String,
    /// The file-system path of a file-path operation (ERR-012), when the
    /// failure involves one.
    path: Option<PathBuf>,
    /// The name of the documented limit that stopped the operation (ERR-010
    /// item 1), when the failure carries the limit property.
    limit: Option<&'static str>,
    /// The declared version and the active release (ERR-010 item 2), when the
    /// failure carries the version property.
    version: Option<Version>,
    /// The structured entries of the failure (PRS-006). The list is empty
    /// when the failure has no entry.
    entries: Vec<Entry>,
    /// True when `entries` holds only some of the failures (PRS-012).
    entries_incomplete: bool,
}

impl Error {
    /// Returns the most specific category of the error (ERR-001).
    ///
    /// Use [`Error::is`] to test the category and its ancestors.
    pub fn category(&self) -> Category {
        self.inner.category
    }

    /// Tests whether the error is in `category` or in a descendant of it
    /// (ERR-009).
    ///
    /// The test is true when `category` is the category of the error or an
    /// ancestor of that category, and false for any other category. For
    /// example, a document-type-mismatch error is in
    /// [`Category::DocumentTypeMismatch`] and in [`Category::Parse`], while a
    /// parse error is not in [`Category::DocumentTypeMismatch`].
    pub fn is(&self, category: Category) -> bool {
        let mut ancestor = Some(self.inner.category);
        while let Some(current) = ancestor {
            if current == category {
                return true;
            }
            ancestor = current.parent();
        }
        false
    }

    /// Returns the full text of the failure.
    ///
    /// [`fmt::Display`] writes the same text, so the message has one source.
    pub fn message(&self) -> &str {
        &self.inner.message
    }

    /// Returns the file-system path of the failure, or `None` when the
    /// failure involves no path (ERR-012).
    pub fn path(&self) -> Option<&Path> {
        self.inner.path.as_deref()
    }

    /// Returns the name of the documented limit that stopped the operation,
    /// or `None` when the error carries no limit property (ERR-010 item 1).
    ///
    /// The property is independent of the category: an error in any category
    /// can carry it, and an error identifies a limit only when it carries
    /// this property.
    pub fn limit(&self) -> Option<&'static str> {
        self.inner.limit
    }

    /// Returns the version property of the error, or `None` when the error
    /// carries no version property (ERR-010 item 2, PRS-027).
    pub fn version(&self) -> Option<&Version> {
        self.inner.version.as_ref()
    }

    /// Returns the structured entries of the failure (PRS-006).
    ///
    /// The slice is empty when the failure has no entry. Use
    /// [`Error::entries_incomplete`] to test whether the slice holds only
    /// some of the failures.
    pub fn entries(&self) -> &[Entry] {
        &self.inner.entries
    }

    /// Returns true when the list of entries holds only some of the failures
    /// (PRS-012).
    ///
    /// An incomplete list identifies the limit that stopped the collection
    /// of entries; [`Error::limit`] gives that limit.
    pub fn entries_incomplete(&self) -> bool {
        self.inner.entries_incomplete
    }
}

// The constructors are `pub(crate)` because no contract requirement defines a
// caller that builds an error (SRF-001). No operation builds one yet, so a
// non-test build would warn `dead_code` for each of them. The `expect` also
// warns when a later operation makes a constructor live and the attribute is
// no longer needed.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the operations of later issues build errors")
)]
impl Error {
    /// Builds an error with no path, no property and no entry.
    pub(crate) fn new(category: Category, message: impl Into<String>) -> Error {
        Error {
            inner: Box::new(Inner {
                category,
                message: message.into(),
                path: None,
                limit: None,
                version: None,
                entries: Vec::new(),
                entries_incomplete: false,
            }),
        }
    }

    /// Sets the file-system path of a file-path operation (ERR-012).
    pub(crate) fn with_path(mut self, path: impl Into<PathBuf>) -> Error {
        self.inner.path = Some(path.into());
        self
    }

    /// Sets the name of the documented limit that stopped the operation
    /// (ERR-010 item 1).
    pub(crate) fn with_limit(mut self, name: &'static str) -> Error {
        self.inner.limit = Some(name);
        self
    }

    /// Sets the version property (ERR-010 item 2, PRS-027).
    pub(crate) fn with_version(mut self, version: Version) -> Error {
        self.inner.version = Some(version);
        self
    }

    /// Sets the structured entries, and marks the list complete (PRS-006,
    /// PRS-012).
    ///
    /// When the list replaces an incomplete list, the limit that stopped the
    /// incomplete list no longer applies, so the limit property is removed
    /// (ERR-010).
    pub(crate) fn with_entries(mut self, entries: Vec<Entry>) -> Error {
        if self.inner.entries_incomplete {
            self.inner.limit = None;
        }
        self.inner.entries = entries;
        self.inner.entries_incomplete = false;
        self
    }

    /// Sets the structured entries, marks the list incomplete, and sets the
    /// limit that stopped the collection of entries (PRS-012 items 2 and 3).
    ///
    /// An incomplete list identifies the limit that stopped it, so this is
    /// the one constructor that sets `entries_incomplete` to true.
    pub(crate) fn with_incomplete_entries(
        mut self,
        entries: Vec<Entry>,
        limit: &'static str,
    ) -> Error {
        self.inner.entries = entries;
        self.inner.entries_incomplete = true;
        self.inner.limit = Some(limit);
        self
    }
}

// The producer of the error writes the full text, so `Display` writes the
// message only. This keeps the text in one place.
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

// No situation of this change has a source error, so the default `source` of
// `std::error::Error` applies.
impl std::error::Error for Error {}

/// The version property of an error (ERR-010 item 2, PRS-027).
///
/// `declared` is the version that the input declares, and `active` is the
/// OSCAL release that this binding was generated from. A producer builds the
/// property with [`Version::new`], which sets the active release to
/// [`crate::v1::OSCAL_RELEASE`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Version {
    /// The version that the input declares (PRS-027).
    declared: String,
    /// The active OSCAL release (VER-002), [`crate::v1::OSCAL_RELEASE`].
    active: &'static str,
}

impl Version {
    /// Returns the version that the input declares (PRS-027).
    pub fn declared(&self) -> &str {
        &self.declared
    }

    /// Returns the active OSCAL release of this binding (VER-002).
    pub fn active(&self) -> &'static str {
        self.active
    }
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the operations of later issues build errors")
)]
impl Version {
    /// Builds the version property from the declared version of the input.
    ///
    /// The active release is always [`crate::v1::OSCAL_RELEASE`], so a
    /// producer cannot state another active release.
    pub(crate) fn new(declared: impl Into<String>) -> Version {
        Version {
            declared: declared.into(),
            active: super::OSCAL_RELEASE,
        }
    }
}

/// A structured entry of a parse error (PRS-006), or of another failure that
/// the contract gives entries.
///
/// An entry holds the failing location as RFC 9535 Normalized Path text, a
/// message, the manifest `id` of a constraint failure, and the departure of
/// ERR-017. Only crate code builds an entry; a caller reads it with the
/// accessors of this type.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    /// The failing location as RFC 9535 Normalized Path text.
    location: String,
    /// The text that states the failure at the location.
    message: String,
    /// The manifest `id` of a constraint failure, or `None` for each other
    /// failure.
    id: Option<String>,
    /// The departure of the failure, or `None` (ERR-017).
    departure: Option<String>,
}

impl Entry {
    /// Returns the failing location as RFC 9535 Normalized Path text.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Returns the text that states the failure at the location.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the manifest `id` of a constraint failure, or `None` for each
    /// other failure.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Returns the departure of the entry as `D-` and three digits, or `None`
    /// (ERR-017).
    pub fn departure(&self) -> Option<&str> {
        self.departure.as_deref()
    }
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the operations of later issues build errors")
)]
impl Entry {
    /// Builds an entry from its Normalized Path location and message.
    ///
    /// The location has no check here: the producer of the entry is the
    /// parser of a later issue, which knows the location and owns its RFC
    /// 9535 Normalized Path form.
    pub(crate) fn new(location: impl Into<String>, message: impl Into<String>) -> Entry {
        Entry {
            location: location.into(),
            message: message.into(),
            id: None,
            departure: None,
        }
    }

    /// Sets the manifest `id` of a constraint failure.
    pub(crate) fn with_id(mut self, id: impl Into<String>) -> Entry {
        self.id = Some(id.into());
        self
    }

    /// Sets the departure of the entry (ERR-017).
    ///
    /// # Panics
    ///
    /// Panics when `departure` is not `D-` and three ASCII digits, with the
    /// message `departure must be D- and three digits: <value>`. The
    /// departure comes from the contract data of the binding, not from a
    /// caller, so a wrong value is a defect of the binding, and the panic
    /// stops it before it reaches a caller.
    pub(crate) fn with_departure(mut self, departure: impl Into<String>) -> Entry {
        let departure = departure.into();
        let valid = departure.strip_prefix("D-").is_some_and(|digits| {
            digits.len() == 3 && digits.bytes().all(|digit| digit.is_ascii_digit())
        });
        assert!(valid, "departure must be D- and three digits: {departure}");
        self.departure = Some(departure);
        self
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::v1::OSCAL_RELEASE;

    /// Each category of ERR-001 once, in the order of ERR-001.
    const ALL: [Category; 11] = [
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

    /// ERR-009.01: an error in a subcategory is also in its parent.
    #[test]
    fn err_009_01_subcategory_is_in_its_parent() {
        let error = Error::new(Category::DocumentTypeMismatch, "expected a catalog");
        assert_eq!(error.category(), Category::DocumentTypeMismatch);
        assert!(error.is(Category::DocumentTypeMismatch));
        assert!(error.is(Category::Parse));
    }

    /// ERR-009.02: an error in a parent is not in its subcategory.
    #[test]
    fn err_009_02_parent_is_not_in_its_subcategory() {
        let error = Error::new(Category::Parse, "input is not valid JSON");
        assert!(error.is(Category::Parse));
        assert!(!error.is(Category::DocumentTypeMismatch));
    }

    /// ERR-009.03: a reference error is not a parse error or a not-found
    /// error.
    #[test]
    fn err_009_03_reference_error_is_not_parse_or_not_found() {
        let error = Error::new(Category::Reference, "relative href has no base URI");
        assert!(error.is(Category::Reference));
        assert!(!error.is(Category::Parse));
        assert!(!error.is(Category::NotFound));
    }

    /// ERR-009.04: an integrity error is not a parse error or a reference
    /// error.
    #[test]
    fn err_009_04_integrity_error_is_not_parse_or_reference() {
        let error = Error::new(Category::Integrity, "hash algorithm is not supported");
        assert!(error.is(Category::Integrity));
        assert!(!error.is(Category::Parse));
        assert!(!error.is(Category::Reference));
    }

    /// ERR-009.05: a resolution error is not a parse error or a reference
    /// error.
    #[test]
    fn err_009_05_resolution_error_is_not_parse_or_reference() {
        let error = Error::new(Category::Resolution, "profile imports itself");
        assert!(error.is(Category::Resolution));
        assert!(!error.is(Category::Parse));
        assert!(!error.is(Category::Reference));
    }

    /// The tree of ERR-009 has exactly one edge, from document-type mismatch
    /// to parse error.
    /// spec: ERR-001
    #[test]
    fn tree_has_one_edge() {
        for (index, category) in ALL.into_iter().enumerate() {
            assert!(
                !ALL[..index].contains(&category),
                "duplicate category {category:?}"
            );
        }
        for a in ALL {
            let error = Error::new(a, "tree test");
            for b in ALL {
                let expected =
                    a == b || (a == Category::DocumentTypeMismatch && b == Category::Parse);
                assert_eq!(error.is(b), expected, "{a:?}.is({b:?})");
            }
        }
    }

    /// ERR-010.01: an error in each category can carry the limit property,
    /// so the property is independent of the category.
    #[test]
    fn err_010_01_limit_property_is_present() {
        let parse =
            Error::new(Category::Parse, "document is over the limit").with_limit("max-bytes");
        let limit = Error::new(Category::LimitExceeded, "document is over the limit")
            .with_limit("max-bytes");
        assert_eq!(parse.limit(), Some("max-bytes"));
        assert_eq!(limit.limit(), Some("max-bytes"));
    }

    /// ERR-010.02: an error within each limit carries no limit property.
    #[test]
    fn err_010_02_error_within_each_limit_has_no_limit_property() {
        let entries = vec![
            Entry::new("$['catalog']", "first failure"),
            Entry::new("$['catalog']['metadata']", "second failure"),
        ];
        let error = Error::new(Category::Parse, "schema validation failed").with_entries(entries);
        assert_eq!(error.limit(), None);
        assert!(!error.entries_incomplete());
    }

    /// The version property holds the declared version and the active
    /// release (ERR-010 item 2, PRS-027).
    #[test]
    fn version_property_holds_declared_and_active() {
        let version = Version::new("2.0.0");
        assert_eq!(version.declared(), "2.0.0");
        assert_eq!(version.active(), OSCAL_RELEASE);

        let error =
            Error::new(Category::Parse, "declared version is not active").with_version(version);
        let property = error.version().expect("version property");
        assert_eq!(property.declared(), "2.0.0");
        assert_eq!(property.active(), OSCAL_RELEASE);

        let without = Error::new(Category::Parse, "no version property");
        assert!(without.version().is_none());
    }

    /// An incomplete list of entries identifies the limit that stopped its
    /// collection (PRS-012 items 2 and 3).
    #[test]
    fn incomplete_entries_identify_a_limit() {
        let entries: Vec<Entry> = (0..100)
            .map(|index| Entry::new(format!("$['catalog'][{index}]"), "failure"))
            .collect();
        let error = Error::new(Category::LimitExceeded, "too many failures")
            .with_incomplete_entries(entries, "max-entries");
        assert_eq!(error.entries().len(), 100);
        assert!(error.entries_incomplete());
        assert_eq!(error.limit(), Some("max-entries"));
    }

    /// An entry gives its location, message, manifest `id` and departure
    /// (ERR-017).
    #[test]
    fn err_017_entry_departure() {
        let plain = Entry::new("$['catalog']['metadata']", "member is not defined");
        assert_eq!(plain.location(), "$['catalog']['metadata']");
        assert_eq!(plain.message(), "member is not defined");
        assert_eq!(plain.id(), None);
        assert_eq!(plain.departure(), None);

        let entry = Entry::new(
            "$['catalog']['metadata']",
            "last-modified is not a leap day",
        )
        .with_id("oscal-control-prop-name")
        .with_departure("D-001");
        assert_eq!(entry.location(), "$['catalog']['metadata']");
        assert_eq!(entry.message(), "last-modified is not a leap day");
        assert_eq!(entry.id(), Some("oscal-control-prop-name"));
        assert_eq!(entry.departure(), Some("D-001"));
    }

    /// A departure of two digits is a defect of the binding, so the
    /// constructor panics (ERR-017).
    #[test]
    #[should_panic(expected = "departure must be")]
    fn departure_rejects_two_digits() {
        Entry::new("$['catalog']", "departure").with_departure("D-01");
    }

    /// A departure of four digits is a defect of the binding, so the
    /// constructor panics (ERR-017).
    #[test]
    #[should_panic(expected = "departure must be")]
    fn departure_rejects_four_digits() {
        Entry::new("$['catalog']", "departure").with_departure("D-0001");
    }

    /// A departure with another prefix is a defect of the binding, so the
    /// constructor panics (ERR-017).
    #[test]
    #[should_panic(expected = "departure must be")]
    fn departure_rejects_another_prefix() {
        Entry::new("$['catalog']", "departure").with_departure("X-001");
    }

    /// A path is present only when the producer sets it.
    #[test]
    fn path_is_present_only_when_set() {
        let error = Error::new(Category::Read, "cannot read the path").with_path("catalog.json");
        assert_eq!(error.path(), Some(Path::new("catalog.json")));

        let without = Error::new(Category::Read, "no path");
        assert_eq!(without.path(), None);
    }

    /// `Display` writes the message only.
    #[test]
    fn display_writes_the_message() {
        let error = Error::new(Category::Builder, "hash algorithm is not allowed");
        assert_eq!(error.to_string(), "hash algorithm is not allowed");
    }

    /// Accepts only a type that is an error, is `Send + Sync`, and has a
    /// `'static` lifetime.
    fn require_error<T: std::error::Error + Send + Sync + 'static>(_: T) {}

    /// `Error` is `Send + Sync + 'static`, so a caller can move it across
    /// threads and keep it.
    #[test]
    fn error_is_send_sync_static() {
        require_error(Error::new(Category::Parse, "thread-safe"));
    }

    /// `Error` is one pointer in size, so a `Result` that carries it stays
    /// small (decision 3, reason 1).
    #[test]
    fn error_is_one_pointer() {
        assert_eq!(std::mem::size_of::<Error>(), std::mem::size_of::<usize>());
    }

    /// `Error::new` leaves every optional property unset and the entries empty.
    #[test]
    fn new_error_has_no_optional_state() {
        let error = Error::new(Category::NotFound, "catalog is missing");
        assert_eq!(error.category(), Category::NotFound);
        assert_eq!(error.message(), "catalog is missing");
        assert!(error.path().is_none());
        assert!(error.limit().is_none());
        assert!(error.version().is_none());
        assert!(error.entries().is_empty());
        assert!(!error.entries_incomplete());
    }

    /// The entries accessor keeps the order and the values of the list.
    #[test]
    fn entries_keep_order_and_values() {
        let entries = vec![
            Entry::new("$['catalog']", "first failure").with_id("first-id"),
            Entry::new("$['catalog']['metadata']", "second failure").with_departure("D-002"),
        ];
        let error = Error::new(Category::Parse, "two failures").with_entries(entries.clone());
        assert_eq!(error.entries(), entries.as_slice());
        assert!(!error.entries_incomplete());
    }

    /// A complete list replaces an incomplete list and clears its flag and its
    /// limit (ERR-010). A limit of a complete list stays.
    #[test]
    fn with_entries_replaces_an_incomplete_list_and_marks_it_complete() {
        let complete = vec![Entry::new("$['catalog']", "complete failure")];
        let error = Error::new(Category::Parse, "first list")
            .with_incomplete_entries(
                vec![Entry::new("$['profile']", "partial failure")],
                "max-entries",
            )
            .with_entries(complete.clone());
        assert_eq!(error.entries(), complete.as_slice());
        assert!(!error.entries_incomplete());
        assert_eq!(error.limit(), None);

        let limited = Error::new(Category::Parse, "document is over the limit")
            .with_limit("max-bytes")
            .with_entries(complete);
        assert_eq!(limited.limit(), Some("max-bytes"));
    }

    /// The limit and version properties are available in every category.
    #[test]
    fn portable_properties_are_independent_of_every_category() {
        for category in ALL {
            let error = Error::new(category, "portable properties")
                .with_limit("max-bytes")
                .with_version(Version::new("2.0.0"));
            assert_eq!(error.category(), category);
            assert_eq!(error.limit(), Some("max-bytes"));
            let version = error.version().expect("version property");
            assert_eq!(version.declared(), "2.0.0");
            assert_eq!(version.active(), OSCAL_RELEASE);
        }
    }

    /// The default `std::error::Error::source` is none for this error.
    #[test]
    fn error_source_is_none() {
        let error = Error::new(Category::Parse, "no source");
        assert!(std::error::Error::source(&error).is_none());
    }

    /// A three-byte suffix with an ASCII non-digit is not three digits.
    #[test]
    #[should_panic(expected = "departure must be D- and three digits: D-0 1")]
    fn departure_rejects_an_ascii_non_digit() {
        Entry::new("$['catalog']", "departure").with_departure("D-0 1");
    }

    /// The digits are ASCII, even when a non-ASCII encoding has three bytes.
    #[test]
    #[should_panic(expected = "departure must be D- and three digits")]
    fn departure_rejects_non_ascii_digits() {
        Entry::new("$['catalog']", "departure").with_departure("D-\u{0660}1");
    }
}
