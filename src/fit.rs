//! Deterministic, tolerance-aware fitting of a source path into a token stream.
//!
//! The fitting rules are applied at the cursor in this priority order:
//!
//! 1. **Arc run** - if the points starting at the cursor lie exactly on one
//!    circle with a rational centre and radius and their circle parameters
//!    form an exact arithmetic progression, one `arc` token is emitted for
//!    the maximal such run. An arc is never emitted unless every point it
//!    covers re-evaluates to the source point exactly.
//! 2. **Sharp feature** - if the turn at the next point is sharp (the dot
//!    product of the incoming and outgoing difference vectors is negative), a
//!    residual `pt` token is emitted for that point.
//! 3. **Greedy line** - otherwise the farthest endpoint whose segment keeps
//!    every intermediate source point within the declared tolerance is emitted
//!    as a `line` token.
//!
//! All comparisons are exact: integer arithmetic where the coordinates are
//! integers, checked rational arithmetic otherwise. No floating point is used.

use camel_exact::{Pt2, Rat};

use crate::expand::arc_point;
use crate::format::Encoded;
use crate::path::Path;
use crate::token::Token;
use crate::{CodecError, Result};

/// The minimum number of points an arc run must cover to be emitted.
pub const MIN_ARC_RUN: usize = 8;

/// The kind of a fitted token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    /// A straight segment.
    Line,
    /// A residual waypoint.
    Pt,
    /// A rational circle-arc run.
    Arc,
}

/// How one fitted token covers the source path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// The kind of the token.
    pub kind: SegmentKind,
    /// The index of the token in the encoded stream.
    pub token_index: usize,
    /// The first source point index covered by the token.
    pub source_first: usize,
    /// The last source point index covered by the token.
    pub source_last: usize,
    /// The index of the token's first new point in the expanded path.
    pub expanded_first: usize,
}

/// The result of fitting a source path.
#[derive(Clone, Debug)]
pub struct Fit {
    /// The encoded token stream.
    pub encoded: Encoded,
    /// One entry per token, describing the source coverage.
    pub segments: Vec<Segment>,
    /// Number of `line` tokens.
    pub line_tokens: usize,
    /// Number of `pt` tokens.
    pub pt_tokens: usize,
    /// Number of `arc` tokens.
    pub arc_tokens: usize,
    /// Number of arc fits that hit an arithmetic overflow and fell back to
    /// line/point fitting.
    pub arc_overflows: usize,
    /// Number of cursor positions where an arc candidate was computed but
    /// rejected (not concyclic, not an arithmetic progression, or too short).
    pub arc_rejected: usize,
}

fn int_pt(p: &Pt2) -> Option<(i128, i128)> {
    if p.x.den() == 1 && p.y.den() == 1 {
        Some((p.x.num(), p.y.num()))
    } else {
        None
    }
}

/// Exact squared-distance predicate for integer coordinates.
///
/// The perpendicular case is `cross^2 <= tol^2 * len^2`; when the projection
/// falls outside the segment the clamped endpoints are used instead.
fn within_tol_int(
    ax: i128,
    ay: i128,
    bx: i128,
    by: i128,
    px: i128,
    py: i128,
    tol2: i128,
) -> Option<bool> {
    let dx = bx.checked_sub(ax)?;
    let dy = by.checked_sub(ay)?;
    let ux = px.checked_sub(ax)?;
    let uy = py.checked_sub(ay)?;
    let len2 = dx.checked_mul(dx)?.checked_add(dy.checked_mul(dy)?)?;
    if len2 == 0 {
        let d2 = ux.checked_mul(ux)?.checked_add(uy.checked_mul(uy)?)?;
        return Some(d2 <= tol2);
    }
    let dot = dx.checked_mul(ux)?.checked_add(dy.checked_mul(uy)?)?;
    if dot >= 0 && dot <= len2 {
        let cross = dx.checked_mul(uy)?.checked_sub(dy.checked_mul(ux)?)?;
        let c2 = cross.checked_mul(cross)?;
        let rhs = tol2.checked_mul(len2)?;
        Some(c2 <= rhs)
    } else {
        let da = ux.checked_mul(ux)?.checked_add(uy.checked_mul(uy)?)?;
        let ex = px.checked_sub(bx)?;
        let ey = py.checked_sub(by)?;
        let db = ex.checked_mul(ex)?.checked_add(ey.checked_mul(ey)?)?;
        Some(da.min(db) <= tol2)
    }
}

