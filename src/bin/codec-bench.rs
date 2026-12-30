//! The `codec-bench` deterministic benchmark for the Camel D4 codec.
//!
//! ```text
//! codec-bench --out camel/results/p4-codec.json [--fixtures camel/fixtures/codec]
//! ```
//!
//! The generator is deterministic: a fixed literal seed (4242) with splitmix64.
//! Five path families are generated (20 paths each, 2 000 to 10 000 points);
//! every path is encoded and expanded at the tolerances 0.1 / 0.01 / 0.001 mm
//! (100 000 / 10 000 / 1 000 units) and the exact deviation is measured.
//!
//! No floating point is used anywhere: all arithmetic is integer or exact
//! rational.

use std::fmt::Write as _;

use camel_codec::{
    expand, fit, max_deviation_fit, parse_text, path_to_text, to_text, Fit, Path, Pt2, Rat,
};

/// The fixed literal seed of the generator.
const SEED: u64 = 4242;
/// The tolerances, in units (1 mm = 1 000 000 units).
const TOLERANCES: [i64; 3] = [100_000, 10_000, 1_000];
/// The number of paths per family.
const PATHS_PER_FAMILY: usize = 20;
/// The families, in generation order.
const FAMILIES: [&str; 5] = ["rectilinear", "sine", "arc", "zigzag", "mixed"];

/// A splitmix64 generator.
struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }
}

fn ip(x: i128, y: i128) -> Pt2 {
    Pt2::new(Rat::from_int(x), Rat::from_int(y))
}

/// The rational unit circle direction `u(t) = ((1-t^2)/(1+t^2), 2t/(1+t^2))`.
fn unit_dir(t: Rat) -> (Rat, Rat) {
    let one = Rat::from_int(1);
    let two = Rat::from_int(2);
    let t2 = t.mul(t).unwrap();
    let den = one.add(t2).unwrap();
    let x = one.sub(t2).unwrap().div(den).unwrap();
    let y = t.mul(two).unwrap().div(den).unwrap();
    (x, y)
}

/// Family (a): rectilinear contours.
///
/// A closed axis-aligned rectangle sampled along its perimeter, with the
/// corners sampled exactly.
fn gen_rectilinear(rng: &mut Rng, n: usize) -> Vec<Pt2> {
    let w = 20_000_000i128 + rng.below(40_000_000) as i128;
    let h = 10_000_000i128 + rng.below(30_000_000) as i128;
    let x0 = rng.below(1_000_000) as i128;
    let y0 = rng.below(1_000_000) as i128;
    let (x1, y1) = (x0 + w, y0 + h);
    let sides = [
        (ip(x0, y0), ip(x1, y0), w),
        (ip(x1, y0), ip(x1, y1), h),
        (ip(x1, y1), ip(x0, y1), w),
        (ip(x0, y1), ip(x0, y0), h),
    ];
    let perim = 2 * (w + h);
    let mut pts = Vec::with_capacity(n);
    let mut assigned = 0usize;
    for (si, (a, b, len)) in sides.iter().enumerate() {
        let share = if si == 3 {
            n - assigned
        } else {
            ((n as i128) * *len / perim) as usize
        };
        assigned += share;
        let count = share.max(2);
        let dx = (b.x.num() - a.x.num()) / ((count - 1) as i128);
        let dy = (b.y.num() - a.y.num()) / ((count - 1) as i128);
        for j in 0..count {
            if si > 0 && j == 0 {
                continue;
            }
            pts.push(ip(a.x.num() + dx * j as i128, a.y.num() + dy * j as i128));
        }
    }
    pts
}

/// Family (b): smooth sampled sine-like polylines in integer units.
///
/// The wave is the exact rational bump `2u/(1+u^2)` (the sine of the angle
/// `2 atan(u)`), sampled on a rational phase grid and rounded to units.
fn gen_sine(rng: &mut Rng, n: usize) -> Vec<Pt2> {
    let dx = 18_000i128 + rng.below(4_000) as i128;
    let amp = 6_000_000i128 + rng.below(3_000_000) as i128;
    let half: i128 = (n / 2).max(8) as i128;
    let x0 = rng.below(1_000_000) as i128;
    let y0 = rng.below(1_000_000) as i128;
    let mut pts = Vec::with_capacity(n);
    for k in 0..n {
        let phase = (k % (2 * half as usize)) as i128;
        let u_num = if phase <= half {
            phase
        } else {
            2 * half - phase
        };
        // y = amp * 2u/(1+u^2), with u = u_num/half, rounded to units.
        let num = amp * 2 * u_num * half;
        let den = half * half + u_num * u_num;
        let y = y0 + (num + den / 2) / den;
        pts.push(ip(x0 + dx * k as i128, y));
    }
    pts
}

