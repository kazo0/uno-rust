//! Exercise the real desktop command line, including systems without a window host.
#![cfg(any(windows, target_os = "linux", target_os = "macos"))]

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_catalog");

#[cfg(not(windows))]
#[test]
fn without_a_window_host_the_program_explains_how_to_run() {
    let output = Command::new(BIN).output().expect("run catalog");
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains("there is no window host for this system yet; use --headless"), "{error}");
}

#[test]
fn headless_writes_a_png() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("catalog-{}.png", std::process::id()));
    let output = Command::new(BIN)
        .arg("--headless")
        .arg(&path)
        .output()
        .expect("run catalog");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let bytes = std::fs::read(&path).expect("read capture");
    std::fs::remove_file(path).expect("remove capture");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}
