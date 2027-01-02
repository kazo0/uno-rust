//! `cargo xtask stub-gate` (TOOL-01/D-11): text scan for stub forms that clippy cannot cover.
//!
//! Scans every `*.rs` under `crates/`, `tools/`, `apps/` and `tests/` (skipping `target/`,
//! `spikes/` and `crates/uno-skia-sys/src/generated*`). Reports every `todo` macro invocation,
//! every `unimplemented` macro invocation, and every ignore attribute whose reason is not
//! `waiver: <reason> <link>` with an `http` link. Workspace lints deny the first two at compile
//! time; this scan is the fast, cross-crate check CI runs before building. It also reports the
//! thread-locals that [`thread_locals`](crate::thread_locals) finds.
//!
//! Exit codes: 0 clean, 1 findings, 3 usage or I/O error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const SCAN_DIRS: [&str; 4] = ["crates", "tools", "apps", "tests"];

/// Tokens are assembled with `concat!` so this module's own source never contains them
/// verbatim and the scan never flags its own fixtures.
const TODO_TOKEN: &str = concat!("to", "do!(");
const UNIMPL_TOKEN: &str = concat!("unimpl", "emented!(");
const IGNORE_TOKEN: &str = concat!("#[ign", "ore");
/// Finding kind for a non-waiver ignore attribute, also assembled so this file never
/// contains the literal token it scans for.
const IGNORE_KIND: &str = concat!("#[ign", "ore]");

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    path: String,
    line: usize,
    kind: &'static str,
}

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    if let Some(a) = args.first() {
        return Err(format!("unknown argument `{a}`; usage: cargo xtask stub-gate"));
    }
    let findings = scan_root(root)?;
    for f in &findings {
        println!("{}:{}: {}", f.path, f.line, f.kind);
    }
    Ok(if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn scan_root(root: &Path) -> Result<Vec<Finding>, String> {
    let files = scan_files(root)?;
    let mut findings = Vec::new();
    let mut sources = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        scan_text(&text, &rel, &mut findings);
        sources.push((rel, text));
    }
    for (path, line) in crate::thread_locals::scan(&sources) {
        findings.push(Finding { path: path.to_string(), line, kind: crate::thread_locals::KIND });
    }
    findings.sort();
    Ok(findings)
}

