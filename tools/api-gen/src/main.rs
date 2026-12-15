use api_gen::{Paths, check, generate};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: api-gen (generate|check) [--sources DIR] [--out-model DIR] [--out-rust FILE] [--out-c FILE]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    // Defaults are the checked-in locations, so `cargo run --manifest-path ... -- check` works from anywhere.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Paths::under(&root);
    let mut it = args[1..].iter();
    while let Some(flag) = it.next() {
        let Some(v) = it.next().map(PathBuf::from) else {
            eprintln!("{flag}: missing value\n{USAGE}");
            return ExitCode::from(2);
        };
        match flag.as_str() {
            "--sources" => paths.sources = v,
            "--out-model" => paths.out_model = v,
            "--out-rust" => paths.out_rust = v,
            "--out-c" => paths.out_c = v,
            _ => {
                eprintln!("unknown flag {flag}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let result = match cmd.as_str() {
        "generate" => generate(&paths).map(|()| Vec::new()),
        "check" => check(&paths),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(drift) if drift.is_empty() => ExitCode::SUCCESS,
        Ok(drift) => {
            for d in drift {
                println!("{d}");
            }
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
