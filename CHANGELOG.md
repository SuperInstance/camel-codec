# Changelog

All notable changes to `camel-codec` are documented here.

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
