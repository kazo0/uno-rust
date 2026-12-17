//! The combined criterion-3 scene (plan 03-23, APP-04): golden candidates through the headless
//! host, compared with the Uno goldens `tests/golden/combined-basic-{100,150}.png` by
//! `cargo xtask image-diff --all`.

#[path = "../src/scene.rs"]
#[allow(dead_code)]
mod scene;

#[test]
fn golden_combined_basic() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene("combined-basic", scale, || scene::combined_scene().0, scene::WINDOW)
            .expect("render combined-basic");
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!((width, height), ((320.0 * scale).round() as u32, (240.0 * scale).round() as u32));
    }
}