/// Exact squared-distance predicate for general rational coordinates.
fn within_tol_rat(a: &Pt2, b: &Pt2, p: &Pt2, tol2: &Rat) -> Result<bool> {
    let dx = b.x.sub(a.x)?;
    let dy = b.y.sub(a.y)?;
    let ux = p.x.sub(a.x)?;
    let uy = p.y.sub(a.y)?;
    let len2 = dx.mul(dx)?.add(dy.mul(dy)?)?;
    if len2.is_zero() {
        let d2 = ux.mul(ux)?.add(uy.mul(uy)?)?;
        return Ok(d2 <= *tol2);
    }
    let dot = dx.mul(ux)?.add(dy.mul(uy)?)?;
    if !dot.is_neg() && dot <= len2 {
        let cross = dx.mul(uy)?.sub(dy.mul(ux)?)?;
        let c2 = cross.mul(cross)?;
        Ok(c2 <= tol2.mul(len2)?)
    } else {
        let da = ux.mul(ux)?.add(uy.mul(uy)?)?;
        let ex = p.x.sub(b.x)?;
        let ey = p.y.sub(b.y)?;
        let db = ex.mul(ex)?.add(ey.mul(ey)?)?;
        Ok(da <= *tol2 || db <= *tol2)
    }
}

/// True iff the point `p` lies within `tol2` (a squared tolerance) of the
/// segment `a`-`b`.
pub fn within_tolerance(a: &Pt2, b: &Pt2, p: &Pt2, tol2: i64) -> Result<bool> {
    if let (Some((ax, ay)), Some((bx, by)), Some((px, py))) = (int_pt(a), int_pt(b), int_pt(p)) {
        return within_tol_int(ax, ay, bx, by, px, py, tol2 as i128).ok_or(CodecError::Overflow);
    }
    within_tol_rat(a, b, p, &Rat::from_int(tol2 as i128))
}

/// Exact squared distance from `p` to the segment `a`-`b`.
fn deviation_sq(a: &Pt2, b: &Pt2, p: &Pt2) -> Result<Rat> {
    let dx = b.x.sub(a.x)?;
    let dy = b.y.sub(a.y)?;
    let ux = p.x.sub(a.x)?;
    let uy = p.y.sub(a.y)?;
    let len2 = dx.mul(dx)?.add(dy.mul(dy)?)?;
    if len2.is_zero() {
        return Ok(ux.mul(ux)?.add(uy.mul(uy)?)?);
    }
    let dot = dx.mul(ux)?.add(dy.mul(uy)?)?;
    if !dot.is_neg() && dot <= len2 {
        let cross = dx.mul(uy)?.sub(dy.mul(ux)?)?;
        return Ok(cross.mul(cross)?.div(len2)?);
    }
    let da = ux.mul(ux)?.add(uy.mul(uy)?)?;
    let ex = p.x.sub(b.x)?;
    let ey = p.y.sub(b.y)?;
    let db = ex.mul(ex)?.add(ey.mul(ey)?)?;
    Ok(if da <= db { da } else { db })
}

/// The integer square root of a non-negative `u128`.
fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x: u128 = 1u128 << ((128 - n.leading_zeros() + 1) / 2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            break;
        }
        x = y;
    }
    x
}

/// The exact square root of a rational, when it is a rational.
fn rational_sqrt(q: &Rat) -> Option<Rat> {
    if q.is_neg() {
        return None;
    }
    let num = q.num() as u128;
    let den = q.den() as u128;
    let rn = isqrt_u128(num);
    let rd = isqrt_u128(den);
    if rn.checked_mul(rn)? != num || rd.checked_mul(rd)? != den {
        return None;
    }
    Rat::new(rn as i128, rd as i128).ok()
}

