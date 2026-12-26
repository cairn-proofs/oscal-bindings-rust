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

//! SHA-1 for the UUID version 5 function.
//!
//! [`digest`] hashes the concatenation of its input parts as FIPS 180-4,
//! Section 6.1 defines SHA-1. It keeps one block buffer, so a caller can hash a
//! namespace and a name without making a copy of their concatenation. SHA-1 is
//! not a security control here: RFC 9562 uses it only to spread the bits of a
//! name.

/// Returns the 20-byte SHA-1 digest of the concatenation of `parts`.
///
/// The parts are read in order and are not changed. The function uses a
/// 64-byte block buffer and a 64-bit bit count. It has no failure case.
pub(super) fn digest(parts: &[&[u8]]) -> [u8; 20] {
    let mut state = [
        0x67452301u32,
        0xefcdab89,
        0x98badcfe,
        0x10325476,
        0xc3d2e1f0,
    ];
    let mut total_bytes = 0u64;
    let mut buffer = [0u8; 64];
    let mut buffered = 0usize;

    // Each iteration adds one part to the final partial block first, then
    // compresses each complete block directly from the part.
    for part in parts {
        total_bytes = total_bytes.wrapping_add(part.len() as u64);
        let mut remaining = *part;
        if buffered > 0 {
            let needed = 64 - buffered;
            let take = needed.min(remaining.len());
            buffer[buffered..buffered + take].copy_from_slice(&remaining[..take]);
            buffered += take;
            remaining = &remaining[take..];
            if buffered < 64 {
                continue;
            }
            compress(&mut state, &buffer);
        }

        let mut blocks = remaining.chunks_exact(64);
        for block in &mut blocks {
            compress(&mut state, block);
        }
        let tail = blocks.remainder();
        buffer[..tail.len()].copy_from_slice(tail);
        buffered = tail.len();
    }

    // Padding needs one block when the final partial block has fewer than 56
    // bytes, and two blocks otherwise. The final eight bytes hold the bit
    // length in big-endian order.
    let bit_length = total_bytes.wrapping_mul(8);
    let padded_length = if buffered < 56 { 64 } else { 128 };
    let mut final_blocks = [0u8; 128];
    final_blocks[..buffered].copy_from_slice(&buffer[..buffered]);
    final_blocks[buffered] = 0x80;
    final_blocks[padded_length - 8..padded_length].copy_from_slice(&bit_length.to_be_bytes());
    for block in final_blocks[..padded_length].chunks_exact(64) {
        compress(&mut state, block);
    }

    let mut digest = [0u8; 20];
    for (bytes, word) in digest.chunks_exact_mut(4).zip(state) {
        bytes.copy_from_slice(&word.to_be_bytes());
    }
    digest
}

/// Compresses one 64-byte block into the five SHA-1 state words.
///
/// The 80 words of the message schedule come from the block in big-endian
/// order. The four rounds use the functions and constants of FIPS 180-4,
/// Section 4.1. All additions wrap modulo 2^32.
fn compress(state: &mut [u32; 5], block: &[u8]) {
    debug_assert_eq!(block.len(), 64);
    let mut schedule = [0u32; 80];
    for (word, bytes) in schedule[..16].iter_mut().zip(block.chunks_exact(4)) {
        *word = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    for index in 16..80 {
        schedule[index] = (schedule[index - 3]
            ^ schedule[index - 8]
            ^ schedule[index - 14]
            ^ schedule[index - 16])
            .rotate_left(1);
    }

    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    for (index, word) in schedule.into_iter().enumerate() {
        let (function, constant) = match index {
            0..=19 => ((b & c) | (!b & d), 0x5a827999),
            20..=39 => (b ^ c ^ d, 0x6ed9eba1),
            40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
            _ => (b ^ c ^ d, 0xca62c1d6),
        };
        let temporary = a
            .rotate_left(5)
            .wrapping_add(function)
            .wrapping_add(e)
            .wrapping_add(constant)
            .wrapping_add(word);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = temporary;
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// Returns the lowercase hexadecimal text of `bytes`.
    fn hex(bytes: &[u8]) -> String {
        let mut text = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(text, "{byte:02x}").expect("writing to a String cannot fail");
        }
        text
    }

    /// The empty input and the first two FIPS 180-4 samples give their stated
    /// digests.
    #[test]
    fn fips_180_samples() {
        assert_eq!(
            hex(&digest(&[])),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
        assert_eq!(
            hex(&digest(&[b"abc"])),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&digest(&[
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            ])),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    /// One million `a` bytes give the FIPS 180-4 long-input digest.
    #[test]
    fn one_million_a() {
        let input = vec![b'a'; 1_000_000];
        assert_eq!(
            hex(&digest(&[&input])),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }

    /// Lengths around the padding boundary give their known digests.
    #[test]
    fn block_boundaries() {
        let cases = [
            (55, "c1c8bbdc22796e28c0e15163d20899b65621d65a"),
            (56, "c2db330f6083854c99d4b5bfb6e8f29f201be699"),
            (63, "03f09f5b158a7a8cdad920bddc29b81c18a551f5"),
            (64, "0098ba824b5c16427bd7a1122a5a442a25ec644d"),
            (65, "11655326c708d70319be2610e8a57d9a5b959d3b"),
        ];
        for (length, expected) in cases {
            let input = vec![b'a'; length];
            assert_eq!(hex(&digest(&[&input])), expected, "length {length}");
        }
    }

    /// Splitting the input into parts gives the digest of the concatenation.
    #[test]
    fn parts_give_the_digest_of_their_concatenation() {
        assert_eq!(digest(&[b"ab", b"c"]), digest(&[b"abc"]));

        let input = vec![b'a'; 100];
        assert_eq!(digest(&[&input[..30], &input[30..]]), digest(&[&input]));
    }

    /// Each two-part split of a message gives the digest of the whole message.
    #[test]
    fn each_split_of_a_message_gives_the_same_digest() {
        for length in 0..=130usize {
            let message: Vec<u8> = (0..length).map(|index| (index % 251) as u8).collect();
            let whole = digest(&[&message]);
            for split in 0..=length {
                assert_eq!(
                    digest(&[&message[..split], &message[split..]]),
                    whole,
                    "length {length}, split {split}"
                );
            }
        }
    }
}
