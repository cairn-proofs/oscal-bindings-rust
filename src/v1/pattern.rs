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

//! The compiled patterns of the OSCAL schema and of the constraint manifest.
//!
//! A [`Pattern`] holds one pattern of the `regex` crate, compiled once from a
//! source pattern of the schema dialect or of the I-Regexp dialect. The
//! translator of this module maps the two dialects to the meaning that
//! PRS-007, RFC 9485 and CNS-010 define. [`Cache`] shares one compiled pattern
//! for each dialect and source text. The module is crate-private because no
//! contract requirement defines a public pattern operation.

use std::collections::HashMap;
use std::fmt;

mod translate;

#[cfg(test)]
pub(crate) mod tests;

/// The grammar of a source pattern.
///
/// The two dialects share the grammar of RFC 9485. The schema dialect adds
/// `\s`, `\S`, and the anchors `^` and `$`. An I-Regexp matches the full
/// value, while a schema pattern searches the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    /// A `pattern` keyword of the vendored schema.
    Schema,
    /// An I-Regexp of RFC 9485: the `pattern` of a `matches` entry, or the
    /// second argument of `match()`.
    IRegexp,
}

/// A failure to compile a source pattern.
///
/// Each failure belongs to one pattern. The caller gets the error and no
/// compiled pattern. The patterns of this binding come from the pinned
/// archive, so an error is a defect of the binding or of that archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PatternError {
    /// The source is not in the grammar of its dialect.
    Syntax {
        /// The byte offset of the problem in the source.
        offset: usize,
        /// The reason text of the problem.
        reason: &'static str,
    },
    /// The `regex` crate rejects the translated pattern, for example over the
    /// size limit of the compiled program.
    Compile {
        /// The `Display` text of `regex::Error`.
        message: String,
    },
}

impl fmt::Display for PatternError {
    /// Writes the reason and the byte offset, or the message of the `regex`
    /// crate.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PatternError::Syntax { offset, reason } => {
                write!(formatter, "{reason} at byte {offset}")
            }
            PatternError::Compile { message } => formatter.write_str(message),
        }
    }
}

/// The maximum size of the compiled program of one pattern, in bytes.
///
/// The value is 10 MiB, the default of the `regex` crate. The constant states
/// the limit in the code and in `docs/regex.md`. It applies to the vendored
/// patterns and to no input of an operation, so `docs/limits.md` has no row
/// for it. The archive test proves that the limit rejects no pattern of the
/// pinned archive.
pub(crate) const SIZE_LIMIT: usize = 10 * (1 << 20);

/// One compiled pattern of a dialect and its source text.
///
/// A clone shares the compiled program of the `regex` crate and compiles
/// nothing again. The type is `Send` and `Sync`. Matching takes time linear in
/// the size of the pattern and of the value.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    /// The compiled form of the translated source.
    regex: regex::Regex,
}

impl Pattern {
    /// Compiles `source` of `dialect`.
    ///
    /// The function translates the source, then builds the `regex` crate
    /// pattern in Unicode mode with the size limit [`SIZE_LIMIT`]. A source
    /// outside the grammar gives [`PatternError::Syntax`]. A translated
    /// pattern that the `regex` crate rejects gives
    /// [`PatternError::Compile`]. On success the caller owns the compiled
    /// pattern, and each clone of it shares the same program.
    pub(crate) fn new(dialect: Dialect, source: &str) -> Result<Pattern, PatternError> {
        let translated = translate::translate(dialect, source)?;
        let regex = regex::RegexBuilder::new(&translated)
            .unicode(true)
            .size_limit(SIZE_LIMIT)
            .build()
            .map_err(|error| PatternError::Compile {
                message: error.to_string(),
            })?;
        Ok(Pattern { regex })
    }

    /// Tells whether the pattern matches `value`.
    ///
    /// An I-Regexp matches the full value. A schema pattern searches the
    /// value. Matching has no failure case.
    pub(crate) fn is_match(&self, value: &str) -> bool {
        self.regex.is_match(value)
    }
}

/// The compiled patterns that one dialect and one source text share.
///
/// The cache holds one map for each dialect, so a lookup needs no allocation.
/// It is a value and not a global: the caller owns the cache and can drop or
/// reset it. A failed compilation leaves no entry.
#[derive(Debug, Default)]
pub(crate) struct Cache {
    /// The compiled patterns of the schema dialect, keyed by source text.
    schema: HashMap<String, Pattern>,
    /// The compiled patterns of the I-Regexp dialect, keyed by source text.
    i_regexp: HashMap<String, Pattern>,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the pattern tests exercise the cache")
)]
impl Cache {
    /// Returns the compiled pattern of `source` in `dialect`.
    ///
    /// A hit returns a clone that shares the compiled program. A miss
    /// compiles the source, stores the pattern on success, and returns it. An
    /// error leaves the cache unchanged and gives the caller no pattern.
    pub(crate) fn get(&mut self, dialect: Dialect, source: &str) -> Result<Pattern, PatternError> {
        let map = match dialect {
            Dialect::Schema => &mut self.schema,
            Dialect::IRegexp => &mut self.i_regexp,
        };
        if let Some(pattern) = map.get(source) {
            return Ok(pattern.clone());
        }
        let pattern = Pattern::new(dialect, source)?;
        map.insert(source.to_string(), pattern.clone());
        Ok(pattern)
    }

    /// Returns the number of stored patterns of the two dialects.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.schema.len() + self.i_regexp.len()
    }
}