/// The circle parameter of a point relative to a circle, when it is defined.
///
/// `t = (p.y - cy) / (r + (p.x - cx))`; the point diametrically opposite the
/// `t = 0` point has no finite parameter and is rejected.
fn circle_parameter(p: &Pt2, cx: &Rat, cy: &Rat, r: &Rat) -> Option<Rat> {
    let num = p.y.sub(*cy).ok()?;
    let den = r.add(p.x.sub(*cx).ok()?).ok()?;
    if den.is_zero() {
        return None;
    }
    num.div(den).ok()
}

/// A candidate arc run found at a cursor position.
struct ArcCandidate {
    cx: Rat,
    cy: Rat,
    r: Rat,
    t0: Rat,
    step: Rat,
    count: usize,
}

/// Try to fit an arc run starting at the cursor `i`.
///
/// The candidate circle is the exact circumcircle of the cursor point and the
/// next two points; the run is extended while every following point lies
/// exactly on that circle, has the expected arithmetic-progression parameter
/// and re-evaluates to the source point exactly.
fn fit_arc(path: &Path, i: usize) -> Result<Option<ArcCandidate>> {
    let pts = &path.pts;
    let n = pts.len();
    if i + 2 >= n {
        return Ok(None);
    }
    let a = pts[i];
    let b = pts[i + 1];
    let c = pts[i + 2];

    let dx1 = b.x.sub(a.x)?;
    let dy1 = b.y.sub(a.y)?;
    let dx2 = c.x.sub(a.x)?;
    let dy2 = c.y.sub(a.y)?;
    let det = dx1.mul(dy2)?.sub(dy1.mul(dx2)?)?;
    if det.is_zero() {
        return Ok(None);
    }
    let len2_d = dx1.mul(dx1)?.add(dy1.mul(dy1)?)?;
    let len2_e = dx2.mul(dx2)?.add(dy2.mul(dy2)?)?;

    // d2 = 2 (O - A) solves d2 . d = |d|^2 and d2 . e = |e|^2.
    let d2x = len2_d.mul(dy2)?.sub(len2_e.mul(dy1)?)?.div(det)?;
    let d2y = len2_e.mul(dx1)?.sub(len2_d.mul(dx2)?)?.div(det)?;
    let two = Rat::from_int(2);
    let w = Pt2::new(d2x.div(two)?, d2y.div(two)?);
    let o = Pt2::new(a.x.add(w.x)?, a.y.add(w.y)?);

    // The radius must be rational: r^2 = |O - A|^2 has to be a rational square.
    let r2 = w.x.mul(w.x)?.add(w.y.mul(w.y)?)?;
    let r = match rational_sqrt(&r2) {
        Some(r) if r.is_pos() => r,
        _ => return Ok(None),
    };

    let t0 = match circle_parameter(&a, &o.x, &o.y, &r) {
        Some(t) => t,
        None => return Ok(None),
    };
    let t1 = match circle_parameter(&b, &o.x, &o.y, &r) {
        Some(t) => t,
        None => return Ok(None),
    };
    let step = t1.sub(t0)?;
    if step.is_zero() {
        return Ok(None);
    }

    let mut count = 1usize;
    let mut k = 2usize;
    while i + k < n {
        let p = pts[i + k];
        let dx = p.x.sub(o.x)?;
        let dy = p.y.sub(o.y)?;
        let d2 = dx.mul(dx)?.add(dy.mul(dy)?)?;
        if d2 != r2 {
            break;
        }
        let tk = match circle_parameter(&p, &o.x, &o.y, &r) {
            Some(t) => t,
            None => break,
        };
        let expected = t0.add(step.mul(Rat::from_int(k as i128))?)?;
        if tk != expected {
            break;
        }
        // Every emitted point must re-evaluate to the source point exactly.
        if arc_point(o.x, o.y, r, expected)? != p {
            break;
        }
        count = k;
        k += 1;
    }

    if count < MIN_ARC_RUN {
        return Ok(None);
    }
    Ok(Some(ArcCandidate {
        cx: o.x,
        cy: o.y,
        r,
        t0,
        step,
        count,
    }))
}

