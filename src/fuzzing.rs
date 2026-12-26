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

//! The entry points of the fuzz targets.
//!
//! `cargo fuzz` builds the crate with `--cfg fuzzing`, so only that build has
//! this module. Each function runs one parser or reader on the bytes of one
//! input, so the fuzzer finds a panic, an integer overflow or a stack overflow.
//! The URI entry point also checks the invariants that the parser promises.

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

/// Parses `data` as a URI reference and as a URI.
///
/// An input that is not UTF-8 is not a reference of this crate, so the
/// function returns for it. For a successful parse, `Display` must rebuild the
/// input, and a successful URI parse must give the same components as the
/// reference parse. For a failure, the error offset must be at most the input
/// length and a char boundary.
pub fn parse_uri(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };

    let reference = crate::v1::datatype::uri::parse_reference(text);
    match &reference {
        Ok(reference) => assert_eq!(reference.to_string(), text),
        Err(error) => {
            assert!(error.offset <= text.len());
            assert!(text.is_char_boundary(error.offset));
        }
    }

    if let Ok(uri) = crate::v1::datatype::uri::parse_uri(text) {
        assert_eq!(reference, Ok(uri));
    }
}
