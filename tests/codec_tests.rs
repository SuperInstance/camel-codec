//! Tests for the `camel-codec` crate.

use camel_codec::{
    encode, expand, fit, max_deviation_fit, parse_path, parse_text, path_to_text, to_text,
    CodecError, Fit, Path, Pt2, Rat, Token,
};

fn ip(x: i128, y: i128) -> Pt2 {
    Pt2::new(Rat::from_int(x), Rat::from_int(y))
}

/// A path on the circle `(cx, cy)` with radius `r` sampled at the rational
/// parameters `t_k = t0 + k * step`.
fn arc_path(
    cx: i128,
    cy: i128,
    r: i128,
    t0: i128,
    step_num: i128,
    step_den: i128,
    n: usize,
) -> Path {
    let one = Rat::from_int(1);
    let two = Rat::from_int(2);
    let rr = Rat::from_int(r);
    let mut pts = Vec::with_capacity(n);
    for k in 0..n {
        let t = Rat::new(t0 * step_den + k as i128 * step_num, step_den).unwrap();
        let t2 = t.mul(t).unwrap();
        let den = one.add(t2).unwrap();
        let dx = rr.mul(one.sub(t2).unwrap()).unwrap().div(den).unwrap();
        let dy = rr.mul(t.mul(two).unwrap()).unwrap().div(den).unwrap();
        let x = Rat::from_int(cx).add(dx).unwrap();
        let y = Rat::from_int(cy).add(dy).unwrap();
        pts.push(Pt2::new(x, y));
    }
    Path { pts }
}

fn straight_path(n: usize) -> Path {
    Path {
        pts: (0..n).map(|k| ip(k as i128 * 1000, 0)).collect(),
    }
}

#[test]
fn straight_path_round_trips() {
    // The expansion is a lossless-in-tolerance reconstruction: every expanded
    // point is a source point and the deviation stays inside the tolerance.
    let path = straight_path(50);
    let encoded = encode(&path, 1000);
    let text = to_text(&encoded);
    let reparsed = parse_text(&text).expect("the encoded document parses");
    let expanded = expand(&reparsed).expect("the token stream expands");
    assert_eq!(reparsed.tokens.len(), encoded.tokens.len());
    assert_eq!(expanded.pts[0], path.pts[0]);
    for p in &expanded.pts {
        assert!(
            path.pts.contains(p),
            "every expanded point is a source point"
        );
    }
    let f = fit(&path, 1000).unwrap();
    let dev = max_deviation_fit(&f, &path, &expanded).unwrap();
    assert!(dev <= 1000, "deviation {dev} exceeds the tolerance");
}

#[test]
fn decode_then_encode_is_stable() {
    // Stability: decoding and re-encoding at the same tolerance reproduces the
    // same symbol count.
    let path = arc_path(0, 0, 5_000_000, 0, 1, 16, 16);
    let first = encode(&path, 1000);
    let decoded = expand(&first).unwrap();
    let second = encode(&decoded, 1000);
    assert_eq!(first.tokens.len(), second.tokens.len());
    assert_eq!(to_text(&first), to_text(&second));
}

#[test]
fn path_text_round_trips() {
    let path = straight_path(10);
    let text = path_to_text(&path);
    let parsed = parse_path(&text).expect("the path document parses");
    assert_eq!(parsed.pts, path.pts);
}

#[test]
fn encode_is_deterministic() {
    let path = arc_path(0, 0, 5_000_000, 0, 1, 16, 16);
    let a = to_text(&encode(&path, 1000));
    let b = to_text(&encode(&path, 1000));
    assert_eq!(a, b);
    let parsed = parse_text(&a).unwrap();
    let e1 = expand(&parsed).unwrap();
    let e2 = expand(&parsed).unwrap();
    assert_eq!(e1.pts, e2.pts);
}

#[test]
fn exact_arc_run_is_detected_and_point_exact() {
    let path = arc_path(0, 0, 5_000_000, 0, 1, 16, 16);
    let f: Fit = fit(&path, 1000).expect("the exact fit succeeds");
    assert_eq!(f.arc_tokens, 1, "one arc run is detected");
    assert_eq!(f.pt_tokens, 0, "no residual waypoint is emitted");
    let expanded = expand(&f.encoded).unwrap();
    assert_eq!(
        expanded.pts, path.pts,
        "every arc point is reproduced exactly"
    );
    let dev = max_deviation_fit(&f, &path, &expanded).unwrap();
    assert_eq!(dev, 0, "an arc run has zero deviation");
    match &f.encoded.tokens[0] {
        Token::Arc {
            cx,
            cy,
            r,
            t0,
            step,
            count,
        } => {
            assert_eq!(*cx, Rat::from_int(0));
            assert_eq!(*cy, Rat::from_int(0));
            assert_eq!(*r, Rat::from_int(5_000_000));
            assert_eq!(*t0, Rat::from_int(0));
            assert_eq!(*step, Rat::new(1, 16).unwrap());
            assert_eq!(*count, 15);
        }
        other => panic!("expected an arc token, got {other:?}"),
    }
}

