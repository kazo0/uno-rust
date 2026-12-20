//! Brushes golden scene tests (APP-04, D-14, LAYT-08, CTRL-03): renders the `brushes-basic`
//! and `acrylic-basic` scenes at 100% and 150% through the real headless host and writes
//! `target/golden-candidates/<scene>-{100,150}.png`, which `cargo xtask image-diff --all`
//! compares with the Uno goldens captured by `tools/oracles/uno-capture`
//! (`tests/golden/<scene>-{100,150}.png`).

mod support;

#[test]
fn golden_brushes_basic() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "brushes-basic",
            scale,
            support::build_brushes_basic,
            (260.0, 180.0),
        )
        .expect("render brushes-basic");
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

/// The `acrylic-basic` scene (plan 08-25, CTRL-03): AcrylicBrush over coloured stripes at 100%
/// and 150%, compared with `tests/golden/acrylic-basic-{100,150}.png` from `AcrylicScene.cs`.
#[test]
fn golden_acrylic_basic() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "acrylic-basic",
            scale,
            support::build_acrylic_basic,
            (220.0, 120.0),
        )
        .expect("render acrylic-basic");
        assert!(path.is_file(), "candidate {} exists", path.display());
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!(
            (width, height),
            (
                (220.0 * scale).round() as u32,
                (120.0 * scale).round() as u32
            )
        );
    }
}
