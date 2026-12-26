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

//! The test that runs the binding checker of the pinned archive.
//!
//! The checker is the contract's own check of the record schema, the
//! requirement statuses, the badge, the operation names and the binding-local
//! identifiers. The test writes the verified archive below `target/`, which
//! Git ignores, and runs the checker with Node.js. A missing archive or a
//! missing `node` is a failure, never a skip.

use std::fs;
use std::path::Path;
use std::process::Command;

use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use xtask::{Archive, pinned_archive};

/// The repository root, which holds `openspec/`.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent")
}

/// The binding checker of the pinned archive passes on the working tree.
/// spec: SRF-002, SRF-003, SRF-010, SRF-015, SRF-016, SRF-017
#[test]
fn binding_checker_passes() {
    let root = repo_root();
    let archive = pinned_archive(root).unwrap_or_else(|message| panic!("{message}"));
    let check_dir = root.join("target/check-binding");
    let store = check_dir.join("store");
    let _ = fs::remove_dir_all(&check_dir);
    for (path, bytes) in archive.files() {
        let target = store.join(path);
        let parent = target
            .parent()
            .expect("a file below the store directory has a parent");
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("{} cannot be created: {e}", parent.display()));
        fs::write(&target, bytes)
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", target.display()));
    }
    let checker = store.join("templates/binding/bin/check-binding.mjs");
    let output = Command::new("node")
        .arg(&checker)
        .arg("--contract-store")
        .arg(&store)
        .arg("--record")
        .arg("openspec/traceability.json")
        .current_dir(root)
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "node cannot start: {e}; run the test in a shell that loads the mise environment"
            )
        });
    assert!(
        output.status.success(),
        "exit code {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Appends one entry to an in-memory tar archive.
fn append(builder: &mut tar::Builder<Vec<u8>>, path: &str, contents: &[u8], kind: tar::EntryType) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(contents.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, path, contents)
        .expect("the in-memory tar accepts the entry");
}

/// Appends one entry whose path bypasses the `..` check of `append_data`.
fn append_raw_path(builder: &mut tar::Builder<Vec<u8>>, path: &str, contents: &[u8]) {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Regular);
    header.set_size(contents.len() as u64);
    header.set_mode(0o644);
    let bytes = header.as_mut_bytes();
    bytes[..path.len()].copy_from_slice(path.as_bytes());
    header.set_cksum();
    builder
        .append(&header, contents)
        .expect("the in-memory tar accepts the entry");
}

/// Archive paths stay below the store: `..` components are dropped, and a
/// symbolic link is not materialized. This is the safety of the extraction in
/// `binding_checker_passes`.
#[test]
fn archive_paths_stay_below_the_store() {
    let mut builder = tar::Builder::new(Vec::new());
    append(
        &mut builder,
        "pkg/normal.txt",
        b"normal",
        tar::EntryType::Regular,
    );
    append_raw_path(&mut builder, "pkg/../../escape.txt", b"escape");
    append(&mut builder, "pkg/dir", b"", tar::EntryType::Directory);
    append(&mut builder, "pkg/link", b"", tar::EntryType::Symlink);
    let tar_bytes = builder.into_inner().expect("the tar finishes");
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    std::io::Write::write_all(&mut encoder, &tar_bytes).expect("the gzip encoder accepts the tar");
    let bytes = encoder.finish().expect("the gzip stream finishes");
    let digest = Sha256::digest(&bytes);
    let sha256: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();

    let archive = Archive::open(&bytes, &sha256).expect("the archive opens");
    let paths: Vec<&str> = archive.files().map(|(path, _)| path).collect();
    assert_eq!(paths, vec!["escape.txt", "normal.txt"]);
}
