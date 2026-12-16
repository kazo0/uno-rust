//! Determinism tests (APP-04, criterion 4, D-07): the headless host drives a fake clock and
//! replays on the pumping thread, so rendering the same scene twice in two fresh hosts yields
//! byte-identical PNG bytes.

mod support;

use uno_host_headless::HeadlessHost;

fn render_png(scale: f32) -> Vec<u8> {
    let mut host = HeadlessHost::new(200.0, 120.0, scale).expect("headless host");
    host.set_content(support::build_border_basic())
        .expect("set content");
    host.run_until_idle().expect("scene becomes idle");
    let path = std::env::temp_dir().join(format!(
        "uno-headless-deterministic-{}-{}.png",
        std::process::id(),
        (scale * 100.0) as u32
    ));
    host.write_png(&path).expect("write png");
    let bytes = std::fs::read(&path).expect("read png");
    let _ = std::fs::remove_file(&path);
    bytes
}

#[test]
fn border_basic_renders_byte_identical_pngs_in_fresh_hosts() {
    for scale in [1.0_f32, 1.5] {
        let first = render_png(scale);
        let second = render_png(scale);
        assert!(
            first.starts_with(b"\x89PNG\r\n\x1a\n"),
            "scale {scale}: PNG header"
        );
        assert_eq!(
            first.len(),
            second.len(),
            "scale {scale}: PNG lengths differ between fresh hosts"
        );
        assert_eq!(
            first, second,
            "scale {scale}: PNG bytes differ between fresh hosts"
        );
    }
}
