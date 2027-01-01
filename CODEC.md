# In-crate copy

This file is the normative `camel/path-codec@0` description, shipped inside the
`camel-codec` crate so a crates.io consumer can read the format without the
research tree. The format rules below are the `camel/CODEC.md` text. The status
line is updated to name this crate; the research-tree original is unchanged.

# camel/path-codec@0 — tolerance-labelled macro-primitive + residual codec (Camel D4)

Status: implemented by this crate (`camel-codec`). The research-tree original is `camel/CODEC.md`.
Evidence labels: `[proved]` = exact finite check actually run here; `[measured]` = observed on this
machine by `codec-bench`; `[design]` = specified but not exercised; `[unverified]` = not checked.

## 1. Units

1 mm = 1 000 000 units. Every tolerance is an integer number of units. The benchmark tolerances are
100 000 / 10 000 / 1 000 units = 0.1 / 0.01 / 0.001 mm.

## 2. Source path format `camel/path@0` (normative)

```text
camel/path@0
<x> <y>
<x> <y>
...
```

ASCII (UTF-8 subset), LF line endings, exactly one trailing LF after the last point line.
Each point is two canonical rationals `p/q` (always with a denominator, `den > 0`, `gcd(|p|, q) = 1`,
no leading zeros, `0` only as `0/1`). A point may not repeat as `2/4` or as a bare `3`.

## 3. Encoded format `camel/path-codec@0` (normative)

```text
camel/path-codec@0
tol <int>
start <x> <y>
<token lines>
end
```

`tol <int>` is the declared tolerance in units (>= 0). `start <x> <y>` is the first source point
and the initial cursor. Token lines:

```text
line <x> <y>
arc <cx> <cy> <r> <t0> <step> <count>
pt <x> <y>
```

* `line <x> <y>` — emit the endpoint; the cursor becomes it.
* `arc <cx> <cy> <r> <t0> <step> <count>` — the circle `P(t) = (cx + r(1-t^2)/(1+t^2),
  cy + r·2t/(1+t^2))`; the cursor must equal `P(t0)`; emits `count` **new** points
  `P(t0 + k·step)`, `k = 1..=count`; the cursor becomes the last one.
* `pt <x> <y>` — a residual waypoint, emitted exactly; the cursor becomes it.

All rational fields are canonical `p/q`; `count` is a plain integer. The file ends with `end` and
one trailing LF. Parsing is strict: anything else is rejected with a typed error.

**Symbols** = 1 (the `start`) + the number of token lines. `end` and the header are not counted.
**Compression** = source points / symbols.

## 4. Fitting rules (deterministic, exact)

Applied at the cursor `i` in this priority order:

1. **Arc run.** If the next >= 8 points (from `i+1`) lie exactly on one circle with a rational
   centre and radius, and their circle parameters `t = (p-c)_y / (r + (p-c)_x)` form an exact
   arithmetic progression `t_k = t0 + k·step`, one `arc` token is emitted for the maximal such
   run (`count` = run length). The candidate circle is the exact circumcircle of the cursor point
   and the next two points (exact rational perpendicular bisectors); the runtime test is that every
   squared distance from the centre is exactly `r^2`. An `arc` is never emitted unless every
   point it covers re-evaluates to the source point exactly.
2. **Sharp feature.** If the turn at point `i+1` is sharp — the dot product of the incoming and
   outgoing difference vectors is negative (exact rational dot) — a residual `pt` token is emitted
   for `i+1`.
3. **Greedy line.** Otherwise let `j` be the farthest index such that every point `i+1..j-1` lies
   within `tol` of the segment `(pts[i], pts[j])`: the perpendicular case is
   `cross^2 <= tol^2 · len^2`, the clamped case uses the squared distance to the nearer endpoint.
   A `line` token to `pts[j]` is emitted and the cursor becomes `j`.

Expansion is a deterministic replay of the token lines; `arc` uses the formula above; the expanded
points are exact rationals, re-emitted in canonical form.

## 5. Deviation measurement rule

* **Arc points.** Every source point covered by an `arc` token must equal the expanded point
  exactly; the deviation of such a point is 0. Any mismatch fails the case.
* **Line / pt segments.** Source and expanded endpoints are integer units; the distance from every
  covered source point to the segment that covers it is checked with exact `i128` arithmetic
  (`cross^2 <= tol^2 · len^2` for the perpendicular case, squared distances to the endpoints for
  the clamped case). `max_dev_units` is the smallest integer `D` with every check `<= D^2`.
* A computation that would overflow `i128` fails that case and is reported; there is no
  floating-point fallback anywhere in the crate.

## 6. Limits

* 2D only; coordinates are exact rationals.
* A circle whose centre or radius is not rational is **not** representable as an `arc`; the fit
  falls back to `line`/`pt` tokens.
* The point diametrically opposite the `t = 0` point of a circle has no finite parameter and
  cannot appear in an `arc` run.
* **No `helix` token.** This is a deviation from D4's line/arc/helix vocabulary: the codec
  implements line/arc/pt only, and a helical path is represented by `pt` residual waypoints.
* The exact circumcircle fit needs `(N·D)^3` magnitude intermediates, where `N` is the numerator
  and `D` the denominator of the point coordinates. With `i128` this bounds an arc run to
  circle parameters whose reduced numerators and denominators stay small; longer runs fall back to
  `line`/`pt` and are reported (see `camel/results/p4-codec.md`).

## 7. What is NOT claimed

* No "100x+ universal" compression: the measured compression is tolerance- and vocabulary-dependent
  and ranges from 2x (sharp zigzags) to ~2400x (rectilinear contours) on this bench.
* No "bit-exact pipeline" claim; the codec is exact on its own inputs, nothing more.
* No claim about model quality or downstream learning value; this lane only establishes the
  schema, the invariant and the measured numbers.
