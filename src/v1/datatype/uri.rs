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

//! The parser of the productions `URI` and `URI-reference` of RFC 3986.
//!
//! The parser reads the input once and borrows each component from it. It
//! applies the ABNF strictly and changes no value. It performs no resolution
//! and no normalization. The [`Reference`] type keeps the five components, so
//! a caller that resolves references can use it without a second parse.

use std::fmt;

/// The five components of a URI reference.
///
/// Each component borrows the input without its delimiter. `scheme` has no
/// colon, `authority` has no leading `//`, `query` has no `?`, and `fragment`
/// has no `#`. A `Display` implementation writes the components with their
/// delimiters, so its text is the input that produced the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reference<'a> {
    /// The scheme before the first colon, when the reference is a URI.
    pub(crate) scheme: Option<&'a str>,
    /// The authority between `//` and the next slash, when present.
    pub(crate) authority: Option<&'a str>,
    /// The path, which can be empty.
    pub(crate) path: &'a str,
    /// The query between `?` and `#`, when present.
    pub(crate) query: Option<&'a str>,
    /// The fragment after `#`, when present.
    pub(crate) fragment: Option<&'a str>,
}

impl fmt::Display for Reference<'_> {
    /// Writes the reference in the order scheme, authority, path, query and
    /// fragment.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(scheme) = self.scheme {
            write!(formatter, "{scheme}:")?;
        }
        if let Some(authority) = self.authority {
            write!(formatter, "//{authority}")?;
        }
        formatter.write_str(self.path)?;
        if let Some(query) = self.query {
            write!(formatter, "?{query}")?;
        }
        if let Some(fragment) = self.fragment {
            write!(formatter, "#{fragment}")?;
        }
        Ok(())
    }
}

/// A byte that the grammar of RFC 3986 does not allow.
///
/// `offset` is the byte offset of that byte in the input, and is a char
/// boundary of it. `reason` is one of the reason constants of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UriError {
    /// The byte offset of the failure.
    pub(crate) offset: usize,
    /// The reason text of the failure.
    pub(crate) reason: &'static str,
}

/// A character outside the grammar at this point.
pub(crate) const CHARACTER: &str = "a character that RFC 3986 does not allow at this point";

/// A percent sign that two hexadecimal digits do not follow.
pub(crate) const PERCENT: &str = "a percent sign that two hexadecimal digits do not follow";

/// An IP literal without a closing bracket.
pub(crate) const BRACKET: &str = "an IP literal without a closing bracket";

/// An IP literal that is not an IPv6 address or an IPvFuture address.
pub(crate) const IP_LITERAL: &str =
    "an IP literal that is not an IPv6 address or an IPvFuture address";

/// A port with a character that is not a digit.
pub(crate) const PORT: &str = "a port with a character that is not a digit";

/// A colon in the first segment of a relative path.
pub(crate) const COLON: &str = "a colon in the first segment of a relative path";

/// A URI without a scheme.
pub(crate) const SCHEME: &str = "a URI without a scheme";

