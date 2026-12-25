//! The `cargo xtask` command of the repository.
//!
//! The only subcommand is `vendor`, which writes the files of
//! [`xtask::VENDORED`] from the pinned archive to `data/`. The command uses the
//! same archive reader as the pin tests, so a copy and a test always agree on
//! the bytes of the pinned archive.

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use xtask::{DATA_DIR, VENDORED, pinned_archive};

/// The usage line for a call with no subcommand or with an unknown subcommand.
const USAGE: &str = "usage: cargo xtask vendor";

/// Runs the subcommand named by the first argument.
///
/// A missing or unknown subcommand prints the usage line and exits with code 2.
/// A failure of `vendor` prints its message and exits with code 1.
fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some("vendor"), None) => match vendor() {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Writes each file of `VENDORED` from the verified archive to `data/`.
///
/// The repository root is the parent directory of the manifest directory of
/// `xtask`. The function creates the directories of each copy. It writes no
/// file until the archive passes the pin check, and it stops at the first
/// failure with the message of the reader or of the write.
fn vendor() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the xtask manifest directory has a parent");
    let archive = pinned_archive(root)?;
    for path in VENDORED {
        let bytes = archive
            .file(path)
            .ok_or_else(|| format!("{path} is not in the pinned archive"))?;
        let target = root.join(DATA_DIR).join(path);
        let parent = target
            .parent()
            .expect("a path below the repository root has a parent");
        fs::create_dir_all(parent)
            .map_err(|e| format!("{} cannot be created: {e}", parent.display()))?;
        fs::write(&target, bytes)
            .map_err(|e| format!("{} cannot be written: {e}", target.display()))?;
    }
    Ok(())
}
