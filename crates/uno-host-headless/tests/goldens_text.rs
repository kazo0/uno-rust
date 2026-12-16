//! Text golden scene tests (APP-04, D-14, REND-03): renders the `text-basic` scene at 100% and
//! 150% through the real headless host and writes
//! `target/golden-candidates/text-basic-{100,150}.png`, which `cargo xtask image-diff --all`
//! compares with the Uno goldens captured by `tools/oracles/uno-capture`
//! (`tests/golden/text-basic-{100,150}.png`).

mod support;

#[test]
fn golden_text_basic() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "text-basic",
            scale,
            support::build_text_basic,
            (320.0, 240.0),
        )
        .expect("render text-basic");
        assert!(path.is_file(), "candidate {} exists", path.display());
        let expected_width = (320.0 * scale).round() as u32;
        let expected_height = (240.0 * scale).round() as u32;
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!((width, height), (expected_width, expected_height));

        // T-03-37: the headless host installed the committed collection (D-08) and the golden
        // sidecar records only committed font files, never a machine-installed font.
        assert!(
            uno_text::has_font_source(),
            "the headless host installs a font source on the UI thread"
        );
        let percent = (scale * 100.0).round() as u32;
        let sidecar_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(format!("tests/golden/text-basic-{percent}.json"));
        let sidecar = std::fs::read_to_string(&sidecar_path)
            .unwrap_or_else(|error| panic!("{}: {error}", sidecar_path.display()));
        let mut font_files = 0usize;
        for line in sidecar.lines() {
            if let Some(rest) = line.trim().strip_prefix("\"file\":") {
                assert!(
                    rest.contains("\"spikes/"),
                    "golden font is a committed file (D-08): {line}"
                );
                font_files += 1;
            }
        }
        assert_eq!(font_files, 7, "the sidecar records the committed font set");
    }
}