/// Family (c): exact rational arc paths.
///
/// A chain of exact rational circle-arc runs joined by straight connectors.
/// Every arc run samples the rational parameters t_k = k/16 on its own circle,
/// so the circle parameters stay small and exact. The connector is short, so
/// the whole path stays inside the exact-arithmetic range of the i128
/// circumcircle fit.
fn gen_arc(rng: &mut Rng, n: usize) -> Vec<Pt2> {
    let rho = Rat::from_int(300_000 + rng.below(200_000) as i128);
    let steps = 16usize;
    // The connector direction: the exit tangent of an arc run is (-480, 31)
    // and the entry tangent of the next run is (0, 481); (-15, 16) sits between
    // them, so both joins turn by less than 90 degrees.
    let conn_dir = (Rat::from_int(-15), Rat::from_int(16));
    let conn_step = Rat::from_int(400 + rng.below(300) as i128);
    let zero = Rat::from_int(0);

    let mut pts: Vec<Pt2> = Vec::with_capacity(n);
    let mut centre = (zero, zero);
    let mut k0 = 0usize;
    loop {
        // Arc run: t_k = k/16 on the current circle.
        let first = k0 == 0;
        for k in if first { 0 } else { 1 }..steps {
            let t = Rat::new(k as i128, 16).unwrap();
            let (ux, uy) = unit_dir(t);
            let x = centre.0.add(rho.mul(ux).unwrap()).unwrap();
            let y = centre.1.add(rho.mul(uy).unwrap()).unwrap();
            pts.push(Pt2::new(x, y));
        }
        // The exit point of the run.
        let (ux, uy) = unit_dir(Rat::new(15, 16).unwrap());
        let ex = centre.0.add(rho.mul(ux).unwrap()).unwrap();
        let ey = centre.1.add(rho.mul(uy).unwrap()).unwrap();
        // The connector: one straight step along conn_dir.
        let nx = ex.add(conn_dir.0.mul(conn_step).unwrap()).unwrap();
        let ny = ey.add(conn_dir.1.mul(conn_step).unwrap()).unwrap();
        pts.push(Pt2::new(nx, ny));
        // The next circle starts at its t = 0 point, the rightmost point.
        centre = (nx.sub(rho).unwrap(), ny);
        k0 += 1;
        if pts.len() >= n {
            break;
        }
    }
    pts.truncate(n);
    pts
}

/// Family (d): random-walk / zigzag polylines in integer units.
fn gen_zigzag(rng: &mut Rng, n: usize) -> Vec<Pt2> {
    let step = 200_000i128 + rng.below(1_500_000) as i128;
    let mut x = rng.below(1_000_000) as i128;
    let mut y = rng.below(1_000_000) as i128;
    let mut pts = Vec::with_capacity(n);
    let mut up = true;
    for _ in 0..n {
        if up {
            y += step;
        } else {
            y -= step;
        }
        up = !up;
        x += step / 2;
        pts.push(ip(x, y));
    }
    pts
}

