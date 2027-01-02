//! `cargo xtask core-purity` (D-18): no thread, sleep or clock in core crate sources.
//!
//! Scans every `crates/*/src/**/*.rs` except the host crates and `uno-skia-sys`. Text from the
//! first line starting with `#[cfg(test)]` to end of file is ignored (test modules may spawn
//! threads). Findings are reported as `path:line: token`.
//!
//! Exit codes: 0 clean, 1 findings, 3 usage or I/O error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Crates allowed to own threads or read clocks: hosts drive the pump, `uno-skia-sys` is FFI.
const EXCLUDED_CRATES: [&str; 4] = [
    "uno-host-headless",
    "uno-host-win32",
    "uno-host-winit",
    "uno-skia-sys",
];

/// Tokens forbidden outside test modules.
const TOKENS: [&str; 5] = [
    "thread::spawn",
    "thread::Builder",
    "thread::sleep",
    "Instant::now",
    "SystemTime",
];

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    if let Some(a) = args.first() {
        return Err(format!("unknown argument `{a}`; usage: cargo xtask core-purity"));
    }
    let mut findings = Vec::new();
    let crates_dir = root.join("crates");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&crates_dir)
        .map_err(|e| format!("{}: {e}", crates_dir.display()))?
        .map(|e| e.map(|e| e.path()).map_err(|e| format!("{}: {e}", crates_dir.display())))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for crate_dir in entries {
        if !crate_dir.is_dir() {
            continue;
        }
        let name = crate_dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if EXCLUDED_CRATES.contains(&name) {
            continue;
        }
        let src = crate_dir.join("src");
        if !src.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_rs(&src, &mut files)?;
        files.sort();
        for file in files {
            let text = std::fs::read_to_string(&file)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            let rel = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            for (line, token) in scan(&text) {
                findings.push(format!("{rel}:{line}: {token}"));
            }
        }
    }
    for f in &findings {
        println!("{f}");
    }
    Ok(if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .map(|e| e.map(|e| e.path()).map_err(|e| format!("{}: {e}", dir.display())))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name == "tests" || name == "target" {
                continue;
            }
            collect_rs(&path, out)?;
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
    Ok(())
}

/// Forbidden tokens in a source text, as `(line, token)`; stops at the first `#[cfg(test)]` line.
pub fn scan(text: &str) -> Vec<(usize, &'static str)> {
    let mut findings = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        for token in TOKENS {
            if line.contains(token) {
                findings.push((i + 1, token));
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_spawn_outside_a_test_module_is_flagged() {
        let text = "fn f() {\n    std::thread::spawn(|| {});\n}\n";
        assert_eq!(scan(text), vec![(2, "thread::spawn")]);
    }

    #[test]
    fn clock_read_is_flagged() {
        let text = "fn f() { let _ = std::time::Instant::now(); }\n";
        assert_eq!(scan(text), vec![(1, "Instant::now")]);
    }

    #[test]
    fn thread_builder_sleep_and_system_time_are_flagged() {
        let text = "let b = std::thread::Builder::new();\nstd::thread::sleep(d);\nlet t = std::time::SystemTime::now();\n";
        assert_eq!(
            scan(text),
            vec![(1, "thread::Builder"), (2, "thread::sleep"), (3, "SystemTime")]
        );
    }

    #[test]
    fn call_after_cfg_test_is_ignored() {
        let text = "fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { std::thread::spawn(|| {}); }\n}\n";
        assert!(scan(text).is_empty());
    }
}