/// Parses the production `URI-reference` of RFC 3986.
///
/// The function accepts a URI or a relative reference. It does not normalize
/// the input. On failure it gives the byte offset and the reason of the first
/// grammar violation in the parse order scheme, authority, path, query and
/// fragment.
pub(crate) fn parse_reference(text: &str) -> Result<Reference<'_>, UriError> {
    let bytes = text.as_bytes();
    let colon = scheme_colon(bytes);
    let scheme = colon.map(|colon| &text[..colon]);
    let rest = colon.map_or(0, |colon| colon + 1);

    let fragment_start = text[rest..].find('#').map(|offset| rest + offset);
    let before_fragment = fragment_start.unwrap_or(text.len());
    let query_start = text[rest..before_fragment]
        .find('?')
        .map(|offset| rest + offset);
    let path_end = query_start.unwrap_or(before_fragment);

    let (authority, authority_start, path_start) = if text[rest..path_end].starts_with("//") {
        let authority_start = rest + 2;
        let authority_end = text[authority_start..path_end]
            .find('/')
            .map_or(path_end, |offset| authority_start + offset);
        (
            Some(&text[authority_start..authority_end]),
            authority_start,
            authority_end,
        )
    } else {
        (None, rest, rest)
    };

    if let Some(authority) = authority {
        validate_authority(text, authority_start, authority_start + authority.len())?;
    }
    validate_path(
        text,
        path_start,
        path_end,
        scheme.is_some(),
        authority.is_some(),
    )?;

    if let Some(query_start) = query_start {
        validate_query_or_fragment(text, query_start + 1, before_fragment)?;
    }
    if let Some(fragment_start) = fragment_start {
        validate_query_or_fragment(text, fragment_start + 1, text.len())?;
    }

    Ok(Reference {
        scheme,
        authority,
        path: &text[path_start..path_end],
        query: query_start.map(|start| &text[start + 1..before_fragment]),
        fragment: fragment_start.map(|start| &text[start + 1..]),
    })
}

/// Parses the production `URI` of RFC 3986.
///
/// A URI must have a scheme. When the input has no scheme, the error is
/// [`SCHEME`] at offset 0. When a scheme exists, the function applies the same
/// grammar as [`parse_reference`].
pub(crate) fn parse_uri(text: &str) -> Result<Reference<'_>, UriError> {
    if scheme_colon(text.as_bytes()).is_none() {
        return Err(UriError {
            offset: 0,
            reason: SCHEME,
        });
    }
    parse_reference(text)
}

/// Returns the colon that ends a scheme at the start of `bytes`.
///
/// The first byte must be an ASCII letter. The scan stops at a byte that a
/// scheme does not allow, and then there is no scheme. The parser treats the
/// input as a relative reference in that case.
fn scheme_colon(bytes: &[u8]) -> Option<usize> {
    if !matches!(bytes.first(), Some(byte) if byte.is_ascii_alphabetic()) {
        return None;
    }
    let mut index = 1;
    while index < bytes.len() {
        match bytes[index] {
            b':' => return Some(index),
            byte if is_scheme_character(byte) => index += 1,
            _ => return None,
        }
    }
    None
}

/// Validates the userinfo, host and port of one authority.
///
/// `start` is the first byte after `//`, and `end` is the byte after the
/// authority. An `@` separates the userinfo from the host. An IP literal must
/// have a closing bracket. A colon after the host starts the port.
fn validate_authority(text: &str, start: usize, end: usize) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    let at = (start..end).find(|index| bytes[*index] == b'@');
    let host_start = match at {
        Some(at) => {
            validate_userinfo(text, start, at)?;
            at + 1
        }
        None => start,
    };

    if bytes.get(host_start) == Some(&b'[') {
        let Some(close) = (host_start + 1..end).find(|index| bytes[*index] == b']') else {
            return Err(UriError {
                offset: host_start,
                reason: BRACKET,
            });
        };
        validate_ip_literal(text, host_start + 1, close)?;
        if close + 1 < end {
            if bytes[close + 1] != b':' {
                return Err(UriError {
                    offset: close + 1,
                    reason: CHARACTER,
                });
            }
            validate_port(text, close + 2, end)?;
        }
        return Ok(());
    }

    let mut index = host_start;
    while index < end && bytes[index] != b':' {
        if bytes[index] == b'%' {
            validate_percent(bytes, index)?;
            index += 3;
        } else if is_reg_name_character(bytes[index]) {
            index += 1;
        } else {
            return Err(UriError {
                offset: index,
                reason: CHARACTER,
            });
        }
    }
    if index < end {
        validate_port(text, index + 1, end)?;
    }
    Ok(())
}

/// Validates the userinfo before an `@`.
fn validate_userinfo(text: &str, start: usize, end: usize) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < end {
        if bytes[index] == b'%' {
            validate_percent(bytes, index)?;
            index += 3;
        } else if is_unreserved(bytes[index])
            || is_sub_delimiter(bytes[index])
            || bytes[index] == b':'
        {
            index += 1;
        } else {
            return Err(UriError {
                offset: index,
                reason: CHARACTER,
            });
        }
    }
    Ok(())
}

