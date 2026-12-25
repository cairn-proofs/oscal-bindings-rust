//! The archive reader that the tests and `cargo xtask vendor` share.
//!
//! The reader opens the pinned spec artifact archive from the file that
//! `OSCAL_SPECS_ARCHIVE` names, verifies its sha256 against `pin.sha256` of the
//! traceability record, and gives the regular files below the one top directory
//! of the archive. It writes nothing. Each failure is one message, because each
//! caller only prints the message and then stops.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path};

use flate2::read::GzDecoder;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The path of the traceability record below the repository root.
pub const RECORD: &str = "openspec/traceability.json";

/// The directory of the vendored copies below the repository root.
pub const DATA_DIR: &str = "data";

/// The archive paths of the copies, below the top directory of the archive.
pub const VENDORED: [&str; 3] = [
    "schemas/1.2.3/oscal_complete_schema.json",
    "manifest/1.2.3/names.json",
    "manifest/1.2.3/constraints.json",
];

/// The regular files of a verified archive, keyed by the path below the top
/// directory.
///
/// An `Archive` holds only the archive that passed the sha256 check of
/// [`Archive::open`]. The map owns its bytes, so the value stays valid after the
/// compressed input is dropped.
pub struct Archive {
    /// The regular files, keyed by the path below the one top directory.
    files: BTreeMap<String, Vec<u8>>,
}

impl Archive {
    /// Verifies `bytes` against `sha256` and reads the archive.
    ///
    /// `sha256` is the lowercase hex text of `pin.sha256`. On a mismatch the
    /// function returns before it decompresses anything. The error message
    /// holds the computed hash, `sha256`, and the command to run. A decoder
    /// failure names the decoder error. An archive without exactly one top
    /// directory is rejected, and the message holds the number of top
    /// directories found.
    pub fn open(bytes: &[u8], sha256: &str) -> Result<Archive, String> {
        let actual = sha256_hex(bytes);
        if actual != sha256 {
            return Err(format!(
                "the archive sha256 is {actual}, the pin is {sha256}; run `mise run archive`"
            ));
        }
        let decoder = GzDecoder::new(bytes);
        let mut tar = tar::Archive::new(decoder);
        let entries = tar
            .entries()
            .map_err(|e| format!("cannot read the archive entries: {e}"))?;
        let mut top_dirs = BTreeSet::new();
        let mut files = BTreeMap::new();
        for entry in entries {
            let mut entry = entry.map_err(|e| format!("cannot read an archive entry: {e}"))?;
            let path = entry
                .path()
                .map_err(|e| format!("cannot read the path of an archive entry: {e}"))?;
            let parts = normal_components(&path);
            let Some((top, rest)) = parts.split_first() else {
                continue;
            };
            let entry_type = entry.header().entry_type();
            // A tar archive can hold metadata entries, such as the global pax
            // header, at its root. They are not content, so they do not count
            // as a top directory and they are not stored.
            if !entry_type.is_file() && !entry_type.is_dir() {
                continue;
            }
            top_dirs.insert(top.clone());
            if entry_type.is_file() && !rest.is_empty() {
                let mut contents = Vec::new();
                entry
                    .read_to_end(&mut contents)
                    .map_err(|e| format!("cannot read {} of the archive: {e}", rest.join("/")))?;
                files.insert(rest.join("/"), contents);
            }
        }
        if top_dirs.len() != 1 {
            return Err(format!(
                "the archive has {} top directories, expected 1",
                top_dirs.len()
            ));
        }
        Ok(Archive { files })
    }

    /// Returns the bytes of `path` below the top directory, or `None` when the
    /// archive has no regular file at that path.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }

    /// Returns the text of `VERSION` without its one line end.
    ///
    /// The line end is `\n` or `\r\n`. The function returns an error when the
    /// archive has no `VERSION`, when the text is not UTF-8, and when the text is
    /// empty.
    pub fn version(&self) -> Result<&str, String> {
        let bytes = self
            .file("VERSION")
            .ok_or_else(|| "the archive has no VERSION".to_string())?;
        let text = std::str::from_utf8(bytes).map_err(|e| format!("VERSION is not UTF-8: {e}"))?;
        let text = text
            .strip_suffix("\r\n")
            .or_else(|| text.strip_suffix('\n'))
            .unwrap_or(text);
        if text.is_empty() {
            return Err("VERSION is empty".to_string());
        }
        Ok(text)
    }
}

