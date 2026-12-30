//! The canonical `camel/path-codec@0` document format.

use camel_exact::{Pt2, Rat};

use crate::token::Token;
use crate::{CodecError, Result, CODEC_HEADER};

/// An encoded path: a declared tolerance, the first source point and the tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    /// The declared tolerance, in integer units (1 mm = 1 000 000 units).
    pub tol_units: i64,
    /// The first source point; also the initial cursor.
    pub start: Pt2,
    /// The token stream.
    pub tokens: Vec<Token>,
}

fn push_rat(out: &mut String, r: &Rat) {
    out.push_str(&r.to_canonical_string());
}

fn push_pt(out: &mut String, p: &Pt2) {
    push_rat(out, &p.x);
    out.push(' ');
    push_rat(out, &p.y);
}

/// Render an encoded path as a `camel/path-codec@0` document.
pub fn to_text(enc: &Encoded) -> String {
    let mut out = String::from(CODEC_HEADER);
    out.push('\n');
    out.push_str("tol ");
    out.push_str(&enc.tol_units.to_string());
    out.push('\n');
    out.push_str("start ");
    push_pt(&mut out, &enc.start);
    out.push('\n');
    for tok in &enc.tokens {
        match tok {
            Token::Line(p) => {
                out.push_str("line ");
                push_pt(&mut out, p);
                out.push('\n');
            }
            Token::Pt(p) => {
                out.push_str("pt ");
                push_pt(&mut out, p);
                out.push('\n');
            }
            Token::Arc {
                cx,
                cy,
                r,
                t0,
                step,
                count,
            } => {
                out.push_str("arc ");
                push_rat(&mut out, cx);
                out.push(' ');
                push_rat(&mut out, cy);
                out.push(' ');
                push_rat(&mut out, r);
                out.push(' ');
                push_rat(&mut out, t0);
                out.push(' ');
                push_rat(&mut out, step);
                out.push(' ');
                out.push_str(&count.to_string());
                out.push('\n');
            }
        }
    }
    out.push_str("end\n");
    out
}

fn parse_rat(field: &str) -> Result<Rat> {
    Rat::parse_canonical(field).map_err(CodecError::from)
}

/// Parse a `camel/path-codec@0` document.
///
/// The grammar is strict: header, `tol <int>`, `start <x> <y>`, zero or more
/// token lines, then `end`. Rationals must be canonical (always with a
/// denominator, reduced, no leading zeros).
pub fn parse_text(text: &str) -> Result<Encoded> {
    let mut parts: Vec<&str> = text.split('\n').collect();
    if parts.last().copied() != Some("") {
        return Err(CodecError::MalformedText);
    }
    parts.pop();
    if parts.len() < 3 || parts[0] != CODEC_HEADER {
        return Err(CodecError::MalformedText);
    }

    let mut it = parts[1].split(' ');
    match (it.next(), it.next(), it.next()) {
        (Some("tol"), Some(v), None) => {
            let tol_units: i64 = v.parse().map_err(|_| CodecError::MalformedText)?;
            if tol_units < 0 {
                return Err(CodecError::MalformedText);
            }
            // keep going below
            let mut enc = Encoded {
                tol_units,
                start: Pt2::new(Rat::from_int(0), Rat::from_int(0)),
                tokens: Vec::new(),
            };
            // parse start
            let start_fields: Vec<&str> = parts[2].split(' ').collect();
            if start_fields.len() != 3 || start_fields[0] != "start" {
                return Err(CodecError::MalformedText);
            }
            enc.start = Pt2::new(parse_rat(start_fields[1])?, parse_rat(start_fields[2])?);
            // parse tokens
            let mut idx = 3;
            while idx < parts.len() {
                let line = parts[idx];
                idx += 1;
                if line == "end" {
                    if idx != parts.len() {
                        return Err(CodecError::MalformedText);
                    }
                    return Ok(enc);
                }
                let fields: Vec<&str> = line.split(' ').collect();
                let tok = match fields[0] {
                    "line" | "pt" => {
                        if fields.len() != 3 {
                            return Err(CodecError::MalformedText);
                        }
                        let p = Pt2::new(parse_rat(fields[1])?, parse_rat(fields[2])?);
                        if fields[0] == "line" {
                            Token::Line(p)
                        } else {
                            Token::Pt(p)
                        }
                    }
                    "arc" => {
                        if fields.len() != 7 {
                            return Err(CodecError::MalformedText);
                        }
                        let count: usize =
                            fields[6].parse().map_err(|_| CodecError::MalformedText)?;
                        Token::Arc {
                            cx: parse_rat(fields[1])?,
                            cy: parse_rat(fields[2])?,
                            r: parse_rat(fields[3])?,
                            t0: parse_rat(fields[4])?,
                            step: parse_rat(fields[5])?,
                            count,
                        }
                    }
                    _ => return Err(CodecError::MalformedText),
                };
                enc.tokens.push(tok);
            }
            Err(CodecError::MalformedText)
        }
        _ => Err(CodecError::MalformedText),
    }
}