/// Validates a port. An empty port is valid, and each byte of a non-empty port
/// must be an ASCII digit.
fn validate_port(text: &str, start: usize, end: usize) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    for (offset, byte) in bytes.iter().enumerate().take(end).skip(start) {
        if !byte.is_ascii_digit() {
            return Err(UriError {
                offset,
                reason: PORT,
            });
        }
    }
    Ok(())
}

/// Validates an IPv6 address or an IPvFuture address without its brackets.
///
/// `start` points to the first byte after `[`, and `end` points to `]`.
fn validate_ip_literal(text: &str, start: usize, end: usize) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    let invalid = || UriError {
        offset: start,
        reason: IP_LITERAL,
    };

    if start == end {
        return Err(invalid());
    }
    if matches!(bytes[start], b'v' | b'V') {
        let mut index = start + 1;
        let hex_start = index;
        while index < end && bytes[index].is_ascii_hexdigit() {
            index += 1;
        }
        if index == hex_start || index >= end || bytes[index] != b'.' {
            return Err(invalid());
        }
        index += 1;
        let tail_start = index;
        while index < end
            && (is_unreserved(bytes[index])
                || is_sub_delimiter(bytes[index])
                || bytes[index] == b':')
        {
            index += 1;
        }
        if index == tail_start || index != end {
            return Err(invalid());
        }
        return Ok(());
    }

    let mut index = start;
    let mut groups = 0u8;
    let mut compressed = false;

    if bytes[index] == b':' {
        if index + 1 >= end || bytes[index + 1] != b':' {
            return Err(invalid());
        }
        compressed = true;
        index += 2;
        if index == end {
            return Ok(());
        }
    }

    loop {
        let piece_start = index;
        while index < end && bytes[index] != b':' {
            index += 1;
        }
        let piece = &bytes[piece_start..index];
        if piece.is_empty() {
            return Err(invalid());
        }

        if piece.contains(&b'.') {
            if index != end || !is_ipv4_address(piece) {
                return Err(invalid());
            }
            groups += 2;
        } else {
            if piece.len() > 4 || !piece.iter().all(u8::is_ascii_hexdigit) {
                return Err(invalid());
            }
            groups += 1;
        }
        if groups > 8 {
            return Err(invalid());
        }

        if index == end {
            break;
        }
        index += 1;
        if index == end {
            return Err(invalid());
        }
        if bytes[index] == b':' {
            if compressed {
                return Err(invalid());
            }
            compressed = true;
            index += 1;
            if index == end {
                break;
            }
        }
    }

    if compressed {
        if groups <= 7 { Ok(()) } else { Err(invalid()) }
    } else if groups == 8 {
        Ok(())
    } else {
        Err(invalid())
    }
}

/// Tells whether `bytes` holds four decimal octets of an IPv4 address.
///
/// A leading zero in an octet of more than one digit is not allowed.
fn is_ipv4_address(bytes: &[u8]) -> bool {
    let mut index = 0;
    let mut parts = 0;
    while index < bytes.len() {
        let start = index;
        let mut value = 0u16;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            if index - start == 3 {
                return false;
            }
            value = value * 10 + u16::from(bytes[index] - b'0');
            index += 1;
        }
        let digits = index - start;
        if digits == 0 || value > 255 {
            return false;
        }
        if digits > 1 && bytes[start] == b'0' {
            return false;
        }
        parts += 1;
        if parts > 4 {
            return false;
        }
        if index == bytes.len() {
            break;
        }
        if bytes[index] != b'.' {
            return false;
        }
        index += 1;
        if index == bytes.len() {
            return false;
        }
    }
    parts == 4
}

