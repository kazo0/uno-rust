//! Shadows, color filters and effect-node fusion through the Skia C API (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IColorFilter.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IEffectFilter.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/EffectNode.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaEffectFuser.cs

use uno_gfx::{DrawingFactory, EffectNode, Geometry, RectF, IDENTITY_3X2};
use uno_gfx_skia::SkiaDrawingFactory;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

fn rect_geometry(factory: &SkiaDrawingFactory, r: RectF) -> std::sync::Arc<dyn Geometry> {
    let mut builder = factory
        .geometry_factory()
        .create_primitive_geometry_builder()
        .expect("primitive builder");
    builder.add_rectangle(r);
    builder.build()
}

/// 4x5 row-major grayscale color matrix (Rec.709 luma weights), Skia order.
const GRAYSCALE: [f32; 20] = [
    0.2126, 0.7152, 0.0722, 0.0, 0.0, //
    0.2126, 0.7152, 0.0722, 0.0, 0.0, //
    0.2126, 0.7152, 0.0722, 0.0, 0.0, //
    0.0, 0.0, 0.0, 1.0, 0.0,
];

#[test]
fn tint_filter_paints_the_tint_color() {
    let factory = factory();
    let filter = factory
        .create_tint_color_filter(0xFF33_66CC)
        .expect("tint filter");
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.save_layer_color_filter(filter.as_ref());
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFFF_FFFF);
        session.restore();
    }
    let p = pixel(&target.read_pixels(), 16, 8, 8);
    // The software target reads back RGBA8 unpremultiplied: tint #FF3366CC is [33, 66, CC, FF].
    assert!((p[0] as i32 - 0x33).abs() <= 1, "red channel {p:?}");
    assert!((p[1] as i32 - 0x66).abs() <= 1, "green channel {p:?}");
    assert!((p[2] as i32 - 0xCC).abs() <= 1, "blue channel {p:?}");
    assert_eq!(p[3], 255, "alpha channel");
}

#[test]
fn color_matrix_filter_grayscales_red() {
    let factory = factory();
    let filter = factory
        .create_color_matrix_color_filter(&GRAYSCALE)
        .expect("color matrix filter");
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.save_layer_color_filter(filter.as_ref());
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFFF_0000);
        session.restore();
    }
    let p = pixel(&target.read_pixels(), 16, 8, 8);
    assert_eq!(p[3], 255, "alpha stays opaque");
    assert!(p[0] > 0, "grayscale of pure red is not black: {p:?}");
    assert_eq!(p[0], p[1], "R == G");
    assert_eq!(p[1], p[2], "G == B");
}

#[test]
fn shadow_puts_alpha_outside_source_rect_on_offset_side() {
    let factory = factory();
    let silhouette = rect_geometry(&factory, rect(8.0, 8.0, 8.0, 8.0));
    let mut target = factory.create_software_target(48, 48).expect("target");
    {
        let session = target.session();
        // The composition layer applies the shadow offset as a canvas translate before DrawShadow.
        session.save();
        session.translate(2.0, 2.0);
        session.draw_shadow(silhouette.as_ref(), 0xFF00_0000, 4.0, 4.0, false);
        session.restore();
    }
    let pixels = target.read_pixels();
    let alpha = |x: usize, y: usize| pixel(&pixels, 48, x, y)[3];

    // Outside the source rect (x 8..16) on the offset side (right), the blur puts non-zero alpha.
    assert!(alpha(17, 12) > 0, "non-zero alpha just outside the source rect on the offset side");
    // The offset side carries more alpha than the opposite side at equal distance from the rect.
    assert!(
        alpha(17, 12) > alpha(6, 12),
        "offset side alpha {} exceeds opposite side {}",
        alpha(17, 12),
        alpha(6, 12)
    );
    // The shadow reaches further past the source rect on the offset side than on the opposite side.
    let leftmost = (0..48).find(|&x| alpha(x, 12) > 0).unwrap_or(0);
    let rightmost = (0..48).rev().find(|&x| alpha(x, 12) > 0).unwrap_or(0);
    assert!(
        rightmost - 16 > 8 - leftmost,
        "offset-side extent {} > opposite-side extent {}",
        rightmost - 16,
        8 - leftmost
    );
}

