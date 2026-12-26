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

//! A counting allocator for the ignored benchmarks.
//!
//! The library forbids `unsafe`, while a [`GlobalAlloc`] implementation needs
//! it. This module lives in `xtask`, which the library's tests already share.
//! The test build installs [`Counting`] as its global allocator, so a benchmark
//! can read the live and peak bytes of its own thread. The benchmark runs with
//! `--test-threads=1`, which keeps other tests out of the counts.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The bytes that are allocated through [`Counting`] and not yet freed.
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// The highest value of [`LIVE`] since the last reset.
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// A [`GlobalAlloc`] that forwards to [`System`] and counts live bytes.
///
/// The counters use relaxed atomics because they give measurements and do not
/// order other memory. `peak` is at least `live` after each allocation.
pub struct Counting;

// SAFETY: each method forwards to `System` with the caller's layout, and the
// counter updates touch only atomics. The returned pointer and the ownership
// of the block are those of `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller gives a valid layout to `GlobalAlloc::alloc`.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            let live = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller gives a block that this allocator returned for
        // the same layout.
        unsafe { System.dealloc(pointer, layout) };
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
    }
}

/// Returns the bytes that are allocated and not yet freed through [`Counting`].
pub fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

/// Returns the highest live byte count since the last call to [`reset_peak`].
pub fn peak() -> usize {
    PEAK.load(Ordering::Relaxed)
}

/// Resets the peak to the current live byte count.
pub fn reset_peak() {
    PEAK.store(live(), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A direct allocation and deallocation updates live and peak bytes.
    #[test]
    fn counting_tracks_live_and_peak_bytes() {
        let allocator = Counting;
        let layout = Layout::from_size_align(64, 8).expect("the test layout is valid");
        reset_peak();
        // SAFETY: the layout is valid and the block is freed below with the
        // same layout.
        let pointer = unsafe { allocator.alloc(layout) };
        assert!(!pointer.is_null());
        assert_eq!(live(), 64);
        assert_eq!(peak(), 64);
        // SAFETY: the pointer came from the allocation above and has not been
        // freed.
        unsafe { allocator.dealloc(pointer, layout) };
        assert_eq!(live(), 0);
        assert_eq!(peak(), 64);
        reset_peak();
        assert_eq!(peak(), 0);
    }
}
