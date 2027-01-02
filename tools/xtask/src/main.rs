//! Repo automation.
//!
//! `cargo xtask size [--features F] [--target T] [--report]` exit codes: 0 within budget, 1 over budget,
//! 2 no budget entry for the target, 3 usage or build error.
//! `--report` measures even without a budget and skips only the budget failure.
//! `cargo xtask image-diff ...`: see `image_diff.rs`.
//! `cargo xtask stub-gate`: see `stub_gate.rs`.
//! `cargo xtask plan-gate --base <rev> --head <rev>`: see `plan_gate.rs`.
//! `cargo xtask skia-gate`: see `skia_gate.rs`.
//! `cargo xtask core-purity`: see `core_purity.rs`.
//! `cargo xtask xaml-strict`: see `xaml_strict.rs`.
//! `cargo xtask corpus-unknowns [--check]`: see `corpus_unknowns.rs`.
//! `cargo xtask template-contract [--check | --extract <Control> ...]`: see `template_contract.rs`.

mod capi;
mod core_purity;
mod corpus_unknowns;
mod image_diff;
mod plan_gate;
mod port_status;
mod size_report;
mod skia_gate;
mod stub_gate;
mod template_contract;
mod thread_locals;
mod xaml_gen;
mod xaml_strict;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const BUDGET_FILE: &str = "size-budget.toml";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("size-report") => size_report::run(&args[1..], &workspace_root()),
        Some("size") => size(&args[1..]),
        Some("image-diff") => image_diff::run(&args[1..], &workspace_root()),
        Some("stub-gate") => stub_gate::run(&args[1..], &workspace_root()),
        Some("plan-gate") => plan_gate::run(&args[1..], &workspace_root()),
        Some("skia-gate") => skia_gate::run(&args[1..], &workspace_root()),
        Some("core-purity") => core_purity::run(&args[1..], &workspace_root()),
        Some("port-status") => port_status::run(&args[1..], &workspace_root()),
        Some("xaml-strict") => xaml_strict::run(&args[1..], &workspace_root()),
        Some("xaml-gen") if args.len() == 1 => xaml_gen::run_gen(&workspace_root()),
        Some("xaml-check") if args.len() == 1 => xaml_gen::run_check(&workspace_root()),
        Some("corpus-unknowns") => corpus_unknowns::run(&args[1..], &workspace_root()),
        Some("template-contract") => template_contract::run(&args[1..], &workspace_root()),
        Some("capi-header-check") => capi::header_check(&workspace_root()),
        Some("capi-harness") => capi::harness(&workspace_root()),
        Some("capi-readiness-gate") => capi::readiness_gate(&workspace_root()),
        _ => Err(
            "usage: cargo xtask size [--features F] [--target T] [--report] | size-report [--check] | image-diff ... | stub-gate | plan-gate --base <rev> --head <rev> | skia-gate | core-purity | port-status [--capture] [--check] | xaml-gen | xaml-check | xaml-strict | corpus-unknowns [--check] | template-contract [--check | --extract <Control> ...] | capi-header-check | capi-harness | capi-readiness-gate"
                .into(),
        ),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::from(3)
        }
    }
}