/// Validates a path.
///
/// In a relative reference without a scheme or authority, a path that does
/// not start with `/` cannot hold a colon in its first segment. Each other
/// byte is a `pchar` or `/`.
fn validate_path(
    text: &str,
    start: usize,
    end: usize,
    has_scheme: bool,
    has_authority: bool,
) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    let colon_forbidden = !has_scheme && !has_authority && bytes.get(start) != Some(&b'/');
    let first_segment_end = if colon_forbidden {
        bytes[start..end]
            .iter()
            .position(|byte| *byte == b'/')
            .map_or(end, |offset| start + offset)
    } else {
        start
    };

    let mut index = start;
    while index < end {
        let byte = bytes[index];
        if colon_forbidden && index < first_segment_end && byte == b':' {
            return Err(UriError {
                offset: index,
                reason: COLON,
            });
        }
        if byte == b'%' {
            validate_percent(bytes, index)?;
            index += 3;
        } else if byte == b'/' || is_pchar(byte) {
            index += 1;
        } else {
            return Err(UriError {
                offset: index,
                reason: CHARACTER,
            });
        }
    }
    Ok(())
}

/// Validates a query or a fragment. Each byte is a `pchar`, `/` or `?`.
fn validate_query_or_fragment(text: &str, start: usize, end: usize) -> Result<(), UriError> {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < end {
        if bytes[index] == b'%' {
            validate_percent(bytes, index)?;
            index += 3;
        } else if is_pchar(bytes[index]) || matches!(bytes[index], b'/' | b'?') {
            index += 1;
        } else {
            return Err(UriError {
                offset: index,
                reason: CHARACTER,
            });
        }
    }
    Ok(())
}

/// Checks `%` and its two hexadecimal digits at `index`.
fn validate_percent(bytes: &[u8], index: usize) -> Result<(), UriError> {
    if matches!(bytes.get(index + 1), Some(byte) if byte.is_ascii_hexdigit())
        && matches!(bytes.get(index + 2), Some(byte) if byte.is_ascii_hexdigit())
    {
        Ok(())
    } else {
        Err(UriError {
            offset: index,
            reason: PERCENT,
        })
    }
}

/// Tells whether `byte` can follow the first letter of a scheme.
fn is_scheme_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')
}

/// Tells whether `byte` is in `unreserved` of RFC 3986.
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

/// Tells whether `byte` is in `sub-delims` of RFC 3986.
fn is_sub_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

/// Tells whether `byte` is a `pchar` without its percent-encoded alternative.
fn is_pchar(byte: u8) -> bool {
    is_unreserved(byte) || is_sub_delimiter(byte) || matches!(byte, b':' | b'@')
}

/// Tells whether `byte` is in a `reg-name` without its percent-encoded
/// alternative.
fn is_reg_name_character(byte: u8) -> bool {
    is_unreserved(byte) || is_sub_delimiter(byte)
}

/// Resolves `reference` against `base` by RFC 3986, Section 5.2.2, in its
/// strict form.
///
/// A reference with a scheme is absolute, also when its scheme equals the
/// scheme of the base. The result holds no fragment. The function changes no
/// case and no percent-encoding. With `base` `None`, a reference with a
/// scheme gives its own components with the dot segments removed, and a
/// relative reference gives `None`.
///
/// The base must be the result of [`parse_uri`], so it has a scheme. The
/// function ignores the fragment of the base.
pub(crate) fn resolve(base: Option<&Reference<'_>>, reference: &Reference<'_>) -> Option<String> {
    let mut scheme = reference.scheme;
    let mut authority = reference.authority;
    let mut query = reference.query;

    let path = if scheme.is_some() {
        remove_dot_segments(reference.path)
    } else {
        let base = base?;
        scheme = base.scheme;
        if authority.is_some() {
            remove_dot_segments(reference.path)
        } else {
            authority = base.authority;
            if reference.path.is_empty() {
                if query.is_none() {
                    query = base.query;
                }
                base.path.to_string()
            } else if reference.path.starts_with('/') {
                remove_dot_segments(reference.path)
            } else {
                remove_dot_segments(&merge_paths(base, reference.path))
            }
        }
    };

    let mut target = String::new();
    if let Some(scheme) = scheme {
        target.push_str(scheme);
        target.push(':');
    }
    if let Some(authority) = authority {
        target.push_str("//");
        target.push_str(authority);
    }
    target.push_str(&path);
    if let Some(query) = query {
        target.push('?');
        target.push_str(query);
    }
    Some(target)
}