/// Family (e): mixed straight runs joined by exact rational quarter arcs.
///
/// A quarter arc samples the rational parameters t_k = k/8 on a circle of
/// radius rho; the arc runs alternate with straight runs in integer units.
fn gen_mixed(rng: &mut Rng, n: usize) -> Vec<Pt2> {
    let rho = Rat::from_int(200_000 + rng.below(600_000) as i128);
    let run = 30usize + rng.below(60) as usize;
    let arc_pts = 9usize;
    let zero = Rat::from_int(0);
    let mut pts: Vec<Pt2> = Vec::with_capacity(n);
    let mut x = rng.below(1_000_000) as i128;
    let y = rng.below(1_000_000) as i128;
    let mut centre = (zero, zero);
    while pts.len() < n {
        // Straight run.
        for _ in 0..run {
            if pts.len() >= n {
                break;
            }
            x += 200_000i128;
            pts.push(ip(x, y));
        }
        // Quarter arc: t_k = k/8 on the current circle.
        for k in 0..arc_pts {
            if pts.len() >= n {
                break;
            }
            let t = Rat::new(k as i128, 8).unwrap();
            let (tx, ty) = unit_dir(t);
            let px = centre.0.add(rho.mul(tx).unwrap()).unwrap();
            let py = centre.1.add(rho.mul(ty).unwrap()).unwrap();
            pts.push(Pt2::new(px, py));
        }
        // The next circle starts where this one ended, at its t = 0 point.
        let (vx, vy) = unit_dir(Rat::new(1, 8).unwrap());
        let ex = centre.0.add(rho.mul(vx).unwrap()).unwrap();
        let ey = centre.1.add(rho.mul(vy).unwrap()).unwrap();
        centre = (ex.sub(rho).unwrap(), ey);
    }
    pts.truncate(n);
    pts
}

fn generate(family: &str, index: usize, rng: &mut Rng) -> Vec<Pt2> {
    // Path sizes are spread over the 2 000 .. 10 000 range deterministically.
    let n = 2_000 + (index * 421) % 8_001;
    match family {
        "rectilinear" => gen_rectilinear(rng, n),
        "sine" => gen_sine(rng, n),
        "arc" => gen_arc(rng, n),
        "zigzag" => gen_zigzag(rng, n),
        "mixed" => gen_mixed(rng, n),
        _ => unreachable!(),
    }
}

/// One measured case.
struct Case {
    family: &'static str,
    path_index: usize,
    tol_units: i64,
    n_points: usize,
    symbols: usize,
    lines: usize,
    arcs: usize,
    pts: usize,
    arc_points: usize,
    arc_points_exact: usize,
    max_dev_units: i64,
    compression_num: usize,
    compression_den: usize,
    encode_deterministic: bool,
    expand_deterministic: bool,
    stability_symbols: usize,
    stability_match: bool,
    overflowed: bool,
}

fn measure(path: &Path, tol_units: i64) -> Result<Case, String> {
    let f: Fit = fit(path, tol_units).map_err(|e| e.to_string())?;
    let text = to_text(&f.encoded);
    let reparsed = parse_text(&text).map_err(|e| e.to_string())?;
    let expanded = expand(&reparsed).map_err(|e| e.to_string())?;
    let text2 = to_text(&fit(path, tol_units).map_err(|e| e.to_string())?.encoded);
    let expanded2 =
        expand(&parse_text(&text2).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let dev = max_deviation_fit(&f, path, &expanded).map_err(|e| e.to_string())?;
    // Stability: decoding the stream and encoding the decoded path again at the
    // same tolerance must reproduce the same symbol count.
    let decoded = expand(&f.encoded).map_err(|e| e.to_string())?;
    let re_encoded = fit(&decoded, tol_units).map_err(|e| e.to_string())?;
    let stability_symbols = 1 + re_encoded.encoded.tokens.len();
    let mut arc_points = 0usize;
    let mut arc_points_exact = 0usize;
    for seg in &f.segments {
        if let camel_codec::fit::SegmentKind::Arc = seg.kind {
            for (k, src) in (seg.source_first..=seg.source_last).enumerate() {
                arc_points += 1;
                if let Some(e) = expanded.pts.get(seg.expanded_first + k) {
                    if *e == path.pts[src] {
                        arc_points_exact += 1;
                    }
                }
            }
        }
    }
    let symbols = 1 + f.encoded.tokens.len();
    Ok(Case {
        family: "",
        path_index: 0,
        tol_units,
        n_points: path.pts.len(),
        symbols,
        lines: f.line_tokens,
        arcs: f.arc_tokens,
        pts: f.pt_tokens,
        arc_points,
        arc_points_exact,
        max_dev_units: dev,
        compression_num: path.pts.len(),
        compression_den: symbols,
        encode_deterministic: text == text2,
        expand_deterministic: expanded == expanded2,
        stability_symbols,
        stability_match: stability_symbols == symbols,
        overflowed: f.arc_overflows > 0,
    })
}

/// The exact median of a set of rationals, as (numerator, denominator).
fn median(cases: &[(usize, usize)]) -> (i128, i128) {
    let mut v: Vec<(i128, i128)> = cases
        .iter()
        .map(|(n, d)| (*n as i128, *d as i128))
        .collect();
    v.sort_by(|a, b| {
        let l = a.0 * b.1;
        let r = b.0 * a.1;
        l.cmp(&r)
    });
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        v[mid]
    } else {
        (
            v[mid - 1].0 * v[mid].1 + v[mid].0 * v[mid - 1].1,
            v[mid - 1].1 * v[mid].1,
        )
    }
}