fn size(args: &[String]) -> Result<ExitCode, String> {
    let (mut features, mut target) = (None, None);
    let mut report = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--report" => {
                report = true;
                continue;
            }
            "--features" => &mut features,
            "--target" => &mut target,
            _ => return Err(format!("unknown argument `{a}`")),
        };
        *slot = Some(it.next().ok_or(format!("`{a}` needs a value"))?.clone());
    }
    let target = match target {
        Some(t) => t,
        None => host_triple()?,
    };

    let root = workspace_root();
    let budget_text = std::fs::read_to_string(root.join(BUDGET_FILE))
        .map_err(|e| format!("cannot read {BUDGET_FILE}: {e}"))?;
    let max = max_bytes(&budget_text, &target)?;
    // A normal check still fails before building for an unbudgeted target.
    if max.is_none() && !report {
        eprintln!("size: no [targets.{target}] max_bytes in {BUDGET_FILE}; refusing to pass");
        return Ok(size_verdict(0, max, report));
    }

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.current_dir(&root).args([
        "build",
        "-p",
        "hello",
        "--profile",
        "dist",
        "--target",
        &target,
    ]);
    if let Some(f) = &features {
        cmd.args(["--features", f]);
    }
    let status = cmd.status().map_err(|e| format!("cannot run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build failed: {status}"));
    }

    let exe = if target.contains("windows") {
        "hello.exe"
    } else {
        "hello"
    };
    let artefact = root.join("target").join(&target).join("dist").join(exe);
    let actual = std::fs::metadata(&artefact)
        .map_err(|e| format!("cannot stat {}: {e}", artefact.display()))?
        .len();
    let features = features.as_deref().unwrap_or("default");
    if let Some(limit) = max {
        let delta = i128::from(actual) - i128::from(limit);
        println!("size: {target} actual={actual} max={limit} delta={delta:+} features={features}");
        if delta > 0 && !report {
            println!("OVER BUDGET by {delta} bytes");
        }
    } else {
        println!("size: {target} actual={actual} max=none features={features}");
    }
    Ok(size_verdict(actual, max, report))
}

fn size_verdict(actual: u64, max: Option<u64>, report: bool) -> ExitCode {
    match max {
        _ if report => ExitCode::SUCCESS,
        None => ExitCode::from(2),
        Some(limit) if actual > limit => ExitCode::from(1),
        Some(_) => ExitCode::SUCCESS,
    }
}

fn host_triple() -> Result<String, String> {
    let out = Command::new("rustc")
        .arg("-vV")
        .output()
        .map_err(|e| format!("cannot run rustc: {e}"))?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_owned))
        .ok_or_else(|| "rustc -vV printed no host line".into())
}

fn workspace_root() -> PathBuf {
    // tools/xtask -> repo root
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

/// Reads `max_bytes` from the `[targets.<target>]` table. Handles only the flat
/// `key = integer` subset size-budget.toml uses; anything else in that table is an error.
fn max_bytes(text: &str, target: &str) -> Result<Option<u64>, String> {
    let header = format!("[targets.{target}]");
    let mut in_table = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if line.starts_with('[') {
            in_table = line == header;
        } else if in_table
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == "max_bytes"
        {
            let v = v.trim().replace('_', "");
            return v
                .parse()
                .map(Some)
                .map_err(|_| format!("{target}: max_bytes `{v}` is not an integer"));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{ExitCode, max_bytes, size, size_verdict};

    #[test]
    fn size_verdict_accepts_the_limit() {
        assert_eq!(size_verdict(100, Some(100), false), ExitCode::SUCCESS);
    }

    #[test]
    fn size_verdict_rejects_growth_over_the_limit() {
        assert_eq!(size_verdict(101, Some(100), false), ExitCode::from(1));
    }

    #[test]
    fn size_verdict_requires_a_budget_by_default() {
        assert_eq!(size_verdict(100, None, false), ExitCode::from(2));
    }

    #[test]
    fn size_verdict_reports_growth_over_the_limit() {
        assert_eq!(size_verdict(101, Some(100), true), ExitCode::SUCCESS);
    }

    #[test]
    fn size_verdict_reports_without_a_limit() {
        assert_eq!(size_verdict(100, None, true), ExitCode::SUCCESS);
    }

    #[test]
    fn size_verdict_report_still_fails_a_broken_build() {
        let args = ["--report", "--features", "invalid-size-test-feature"].map(String::from);
        let error = size(&args).expect_err("cargo must reject the unknown feature");
        assert!(error.contains("cargo build failed"), "{error}");
    }

    const T: &str = "# comment\n[targets.a]\nmax_bytes = 1_000 # note\nother_key = 5\n\n[targets.b]\nother_key = 5\n";

    #[test]
    fn reads_only_the_named_table() {
        assert_eq!(max_bytes(T, "a"), Ok(Some(1000)));
        assert_eq!(max_bytes(T, "b"), Ok(None));
        assert_eq!(max_bytes(T, "missing"), Ok(None));
        assert!(max_bytes("[targets.a]\nmax_bytes = x\n", "a").is_err());
    }
}
