//! `IEffectFilter` and the neutral `EffectNode` graph the factory fuses into it (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IEffectFilter.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/EffectNode.cs
//!
//! The node set covers the effects this phase's scope needs (colour matrix, blur, modulate,
//! luminance-to-alpha, transform, blend (the acrylic material's luminosity/colour blends) and the
//! four pre-m88 SkSL effects Uno still carries). Texture inputs, composite/alpha-mask/arithmetic/
//! lighting/noise nodes arrive with the composition brush plans; every node declared here is
//! handled by the Skia fuser.

use std::any::Any;

use crate::drawing_enums::BlendMode;
use crate::drawing_session::{Color, Matrix3x2};

/// Opaque, backend-owned handle to a realized effect graph.
pub trait EffectFilter: Any {
    fn as_any(&self) -> &dyn Any;
}

/// A neutral, closed effect-graph node (Uno's `EffectNode` records, flattened to an enum).
#[derive(Clone, Debug, PartialEq)]
pub enum EffectNode {
    /// The effect's deferred input — the pixels the applying verb supplies (implicit null input).
    SourceInput,
    /// A solid colour source filling the effect bounds (D2D `ColorSourceEffect`).
    ColorInput(Color),
    /// A per-pixel colour transform: 4x5 row-major, Skia-order colour matrix.
    ColorMatrix {
        source: Box<EffectNode>,
        matrix: [f32; 20],
    },
    /// Per-channel multiply of `source` by `color` (D2D `TintEffect`).
    Modulate { source: Box<EffectNode>, color: Color },
    /// Replaces each pixel's alpha with its luminance.
    LuminanceToAlpha { source: Box<EffectNode> },
    /// Gaussian blur of `source`; `clamp_edge` = D2D `BorderMode.Hard`.
    Blur {
        source: Box<EffectNode>,
        sigma: f32,
        clamp_edge: bool,
    },
    /// D2D `ContrastEffect` — a non-matrix per-pixel curve realized by an SkSL shader.
    Contrast {
        source: Box<EffectNode>,
        contrast: f32,
        clamp: bool,
    },
    /// D2D `LinearTransferEffect` — per-channel `offset + value * slope` (R,G,B,A order).
    LinearTransfer {
        source: Box<EffectNode>,
        offsets: [f32; 4],
        slopes: [f32; 4],
        disable: [bool; 4],
        clamp: bool,
    },
    /// D2D `GammaTransferEffect` — per-channel `amplitude * value^exponent + offset`.
    GammaTransfer {
        source: Box<EffectNode>,
        amplitudes: [f32; 4],
        exponents: [f32; 4],
        offsets: [f32; 4],
        disable: [bool; 4],
        clamp: bool,
    },
    /// D2D `Transform2DEffect` — a 2D affine transform of the source.
    Transform2D {
        source: Box<EffectNode>,
        matrix: Matrix3x2,
    },
    /// Two inputs combined with a blend `mode` (D2D `BlendEffect`). The acrylic luminosity/colour
    /// non-separable blends are this node.
    Blend {
        background: Box<EffectNode>,
        foreground: Box<EffectNode>,
        mode: BlendMode,
    },
    /// D2D `CrossFadeEffect` — linear blend of two sources by `weight` (0 = A, 1 = B).
    CrossFade {
        source_a: Box<EffectNode>,
        source_b: Box<EffectNode>,
        weight: f32,
    },
    /// An effect the parser does not translate to a neutral node; a backend renders `source`
    /// unmodified (or fails when there is none).
    Unsupported {
        effect_name: String,
        source: Option<Box<EffectNode>>,
    },
}
