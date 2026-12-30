//! Commit and replay: a visual tree becomes a `Send` snapshot that replays to pixels.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Compositor.cs

use uno_composition::frame_snapshot::replay;
use uno_composition::{Compositor, FrameSnapshot};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn assert_send<T: Send>() {}

#[test]
fn snapshot_is_send() {
    assert_send::<FrameSnapshot>();
}

#[test]
fn sprite_visual_commits_and_replays() {
    let factory = factory();
    let compositor = Compositor::new();

    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);

    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");

    let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
    let mut target = factory.create_software_target(32, 32).expect("target");
    replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert_eq!(pixels.len(), 32 * 32 * 4);
    assert_eq!(
        pixel(&pixels, 32, 6, 6),
        [0, 0, 255, 255],
        "the sprite at offset (4,4) size (8,8) is blue at (6,6)"
    );
    assert_eq!(
        pixel(&pixels, 32, 2, 2),
        [0, 0, 0, 0],
        "outside the sprite is transparent"
    );

    assert_eq!(
        compositor.recorded_visual_count(),
        1,
        "the first commit records the sprite"
    );
    let _second = compositor.commit(&root, &factory, (32, 32), 1.0);
    assert_eq!(
        compositor.recorded_visual_count(),
        1,
        "a second commit without changes re-records zero visuals"
    );
}

#[test]
fn deep_visual_tree_commits_and_releases_without_stack_overflow() {
    // T-03-16: iterative traversal in commit and iterative release in Owner::drain_owned.
    let handle = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let factory = factory();
            let compositor = Compositor::new();
            let root = compositor.create_container_visual();
            let mut current = root.clone();
            for _ in 0..10_000 {
                let child = compositor.create_container_visual();
                current.children().insert_at_top(&child).expect("insert");
                current = child;
            }
            let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
            let items = snapshot.items.len();
            drop(snapshot);
            drop(current);
            drop(root);
            items
        })
        .expect("spawn the deep-tree thread");
    assert_eq!(handle.join().expect("deep tree panicked"), 20_002);
}