/// The farthest index `j` such that every point strictly between `i` and `j`
/// lies within the tolerance of the segment `pts[i]`-`pts[j]`.
fn farthest_within_tolerance(path: &Path, i: usize, tol2: i64) -> Result<usize> {
    let n = path.pts.len();
    let mut best = i + 1;
    for j in (i + 1)..n {
        let mut ok = true;
        for k in (i + 1)..j {
            if !within_tolerance(&path.pts[i], &path.pts[j], &path.pts[k], tol2)? {
                ok = false;
                break;
            }
        }
        if ok {
            best = j;
        }
    }
    Ok(best)
}

/// Fit a source path into a token stream at the given tolerance.
///
/// The fitting is deterministic: the same path and tolerance always produce the
/// same token stream.
pub fn fit(path: &Path, tol_units: i64) -> Result<Fit> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    let mut line_tokens = 0usize;
    let mut pt_tokens = 0usize;
    let mut arc_tokens = 0usize;
    let mut arc_overflows = 0usize;
    let mut arc_rejected = 0usize;

    let n = path.pts.len();
    let start = if n == 0 {
        Pt2::new(Rat::from_int(0), Rat::from_int(0))
    } else {
        path.pts[0]
    };
    let tol2 = tol_units.checked_mul(tol_units).unwrap_or(i64::MAX);
    let mut expanded_next = 1usize;

    if n >= 2 {
        let mut i = 0usize;
        while i + 1 < n {
            // 1. arc run
            let mut handled = false;
            match fit_arc(path, i) {
                Ok(Some(cand)) => {
                    let token_index = tokens.len();
                    tokens.push(Token::Arc {
                        cx: cand.cx,
                        cy: cand.cy,
                        r: cand.r,
                        t0: cand.t0,
                        step: cand.step,
                        count: cand.count,
                    });
                    segments.push(Segment {
                        kind: SegmentKind::Arc,
                        token_index,
                        source_first: i + 1,
                        source_last: i + cand.count,
                        expanded_first: expanded_next,
                    });
                    expanded_next += cand.count;
                    arc_tokens += 1;
                    i += cand.count;
                    handled = true;
                }
                Ok(None) => {
                    arc_rejected += 1;
                }
                Err(CodecError::Overflow) | Err(CodecError::Exact(_)) => {
                    // The exact arc fit overflowed: fall back to line/point
                    // fitting and report it. No floating-point fallback is used.
                    arc_overflows += 1;
                }
                Err(_) => {
                    arc_rejected += 1;
                }
            }
            if handled {
                continue;
            }

            // 2. sharp feature
            if i + 2 < n {
                let inc_x = path.pts[i + 1].x.sub(path.pts[i].x)?;
                let inc_y = path.pts[i + 1].y.sub(path.pts[i].y)?;
                let out_x = path.pts[i + 2].x.sub(path.pts[i + 1].x)?;
                let out_y = path.pts[i + 2].y.sub(path.pts[i + 1].y)?;
                let dot = inc_x.mul(out_x)?.add(inc_y.mul(out_y)?)?;
                if dot.is_neg() {
                    let token_index = tokens.len();
                    tokens.push(Token::Pt(path.pts[i + 1]));
                    segments.push(Segment {
                        kind: SegmentKind::Pt,
                        token_index,
                        source_first: i + 1,
                        source_last: i + 1,
                        expanded_first: expanded_next,
                    });
                    expanded_next += 1;
                    pt_tokens += 1;
                    i += 1;
                    continue;
                }
            }

            // 3. greedy line
            let j = match farthest_within_tolerance(path, i, tol2) {
                Ok(j) => j,
                Err(_) => i + 1,
            };
            let j = j.max(i + 1).min(n - 1);
            let token_index = tokens.len();
            tokens.push(Token::Line(path.pts[j]));
            segments.push(Segment {
                kind: SegmentKind::Line,
                token_index,
                source_first: i + 1,
                source_last: j,
                expanded_first: expanded_next,
            });
            expanded_next += 1;
            line_tokens += 1;
            i = j;
        }
    }

    Ok(Fit {
        encoded: Encoded {
            tol_units,
            start,
            tokens,
        },
        segments,
        line_tokens,
        pt_tokens,
        arc_tokens,
        arc_overflows,
        arc_rejected,
    })
}

