# Changelog

All notable changes to `camel-codec` are documented here.

## 0.1.2 — 2027-01-01

### Fixed

- Packaging: the published 0.1.1 tarball shipped zero `LICENSE*` files. This
  version ships `LICENSE-MIT` and `LICENSE-APACHE`. The license field remains
  `MIT OR Apache-2.0`.
- Docs: the README pointed at `camel/CODEC.md`, which is outside the crate.
  The normative spec now ships as in-crate `CODEC.md`, and the README points
  at that file.

### Changed

- README and RESULTS rewritten for a crates.io reader. No `src/` change.
  Fitting, expansion, deviation, token vocabulary, and the golden test
  vectors are unchanged.

## 0.1.1 — 2026-12-30

### Fixed

- clippy 1.101 drift: needless_range_loop rewrite, behavior-preserving.
  `src/fit.rs` now iterates `path.pts` directly
  (`iter().take(seg.source_last).skip(seg.source_first)`) instead of indexing
  it with a range loop. Expanded paths, tolerances and the golden test vectors
  are unchanged.

### Changed

- Metadata only: the manifest now carries the `documentation` and `homepage`
  links (docs.rs / crates.io) that the published crate was missing, and the
  repository tracks the human `Cargo.toml` again; `.github/` is now excluded
  from the package. No behaviour change beyond the rewrite above.
