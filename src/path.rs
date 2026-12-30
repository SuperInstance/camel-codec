//! The `camel/path@0` source-path format.

use camel_exact::{Pt2, Rat};

use crate::{CodecError, Result};

/// The canonical header of a source path file.
pub const PATH_HEADER: &str = "camel/path@0";

/// An ordered path of exact rational points.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Path {
    /// The points of the path, in order.
    pub pts: Vec<Pt2>,
}

impl Path {
    /// Number of points in the path.
    pub fn len(&self) -> usize {
        self.pts.len()
    }

    /// True iff the path has no points.
    pub fn is_empty(&self) -> bool {
        self.pts.is_empty()
    }
}

/// Parse a `camel/path@0` document.
///
/// The grammar is strict: the header line, then one `<x> <y>` line per point with
/// canonical rationals (always with a denominator), and exactly one trailing LF.
pub fn parse_path(text: &str) -> Result<Path> {
    let mut parts: Vec<&str> = text.split('\n').collect();
    if parts.last().copied() != Some("") {
        return Err(CodecError::MalformedText);
    }
    parts.pop();
    if parts.is_empty() || parts[0] != PATH_HEADER {
        return Err(CodecError::MalformedText);
    }
    let mut pts = Vec::with_capacity(parts.len());
    for line in &parts[1..] {
        if line.is_empty() {
            return Err(CodecError::MalformedText);
        }
        let mut fields = line.split(' ');
        let xs = fields.next().ok_or(CodecError::MalformedText)?;
        let ys = fields.next().ok_or(CodecError::MalformedText)?;
        if fields.next().is_some() {
            return Err(CodecError::MalformedText);
        }
        let x = Rat::parse_canonical(xs)?;
        let y = Rat::parse_canonical(ys)?;
        pts.push(Pt2::new(x, y));
    }
    Ok(Path { pts })
}

/// Render a path as a `camel/path@0` document.
pub fn path_to_text(path: &Path) -> String {
    let mut out = String::from(PATH_HEADER);
    out.push('\n');
    for p in &path.pts {
        out.push_str(&p.x.to_canonical_string());
        out.push(' ');
        out.push_str(&p.y.to_canonical_string());
        out.push('\n');
    }
    out
}
