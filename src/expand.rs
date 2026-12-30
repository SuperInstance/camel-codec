//! Deterministic expansion of a token stream back into points.

use camel_exact::{Pt2, Rat};

use crate::format::Encoded;
use crate::path::Path;
use crate::token::Token;
use crate::{CodecError, Result};

/// Evaluate the canonical rational circle parametrisation
///
/// `P(t) = (cx + r (1 - t^2)/(1 + t^2), cy + r 2t/(1 + t^2))`
///
/// exactly, with checked rational arithmetic.
pub fn arc_point(cx: Rat, cy: Rat, r: Rat, t: Rat) -> Result<Pt2> {
    let one = Rat::from_int(1);
    let two = Rat::from_int(2);
    let t2 = t.mul(t)?;
    let den = one.add(t2)?;
    if den.is_zero() {
        return Err(CodecError::MalformedText);
    }
    let nx = one.sub(t2)?;
    let ny = t.mul(two)?;
    let x = cx.add(r.mul(nx)?.div(den)?)?;
    let y = cy.add(r.mul(ny)?.div(den)?)?;
    Ok(Pt2::new(x, y))
}

/// Expand an encoded path into its point sequence.
///
/// Expansion is total: every failure mode is reported as a typed
/// [`CodecError`]. An `arc` token must start exactly at the current cursor
/// point, must carry a non-zero count and a non-zero parameter step.
pub fn expand(enc: &Encoded) -> Result<Path> {
    let mut pts: Vec<Pt2> = Vec::new();
    let mut cursor = enc.start;
    pts.push(cursor);
    for tok in &enc.tokens {
        match tok {
            Token::Line(p) | Token::Pt(p) => {
                pts.push(*p);
                cursor = *p;
            }
            Token::Arc {
                cx,
                cy,
                r,
                t0,
                step,
                count,
            } => {
                if *count == 0 {
                    return Err(CodecError::ZeroCount);
                }
                if step.is_zero() {
                    return Err(CodecError::NonIncreasing);
                }
                let p0 = arc_point(*cx, *cy, *r, *t0)?;
                if p0 != cursor {
                    return Err(CodecError::CursorMismatch);
                }
                for k in 1..=*count {
                    let tk = t0.add(step.mul(Rat::from_int(k as i128))?)?;
                    let p = arc_point(*cx, *cy, *r, tk)?;
                    pts.push(p);
                    cursor = p;
                }
            }
        }
    }
    Ok(Path { pts })
}
