//! The token vocabulary of `camel/path-codec@0`.

use camel_exact::{Pt2, Rat};

/// One token of an encoded path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// A straight segment; the cursor becomes the given endpoint.
    Line(Pt2),
    /// An exact rational circle-arc run of `count` new points.
    Arc {
        /// Centre x of the circle.
        cx: Rat,
        /// Centre y of the circle.
        cy: Rat,
        /// Radius of the circle.
        r: Rat,
        /// Parameter of the cursor point on the circle.
        t0: Rat,
        /// Parameter increment per emitted point.
        step: Rat,
        /// Number of emitted points emitted after the cursor.
        count: usize,
    },
    /// A residual waypoint, reproduced exactly; the cursor becomes it.
    Pt(Pt2),
}

impl Token {
    /// The number of new points this token contributes to an expanded path.
    pub fn emitted(&self) -> usize {
        match self {
            Token::Line(_) | Token::Pt(_) => 1,
            Token::Arc { count, .. } => *count,
        }
    }
}
