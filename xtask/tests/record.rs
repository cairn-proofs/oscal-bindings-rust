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

use xtask::pinned_archive;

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