#[test]
fn null_effect_pre_m88_sksl_effects_return_none() {
    let factory = factory();
    let bounds = rect(0.0, 0.0, 16.0, 16.0);
    let source = || Box::new(EffectNode::SourceInput);

    // SPIKE-01 finding 4: Uno's pre-m88 SkSL for these four effects fails to compile on Skia
    // m158/m159, so CreateEffectFilter returns null (Uno paints nothing / falls back to plain draw).
    let nodes = [
        EffectNode::Contrast {
            source: source(),
            contrast: 0.8,
            clamp: true,
        },
        EffectNode::LinearTransfer {
            source: source(),
            offsets: [0.0; 4],
            slopes: [1.0; 4],
            disable: [false; 4],
            clamp: true,
        },
        EffectNode::GammaTransfer {
            source: source(),
            amplitudes: [1.0; 4],
            exponents: [1.0; 4],
            offsets: [0.0; 4],
            disable: [false; 4],
            clamp: true,
        },
        EffectNode::CrossFade {
            source_a: source(),
            source_b: source(),
            weight: 0.5,
        },
    ];
    for node in &nodes {
        assert!(
            factory.create_effect_filter(node, &bounds).is_none(),
            "{:?} must return None on m159 like Uno",
            std::mem::discriminant(node)
        );
    }

    // Drawing with the null effect equals drawing without it: the fallback path draws the same
    // pixels as a plain draw.
    let mut without = factory.create_software_target(16, 16).expect("target");
    without
        .session()
        .draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFE8_1123);
    let mut fallback = factory.create_software_target(16, 16).expect("target");
    if let Some(effect) = factory.create_effect_filter(&nodes[0], &bounds) {
        fallback.session().save_layer_effect(effect.as_ref());
        fallback
            .session()
            .draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFE8_1123);
        fallback.session().restore();
    } else {
        fallback
            .session()
            .draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFE8_1123);
    }
    assert_eq!(without.read_pixels(), fallback.read_pixels());
}

#[test]
fn a_failed_effect_says_why() {
    let factory = factory();
    let bounds = rect(0.0, 0.0, 16.0, 16.0);
    let reason = |node: &EffectNode| factory.try_create_effect_filter(node, &bounds).err();
    let contrast = EffectNode::Contrast {
        source: Box::new(EffectNode::SourceInput),
        contrast: 0.8,
        clamp: true,
    };
    // The message of Skia names the line of the program.
    let message = reason(&contrast).expect("the program does not compile");
    assert!(message.contains("error: "), "{message:?}");
    let message = reason(&EffectNode::SourceInput).expect("nothing to apply");
    assert!(message.contains("bare backdrop source"), "{message:?}");
}

#[test]
fn save_layer_effect_applies_a_color_matrix_effect() {
    let factory = factory();
    let tree = EffectNode::ColorMatrix {
        source: Box::new(EffectNode::SourceInput),
        matrix: GRAYSCALE,
    };
    let bounds = rect(0.0, 0.0, 16.0, 16.0);
    let effect = factory
        .create_effect_filter(&tree, &bounds)
        .expect("a color matrix over SourceInput fuses on m159");
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.save_layer_effect(effect.as_ref());
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFFF_0000);
        session.restore();
    }
    let p = pixel(&target.read_pixels(), 16, 8, 8);
    assert_eq!(p[3], 255, "alpha stays opaque");
    assert_eq!(p[0], p[1], "R == G");
    assert_eq!(p[1], p[2], "G == B");
}

#[test]
fn save_layer_mask_composites_destination_in() {
    let factory = factory();
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFFF_FFFF);
        // SaveLayerMask uses DstIn: the destination (white backdrop) survives only where the
        // layer's alpha is present, and keeps the destination's colour.
        session.save_layer_mask();
        session.draw_rect_color(&rect(0.0, 0.0, 8.0, 16.0), 0xFFFF_0000);
        session.restore();
    }
    let pixels = target.read_pixels();
    assert_eq!(pixel(&pixels, 16, 4, 8), [255, 255, 255, 255], "destination kept where the layer is opaque");
    assert_eq!(pixel(&pixels, 16, 12, 8), [0, 0, 0, 0], "destination dropped where the layer is transparent");
}

#[test]
fn drop_shadow_filter_offsets_the_layer_content() {
    let factory = factory();
    let filter = factory
        .create_drop_shadow_filter(2.0, 2.0, 1.0, 1.0, 0xFF00_0000)
        .expect("drop shadow filter");
    let mut target = factory.create_software_target(32, 32).expect("target");
    {
        let session = target.session();
        session.save_layer_effect(filter.as_ref());
        session.draw_rect_color(&rect(4.0, 4.0, 8.0, 8.0), 0xFFFF_FFFF);
        session.restore();
    }
    let pixels = target.read_pixels();
    let shadow = pixel(&pixels, 32, 8, 8);
    assert!(shadow[3] > 200, "shadow lands offset from the source rect: {shadow:?}");
    assert!(shadow[0] < 32 && shadow[1] < 32 && shadow[2] < 32, "shadow is tinted dark: {shadow:?}");
    assert_eq!(pixel(&pixels, 32, 2, 2), [0, 0, 0, 0], "no shadow reaches the original corner");
    assert!(pixel(&pixels, 32, 4, 4)[3] < 16, "no opaque source content at the original corner");
    assert!(pixel(&pixels, 32, 6, 6)[3] > 100, "shadow starts at the offset corner");
}

#[test]
fn transform_node_identity_and_source_input_are_handled() {
    let factory = factory();
    let bounds = rect(0.0, 0.0, 16.0, 16.0);
    // A bare SourceInput has no operation applied: Uno returns null.
    assert!(factory.create_effect_filter(&EffectNode::SourceInput, &bounds).is_none());
    // Transform2D over SourceInput fuses.
    let tree = EffectNode::Transform2D {
        source: Box::new(EffectNode::SourceInput),
        matrix: IDENTITY_3X2,
    };
    assert!(factory.create_effect_filter(&tree, &bounds).is_some());
}
