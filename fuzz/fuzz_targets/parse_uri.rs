//! The fuzz target of the RFC 3986 URI parser.
//!
//! libFuzzer gives arbitrary bytes to the parser, which must return for each
//! input. A panic, an integer overflow, a broken round trip or an invalid error
//! offset is a crash.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    oscal_bindings::fuzzing::parse_uri(data);
});
