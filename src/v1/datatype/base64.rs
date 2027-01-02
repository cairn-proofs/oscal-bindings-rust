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

//! The base64 rule of RFC 4648, Section 4.
//!
//! The module checks the text form and decodes it. [`is_valid`] decides
//! whether a value is a padded encoding with zero pad bits, and [`decode`]
//! gives its bytes.

/// Tells whether `text` is a base64 encoding with padding and zero pad bits.
///
/// The empty text is valid. A non-empty valid text has a length that is a
/// multiple of four, one or two `=` bytes only at its end, and pad bits that
/// are zero. The function accepts each `&str` and reports no error detail.
pub(super) fn is_valid(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return false;
    }
    if bytes.is_empty() {
        return true;
    }

    for (index, byte) in bytes.iter().copied().enumerate() {
        let in_last_two = index >= bytes.len() - 2;
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'/' => {}
            b'=' if in_last_two => {}
            _ => return false,
        }
    }

    let last = bytes.len() - 1;
    if bytes[last - 1] == b'=' {
        bytes[last] == b'=' && decode_value(bytes[last - 2]) & 0x0f == 0
    } else if bytes[last] == b'=' {
        decode_value(bytes[last - 1]) & 0x03 == 0
    } else {
        true
    }
}

/// Returns the six-bit value of one base64 alphabet byte.
///
/// The caller passes an alphabet byte or a pad byte. A pad byte has no value,
/// and this function does not use that result when it checks the low bits.
fn decode_value(byte: u8) -> u8 {
    match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => 0,
    }
}

/// Decodes the base64 encoding of `text` by RFC 4648, Section 4.
///
/// The function gives `None` when [`is_valid`] rejects `text`. The empty text
/// gives an empty vector.
pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
    if !is_valid(text) {
        return None;
    }
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let first = decode_value(chunk[0]);
        let second = decode_value(chunk[1]);
        decoded.push((first << 2) | (second >> 4));
        if chunk[2] != b'=' {
            let third = decode_value(chunk[2]);
            decoded.push((second << 4) | (third >> 2));
            if chunk[3] != b'=' {
                decoded.push((third << 6) | decode_value(chunk[3]));
            }
        }
    }
    Some(decoded)
}

#[cfg(test)]
mod tests {
    use super::{decode, is_valid};

    /// Each encoding has a length that is a multiple of four and zero pad bits.
    #[test]
    fn valid_encodings() {
        for text in ["", "QQ==", "QUI=", "QUJD", "QUJDRA=="] {
            assert!(is_valid(text), "{text:?} is a valid base64 encoding");
        }
    }

    /// Each encoding has a length, a pad position or pad bits that RFC 4648
    /// does not allow.
    #[test]
    fn invalid_encodings() {
        for text in [
            "QQ", "QUJ", "QR==", "QUJ=", "Q===", "=QQ=", "QQ=Q", "QQ==QQ==", "QQ ==", "QQ\n==",
        ] {
            assert!(!is_valid(text), "{text:?} is not a valid base64 encoding");
        }
    }

    /// The vectors of RFC 4648, Section 10, decode to their bytes, and an
    /// invalid encoding gives no bytes.
    #[test]
    fn decode_gives_the_rfc_4648_vectors() {
        for (text, expected) in [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg==", "foob"),
            ("Zm9vYmE=", "fooba"),
            ("Zm9vYmFy", "foobar"),
        ] {
            assert_eq!(
                decode(text).as_deref(),
                Some(expected.as_bytes()),
                "{text:?}"
            );
        }
        assert_eq!(decode("QR=="), None);
    }
}
