//! The entry points of the fuzz targets.
//!
//! `cargo fuzz` builds the crate with `--cfg fuzzing`, so only that build has
//! this module. Each function runs the reader on the bytes of one input and
//! walks the tree, so the fuzzer finds a panic, an integer overflow or a stack
//! overflow.

/// Reads `data` as JSON and walks the tree with its locations.
///
/// The function returns for each input: the reader gives an error for each
/// input that it does not accept. On success it renders each location, so the
/// Normalized Path rendering runs for each node, and the tree drops.
pub fn read_json(data: &[u8]) {
    if let Ok(value) = crate::v1::json::read(data) {
        value.visit(&mut |location, _| {
            assert!(location.to_string().starts_with('$'));
        });
    }
}