/// Returns the path of `reference` merged with the path of `base` by RFC 3986,
/// Section 5.2.3.
fn merge_paths(base: &Reference<'_>, reference_path: &str) -> String {
    if base.authority.is_some() && base.path.is_empty() {
        format!("/{reference_path}")
    } else {
        let end = base.path.rfind('/').map_or(0, |index| index + 1);
        format!("{}{reference_path}", &base.path[..end])
    }
}

/// Removes the dot segments of `path` by RFC 3986, Section 5.2.4.
///
/// A `..` segment above the root gives no segment above the root. The
/// function reads the input once and does not recurse.
pub(crate) fn remove_dot_segments(path: &str) -> String {
    let mut input = path;
    let mut output = String::with_capacity(path.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest;
        } else if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            input = &input[3..];
            remove_last_segment(&mut output);
        } else if input == "/.." {
            input = "/";
            remove_last_segment(&mut output);
        } else if input == "." || input == ".." {
            input = "";
        } else {
            let end = if let Some(rest) = input.strip_prefix('/') {
                rest.find('/').map_or(input.len(), |index| index + 1)
            } else {
                input.find('/').unwrap_or(input.len())
            };
            output.push_str(&input[..end]);
            input = &input[end..];
        }
    }
    output
}

/// Removes the last segment and its preceding slash from `output`.
fn remove_last_segment(output: &mut String) {
    output.truncate(output.rfind('/').unwrap_or(0));
}

#[cfg(test)]
mod tests {
    use super::{
        BRACKET, CHARACTER, COLON, IP_LITERAL, PERCENT, PORT, Reference, SCHEME, UriError,
        parse_reference, parse_uri, remove_dot_segments, resolve,
    };