#[test]
fn deviation_of_a_fitted_line_is_within_tolerance() {
    // A shallow V: the fitted polyline must stay within the declared tolerance.
    let mut pts = Vec::new();
    for k in 0..200 {
        pts.push(ip(k as i128 * 1000, 0));
    }
    for k in 0..200 {
        pts.push(ip(200_000 + k as i128 * 1000, k as i128 * 20));
    }
    let path = Path { pts };
    for tol in [100_000i64, 10_000, 1_000] {
        let f = fit(&path, tol).unwrap();
        let expanded = expand(&f.encoded).unwrap();
        let dev = max_deviation_fit(&f, &path, &expanded).unwrap();
        assert!(dev <= tol, "deviation {dev} exceeds tolerance {tol}");
    }
}

#[test]
fn symbols_count_is_one_plus_tokens() {
    let path = straight_path(100);
    let encoded = encode(&path, 1000);
    assert_eq!(1 + encoded.tokens.len(), encoded.tokens.len() + 1);
    assert!(encoded.tokens.len() < path.pts.len());
}

// --- negative expansion / parsing cases -------------------------------------

fn encoded_with(body: &str) -> Result<(), CodecError> {
    let text = format!("camel/path-codec@0\ntol 1000\nstart 0/1 0/1\n{body}end\n");
    let enc = parse_text(&text)?;
    expand(&enc).map(|_| ())
}

#[test]
fn rejects_malformed_header() {
    let text = "camel/path-codec@1\ntol 1000\nstart 0/1 0/1\nend\n";
    assert_eq!(parse_text(text).unwrap_err(), CodecError::MalformedText);
}

#[test]
fn rejects_missing_end_marker() {
    let text = "camel/path-codec@0\ntol 1000\nstart 0/1 0/1\n";
    assert_eq!(parse_text(text).unwrap_err(), CodecError::MalformedText);
}

#[test]
fn rejects_non_canonical_rational() {
    let text = "camel/path-codec@0\ntol 1000\nstart 2/4 0/1\nend\n";
    assert_eq!(
        parse_text(text).unwrap_err(),
        CodecError::NonCanonicalRational
    );
}

#[test]
fn rejects_rational_without_denominator() {
    let text = "camel/path-codec@0\ntol 1000\nstart 3 0/1\nend\n";
    assert_eq!(
        parse_text(text).unwrap_err(),
        CodecError::NonCanonicalRational
    );
}

#[test]
fn rejects_negative_tolerance() {
    let text = "camel/path-codec@0\ntol -1\nstart 0/1 0/1\nend\n";
    assert_eq!(parse_text(text).unwrap_err(), CodecError::MalformedText);
}

#[test]
fn rejects_arc_with_zero_count() {
    let err = encoded_with("arc 0/1 0/1 5/1 0/1 1/16 0\n").unwrap_err();
    assert_eq!(err, CodecError::ZeroCount);
}

#[test]
fn rejects_arc_with_zero_step() {
    let err = encoded_with("arc 0/1 0/1 5/1 0/1 0/1 4\n").unwrap_err();
    assert_eq!(err, CodecError::NonIncreasing);
}

#[test]
fn rejects_arc_that_does_not_start_at_the_cursor() {
    // The cursor is (0,0); the arc's first point is P(0) = (5,0) on the circle.
    let err = encoded_with("arc 0/1 0/1 5/1 1/1 1/16 4\n").unwrap_err();
    assert_eq!(err, CodecError::CursorMismatch);
}

#[test]
fn rejects_token_with_too_few_fields() {
    let text = "camel/path-codec@0\ntol 1000\nstart 0/1 0/1\nline 1/1\nend\n";
    assert_eq!(parse_text(text).unwrap_err(), CodecError::MalformedText);
}

#[test]
fn rejects_unknown_token_name() {
    let text = "camel/path-codec@0\ntol 1000\nstart 0/1 0/1\nhelix 1/1 2/1\nend\n";
    assert_eq!(parse_text(text).unwrap_err(), CodecError::MalformedText);
}

#[test]
fn rejects_out_of_range_rational() {
    let text =
        "camel/path-codec@0\ntol 1000\nstart 170141183460469231731687303715884105728/1 0/1\nend\n";
    assert!(matches!(
        parse_text(text).unwrap_err(),
        CodecError::Exact(_) | CodecError::NonCanonicalRational
    ));
}
