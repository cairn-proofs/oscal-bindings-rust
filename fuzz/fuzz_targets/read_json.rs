//! The fuzz target of the JSON reader.
//!
//! libFuzzer gives arbitrary bytes to the reader, which must return for each
//! input. A panic, an integer overflow or a stack overflow is a crash.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    oscal_bindings::fuzzing::read_json(data);
});
