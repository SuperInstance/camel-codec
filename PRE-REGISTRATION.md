# PRE-REGISTRATION — Camel public-face refine (camel-codec 0.1.2 + camel-cam-core 0.1.3)

Frozen before the first test run of this patch.
Worktree: `/home/proart/tmp/wt-grok7-camel`
Branch: `grok/grok7-camel-refine-20270101`
This file is not edited after the sha256 below is recorded. Kill text is never retuned.

Evidence labels: `[measured]` observed on this machine; `[design]` a choice, not an observation; `[inferred]` a reading of sources, not a run.

## Scope frozen here

This patch is hygiene and honesty only. Behavior, published API, verdicts, wire codes, and goldens stay unchanged.

(a) `camel-codec` 0.1.1 → 0.1.2
- Ship `LICENSE-MIT` and `LICENSE-APACHE` in the crate tarball.
- Keep the dual license field `MIT OR Apache-2.0`.
- Ship the normative spec as in-crate `CODEC.md`.
- Point the README at that in-crate file.
- No `src/` change. No test change. No fixture change.

(b) `camel-cam-core` 0.1.2 → 0.1.3
- Correct the README claim `no_std core + CLI`.
- State the truth: this is a std host crate. `src/lib.rs` uses the Rust standard library. `Cargo.toml` has no `[features]`. The CLI bins use `std`.
- `no_std` is `camel-exact`'s future carve-out. This patch does not implement `no_std`.
- Do not leave the false `no_std` claim standing in the crate README.

Out of scope, recorded so it is not silently absorbed:
- `camel-exact` README still says `no_std` while `camel-exact` `src/lib.rs` says the crate uses std. That crate is not bumped here.
- Local workspace `camel-exact` is 0.1.1; crates.io max is 0.1.2. This patch does not retarget that dependency.
- The `camel` umbrella crate is not rebuilt in this patch.
- crates.io publish is root's job. This lane publishes nothing.

## Published-tarball facts recorded before the first test of this patch

These are packaging observations of the live crates.io tarballs, not cargo test results.

- `camel-codec` 0.1.1 checksum `33e86a87c68c7ca7937b89e40b919f53dd2fbf606cb43fa6ec153e13e9d9231b`. Tarball file list contains zero `LICENSE*` files and no `CODEC.md`. README text points at `camel/CODEC.md` and `camel/results/p4-codec.md`, both outside the crate. `[measured]` download 2027-01-01.
- `camel-cam-core` 0.1.2 checksum `dd649eb806918291108efd0e4e9e13058dc98677f6bfd23b78cfc8b520406b1d`. Tarball already ships `LICENSE-MIT` and `LICENSE-APACHE`. Published README still contains the sentence `` `no_std` core + CLI ``. `[measured]` download 2027-01-01.
- crates.io `camel-guard` 0.1.0 dev-depends on `camel-cam-core` `^0.1.2`. `[measured]`

## Pre-registered kills

None new. This patch is behavior-preserving.

The following frozen checks are drift detectors, not new kills. A miss is disclosed with both numbers. Thresholds are not retuned after measurement.

### D1. 223-fixture 0-false-accept gate

Corpus: P1 D1 fixtures under `camel/fixtures/` — `manifest.tsv` data rows = 223 (101 accept rows including `golden.pair`, 122 reject rows). Denominator printed with every rate.

Historical result (`camel/results/d1-fixtures-check.json`, `camel/RESULTS-D1.md`): checked 223, false_accepts 0, false_rejects 0, code_mismatches 0, digest_mismatches 0.

Frozen command shape after a release build of the candidate `camel-verify`:

```text
python3 tools/gen_d1_fixtures.py --check-only ... 
```

If the generator's check-only path is unavailable, score the same 223 manifest rows with `camel-verify` against `expected_verdict` / `expected_code`.

Pass token: `false_accepts = 0/223`. Also print `false_rejects`, `code_mismatches`, and `digest_mismatches` over the same 223.

Any non-zero false-accept count, or a checked count other than 223, is a finding. It is not repaired by editing fixtures or the verifier in this patch.

### D2. Median verify bench

Historical P1 measurement (`camel/RESULTS-D1.md`, `camel/results/d1-results.json`): fixture `fixtures/valid/v1000.pair` (100-move valid pair), release `bench-verify`, warmup 200, iterations 2000, median **43.5 µs**, p99 **69.5 µs**. Denominator: 2000 timed iterations after 200 warm-up.

Frozen command:

```text
./target/release/bench-verify --warmup 200 --iters 2000 fixtures/valid/v1000.pair
```

Print `iterations=2000` and `warmup=200` with the measured median and p99.

The historical 43.5 µs / 69.5 µs pair is the comparison baseline. A different median or p99 is drift to disclose (`old → new`, both with denominator 2000). The bench binary, the fixture, and the warmup/iters counts are not retuned to recover 43.5.

P1 also recorded a pass against median ≤ 50 µs and p99 ≤ 100 µs on this fixture. Those P1 thresholds stay frozen. This patch does not rewrite them. A miss of either threshold is disclosed.

Held-out T3 on `heldout/valid/v0005.pair` already failed the 50/100 µs thresholds in `camel/results/REPORT.md` (frozen reference median 76.155 µs / p99 125.137 µs over 1000 iterations). That held-out fail is not reopened and not retuned here.

### D3. Behavior freeze

- `camel-codec` `src/` tree hash stays identical to the 0.1.1 sources copied into this worktree.
- `camel-cam-core` `src/` and `tests/` stay identical to the 0.1.2 sources copied into this worktree.
- Golden pair digest stays `1bfe285084ddea5e1e03a8bcb095f28ffa9d8dcb67f6699376397e066aae0058`.
- 15 violation codes and their pinned order stay unchanged.
- Codec token vocabulary stays `line` / `arc` / `pt`.

### D4. Packaging freeze

After the codec edit, `cargo package --list -p camel-codec` (or the equivalent crate-local `cargo package --list`) must include `LICENSE-MIT`, `LICENSE-APACHE`, and `CODEC.md`. Absence of any of the three is a finding.

After the cam-core edit, the crate README must not contain the substring `no_std core`. The README must say the crate is a std host crate.

### D5. Blast radius

Chain named by the task: `camel-exact` → `camel-cam-core` → `camel-guard` / `camel` umbrella.

Re-gate `camel-guard` 0.1.0 against the candidate `camel-cam-core` via `[patch.crates-io]`. Print the test count with its denominator.

`camel-codec` composes `camel-exact`; re-run `camel-codec` tests as the codec half of the public face. Print the test count with its denominator.

The `camel` umbrella is a vendored whole-crate on crates.io 0.1.3, not a path consumer of this workspace member. It is named in the chain and is not republished here. That limit is disclosed.

## Gates frozen here

For each of `camel-codec` and `camel-cam-core`:

- `cargo test --locked` on stable
- `cargo +MSRV test --locked` with MSRV inherited (`rust-version = 1.70`)
- `cargo +1.101.0 clippy --all-targets -- -D warnings`
- `cargo fmt --check`

MSRV lock-version incompatibility, if it appears, is handled by moving the v4 lock aside and regenerating a lock the MSRV cargo can read; the original lock is restored afterwards. That procedure is recorded, not treated as a kill retune.

## What this freeze does not authorize

- Implementing `no_std` in `camel-cam-core` or `camel-exact`.
- Changing verifier predicates, codec fitting rules, or fixture bytes.
- Publishing to crates.io.
- Pushing `main`, force-pushing, or deleting.
