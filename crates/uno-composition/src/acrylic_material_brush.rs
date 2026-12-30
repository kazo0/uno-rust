//! `AcrylicMaterialBrush`: the acrylic material drawn directly on the neutral drawing seam rather
//! than as a WinUI composition-effect graph (Uno-internal, not public API).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/AcrylicMaterialBrush.skia.cs
//!
//! The translucent look is a backdrop effect — blur, then a luminosity blend with the luminosity
//! colour, then a colour blend with the tint — expressed as a neutral `EffectNode` tree and applied
//! with `DrawingSession::draw_effect_backdrop`; a tiled noise texture is drawn on top. The opaque
//! short-circuit skips the backdrop and draws tint + noise.
//!
//! Uno hands the brush an already decoded noise `IImage`; here the brush receives the encoded
//! asset and decodes it on first paint with the painting factory's codec (the drawing factory is
//! only reachable at paint time), keeping the decoded image for later paints. Uno caches the fused
//! filter per bounds/scale/device; this port fuses it per paint.
// ponytail: the filter is rebuilt every paint; cache it per bounds if acrylic shows in a profile.

use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{BlendMode, DrawingFactory, DrawingSession, EdgeExtend, EffectNode, Image, RectF};

use crate::composition_brush::{BrushData, CompositionBrush};
use crate::composition_object::{CompositionKind, CompositionObject, KindData};

/// The material's inputs (Uno's `AcrylicMaterialBrush` object-initializer properties).
#[derive(Clone, Copy, Debug)]
pub struct AcrylicMaterial {
    pub blur_sigma: f32,
    pub is_opaque: bool,
    /// `#AARRGGBB`.
    pub luminosity_color: u32,
    /// `#AARRGGBB`.
    pub tint_color: u32,
    pub noise_opacity: f32,
    /// The encoded noise texture (PNG), tiled 1:1 over the painted bounds.
    pub noise_asset: &'static [u8],
}

pub(crate) struct AcrylicMaterialData {
    pub(crate) material: AcrylicMaterial,
    noise_image: Option<Arc<dyn Image>>,
    noise_decode_failed: bool,
}

/// The acrylic material brush.
#[derive(Clone)]
pub struct AcrylicMaterialBrush {
    pub(crate) brush: CompositionBrush,
}

impl AcrylicMaterialBrush {
    pub fn new(material: AcrylicMaterial) -> Self {
        Self {
            brush: CompositionBrush::from_object(CompositionObject::new(
                CompositionKind::AcrylicMaterialBrush,
                KindData::Brush(BrushData::AcrylicMaterial(AcrylicMaterialData {
                    material,
                    noise_image: None,
                    noise_decode_failed: false,
                })),
            )),
        }
    }

    /// Wraps an existing composition object when it is an acrylic material brush.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::AcrylicMaterialBrush).then(|| Self {
            brush: CompositionBrush::from_object(object.clone()),
        })
    }

    pub fn as_brush(&self) -> CompositionBrush {
        self.brush.clone()
    }

    pub fn material(&self) -> AcrylicMaterial {
        self.brush.with_data(|data| match data {
            BrushData::AcrylicMaterial(acrylic) => acrylic.material,
            _ => unreachable!("an AcrylicMaterialBrush holds acrylic material data"),
        })
    }
}

/// `Color.FromArgb((byte)(color.A * opacity), R, G, B)`.
fn with_opacity(color: u32, opacity: f32) -> u32 {
    let alpha = ((color >> 24) as f32 * opacity) as u8;
    (u32::from(alpha) << 24) | (color & 0x00FF_FFFF)
}

/// The decoded noise image, decoding the asset on first use.
fn resolve_noise(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
) -> Option<Arc<dyn Image>> {
    let mut data = brush_object.data.borrow_mut();
    let KindData::Brush(BrushData::AcrylicMaterial(acrylic)) = &mut *data else {
        return None;
    };
    if acrylic.noise_image.is_none() && !acrylic.noise_decode_failed {
        match factory
            .create_image_decoder()
            .decode(acrylic.material.noise_asset)
            .and_then(|frames| frames.first_picture())
        {
            Ok(image) => acrylic.noise_image = Some(image),
            Err(_) => acrylic.noise_decode_failed = true,
        }
    }
    acrylic.noise_image.clone()
}

/// `AcrylicMaterialBrush.TryPaint`.
pub(crate) fn paint_acrylic(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    bounds: RectF,
    opacity: f32,
) -> bool {
    let material = {
        let data = brush_object.data.borrow();
        let KindData::Brush(BrushData::AcrylicMaterial(acrylic)) = &*data else {
            return false;
        };
        acrylic.material
    };

    if material.is_opaque {
        // Opaque tint: no backdrop blur or luminosity needed — just solid tint + noise.
        let tint = if opacity < 1.0 {
            with_opacity(material.tint_color, opacity)
        } else {
            material.tint_color
        };
        session.draw_rect_color(&bounds, tint);
    } else {
        // Backdrop -> Gaussian blur -> luminosity blend (with the luminosity colour) -> colour
        // blend (with the tint), as a neutral effect tree.
        let tree = EffectNode::Blend {
            background: Box::new(EffectNode::Blend {
                background: Box::new(EffectNode::Blur {
                    source: Box::new(EffectNode::SourceInput),
                    sigma: material.blur_sigma,
                    clamp_edge: true,
                }),
                foreground: Box::new(EffectNode::ColorInput(material.luminosity_color)),
                mode: BlendMode::Luminosity,
            }),
            foreground: Box::new(EffectNode::ColorInput(material.tint_color)),
            mode: BlendMode::Color,
        };
        if let Some(filter) = factory.create_effect_filter(&tree, &bounds) {
            session.draw_effect_backdrop(filter.as_ref(), opacity);
        }
    }

    draw_noise(
        brush_object,
        factory,
        session,
        opacity,
        bounds,
        material.noise_opacity,
    );
    true
}

fn draw_noise(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    opacity: f32,
    bounds: RectF,
    noise_opacity: f32,
) {
    let Some(noise) = resolve_noise(brush_object, factory) else {
        return;
    };
    if noise.width() == 0 || noise.height() == 0 {
        return;
    }
    let effective_opacity = noise_opacity * opacity;
    if effective_opacity <= 0.0 {
        return;
    }
    // The grain repeats at 1:1, so it lands on texel centres and stays crisp; drawing it scaled to
    // the bounds would filter it into mush.
    session.draw_image_tiled(
        noise.as_ref(),
        bounds,
        EdgeExtend::Wrap,
        EdgeExtend::Wrap,
        effective_opacity,
    );
}
