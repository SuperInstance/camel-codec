//! `camel-codec`: the Camel D4 tolerance-labelled macro-primitive + residual codec.
//!
//! The crate encodes a rational 2D path (`camel/path@0`) into the canonical token
//! stream `camel/path-codec@0` and expands any token stream deterministically back
//! into points. The vocabulary is `line` (exact straight segment), `arc` (exact
//! rational-parametrised circle arc) and `pt` (residual waypoint reproduced exactly).
//!
//! # Guarantees
//!
//! * No floating point is used anywhere in the crate: all decisions are made with
//!   exact `i128` integer or checked rational arithmetic from `camel-exact`.
//! * Expansion is total and deterministic: the same token stream always expands to
//!   the same points.
//! * Fitting is deterministic: the same path and tolerance always produce the same
//!   token stream.
//! * Deviation is measured exactly: a `line`/`pt` segment is accepted when the
//!   exact squared distance of every covered source point from the segment satisfies
//!   `d^2 <= tol^2`, and every point covered by an `arc` token must be reproduced
//!   exactly.
//!
//! # Example
//!
//! ```
//! use camel_codec::{encode, expand, parse_path, to_text};
//!
//! let path = parse_path("camel/path@0\n0/1 0/1\n1000000/1 0/1\n")?;
//! let encoded = encode(&path, 1000);
//! let text = to_text(&encoded);
//! let reparsed = camel_codec::parse_text(&text)?;
//! assert_eq!(expand(&reparsed)?.pts, path.pts);
//! # Ok::<(), camel_codec::CodecError>(())
//! ```

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]
#![deny(missing_docs)]

pub mod expand;
pub mod fit;
pub mod format;
pub mod path;
pub mod token;

use core::fmt;

use camel_exact::ExactError;

pub use camel_exact::{Pt2, Rat};
pub use expand::expand;
pub use fit::{encode, fit, max_deviation, max_deviation_fit, Fit, Segment, SegmentKind};
pub use format::{parse_text, to_text, Encoded};
pub use path::{parse_path, path_to_text, Path, PATH_HEADER};
pub use token::Token;

/// The canonical header of an encoded path file.
pub const CODEC_HEADER: &str = "camel/path-codec@0";

/// Convenience alias for results produced by this crate.
pub type Result<T> = core::result::Result<T, CodecError>;

/// Every way a codec operation can fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// The document is not well formed (bad header, missing or extra fields).
    MalformedText,
    /// A rational was written in a non-canonical form (or without a denominator).
    NonCanonicalRational,
    /// The underlying exact arithmetic reported an error.
    Exact(ExactError),
    /// An exact computation exceeded the supported integer range.
    Overflow,
    /// An `arc` token carried a count of zero.
    ZeroCount,
    /// An `arc` token did not start at the current cursor point.
    CursorMismatch,
    /// An `arc` token had a zero parameter step, so its points would not advance.
    NonIncreasing,
    /// A path had no points.
    EmptyPath,
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            CodecError::MalformedText => "malformed codec document",
            CodecError::NonCanonicalRational => "non-canonical rational",
            CodecError::Exact(e) => return write!(f, "exact arithmetic error: {e}"),
            CodecError::Overflow => "arithmetic overflow",
            CodecError::ZeroCount => "arc token with zero count",
            CodecError::CursorMismatch => "arc token does not start at the cursor",
            CodecError::NonIncreasing => "arc token with a zero parameter step",
            CodecError::EmptyPath => "path has no points",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for CodecError {}

impl From<ExactError> for CodecError {
    fn from(e: ExactError) -> CodecError {
        match e {
            ExactError::Malformed => CodecError::NonCanonicalRational,
            other => CodecError::Exact(other),
        }
    }
}