fn fmt_ratio(num: i128, den: i128) -> String {
    let whole = num / den;
    let rem = num % den;
    let scaled = (rem * 1000) / den;
    format!("{whole}.{scaled:03}")
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_path = String::from("camel/results/p4-codec.json");
    let mut fixtures_dir: Option<String> = None;
    let mut only: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                out_path = args.get(i + 1).cloned().unwrap_or_else(|| out_path.clone());
                i += 2;
            }
            "--fixtures" => {
                fixtures_dir = args.get(i + 1).cloned();
                i += 2;
            }
            "--only" => {
                only = args.get(i + 1).cloned();
                i += 2;
            }
            _ => {
                i += 1;
            }
        }
    }

    let mut rng = Rng::new(SEED);
    let mut cases: Vec<Case> = Vec::new();
    let mut samples: Vec<(&'static str, Path)> = Vec::new();

    for family in FAMILIES {
        if let Some(f) = only.as_ref() {
            if f != family {
                continue;
            }
        }
        for idx in 0..PATHS_PER_FAMILY {
            let pts = generate(family, idx, &mut rng);
            let path = Path { pts };
            if idx == 0 {
                samples.push((family, path.clone()));
            }
            for tol in TOLERANCES {
                match measure(&path, tol) {
                    Ok(mut c) => {
                        c.family = family;
                        c.path_index = idx;
                        cases.push(c);
                    }
                    Err(e) => {
                        eprintln!("codec-bench: {family} path {idx} tol {tol}: {e}");
                        std::process::exit(1);
                    }
                }
            }
        }
    }

    // Per-family, per-tolerance summaries.
    let mut fam_rows: Vec<String> = Vec::new();
    for family in FAMILIES {
        if let Some(f) = only.as_ref() {
            if f != family {
                continue;
            }
        }
        for tol in TOLERANCES {
            let sel: Vec<&Case> = cases
                .iter()
                .filter(|c| c.family == family && c.tol_units == tol)
                .collect();
            let comps: Vec<(usize, usize)> = sel
                .iter()
                .map(|c| (c.compression_num, c.compression_den))
                .collect();
            let med = median(&comps);
            let max_dev = sel.iter().map(|c| c.max_dev_units).max().unwrap_or(0);
            let over = sel.iter().filter(|c| c.max_dev_units > tol).count();
            let arcs: usize = sel.iter().map(|c| c.arcs).sum();
            let pts_tok: usize = sel.iter().map(|c| c.pts).sum();
            let arc_points: usize = sel.iter().map(|c| c.arc_points).sum();
            let arc_exact: usize = sel.iter().map(|c| c.arc_points_exact).sum();
            let det = sel
                .iter()
                .filter(|c| c.encode_deterministic && c.expand_deterministic)
                .count();
            let stable = sel.iter().filter(|c| c.stability_match).count();
            fam_rows.push(format!(
                "    {{\"family\": {}, \"tol_units\": {tol}, \"median_compression\": {}, \"max_dev_units\": {max_dev}, \"cases_over_tolerance\": {over}, \"arc_tokens\": {arcs}, \"pt_tokens\": {pts_tok}, \"arc_points\": {arc_points}, \"arc_points_exact\": {arc_exact}, \"deterministic_cases\": {det}, \"stable_cases\": {stable} }}\n",
                json_str(family),
                json_str(&fmt_ratio(med.0, med.1)),
            ));
        }
    }

    let mut case_rows: Vec<String> = Vec::new();
    for c in &cases {
        case_rows.push(format!(
            "    {{\"family\": {}, \"path_index\": {}, \"tol_units\": {}, \"n_points\": {}, \"symbols\": {}, \"lines\": {}, \"arcs\": {}, \"pts\": {}, \"arc_points\": {}, \"arc_points_exact\": {}, \"max_dev_units\": {}, \"compression_num\": {}, \"compression_den\": {}, \"encode_deterministic\": {}, \"expand_deterministic\": {}, \"stability_symbols\": {}, \"stability_match\": {}, \"arc_overflow\": {} }}\n",
            json_str(c.family),
            c.path_index,
            c.tol_units,
            c.n_points,
            c.symbols,
            c.lines,
            c.arcs,
            c.pts,
            c.arc_points,
            c.arc_points_exact,
            c.max_dev_units,
            c.compression_num,
            c.compression_den,
            c.encode_deterministic,
            c.expand_deterministic,
            c.stability_symbols,
            c.stability_match,
            c.overflowed,
        ));
    }

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"schema\": \"camel/p4-codec-result@0\",\n");
    json.push_str(&format!("  \"seed\": {SEED},\n"));
    json.push_str("  \"units_per_mm\": 1000000,\n");
    json.push_str("  \"tolerances_units\": [100000, 10000, 1000],\n");
    json.push_str(&format!("  \"paths_per_family\": {PATHS_PER_FAMILY},\n"));
    json.push_str("  \"families\": [\"rectilinear\", \"sine\", \"arc\", \"zigzag\", \"mixed\"],\n");
    json.push_str("  \"summary\": [\n");
    json.push_str(&fam_rows.join(
        ",
",
    ));
    json.push_str("  ],\n");
    json.push_str("  \"cases\": [\n");
    json.push_str(&case_rows.join(
        ",
",
    ));
    json.push_str("  ],\n");
    json.push_str("  \"env\": {\n");
    json.push_str(&format!(
        "    \"rustc\": \"{}\",\n",
        env!("CARGO_PKG_VERSION")
    ));
    json.push_str("    \"crate_version\": \"0.1.0\",\n");
    json.push_str("    \"date\": \"2026-12-30\",\n");
    json.push_str("    \"notes\": \"no floats; splitmix64 seed 4242; exact i128 arithmetic\"\n");
    json.push_str("  }\n");
    json.push_str("}\n");

    if let Some(parent) = std::path::Path::new(&out_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(&out_path, &json) {
        eprintln!("codec-bench: cannot write {out_path}: {e}");
        std::process::exit(1);
    }

    if let Some(dir) = fixtures_dir {
        let _ = std::fs::create_dir_all(&dir);
        let mut manifest = String::from("family\tn_points\ttol_units\tsymbols\tcompression_num\tcompression_den\tmax_dev_units\n");
        for (family, path) in &samples {
            let file = format!("{dir}/{family}.path");
            let _ = std::fs::write(&file, path_to_text(path));
            for tol in TOLERANCES {
                if let Ok(c) = measure(path, tol) {
                    let _ = writeln!(
                        manifest,
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        family,
                        c.n_points,
                        c.tol_units,
                        c.symbols,
                        c.compression_num,
                        c.compression_den,
                        c.max_dev_units
                    );
                }
            }
        }
        let _ = std::fs::write(format!("{dir}/manifest.tsv"), manifest);
    }

    // A short summary on stdout.
    for family in FAMILIES {
        if let Some(f) = only.as_ref() {
            if f != family {
                continue;
            }
        }
        for tol in TOLERANCES {
            let sel: Vec<&Case> = cases
                .iter()
                .filter(|c| c.family == family && c.tol_units == tol)
                .collect();
            let comps: Vec<(usize, usize)> = sel
                .iter()
                .map(|c| (c.compression_num, c.compression_den))
                .collect();
            let med = median(&comps);
            let max_dev = sel.iter().map(|c| c.max_dev_units).max().unwrap_or(0);
            let over = sel.iter().filter(|c| c.max_dev_units > tol).count();
            println!(
                "{family}\ttol={tol}\tmedian_compression={}\tmax_dev={max_dev}\tover={over}",
                fmt_ratio(med.0, med.1)
            );
        }
    }
}
