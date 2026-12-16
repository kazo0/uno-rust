//! `cargo xtask skia-gate` (REND-02): one Skia, one shaper, and `uno-skia-sys` behind `uno-gfx-skia`.

use std::path::Path;
use std::process::ExitCode;

/// One dependency edge from `cargo metadata`: (package, dependency, kind).
pub type Edge = (String, String, String);

pub fn run(_args: &[String], _root: &Path) -> Result<ExitCode, String> {
    Ok(ExitCode::from(1))
}

pub fn check_lock(_text: &str) -> Vec<String> {
    Vec::new()
}

pub fn check_edges(_edges: &[Edge]) -> Vec<String> {
    Vec::new()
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
