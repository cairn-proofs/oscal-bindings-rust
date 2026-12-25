//! The tests that hold the crate and the vendored copies to the pinned
//! archive.
//!
//! Each test reads the archive from `OSCAL_SPECS_ARCHIVE` through
//! [`xtask::pinned_archive`], which verifies the archive against `pin.sha256`
//! before the test uses it. A missing archive is a failure, never a skip: a
//! skip would let a run pass with no check of the pin or of the copies.

use std::path::Path;

use oscal_bindings::v1::{OSCAL_RELEASE, SPEC_VERSION};
use xtask::{Archive, mismatches};

/// Opens the pinned archive, or stops the test with the message of the reader.
fn pinned_archive() -> Archive {
    xtask::pinned_archive(Path::new(env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|message| panic!("{message}"))
}

/// `SPEC_VERSION` is the `VERSION` of the archive (VER-009.01, VER-009.03).
/// spec: VER-009.01, VER-009.03
#[test]
fn spec_version_is_the_pinned_version() {
    let archive = pinned_archive();
    let version = archive
        .version()
        .unwrap_or_else(|message| panic!("{message}"));
    assert_eq!(SPEC_VERSION, version);
}

/// `OSCAL_RELEASE` is the release that `VERSION` of the archive names
/// (VER-002).
/// spec: VER-002
#[test]
fn oscal_release_is_the_release_of_the_pinned_version() {
    let archive = pinned_archive();
    let version = archive
        .version()
        .unwrap_or_else(|message| panic!("{message}"));
    assert!(
        version.ends_with(&format!("+oscal.{OSCAL_RELEASE}")),
        "{version}"
    );
}

/// Each copy below `data/` is byte for byte its file in the archive (VER-005).
/// spec: VER-005
#[test]
fn vendored_copies_are_the_archive_files() {
    let archive = pinned_archive();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let messages = mismatches(&archive, |copy| std::fs::read(root.join(copy)));
    assert!(messages.is_empty(), "{}", messages.join("\n"));
}
