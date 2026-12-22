//! `cargo xtask capi-header-check` and `cargo xtask capi-harness` (ABI-01).
//!
//! `capi-header-check` runs cbindgen over `crates/uno-capi` and byte-compares the result
//! with `bindings/c/uno_generic.h` (exit 1 on drift, 3 if cbindgen is missing).
//! `capi-harness` builds `uno-capi` as a static library, compiles `tests/c/header_smoke.c`
//! (compile only) and `tests/c/capi_harness.c` with `$CC` (or, when it is unset, `clang` on
//! Windows and `cc`, then `clang`, elsewhere), links against the static library and runs the
//! harness.
//! `capi-readiness-gate` builds and runs `tests/c/readiness_gate.c` the same way: the
//! projection-readiness gate (ABI-02, ABI-04), the Phase 7 go/no-go.
//!
//! Exit codes: 0 pass, 1 drift or harness failure, 3 usage or tool failure.

use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

const CAPI_CRATE_DIR: &str = "crates/uno-capi";
const CAPI_CONFIG: &str = "crates/uno-capi/cbindgen.toml";
const GENERATED_HEADER: &str = "bindings/c/uno_generic.h";

/// `cargo xtask capi-header-check`: fail when the checked-in header differs from cbindgen.
pub fn header_check(root: &Path) -> Result<ExitCode, String> {
    let out_dir = root.join("target/capi-header-check");
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create {}: {e}", out_dir.display()))?;
    let generated = out_dir.join("uno_generic.h");
    let status = match Command::new("cbindgen")
        .current_dir(root)
        .arg("--config")
        .arg(CAPI_CONFIG)
        .arg("--crate")
        .arg("uno-capi")
        .arg("--output")
        .arg(&generated)
        .arg(CAPI_CRATE_DIR)
        .status()
    {
        Ok(status) => status,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("capi-header-check: cbindgen not found. Install it with:");
            eprintln!("  cargo install cbindgen --version 0.29.4 --locked");
            return Ok(ExitCode::from(3));
        }
        Err(error) => return Err(format!("cannot run cbindgen: {error}")),
    };
    if !status.success() {
        return Err(format!("cbindgen failed: {status}"));
    }

    let generated_bytes = fs::read(&generated)
        .map_err(|e| format!("cannot read {}: {e}", generated.display()))?;
    let checked_path = root.join(GENERATED_HEADER);
    let checked_bytes =
        fs::read(&checked_path).map_err(|e| format!("cannot read {}: {e}", checked_path.display()))?;
    if generated_bytes != checked_bytes {
        eprintln!("capi-header-check: DRIFT: {GENERATED_HEADER} does not match cbindgen output.");
        eprintln!("Regenerate it with:");
        eprintln!(
            "  cbindgen --config {CAPI_CONFIG} --crate uno-capi --output {GENERATED_HEADER} {CAPI_CRATE_DIR}"
        );
        return Ok(ExitCode::from(1));
    }
    println!("capi-header-check: ok");
    Ok(ExitCode::SUCCESS)
}

/// `cargo xtask capi-harness`: compile and run the C harness against the generated headers.
pub fn harness(root: &Path) -> Result<ExitCode, String> {
    build_and_run(root, "tests/c/capi_harness.c", "capi_harness", true)
}

/// `cargo xtask capi-readiness-gate`: compile and run the projection-readiness C gate.
pub fn readiness_gate(root: &Path) -> Result<ExitCode, String> {
    build_and_run(root, "tests/c/readiness_gate.c", "readiness_gate", false)
}