/// Every `*.rs` under the scan roots, sorted by path (shared with `port_status`).
pub(crate) fn scan_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for dir in SCAN_DIRS {
        let path = root.join(dir);
        if path.is_dir() {
            collect_rs(&path, root, &mut files)?;
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn collect_rs(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .map(|e| e.map(|e| e.path()).map_err(|e| format!("{}: {e}", dir.display())))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let rel = path.strip_prefix(root).unwrap_or(&path);
        if path.is_dir() {
            if name == "target" || name == "spikes" || is_skia_generated(rel) {
                continue;
            }
            collect_rs(&path, root, out)?;
        } else if name.ends_with(".rs") && !is_skia_generated(rel) {
            out.push(path);
        }
    }
    Ok(())
}

/// True for anything under `crates/uno-skia-sys/src/generated*` — the crate is standalone
/// until Phase 3 and its bindings are machine-generated.
fn is_skia_generated(rel: &Path) -> bool {
    let parts: Vec<_> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.windows(3).any(|w| {
        w[0] == "uno-skia-sys" && w[1] == "src" && w[2].starts_with("generated")
    })
}

fn scan_text(text: &str, rel: &str, out: &mut Vec<Finding>) {
    for (i, line) in text.lines().enumerate() {
        let line_no = i + 1;
        if line.contains(TODO_TOKEN) {
            out.push(Finding {
                path: rel.to_string(),
                line: line_no,
                kind: "todo!",
            });
        }
        if line.contains(UNIMPL_TOKEN) {
            out.push(Finding {
                path: rel.to_string(),
                line: line_no,
                kind: "unimplemented!",
            });
        }
        if let Some(pos) = line.find(IGNORE_TOKEN)
            && !is_waiver(&line[pos + IGNORE_TOKEN.len()..])
        {
            out.push(Finding {
                path: rel.to_string(),
                line: line_no,
                kind: IGNORE_KIND,
            });
        }
    }
}

/// Accepts only ` = "waiver: <reason> <link>"` where the reason contains an `http` link.
fn is_waiver(rest: &str) -> bool {
    let rest = rest.trim_start();
    let Some(after_eq) = rest.strip_prefix("= \"") else {
        return false;
    };
    let Some(reason) = after_eq.split('"').next() else {
        return false;
    };
    reason.starts_with("waiver: ") && reason.contains("http")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "xtask-stub-gate-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (rel, contents) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        root
    }

    fn expect_findings(root: &Path, expected: Vec<(&'static str, usize)>) {
        assert_eq!(kinds(root), expected);
    }

    fn kinds(root: &Path) -> Vec<(&'static str, usize)> {
        scan_root(root)
            .unwrap()
            .into_iter()
            .map(|f| (f.kind, f.line))
            .collect()
    }

    #[test]
    fn clean_tree_passes() {
        let root = fixture("clean", &[("crates/a/src/lib.rs", "pub fn f() -> u32 { 1 }\n")]);
        assert_eq!(kinds(&root), Vec::new());
        assert_eq!(run(&[], &root).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn todo_is_reported() {
        let root = fixture(
            "todo",
            &[("crates/a/src/lib.rs", concat!("fn f() {\n    to", "do!();\n}\n"))],
        );
        expect_findings(&root, vec![("todo!", 2)]);
        assert_eq!(run(&[], &root).unwrap(), ExitCode::from(1));
    }

    #[test]
    fn unimplemented_is_reported() {
        let root = fixture(
            "unimpl",
            &[("tools/t/src/main.rs", concat!("fn f() { unimpl", "emented!() }\n"))],
        );
        assert_eq!(kinds(&root), vec![("unimplemented!", 1)]);
    }

    #[test]
    fn bare_ignore_is_reported() {
        let root = fixture(
            "bare-ignore",
            &[("crates/a/tests/it.rs", concat!("#[ign", "ore]\nfn t() {}\n"))],
        );
        assert_eq!(kinds(&root), vec![(IGNORE_KIND, 1)]);
    }

    #[test]
    fn ignore_without_waiver_prefix_is_reported() {
        let root = fixture(
            "slow-ignore",
            &[("crates/a/src/lib.rs", concat!("#[ign", "ore = \"slow\"]\nfn t() {}\n"))],
        );
        assert_eq!(kinds(&root), vec![(IGNORE_KIND, 1)]);
    }

    #[test]
    fn waiver_without_link_is_reported() {
        let root = fixture(
            "waiver-no-link",
            &[(
                "crates/a/src/lib.rs",
                concat!("#[ign", "ore = \"waiver: needs a host\"]\nfn t() {}\n"),
            )],
        );
        assert_eq!(kinds(&root), vec![(IGNORE_KIND, 1)]);
    }

    #[test]
    fn waiver_with_link_passes() {
        let root = fixture(
            "waiver",
            &[(
                "crates/a/src/lib.rs",
                concat!(
                    "#[ign",
                    "ore = \"waiver: needs host https://example.invalid/x\"]\nfn t() {}\n"
                ),
            )],
        );
        assert_eq!(kinds(&root), Vec::new());
        assert_eq!(run(&[], &root).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn findings_are_sorted_and_target_and_spikes_are_skipped() {
        let root = fixture(
            "sorted",
            &[
                ("crates/b/src/lib.rs", concat!("to", "do!();\n")),
                ("crates/a/src/lib.rs", concat!("to", "do!();\n")),
                ("target/x.rs", concat!("to", "do!();\n")),
                ("crates/a/target/y.rs", concat!("to", "do!();\n")),
                ("crates/a/spikes/z.rs", concat!("to", "do!();\n")),
            ],
        );
        let got: Vec<(String, usize)> = scan_root(&root)
            .unwrap()
            .into_iter()
            .map(|f| (f.path, f.line))
            .collect();
        assert_eq!(
            got,
            vec![
                ("crates/a/src/lib.rs".to_string(), 1),
                ("crates/b/src/lib.rs".to_string(), 1),
            ]
        );
    }
}