/// Opens the archive that `OSCAL_SPECS_ARCHIVE` names and verifies it by the pin.
///
/// `root` is the repository root. The function reads `pin.sha256` from
/// `root/RECORD` and then the file of the environment variable. The variable is
/// required: an unset or empty value is an error that names it and the command
/// `mise run archive`. A record that cannot be read or parsed, or that has no
/// string `pin.sha256`, gives an error with the record path and the cause. An
/// archive that cannot be read gives an error with the file path, the I/O
/// error, and the same command.
pub fn pinned_archive(root: &Path) -> Result<Archive, String> {
    let record_path = root.join(RECORD);
    let record_text = fs::read_to_string(&record_path)
        .map_err(|e| format!("{} cannot be read: {e}", record_path.display()))?;
    let record: Value = serde_json::from_str(&record_text)
        .map_err(|e| format!("{} is not JSON: {e}", record_path.display()))?;
    let sha256 = record
        .get("pin")
        .and_then(|pin| pin.get("sha256"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{} has no string pin.sha256", record_path.display()))?;
    let archive_path = env::var("OSCAL_SPECS_ARCHIVE")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "OSCAL_SPECS_ARCHIVE is not set or is empty; run `mise run archive`".to_string()
        })?;
    let bytes = fs::read(&archive_path)
        .map_err(|e| format!("{archive_path} cannot be read: {e}; run `mise run archive`"))?;
    Archive::open(&bytes, sha256)
}

/// Compares each copy below `data/` with its file in the archive.
///
/// `read` receives the path of the copy, for example
/// `data/manifest/1.2.3/names.json`. The result holds one message for each
/// copy that is absent from the archive, that cannot be read, or that has other
/// bytes. An empty result means that the three copies are byte for byte the
/// archive files. The function never fails: it reports each problem in the
/// returned list.
pub fn mismatches(archive: &Archive, read: impl Fn(&str) -> io::Result<Vec<u8>>) -> Vec<String> {
    let mut messages = Vec::new();
    for path in VENDORED {
        let copy = format!("{DATA_DIR}/{path}");
        let Some(expected) = archive.file(path) else {
            messages.push(format!("{path} is not in the pinned archive"));
            continue;
        };
        match read(&copy) {
            Ok(actual) if actual == expected => {}
            Ok(_) => messages.push(format!("{copy} differs from {path} of the pinned archive")),
            Err(e) => messages.push(format!("{copy} cannot be read: {e}")),
        }
    }
    messages
}

/// Returns the lowercase hex sha256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(64);
    for byte in digest {
        write!(text, "{byte:02x}").expect("writing to a String cannot fail");
    }
    text
}

