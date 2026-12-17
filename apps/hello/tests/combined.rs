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

/// Criterion 3 (headless): recoloring the shared brush repaints its two owners by re-recording
/// only them, with no layout pass and unchanged element/visual identities; the pixels change
/// only inside the owners' bounds and show the new color.
#[test]
fn recolor_no_rebuild() {
    use uno_element::{UIElement, composition_target};

    let (width, height) = scene::WINDOW;
    let mut host = uno_host_headless::HeadlessHost::new(width, height, 1.0).expect("host");
    let (root, shared) = scene::combined_scene();
    host.set_content(root.clone()).expect("content");
    host.run_until_idle().expect("settle");
    let before = host.pixels();
    let elements: Vec<_> = std::iter::once(root.clone()).chain(shared.owners.iter().cloned()).collect();
    let visuals: Vec<_> = elements.iter().map(|e| UIElement::visual(e)).collect();
    let sizes: Vec<_> = elements.iter().map(|e| UIElement::render_size(e)).collect();

    shared.recolor(scene::RECOLOR);
    assert!(
        composition_target::layout_is_clean(host.content_root()),
        "a brush colour change does not invalidate layout"
    );
    host.run_until_idle().expect("recolor frame");
    assert_eq!(host.content_root().recorded_element_count(), 2, "exactly the two owners re-record");
    for (index, element) in elements.iter().enumerate() {
        assert!(UIElement::visual(element).same_object(&visuals[index]), "element {index} keeps its visual");
        assert_eq!(UIElement::render_size(element), sizes[index], "element {index} is not re-arranged");
    }

    let after = host.pixels();
    let width = width as usize;
    let inside = |x: usize, y: usize| {
        scene::OWNER_BOUNDS
            .iter()
            .any(|&(left, top, w, h)| (x as f64) >= left && (x as f64) < left + w && (y as f64) >= top && (y as f64) < top + h)
    };
    let mut changed = 0;
    for (index, (a, b)) in before.as_chunks::<4>().0.iter().zip(after.as_chunks::<4>().0).enumerate() {
        let (x, y) = (index % width, index / width);
        if a != b {
            assert!(inside(x, y), "pixel ({x}, {y}) changed outside the owners");
            changed += 1;
        }
    }
    assert_eq!(changed, 2 * 80 * 40, "every owner pixel changed");
    let [r, g, b] = [(scene::RECOLOR >> 16) as u8, (scene::RECOLOR >> 8) as u8, scene::RECOLOR as u8];
    let centre = (196 * width + 160) * 4;
    assert_eq!(&after[centre..centre + 4], &[r, g, b, 255], "owner shows the new color");
}
