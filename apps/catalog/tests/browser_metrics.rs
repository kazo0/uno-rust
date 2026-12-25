//! 10-04-3: the Desktop side of the browser typography comparison.
//!
//! The committed font set the browser package ships (`uno_host_wasm::assets::COMMITTED`) is the
//! headless host's set plus the Fluent symbols font, read here from the repository. Every face is
//! verified against its committed SHA-256, a missing or corrupt face is rejected, and the shared
//! corpus export (`uno_host_wasm::corpus::export`, the same code the diagnostic browser build
//! runs), over the headless host's committed fonts and package root, writes the SHA-tagged
//! Desktop metrics the `input-fonts --case fonts` scenario compares
//! against: `target/wasm/evidence/input-fonts/desktop-metrics.json`. The export carries the source
//! digest of the tree it was made from, and the scenario accepts it only for a package of that tree.

use std::path::PathBuf;
use std::sync::Arc;

use uno_gfx::FontProvider;
use uno_gfx_skia::SkiaFontProvider;
use uno_host_wasm::{assets, corpus};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed() -> Vec<(&'static str, Vec<u8>)> {
    assets::COMMITTED
        .iter()
        .map(|face| (face.path, std::fs::read(repo().join(face.source)).unwrap_or_else(|e| panic!("{}: {e}", face.source))))
        .collect()
}

fn refs<'a>(faces: &'a [(&'static str, Vec<u8>)]) -> Vec<(&'static str, &'a [u8])> {
    faces.iter().map(|(path, bytes)| (*path, bytes.as_slice())).collect()
}

fn hex(digest: [u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sha256_matches_known_vectors() {
    assert_eq!(hex(assets::sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(hex(assets::sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(hex(assets::sha256(long)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
}

#[test]
fn the_committed_set_is_complete_and_any_missing_or_corrupt_face_is_rejected() {
    let faces = committed();
    assert_eq!(faces.len(), 8, "Open Sans, six SPIKE-05 faces and the Fluent symbols font");
    let all = refs(&faces);
    assert_eq!(assets::verify(&all), Ok(()));
    for index in 0..all.len() {
        let mut missing = all.clone();
        let (path, _) = missing.remove(index);
        let error = assets::verify(&missing).expect_err(path);
        assert!(error.contains(path), "{error}");
    }
    let mut corrupt = faces[3].1.clone();
    let middle = corrupt.len() / 2;
    corrupt[middle] ^= 1;
    let mut damaged = all.clone();
    damaged[3].1 = &corrupt;
    assert!(assets::verify(&damaged).expect_err("corrupt").contains(faces[3].0));
    let mut empty = all.clone();
    empty[0].1 = &[];
    assert!(assets::verify(&empty).is_err(), "an empty face is rejected");
}

#[test]
fn desktop_metrics_export() {
    let faces = committed();
    let all = refs(&faces);
    let provider: Arc<dyn FontProvider> = Arc::new(SkiaFontProvider::load_default().expect("Skia"));
    // The Desktop hosts' own font environment: the headless host's committed fonts and its package
    // root (which serves the Fluent symbols font the fallback chain tries first).
    uno_host_headless::install_committed_fonts().expect("committed fonts");
    uno_host_headless::install_package_loader(&uno_host_headless::default_package_root()).expect("package root");
    let json = uno_text::with_font_source(|source| corpus::export(&provider, &all, source)).expect("font source");
    let value: serde_json::Value = serde_json::from_str(&json).expect("the export is JSON");
    assert_eq!(value["shaping"].as_array().map(Vec::len), Some(40), "every SPIKE-05 shaping case");
    assert_eq!(value["layout"].as_array().map(Vec::len), Some(80), "every corpus case at both layout widths");
    let fonts: Vec<&str> = value["fonts"].as_array().expect("fonts").iter().map(|f| f["sha256"].as_str().expect("sha")).collect();
    let committed: Vec<&str> = assets::COMMITTED.iter().map(|f| f.sha256).collect();
    assert_eq!(fonts, committed, "the export names the exact committed bytes");
    // The cross-backend advance baseline (10-01 finding): Skia's advances for Open Sans 32 "Uno"
    // are the linear design advances on every backend.
    assert_eq!(value["skia"][0]["advances"], serde_json::json!([23.328125, 19.625, 19.25]));
    assert!(value["symbols"].as_array().is_some_and(|s| !s.is_empty() && s.iter().all(|g| g["glyph"].as_u64() != Some(0))));

    let revision = std::process::Command::new("git").arg("rev-parse").arg("HEAD").current_dir(repo()).output().expect("git");
    let revision = String::from_utf8_lossy(&revision.stdout).trim().to_owned();
    // Empty without PowerShell: this test still passes, and the browser scenario refuses the export.
    let digest = std::process::Command::new("pwsh")
        .args(["-NoProfile", "-File", "tools/wasm/build.ps1", "-Mode", "Digest"])
        .current_dir(repo())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default();
    // `metrics` stays last: the scenario hashes the text after its key.
    let tagged = format!(
        "{{\"revision\":\"{revision}\",\"source_digest\":\"{digest}\",\"metrics_sha256\":\"{}\",\"metrics\":{json}}}",
        hex(assets::sha256(json.as_bytes()))
    );
    let dir = repo().join("target/wasm/evidence/input-fonts");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    std::fs::write(dir.join("desktop-metrics.json"), tagged).expect("write desktop metrics");
}