/// Fit a source path into a token stream at the given tolerance.
///
/// This wrapper never fails: if the exact fit reports an arithmetic overflow
/// the path is encoded as one residual waypoint per point, which is always
/// exact. Use [`fit`] to observe overflow and fallback events.
pub fn encode(path: &Path, tol_units: i64) -> Encoded {
    match fit(path, tol_units) {
        Ok(f) => f.encoded,
        Err(_) => {
            let start = if path.pts.is_empty() {
                Pt2::new(Rat::from_int(0), Rat::from_int(0))
            } else {
                path.pts[0]
            };
            let tokens = path.pts.iter().skip(1).map(|p| Token::Pt(*p)).collect();
            Encoded {
                tol_units,
                start,
                tokens,
            }
        }
    }
}

/// The smallest integer `D` whose square bounds the rational `q`.
///
/// Returns `None` if the comparison would overflow the supported range.
fn ceil_sqrt_rat(q: &Rat) -> Option<i128> {
    if q.is_neg() {
        return None;
    }
    let num = q.num() as u128;
    let den = q.den() as u128;
    let a = isqrt_u128(num);
    let b = isqrt_u128(den);
    if b == 0 {
        return None;
    }
    let mut d: i128 = ((a + b - 1) / b) as i128;
    if d < 0 {
        d = 0;
    }
    loop {
        let dd = (d as u128).checked_mul(d as u128)?;
        if dd.checked_mul(den)? < num {
            d += 1;
            continue;
        }
        if d > 0 {
            let dp = (d - 1) as u128;
            if dp.checked_mul(dp)?.checked_mul(den)? >= num {
                d -= 1;
                continue;
            }
        }
        return Some(d);
    }
}

/// The maximum deviation of a fitted token stream from its source path.
///
/// Arc-covered points must be reproduced exactly (deviation zero); every other
/// covered point is measured against the exact segment that covers it. The
/// result is the smallest integer `D` (in units) with every check satisfying
/// `d^2 <= D^2`.
pub fn max_deviation_fit(fit: &Fit, path: &Path, expanded: &Path) -> Result<i64> {
    let mut worst = Rat::from_int(0);
    for seg in &fit.segments {
        match seg.kind {
            SegmentKind::Arc => {
                for (k, src) in (seg.source_first..=seg.source_last).enumerate() {
                    let e = expanded
                        .pts
                        .get(seg.expanded_first + k)
                        .ok_or(CodecError::MalformedText)?;
                    if *e != path.pts[src] {
                        return Err(CodecError::CursorMismatch);
                    }
                }
            }
            SegmentKind::Pt => {
                let e = expanded
                    .pts
                    .get(seg.expanded_first)
                    .ok_or(CodecError::MalformedText)?;
                if *e != path.pts[seg.source_first] {
                    return Err(CodecError::CursorMismatch);
                }
            }
            SegmentKind::Line => {
                let a = path.pts[seg.source_first - 1];
                let b = path.pts[seg.source_last];
                for p in path.pts.iter().take(seg.source_last).skip(seg.source_first) {
                    let d2 = deviation_sq(&a, &b, p)?;
                    if d2 > worst {
                        worst = d2;
                    }
                }
            }
        }
    }
    let d = ceil_sqrt_rat(&worst).ok_or(CodecError::Overflow)?;
    Ok(d as i64)
}

/// The maximum distance from every source point to the expanded polyline.
///
/// This is the global polyline measure; it does not know which token covered
/// which source point, so arc runs are measured against their chord
/// approximation. Use [`max_deviation_fit`] for the fit-aware measure.
pub fn max_deviation(path: &Path, expanded: &Path, _tol_units: i64) -> Result<i64> {
    let mut worst = Rat::from_int(0);
    for p in &path.pts {
        let mut best: Option<Rat> = None;
        for w in expanded.pts.windows(2) {
            let d2 = deviation_sq(&w[0], &w[1], p)?;
            best = match best {
                Some(b) if b <= d2 => Some(b),
                _ => Some(d2),
            };
        }
        if let Some(b) = best {
            if b > worst {
                worst = b;
            }
        }
    }
    let d = ceil_sqrt_rat(&worst).ok_or(CodecError::Overflow)?;
    Ok(d as i64)
}
