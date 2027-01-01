# RESULTS — camel-codec 0.1.2

Hygiene and honesty patch. No `src/` change. Fitting, expansion, deviation, and the token vocabulary are unchanged.

Evidence labels: `[measured]` observed on this machine; `[design]` a choice, not an observation; `[inferred]` a reading of sources.

PRE-REGISTRATION sha256: `5a05ff576c7180b0011ed2c181a8ae83cf58069b8a3c2822b9a584387845bb72`.

## What this version adds

- Ships `LICENSE-MIT` and `LICENSE-APACHE`. License field remains `MIT OR Apache-2.0`.
- Ships the normative spec as in-crate `CODEC.md`.
- README points at that in-crate file.

## Published 0.1.1 tarball, recorded before this patch `[measured]`

Download of crates.io `camel-codec` 0.1.1, checksum `33e86a87c68c7ca7937b89e40b919f53dd2fbf606cb43fa6ec153e13e9d9231b`.

Tarball file list contained 0 `LICENSE*` files and no `CODEC.md`. The published README pointed at `camel/CODEC.md` and `camel/results/p4-codec.md`, both outside the crate.

## Candidate package list `[measured]`

`cargo package --list --allow-dirty` for this crate includes `LICENSE-MIT`, `LICENSE-APACHE`, and `CODEC.md`.

## Tests `[measured]`

| gate | result |
|---|---|
| `cargo test --locked` stable rustc 1.99.1 | 18/18 integration tests + 1/1 lib doctest |
| `cargo +1.70.0 test --locked` | 18/18 integration tests + 1/1 lib doctest |
| `cargo +1.101.0 clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| README example compiled as a standalone crate test | 1/1 |

`src/` and `tests/` hashes match the 0.1.1 sources copied into this worktree.

MSRV cargo 1.70 cannot read lockfile version 4. The v4 lock was moved aside, a v3 lock was generated, tests ran `--locked`, and the v4 lock was restored.

## P4 bench numbers, not re-run here

The 300-case `codec-bench` (seed 4242) was not re-run in this patch. The P4 figures in the README remain the 2026-12-30 `[measured]` record:

- 0/300 cases over tolerance
- all-path median compression 19.114x / 16.836x / 16.836x at 0.1 / 0.01 / 0.001 mm, over 100 paths
- pre-registered median gates 40x / 20x / 10x failed at 0.1 mm and 0.01 mm; the distribution was not re-tuned

This patch does not claim those numbers were remeasured today.

## Honest limits

- 2D exact rationals only. No `helix` token.
- `i128` circumcircle intermediates bound arc runs. Overflow falls back to `line` / `pt`. No float fallback.
- This crate is not `no_std`.
- Pair verification is `camel-cam-core`, not this crate.
- crates.io publish is not done by this lane.
