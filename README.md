# camel-codec

Tolerance-labelled macro-primitive + residual codec for 2D toolpaths (Camel D4).

* Canonical text format `camel/path-codec@0`: a tolerance header, a `start` point and a
  token stream over the vocabulary `line`, `arc` (exact rational parametrisation) and
  `pt` (residual waypoint).
* Deterministic fitting and deterministic expansion; expansion is total and reports
  typed errors.
* Exact integer/rational arithmetic only: no floating point anywhere in the crate,
  `#![forbid(unsafe_code)]`, `#![deny(clippy::float_arithmetic)]`.
* Zero dependencies apart from `camel-exact`.

See `camel/CODEC.md` for the normative format description and the measured results in
`camel/results/p4-codec.md`.

License: MIT OR Apache-2.0
