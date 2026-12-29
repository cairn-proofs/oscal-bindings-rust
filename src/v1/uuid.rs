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

//! UUID version 4 and version 5 identifiers of the OSCAL 1.x binding.
//!
//! [`Uuid`] is a 128-bit UUID. [`Uuid::v4`] sets the version and variant bits
//! of caller-supplied random bytes as RFC 9562, Section 5.4 defines.
//! [`Uuid::v5`] derives one from a namespace and a UTF-8 name as RFC 9562,
//! Section 5.5 defines. The two namespace constants are the values of the
//! contract for back-matter resources and resolved catalogs. This module is
//! crate-private because no contract requirement defines a public UUID
//! operation.

use std::fmt;

mod sha1;

/// A 128-bit universally unique identifier.
///
/// The bytes stay in network byte order, so the first byte is the most
/// significant byte of the UUID. The type has no parser. A caller uses
/// [`Uuid::from_u128`] for a constant, or [`Uuid::v5`] to derive an identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Uuid(
    /// The 16 UUID bytes in network byte order.
    [u8; 16],
);

impl Uuid {
    /// Builds a UUID from the big-endian bytes of `value`.
    ///
    /// The caller supplies the bytes in the order in which the hyphenated text
    /// of the UUID prints them.
    pub(crate) const fn from_u128(value: u128) -> Uuid {
        Uuid(value.to_be_bytes())
    }

    /// Builds a UUID version 4 from 16 random bytes.
    ///
    /// The function keeps the random bits and sets the version field to 4 and
    /// the variant field to `10` as RFC 9562, Section 5.4 defines. The caller
    /// supplies the randomness, so the function has no failure case.
    pub(crate) fn v4(random: [u8; 16]) -> Uuid {
        let mut bytes = random;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid(bytes)
    }

    /// Derives the UUID version 5 of `name` in `namespace`.
    ///
    /// The name is encoded as UTF-8 before it is hashed. SHA-1 covers the 16
    /// namespace bytes followed by the name bytes. The result is the first 16
    /// hash bytes with version 5 and variant `10` set. The function has no
    /// failure case.
    pub(crate) fn v5(namespace: Uuid, name: &str) -> Uuid {
        let digest = sha1::digest(&[&namespace.0, name.as_bytes()]);
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&digest[..16]);
        bytes[6] = (bytes[6] & 0x0f) | 0x50;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Uuid(bytes)
    }
}

/// Writes the UUID as 32 lowercase hexadecimal digits in the 8-4-4-4-12 form.
impl fmt::Display for Uuid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, byte) in self.0.iter().enumerate() {
            if matches!(index, 4 | 6 | 8 | 10) {
                formatter.write_str("-")?;
            }
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

/// The namespace of a UUID version 5 that a back-matter resource key derives.
pub(crate) const BACK_MATTER_RESOURCE_NAMESPACE: Uuid =
    Uuid::from_u128(0x3942257f_e1cf_5e06_9c6f_eeb97ecabe77);

/// The namespace of a UUID version 5 that a resolved catalog derives.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "profile resolution of a later issue derives the identifier of a resolved catalog"
    )
)]
pub(crate) const RESOLVED_CATALOG_NAMESPACE: Uuid =
    Uuid::from_u128(0x97163b2a_fc30_5474_beff_01068438979c);

#[cfg(test)]
mod tests {
    use std::path::Path;

    use xtask::Archive;

    use super::*;

    /// The URL namespace of RFC 9562, used to derive the two contract
    /// namespaces in the archive tests.
    const URL_NAMESPACE: Uuid = Uuid::from_u128(0x6ba7b811_9dad_11d1_80b4_00c04fd430c8);

    /// Opens the pinned archive, or stops the test with the reader message.
    fn pinned_archive() -> Archive {
        xtask::pinned_archive(Path::new(env!("CARGO_MANIFEST_DIR")))
            .unwrap_or_else(|message| panic!("{message}"))
    }

    /// `Display` writes lowercase digits and the hyphens of the UUID form.
    #[test]
    fn display_writes_lowercase_hyphenated() {
        assert_eq!(
            URL_NAMESPACE.to_string(),
            "6ba7b811-9dad-11d1-80b4-00c04fd430c8"
        );
    }

    /// The version and variant bits of a UUID version 4 replace the random
    /// bits at their positions.
    #[test]
    fn v4_sets_the_version_and_the_variant() {
        assert_eq!(
            Uuid::v4([0; 16]).to_string(),
            "00000000-0000-4000-8000-000000000000"
        );
        assert_eq!(
            Uuid::v4([0xff; 16]).to_string(),
            "ffffffff-ffff-4fff-bfff-ffffffffffff"
        );
    }

    /// The DNS example of RFC 9562, Appendix A.4, gives its stated UUID.
    #[test]
    fn rfc9562_example_gives_its_uuid() {
        let dns_namespace = Uuid::from_u128(0x6ba7b810_9dad_11d1_80b4_00c04fd430c8);
        assert_eq!(
            Uuid::v5(dns_namespace, "www.example.com").to_string(),
            "2ed6657d-e927-568b-95e1-2665a8aea6a2"
        );
    }

    /// The two key examples of BMB-004 give their stated identifiers.
    #[test]
    fn keys_give_their_identifiers() {
        let cases = [
            (
                "https://example.org/policies/access-control",
                "51beb3e9-30bb-535f-ba49-e68d4661aaa9",
            ),
            (
                "https://example.org/policies/données",
                "daa01937-2576-5dc8-9fb0-4da240946a5e",
            ),
        ];
        for (key, expected) in cases {
            assert_eq!(
                Uuid::v5(BACK_MATTER_RESOURCE_NAMESPACE, key).to_string(),
                expected
            );
        }
    }

    /// Each namespace constant is the UUID version 5 of the URL that its
    /// archive document records.
    #[test]
    fn namespaces_are_the_uuids_of_their_urls() {
        let archive = pinned_archive();
        let cases = [
            ("docs/back-matter-keys.md", BACK_MATTER_RESOURCE_NAMESPACE),
            ("docs/resolved-catalog-uuid.md", RESOLVED_CATALOG_NAMESPACE),
        ];
        for (path, namespace) in cases {
            let bytes = archive
                .file(path)
                .unwrap_or_else(|| panic!("the archive has no {path}"));
            let text = std::str::from_utf8(bytes)
                .unwrap_or_else(|error| panic!("{path} is not UTF-8: {error}"));
            let urls: Vec<&str> = text
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|text| text.starts_with("https://oscalregistry.org/"))
                .collect();
            assert_eq!(urls.len(), 1, "{path} holds one namespace URL");
            assert_eq!(
                Uuid::v5(URL_NAMESPACE, urls[0]),
                namespace,
                "{path} gives the URL of its namespace"
            );
            assert!(
                text.contains(&namespace.to_string()),
                "{path} states the namespace constant"
            );
            assert!(
                text.contains(&URL_NAMESPACE.to_string()),
                "{path} states the URL namespace"
            );
        }
    }
}
