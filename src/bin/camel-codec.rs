//! The `camel-codec` command line tool.
//!
//! Usage:
//!
//! ```text
//! camel-codec encode <path-file> --tol <int>   # encode, print camel/path-codec@0
//! camel-codec decode <encoded-file>            # expand, print camel/path@0
//! camel-codec deviation <path> <encoded>       # exact max deviation, in units
//! ```
//!
//! The `encode` and `deviation` sub-commands write one statistics line to
//! standard error; the document itself goes to standard output.

use std::process::ExitCode;

use camel_codec::{
    expand, fit, max_deviation, max_deviation_fit, parse_path, parse_text, path_to_text, to_text,
    CodecError, Path,
};

fn usage() -> &'static str {
    "usage:
  camel-codec encode <path-file> --tol <int>
  camel-codec decode <encoded-file>
  camel-codec deviation <path-file> <encoded-file>
"
}

fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("camel-codec: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    match cmd {
        "encode" => {
            if args.len() < 3 {
                return Err(usage().to_string());
            }
            let path_text = read_file(&args[1])?;
            let tol = parse_tol(&args[2..])?;
            let path = parse_path(&path_text).map_err(|e| e.to_string())?;
            let f = fit(&path, tol).map_err(|e| e.to_string())?;
            let encoded = to_text(&f.encoded);
            print!("{encoded}");
            let symbols = 1 + f.encoded.tokens.len();
            let permille = (path.pts.len() as u128 * 1000) / symbols as u128;
            eprintln!(
                "camel-codec: points={} symbols={} lines={} arcs={} pts={} compression={}.{:03}x tol_units={}",
                path.pts.len(),
                symbols,
                f.line_tokens,
                f.arc_tokens,
                f.pt_tokens,
                permille / 1000,
                permille % 1000,
                f.encoded.tol_units
            );
            Ok(())
        }
        "decode" => {
            if args.len() < 2 {
                return Err(usage().to_string());
            }
            let text = read_file(&args[1])?;
            let encoded = parse_text(&text).map_err(|e| e.to_string())?;
            let path = expand(&encoded).map_err(|e| e.to_string())?;
            print!("{}", path_to_text(&path));
            Ok(())
        }
        "deviation" => {
            if args.len() < 3 {
                return Err(usage().to_string());
            }
            let path_text = read_file(&args[1])?;
            let enc_text = read_file(&args[2])?;
            let path: Path = parse_path(&path_text).map_err(|e| e.to_string())?;
            let encoded = parse_text(&enc_text).map_err(|e| e.to_string())?;
            let f = fit(&path, encoded.tol_units).map_err(|e| e.to_string())?;
            let expanded = expand(&encoded).map_err(|e| e.to_string())?;
            let dev =
                max_deviation_fit(&f, &path, &expanded).map_err(|e: CodecError| e.to_string())?;
            let poly = max_deviation(&path, &expanded, encoded.tol_units)
                .map_err(|e: CodecError| e.to_string())?;
            println!("max_dev_units {dev}");
            println!("max_dev_units_polyline {poly}");
            println!("tol_units {}", encoded.tol_units);
            println!("symbols {}", 1 + encoded.tokens.len());
            println!("arcs {}", f.arc_tokens);
            println!("pts {}", f.pt_tokens);
            Ok(())
        }
        _ => Err(usage().to_string()),
    }
}

fn parse_tol(rest: &[String]) -> Result<i64, String> {
    let mut tol: Option<i64> = None;
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == "--tol" {
            let v = rest
                .get(i + 1)
                .ok_or_else(|| "--tol needs a value".to_string())?;
            tol = Some(v.parse::<i64>().map_err(|_| format!("bad tolerance {v}"))?);
            i += 2;
        } else {
            return Err(format!("unexpected argument {}", rest[i]));
        }
    }
    tol.ok_or_else(|| "--tol is required".to_string())
}