/// Builds the `uno-capi` static library, compiles `source` against the generated headers only
/// (`-I bindings/c`, `-std=c11 -Wall -Werror`), links it and runs the executable `exe_stem`.
fn build_and_run(
    root: &Path,
    source: &str,
    exe_stem: &str,
    header_smoke: bool,
) -> Result<ExitCode, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(&cargo)
        .current_dir(root)
        .args([
            "rustc",
            "-p",
            "uno-capi",
            "--lib",
            "--crate-type",
            "staticlib",
            "--",
            "--print",
            "native-static-libs",
        ])
        .output()
        .map_err(|e| format!("cannot run cargo rustc: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo rustc -p uno-capi failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let native_libs: Vec<String> = stderr
        .lines()
        .filter_map(|line| line.split_once("native-static-libs:").map(|(_, rest)| rest))
        .flat_map(|rest| rest.split_whitespace().map(str::to_owned))
        .filter_map(|lib| {
            // Rust prints `/defaultlib:msvcrt` for link.exe; the C driver picks its own CRT.
            if lib.starts_with('/') {
                return None;
            }
            // clang on Windows accepts `-lfoo` for `foo.lib` and resolves it through the
            // MSVC library search paths it discovers.
            if let Some(stem) = lib.strip_suffix(".lib") {
                Some(format!("-l{stem}"))
            } else {
                Some(lib)
            }
        })
        .collect();

    let static_lib = ["target/debug/libuno_capi.a", "target/debug/uno_capi.lib"]
        .iter()
        .map(|candidate| root.join(candidate))
        .find(|path| path.is_file())
        .ok_or_else(|| {
            "uno-capi static library not found under target/debug (expected libuno_capi.a or uno_capi.lib)"
                .to_owned()
        })?;

    let compiler = find_compiler()?;

    let out_dir = root.join("target/capi-harness");
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create {}: {e}", out_dir.display()))?;
    let include_dir = root.join("bindings/c");

    // Header smoke test: compile only.
    let smoke_obj = out_dir.join("header_smoke.o");
    let status = if !header_smoke {
        None
    } else {
        Some(Command::new(&compiler)
        .current_dir(root)
        .args(["-std=c11", "-Wall", "-Werror"])
        .arg("-I")
        .arg(&include_dir)
        .arg("-c")
        .arg("tests/c/header_smoke.c")
        .arg("-o")
        .arg(&smoke_obj)
        .status()
        .map_err(|e| format!("cannot run {compiler}: {e}"))?)
    };
    if let Some(status) = status
        && !status.success()
    {
        return Err(format!("header_smoke.c failed to compile: {status}"));
    }

    // Program: compile, link against the static library and run.
    let exe_name = if cfg!(windows) {
        format!("{exe_stem}.exe")
    } else {
        exe_stem.to_owned()
    };
    let exe = out_dir.join(exe_name);
    let mut compile = Command::new(&compiler);
    compile
        .current_dir(root)
        .args(["-std=c11", "-Wall", "-Werror"])
        .arg("-I")
        .arg(&include_dir)
        .arg(source)
        .arg(&static_lib)
        .args(&native_libs)
        .arg("-o")
        .arg(&exe);
    let status = compile
        .status()
        .map_err(|e| format!("cannot run {compiler}: {e}"))?;
    if !status.success() {
        return Err(format!("{source} failed to compile or link: {status}"));
    }

    let run = Command::new(&exe)
        .current_dir(root)
        .status()
        .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    match run.code() {
        Some(0) => Ok(ExitCode::SUCCESS),
        Some(code) => {
            eprintln!("{exe_stem}: exited with status {code}");
            Ok(ExitCode::from(code as u8))
        }
        None => Err(format!("{exe_stem}: terminated by signal: {run}")),
    }
}

/// The C compilers to try, in order, when `$CC` is not set. A `cc` on Windows is MinGW gcc, which
/// cannot link the MSVC-target static library, so it is never offered there.
fn compiler_candidates(windows: bool, user_profile: Option<&str>) -> Vec<String> {
    if !windows {
        return vec!["cc".to_owned(), "clang".to_owned()];
    }
    let mut candidates = vec!["clang".to_owned()];
    candidates.extend(user_profile.map(|profile| format!("{profile}\\LLVM\\LLVM\\bin\\clang.exe")));
    candidates.push(r"C:\Program Files\LLVM\bin\clang.exe".to_owned());
    candidates
}

fn find_compiler() -> Result<String, String> {
    if let Ok(cc) = std::env::var("CC")
        && !cc.trim().is_empty()
    {
        return Ok(cc);
    }
    let candidates = compiler_candidates(cfg!(windows), std::env::var("USERPROFILE").ok().as_deref());
    let runs = |candidate: &&String| {
        Command::new(candidate)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    };
    candidates.iter().find(runs).cloned().ok_or_else(|| {
        format!("no C compiler found ($CC is not set; tried {})", candidates.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::compiler_candidates;

    #[test]
    fn compiler_candidates_per_os() {
        let program_files = r"C:\Program Files\LLVM\bin\clang.exe";
        assert_eq!(
            compiler_candidates(true, Some(r"C:\Users\me")),
            ["clang", r"C:\Users\me\LLVM\LLVM\bin\clang.exe", program_files]
        );
        assert_eq!(compiler_candidates(true, None), ["clang", program_files]);
        assert_eq!(compiler_candidates(false, Some("/home/me")), ["cc", "clang"]);
    }
}