/// Returns the normal path components of `path` as owned text.
///
/// Components such as `.` and `..` are dropped. The reader writes no file, so
/// this normalization only gives stable map keys.
fn normal_components(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;

    /// Builds a gzip tar archive with one top directory, `pkg`, that holds
    /// `VERSION` and the three vendored files.
    fn archive_bytes() -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for path in ["VERSION", VENDORED[0], VENDORED[1], VENDORED[2]] {
            let contents = format!("contents of {path}\n").into_bytes();
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, format!("pkg/{path}"), contents.as_slice())
                .expect("the in-memory tar accepts the entry");
        }
        let tar_bytes = builder.into_inner().expect("the tar finishes");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        io::Write::write_all(&mut encoder, &tar_bytes).expect("the gzip encoder accepts the tar");
        encoder.finish().expect("the gzip stream finishes")
    }

    #[test]
    fn open_accepts_the_matching_sha256() {
        let bytes = archive_bytes();
        let archive = Archive::open(&bytes, &sha256_hex(&bytes)).expect("the pin matches");
        assert_eq!(
            archive.version().expect("VERSION is present"),
            "contents of VERSION\n".trim_end_matches('\n')
        );
        assert_eq!(
            archive.file(VENDORED[0]).expect("the schema is present"),
            b"contents of schemas/1.2.3/oscal_complete_schema.json\n"
        );
    }

    #[test]
    fn open_rejects_another_sha256() {
        let bytes = archive_bytes();
        let expected = sha256_hex(&bytes);
        let other = "00".repeat(32);
        let error = Archive::open(&bytes, &other)
            .err()
            .expect("the pin differs");
        assert!(error.contains(&expected), "{error}");
        assert!(error.contains(&other), "{error}");
    }

    #[test]
    fn open_rejects_two_top_directories() {
        let mut builder = tar::Builder::new(Vec::new());
        for path in ["one/VERSION", "two/VERSION"] {
            let contents = b"version\n";
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, path, contents.as_slice())
                .expect("the in-memory tar accepts the entry");
        }
        let tar_bytes = builder.into_inner().expect("the tar finishes");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        io::Write::write_all(&mut encoder, &tar_bytes).expect("the gzip encoder accepts the tar");
        let bytes = encoder.finish().expect("the gzip stream finishes");
        let error = Archive::open(&bytes, &sha256_hex(&bytes))
            .err()
            .expect("two top directories are invalid");
        assert!(error.contains('2'), "{error}");
    }

    #[test]
    fn mismatches_is_empty_for_equal_bytes() {
        let bytes = archive_bytes();
        let archive = Archive::open(&bytes, &sha256_hex(&bytes)).expect("the pin matches");
        let messages = mismatches(&archive, |copy| {
            let path = copy.strip_prefix("data/").expect("the copy is below data/");
            Ok(archive
                .file(path)
                .expect("each copy is in the archive")
                .to_vec())
        });
        assert!(messages.is_empty(), "{messages:?}");
    }

    #[test]
    fn mismatches_names_the_copy_with_one_changed_byte() {
        let bytes = archive_bytes();
        let archive = Archive::open(&bytes, &sha256_hex(&bytes)).expect("the pin matches");
        let changed = VENDORED[1];
        let messages = mismatches(&archive, |copy| {
            let path = copy.strip_prefix("data/").expect("the copy is below data/");
            let mut contents = archive
                .file(path)
                .expect("each copy is in the archive")
                .to_vec();
            if path == changed {
                contents[0] ^= 1;
            }
            Ok(contents)
        });
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(
            messages[0].contains(&format!("data/{changed}")),
            "{messages:?}"
        );
    }

    #[test]
    fn mismatches_names_unreadable_and_missing_copies() {
        let bytes = archive_bytes();
        let archive = Archive::open(&bytes, &sha256_hex(&bytes)).expect("the pin matches");
        let failing = VENDORED[2];
        let messages = mismatches(&archive, |copy| {
            if copy == format!("data/{failing}") {
                Err(io::Error::new(io::ErrorKind::NotFound, "no such file"))
            } else {
                let path = copy.strip_prefix("data/").expect("the copy is below data/");
                Ok(archive
                    .file(path)
                    .expect("each copy is in the archive")
                    .to_vec())
            }
        });
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(
            messages[0].contains(&format!("data/{failing}")),
            "{messages:?}"
        );
        assert!(messages[0].contains("cannot be read"), "{messages:?}");

        let mut builder = tar::Builder::new(Vec::new());
        let contents = b"contents\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "pkg/VERSION", contents.as_slice())
            .expect("the in-memory tar accepts the entry");
        let tar_bytes = builder.into_inner().expect("the tar finishes");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        io::Write::write_all(&mut encoder, &tar_bytes).expect("the gzip encoder accepts the tar");
        let bytes = encoder.finish().expect("the gzip stream finishes");
        let archive = Archive::open(&bytes, &sha256_hex(&bytes)).expect("the pin matches");
        let messages = mismatches(&archive, |_| Ok(b"contents\n".to_vec()));
        assert_eq!(messages.len(), 3, "{messages:?}");
        assert!(
            messages
                .iter()
                .all(|message| message.contains("is not in the pinned archive")),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|message| message.contains(VENDORED[0])),
            "{messages:?}"
        );
    }
}
