//! `cargo xtask skia-gate` (REND-02): one Skia, one shaper, and `uno-skia-sys` behind `uno-gfx-skia`.
//!
//! Two checks over the workspace:
//! - Cargo.lock must not name a second Skia or shaper crate (libSkiaSharp via `uno-skia-sys` and
//!   `harfrust` are the only ones allowed).
//! - `cargo metadata` must show no workspace package other than `uno-gfx-skia` with a normal or
//!   build dependency on `uno-skia-sys`.
//!
//! Exit codes: 0 clean, 1 findings, 3 usage or I/O error.

use std::path::Path;
use std::process::{Command, ExitCode};

/// Crates that would introduce a second Skia or a second shaper (REND-02).
const FORBIDDEN: [&str; 6] = [
    "skia-bindings",
    "skia-safe",
    "harfbuzz-sys",
    "harfbuzz_rs",
    "rustybuzz",
    "swash",
];

/// One dependency edge from `cargo metadata`: (package, dependency, kind).
pub type Edge = (String, String, String);

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    if let Some(a) = args.first() {
        return Err(format!("unknown argument `{a}`; usage: cargo xtask skia-gate"));
    }
    let lock = std::fs::read_to_string(root.join("Cargo.lock"))
        .map_err(|e| format!("cannot read Cargo.lock: {e}"))?;
    let mut findings = check_lock(&lock);

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata JSON: {e}"))?;
    findings.extend(check_edges(&metadata_edges(&meta)));

    for f in &findings {
        println!("{f}");
    }
    Ok(if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

/// Forbidden package names present in a Cargo.lock text.
pub fn check_lock(text: &str) -> Vec<String> {
    let mut findings = Vec::new();
    for line in text.lines() {
        let Some(name) = line
            .trim()
            .strip_prefix("name = \"")
            .and_then(|rest| rest.split('"').next())
        else {
            continue;
        };
        if FORBIDDEN.contains(&name) {
            findings.push(format!(
                "forbidden package `{name}` in Cargo.lock (one Skia, one shaper: harfrust)"
            ));
        }
    }
    findings
}

/// Violations among metadata dependency edges: only `uno-gfx-skia` may depend on `uno-skia-sys`
/// (normal or build; a dev-dependency is test-only and allowed).
pub fn check_edges(edges: &[Edge]) -> Vec<String> {
    edges
        .iter()
        .filter(|(from, to, kind)| {
            to == "uno-skia-sys" && from != "uno-gfx-skia" && (kind == "normal" || kind == "build")
        })
        .map(|(from, to, kind)| {
            format!("{from} has a {kind} dependency on {to}; only uno-gfx-skia may depend on {to}")
        })
        .collect()
}

fn metadata_edges(meta: &serde_json::Value) -> Vec<Edge> {
    let mut edges = Vec::new();
    let Some(packages) = meta.get("packages").and_then(|p| p.as_array()) else {
        return edges;
    };
    for pkg in packages {
        let Some(from) = pkg.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        let Some(deps) = pkg.get("dependencies").and_then(|d| d.as_array()) else {
            continue;
        };
        for dep in deps {
            let Some(to) = dep.get("name").and_then(|n| n.as_str()) else {
                continue;
            };
            let kind = dep.get("kind").and_then(|k| k.as_str()).unwrap_or("normal");
            edges.push((from.to_string(), to.to_string(), kind.to_string()));
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(from: &str, to: &str, kind: &str) -> Edge {
        (from.to_string(), to.to_string(), kind.to_string())
    }

    #[test]
    fn lock_without_forbidden_packages_passes() {
        let lock = "version = 4\n\n[[package]]\nname = \"harfrust\"\nversion = \"0.16.2\"\n";
        assert!(check_lock(lock).is_empty());
    }

    #[test]
    fn lock_naming_skia_safe_fails_naming_it() {
        let lock = "[[package]]\nname = \"skia-safe\"\nversion = \"0.159.0\"\n";
        let findings = check_lock(lock);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("skia-safe"));
    }

    #[test]
    fn every_forbidden_skia_and_shaper_crate_is_reported() {
        let lock = "[[package]]\nname = \"skia-bindings\"\n[[package]]\nname = \"harfbuzz-sys\"\n[[package]]\nname = \"harfbuzz_rs\"\n[[package]]\nname = \"rustybuzz\"\n[[package]]\nname = \"swash\"\n";
        let findings = check_lock(lock);
        assert_eq!(findings.len(), 5);
        for name in ["skia-bindings", "harfbuzz-sys", "harfbuzz_rs", "rustybuzz", "swash"] {
            assert!(findings.iter().any(|f| f.contains(name)), "missing {name}");
        }
    }

    #[test]
    fn only_uno_gfx_skia_may_depend_on_uno_skia_sys() {
        let edges = [
            edge("uno-gfx-skia", "uno-skia-sys", "normal"),
            edge("uno-composition", "uno-skia-sys", "normal"),
        ];
        let findings = check_edges(&edges);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("uno-composition"));
    }

    #[test]
    fn build_dependency_on_uno_skia_sys_fails() {
        let findings = check_edges(&[edge("uno-host", "uno-skia-sys", "build")]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("uno-host"));
    }

    #[test]
    fn dev_dependency_on_uno_skia_sys_passes() {
        assert!(check_edges(&[edge("uno-composition", "uno-skia-sys", "dev")]).is_empty());
    }
}