    /// The text, scheme, authority, path, query and fragment of one example.
    type UriComponents<'a> = (
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
    );

    /// The URIs of RFC 3986, Section 1.1.2, with their components.
    const RFC_3986_URIS: &[UriComponents<'static>] = &[
        (
            "ftp://ftp.is.co.za/rfc/rfc1808.txt",
            Some("ftp"),
            Some("ftp.is.co.za"),
            "/rfc/rfc1808.txt",
            None,
            None,
        ),
        (
            "http://www.ietf.org/rfc/rfc2396.txt",
            Some("http"),
            Some("www.ietf.org"),
            "/rfc/rfc2396.txt",
            None,
            None,
        ),
        (
            "ldap://[2001:db8::7]/c=GB?objectClass?one",
            Some("ldap"),
            Some("[2001:db8::7]"),
            "/c=GB",
            Some("objectClass?one"),
            None,
        ),
        (
            "mailto:John.Doe@example.com",
            Some("mailto"),
            None,
            "John.Doe@example.com",
            None,
            None,
        ),
        (
            "news:comp.infosystems.www.servers.unix",
            Some("news"),
            None,
            "comp.infosystems.www.servers.unix",
            None,
            None,
        ),
        (
            "tel:+1-816-555-1212",
            Some("tel"),
            None,
            "+1-816-555-1212",
            None,
            None,
        ),
        (
            "telnet://192.0.2.16:80/",
            Some("telnet"),
            Some("192.0.2.16:80"),
            "/",
            None,
            None,
        ),
        (
            "urn:oasis:names:specification:docbook:dtd:xml:4.1.2",
            Some("urn"),
            None,
            "oasis:names:specification:docbook:dtd:xml:4.1.2",
            None,
            None,
        ),
    ];

    /// The relative references of RFC 3986, Sections 5.4.1 and 5.4.2, which
    /// have no scheme.
    const RELATIVE_REFERENCES: &[&str] = &[
        "g",
        "./g",
        "g/",
        "/g",
        "//g",
        "?y",
        "g?y",
        "#s",
        "g#s",
        "g?y#s",
        ";x",
        "g;x",
        "g;x?y#s",
        "",
        ".",
        "./",
        "..",
        "../",
        "../g",
        "../..",
        "../../",
        "../../g",
        "../../../g",
        "../../../../g",
        "/./g",
        "/../g",
        "g.",
        ".g",
        "g..",
        "..g",
        "./../g",
        "./g/.",
        "g/./h",
        "g/../h",
        "g;x=1/./y",
        "g;x=1/../y",
        "g?y/./x",
        "g?y/../x",
        "g#s/./x",
        "g#s/../x",
    ];

    /// The IP-literal references that the parser accepts.
    const VALID_IP_REFERENCES: &[&str] = &[
        "http://[::1]/",
        "http://[2001:db8::7]",
        "http://[::ffff:192.0.2.1]",
        "http://[1:2:3:4:5:6:7:8]",
        "http://[v1.x]",
        "http://h:",
        "http://h:8080",
    ];

    /// Each URI of Section 1.1.2 gives the scheme, authority, path, query and
    /// fragment of that section.
    #[test]
    fn rfc_3986_example_uris_give_their_components() {
        for (text, scheme, authority, path, query, fragment) in RFC_3986_URIS {
            let expected = Reference {
                scheme: *scheme,
                authority: *authority,
                path,
                query: *query,
                fragment: *fragment,
            };
            assert_eq!(parse_uri(text), Ok(expected), "{text:?}");
            assert_eq!(parse_reference(text), Ok(expected), "{text:?}");
        }
    }

    /// The relative references of Sections 5.4.1 and 5.4.2 parse, and each
    /// reference without a scheme is not a URI.
    #[test]
    fn rfc_3986_relative_references_are_accepted() {
        for text in RELATIVE_REFERENCES {
            assert!(parse_reference(text).is_ok(), "{text:?} parses");
            assert_eq!(
                parse_uri(text),
                Err(UriError {
                    offset: 0,
                    reason: SCHEME,
                }),
                "{text:?} has no scheme"
            );
        }
        for text in ["g:h", "http:g"] {
            assert!(parse_reference(text).is_ok(), "{text:?} parses");
            assert!(parse_uri(text).is_ok(), "{text:?} is a URI");
        }
    }

    /// The IP-literal parser accepts the forms of RFC 3986 and rejects a bad
    /// group count, a second compression, a single colon, a bad IPv4 octet,
    /// or an empty IPvFuture.
    #[test]
    fn ip_literals_and_ports() {
        for text in VALID_IP_REFERENCES {
            assert!(parse_uri(text).is_ok(), "{text:?} parses");
        }

        for text in [
            "http://[1:2:3:4:5:6:7:8:9]",
            "http://[1::2::3]",
            "http://[:1]",
            "http://[1:]",
            "http://[::256.0.0.1]",
            "http://[::01.0.0.1]",
            "http://[::1.2.3.4.]",
            "http://[v.x]",
        ] {
            assert_eq!(
                parse_uri(text),
                Err(UriError {
                    offset: 8,
                    reason: IP_LITERAL,
                }),
                "{text:?}"
            );
        }

        assert_eq!(
            parse_uri("http://h:8a"),
            Err(UriError {
                offset: 10,
                reason: PORT,
            })
        );
    }

    /// Each malformed input gives the offset and reason of its first grammar
    /// failure.
    #[test]
    fn rejections_give_the_offset_and_the_reason() {
        let references = [
            ("a b", 1, CHARACTER),
            ("%zz", 0, PERCENT),
            ("http://[x", 7, BRACKET),
            ("#a ", 2, CHARACTER),
            ("java\tscript:alert(1)", 4, CHARACTER),
            ("http://é.example/", 7, CHARACTER),
            ("/a\\b", 2, CHARACTER),
            ("#a\n", 2, CHARACTER),
            ("1a:b", 2, COLON),
            ("http://[::1]x", 12, CHARACTER),
            (
                "tp://[9888888888888888888888888888888888888888888888888888881.]:08/p?)f",
                6,
                IP_LITERAL,
            ),
        ];
        for (text, offset, reason) in references {
            assert_eq!(
                parse_reference(text),
                Err(UriError { offset, reason }),
                "{text:?}"
            );
        }
        assert_eq!(
            parse_uri("a b"),
            Err(UriError {
                offset: 0,
                reason: SCHEME,
            })
        );
    }

    /// The `Display` text of each accepted reference is its input.
    #[test]
    fn components_rebuild_the_text() {
        for (text, ..) in RFC_3986_URIS {
            assert_eq!(parse_reference(text).unwrap().to_string(), *text);
        }
        for text in RELATIVE_REFERENCES {
            assert_eq!(parse_reference(text).unwrap().to_string(), *text);
        }
        for text in VALID_IP_REFERENCES {
            assert_eq!(parse_uri(text).unwrap().to_string(), *text);
        }
    }

    /// The userinfo and the reg-name accept their RFC 3986 characters and
    /// reject each other character.
    #[test]
    fn authority_forms_are_validated() {
        for text in ["http://u:pw@h:21/x", "http://a%20b/", "http://[::1]:8080"] {
            assert!(parse_uri(text).is_ok(), "{text:?} parses");
        }
        assert_eq!(
            parse_reference("http://u s@h/"),
            Err(UriError {
                offset: 8,
                reason: CHARACTER,
            })
        );
    }

    /// An IPv4 tail of an IPv6 address has four complete decimal octets.
    #[test]
    fn ipv4_tails_have_four_complete_octets() {
        for text in ["http://[1:2:3:4:5:6:1.2.3.4]", "http://[::1.2.3.4]"] {
            assert!(parse_uri(text).is_ok(), "{text:?} parses");
        }
        for text in [
            "http://[::1.2.3]",
            "http://[::1.2.3.4.5]",
            "http://[::1.2.3.256]",
            "http://[1:2:3:4:5:1.2.3.4]",
            "http://[1:2:3:4:5:6:7:1.2.3.4]",
        ] {
            assert_eq!(
                parse_uri(text),
                Err(UriError {
                    offset: 8,
                    reason: IP_LITERAL,
                }),
                "{text:?}"
            );
        }
    }

    /// An IPvFuture address has one or more hexadecimal version digits, a dot,
    /// and one or more address characters.
    #[test]
    fn ipvfuture_forms_are_validated() {
        assert!(parse_uri("http://[V1.fe:80]").is_ok());
        for text in ["http://[v1.]", "http://[vG.x]", "http://[v1.x|y]"] {
            assert_eq!(
                parse_uri(text),
                Err(UriError {
                    offset: 8,
                    reason: IP_LITERAL,
                }),
                "{text:?}"
            );
        }
    }

    /// A bad percent escape in a query or a fragment gives its offset.
    #[test]
    fn query_and_fragment_errors_give_the_offset() {
        for (text, offset, reason) in [
            ("?q%2", 2, PERCENT),
            ("#a%zz", 2, PERCENT),
            ("?q ", 2, CHARACTER),
            ("#a|", 2, CHARACTER),
        ] {
            assert_eq!(
                parse_reference(text),
                Err(UriError { offset, reason }),
                "{text:?}"
            );
        }
    }

    /// A colon is forbidden only in the first segment of a relative path
    /// without a scheme or an authority.
    #[test]
    fn path_colon_rules_follow_the_first_segment() {
        for text in ["/a:b", "a/b:c", "//h/a:b"] {
            assert!(parse_reference(text).is_ok(), "{text:?} parses");
        }
    }

    /// Each normal and abnormal example of RFC 3986, Sections 5.4.1 and
    /// 5.4.2, resolves against `http://a/b/c/d;p?q`. The expected texts carry
    /// no fragment.
    #[test]
    fn resolve_gives_the_rfc_3986_examples() {
        let base = parse_uri("http://a/b/c/d;p?q").unwrap();
        let examples = [
            ("g:h", "g:h"),
            ("g", "http://a/b/c/g"),
            ("./g", "http://a/b/c/g"),
            ("g/", "http://a/b/c/g/"),
            ("/g", "http://a/g"),
            ("//g", "http://g"),
            ("?y", "http://a/b/c/d;p?y"),
            ("g?y", "http://a/b/c/g?y"),
            ("#s", "http://a/b/c/d;p?q"),
            ("g#s", "http://a/b/c/g"),
            ("g?y#s", "http://a/b/c/g?y"),
            (";x", "http://a/b/c/;x"),
            ("g;x", "http://a/b/c/g;x"),
            ("g;x?y#s", "http://a/b/c/g;x?y"),
            ("", "http://a/b/c/d;p?q"),
            (".", "http://a/b/c/"),
            ("./", "http://a/b/c/"),
            ("..", "http://a/b/"),
            ("../", "http://a/b/"),
            ("../g", "http://a/b/g"),
            ("../..", "http://a/"),
            ("../../", "http://a/"),
            ("../../g", "http://a/g"),
            ("../../../g", "http://a/g"),
            ("../../../../g", "http://a/g"),
            ("/./g", "http://a/g"),
            ("/../g", "http://a/g"),
            ("g.", "http://a/b/c/g."),
            (".g", "http://a/b/c/.g"),
            ("g..", "http://a/b/c/g.."),
            ("..g", "http://a/b/c/..g"),
            ("./../g", "http://a/b/g"),
            ("./g/.", "http://a/b/c/g/"),
            ("g/./h", "http://a/b/c/g/h"),
            ("g/../h", "http://a/b/c/h"),
            ("g;x=1/./y", "http://a/b/c/g;x=1/y"),
            ("g;x=1/../y", "http://a/b/c/y"),
            ("g?y/./x", "http://a/b/c/g?y/./x"),
            ("g?y/../x", "http://a/b/c/g?y/../x"),
            ("g#s/./x", "http://a/b/c/g"),
            ("g#s/../x", "http://a/b/c/g"),
            ("http:g", "http:g"),
        ];
        for (reference, expected) in examples {
            let reference = parse_reference(reference).unwrap();
            assert_eq!(
                resolve(Some(&base), &reference).as_deref(),
                Some(expected),
                "{reference}"
            );
        }
    }

    /// Without a base, an absolute reference loses its dot segments and its
    /// fragment, and a relative reference gives `None`.
    #[test]
    fn resolve_without_a_base() {
        let absolute = parse_reference("https://example.org/a/../b#fragment").unwrap();
        assert_eq!(
            resolve(None, &absolute).as_deref(),
            Some("https://example.org/b")
        );
        let relative = parse_reference("../b").unwrap();
        assert_eq!(resolve(None, &relative), None);
    }

    /// The examples of RFC 3986, Section 5.2.4, and paths above the root give
    /// the expected result.
    #[test]
    fn remove_dot_segments_of_section_5_2_4() {
        for (path, expected) in [
            ("/a/b/c/./../../g", "/a/g"),
            ("mid/content=5/../6", "mid/6"),
            ("/..", "/"),
            ("/.", "/"),
            ("..", ""),
            (".", ""),
        ] {
            assert_eq!(remove_dot_segments(path), expected, "{path:?}");
        }
    }

    /// A long path of dot segments keeps its RFC 3986 result without the
    /// quadratic byte movement of the old front-draining implementation.
    #[test]
    fn long_dot_segment_paths_resolve_in_one_pass() {
        let path = "/a/..".repeat(200_000);
        assert_eq!(remove_dot_segments(&path), "/");

        let reference_text = format!("https://example.org{path}");
        let reference = parse_reference(&reference_text).unwrap();
        assert_eq!(
            resolve(None, &reference).as_deref(),
            Some("https://example.org/")
        );
    }
}
