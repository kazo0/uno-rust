//! Transforms/clips golden scene tests (APP-04, D-14, LAYT-06, LAYT-10): renders the
//! `transforms-clips` scene at 100% and 150% through the real headless host and writes
//! `target/golden-candidates/transforms-clips-{100,150}.png`, which `cargo xtask image-diff
//! --all` compares with the Uno goldens captured by `tools/oracles/uno-capture`
//! (`tests/golden/transforms-clips-{100,150}.png`).

mod support;

#[test]
fn golden_transforms_clips() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "transforms-clips",
            scale,
            support::build_transforms_clips,
            (260.0, 180.0),
        )
        .expect("render transforms-clips");
        assert!(path.is_file(), "candidate {} exists", path.display());
        let expected_width = (260.0 * scale).round() as u32;
        let expected_height = (180.0 * scale).round() as u32;
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!((width, height), (expected_width, expected_height));
    }
}
