//! Border golden scene tests (APP-04, D-14): renders the `border-basic` scene at 100% and 150%
//! through the real headless host and writes `target/golden-candidates/border-basic-{100,150}.png`,
//! which `cargo xtask image-diff --all` compares with the Uno goldens captured by
//! `tools/oracles/uno-capture` (`tests/golden/border-basic-{100,150}.png`).

mod support;

#[test]
fn border_basic_golden_candidates_render_at_100_and_150_percent() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "border-basic",
            scale,
            support::build_border_basic,
            (200.0, 120.0),
        )
        .expect("render border-basic");
        assert!(path.is_file(), "candidate {} exists", path.display());
        let expected_width = (200.0 * scale).round() as u32;
        let expected_height = (120.0 * scale).round() as u32;
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        // The PNG IHDR carries the dimensions at bytes 16..24 (big-endian).
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!((width, height), (expected_width, expected_height));
    }
}
