# camel-codec

`camel-codec` turns a 2D toolpath into a short token stream, and expands that stream back into points.

You give it a `camel/path@0` document: a header, then one canonical rational point per line. You also give a tolerance in integer units (1 mm = 1 000 000 units). The crate writes a `camel/path-codec@0` document. Each token is one of:

- `line` — a straight segment to an endpoint
- `arc` — an exact rational-parametrised circle arc
- `pt` — a residual waypoint, reproduced exactly

Fitting and expansion are deterministic. Expansion reports a typed error when a token stream is not well formed. Every decision uses integer or checked rational arithmetic from `camel-exact`. The crate uses no floating point, forbids unsafe code, and depends only on `camel-exact`.

The normative format is [`CODEC.md`](CODEC.md), shipped in this crate.

## Use

```rust
use camel_codec::{encode, expand, parse_path, parse_text, to_text};

let path = parse_path("camel/path@0\n0/1 0/1\n1000000/1 0/1\n")?;
let encoded = encode(&path, 1000);
let text = to_text(&encoded);
let reparsed = parse_text(&text)?;
assert_eq!(expand(&reparsed)?.pts, path.pts);
# Ok::<(), camel_codec::CodecError>(())
```

The command-line tool:

```text
camel-codec encode <path-file> --tol <int>
camel-codec decode <encoded-file>
camel-codec deviation <path-file> <encoded-file>
```

## What was measured

These numbers are from the P4 bench (`codec-bench`, seed 4242, 5 families × 20 paths × 3 tolerances = 300 cases). They are `[measured]` on that run. This hygiene patch does not re-tune the path distribution.

| family | median compression at 0.1 mm | at 0.01 mm | at 0.001 mm |
|---|---|---|---|
| rectilinear | 1199.300x | 1199.300x | 919.175x |
| sine | 550.673x | 196.645x | 64.241x |
| arc | 8.056x | 7.992x | 7.989x |
| zigzag | 1.000x | 1.000x | 1.000x |
| mixed | 18.905x | 16.836x | 16.836x |
| all 100 paths | 19.114x | 16.836x | 16.836x |

Compression is source points / symbols. The pre-registered median gates of 40x / 20x / 10x failed at 0.1 mm and 0.01 mm (19.114x / 16.836x over 100 paths). That negative stands. Arc-covered points were point-exact on that bench. See `RESULTS.md`.

## Honest limits

- 2D only. Coordinates are exact rationals.
- There is no `helix` token. A helical path is a sequence of `pt` residual waypoints.
- A circle whose centre or radius is not rational is not an `arc`. The fit falls back to `line` / `pt`.
- The exact circumcircle fit needs large `i128` intermediates. Long or far-from-origin arc runs overflow and fall back. There is no float fallback.
- The crate does not generate machine motion, and it does not certify a CAM pair. Pair verification is `camel-cam-core`.
- `no_std` is not a property of this crate. The library and the CLI use the standard library.

## License

MIT OR Apache-2.0. The crate ships `LICENSE-MIT` and `LICENSE-APACHE`.
