//! `Microsoft.UI.Xaml.Media.AcrylicBrush`: a semi-transparent material brush (backdrop blur,
//! luminosity and tint blends, noise), a `XamlCompositionBrushBase` subclass (CTRL-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Materials/Acrylic/AcrylicBrush.cpp
//!   winui@14364e6c src/controls/dev/Materials/Acrylic/AcrylicBrush.idl
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/AcrylicBrush/AcrylicBrush.cs
//! Implements: Microsoft.UI.Xaml.Media.AcrylicBrush
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_AcrylicBrush.cs
//!
//! The tint and luminosity colours (`GetEffectiveTintColor`, `GetTintOpacityModifier`,
//! `GetEffectiveLuminosityColor`, `GetLuminosityColor`) are the same math in WinUI and Uno; the
//! arithmetic follows Uno's C# exactly (single-precision `/ 255.0f`, truncating byte casts and
//! `Math.Round`'s ties-to-even), since Uno's Skia head is the pixel reference. Rendering is Uno's
//! direct material (`AcrylicMaterialBrush.skia.cs`, `uno_composition::AcrylicMaterialBrush`), not
//! WinUI's composition-effect graph.
//!
//! `AlwaysUseFallback` follows WinUI (`UpdateAcrylicBrush`: the brush becomes a colour brush of
//! `FallbackColor`); Uno at the pin re-creates the acrylic regardless. WinUI's tint transition
//! animations and material-policy fallback are not modelled: a property change re-creates the
//! brush (Uno's `UpdateAcrylicBrush`), and `TintTransitionDuration` is stored only.
//! `TintOpacity`/`TintLuminosityOpacity` are clamped to [0, 1] where they are read
//! (`CoerceToZeroOneRange`). The noise texture is the 256x256 asset both WinUI
//! (`Assets/NoiseAsset_256X256_PNG.png`) and Uno (`Resources/NoiseAsset256x256.png`) ship,
//! byte-identical.

use uno_base::Strong;
use uno_composition::{AcrylicMaterial, AcrylicMaterialBrush, CompositionBrush};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ACRYLICBRUSH_ALWAYSUSEFALLBACK, PROP_ACRYLICBRUSH_TINTCOLOR,
    PROP_ACRYLICBRUSH_TINTLUMINOSITYOPACITY, PROP_ACRYLICBRUSH_TINTOPACITY,
    PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR, TYPE_ACRYLICBRUSH,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::Color;

use crate::brush_paint::{brush_property_changed, drain_brush_data, install_brush_data};
use crate::xaml_composition_brush_base::{
    XAML_COMPOSITION_BRUSH_BASE_VTABLE, XamlCompositionBrushBase,
};

/// The noise texture (WinUI `NoiseAsset_256X256_PNG.png` = Uno `NoiseAsset256x256.png`).
const NOISE_ASSET: &[u8] = include_bytes!("../assets/NoiseAsset256x256.png");

/// `AcrylicBrush.h` `sc_blurRadius` (Uno `BlurRadius`), used as the blur sigma.
const BLUR_RADIUS: f32 = 30.0;
/// `AcrylicBrush.h` `sc_noiseOpacity` (Uno `NoiseOpacity`).
const NOISE_OPACITY: f32 = 0.02;

pub(crate) static ACRYLIC_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ACRYLICBRUSH),
    base: Some(&XAML_COMPOSITION_BRUSH_BASE_VTABLE),
    create: Some(create_acrylic_brush),
    on_property_changed: Some(acrylic_brush_property_changed),
    drain_class_data: Some(drain_brush_data),
    on_connected: Some(on_connected),
    on_disconnected: Some(on_disconnected),
    ..ClassVTable::EMPTY
};

fn create_acrylic_brush(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ACRYLIC_BRUSH_VTABLE);
    install_brush_data(&object);
    object
}

/// `OnConnected`: build the brush for the current values.
fn on_connected(brush: &DependencyObject) {
    update_acrylic_brush(brush);
}

/// `OnDisconnected`: drop the composition brush.
fn on_disconnected(brush: &DependencyObject) {
    XamlCompositionBrushBase::set_composition_brush(brush, None);
}

/// `OnPropertyChanged`: a tint, luminosity, fallback or `AlwaysUseFallback` change re-creates
/// the brush while connected (Uno `UpdateAcrylicBrush`; WinUI animates the same values).
fn acrylic_brush_property_changed(brush: &DependencyObject, change: &PropertyChange) {
    brush_property_changed(brush, change);
    let property = change.property.0;
    if matches!(
        property,
        PROP_ACRYLICBRUSH_TINTCOLOR
            | PROP_ACRYLICBRUSH_TINTOPACITY
            | PROP_ACRYLICBRUSH_TINTLUMINOSITYOPACITY
            | PROP_ACRYLICBRUSH_ALWAYSUSEFALLBACK
            | PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR
    ) && XamlCompositionBrushBase::composition_brush(brush).is_some()
    {
        update_acrylic_brush(brush);
    }
}

/// `UpdateAcrylicBrush` + `CreateAcrylicBrush`: a colour brush of `FallbackColor` under
/// `AlwaysUseFallback`, else the acrylic material for the effective tint and luminosity.
fn update_acrylic_brush(brush: &DependencyObject) {
    let compositor = crate::composition_target::shared_compositor();
    let composition: CompositionBrush = if AcrylicBrush::always_use_fallback(brush) {
        compositor
            .create_color_brush_with_color(argb(XamlCompositionBrushBase::fallback_color(brush)))
            .as_brush()
    } else {
        let tint = AcrylicBrush::effective_tint_color(brush);
        let luminosity = AcrylicBrush::effective_luminosity_color(brush);
        AcrylicMaterialBrush::new(AcrylicMaterial {
            blur_sigma: BLUR_RADIUS,
            is_opaque: tint.a == 255,
            luminosity_color: argb(luminosity),
            tint_color: argb(tint),
            noise_opacity: NOISE_OPACITY,
            noise_asset: NOISE_ASSET,
        })
        .as_brush()
    };
    XamlCompositionBrushBase::set_composition_brush(brush, Some(&composition));
}

fn argb(color: Color) -> u32 {
    (u32::from(color.a) << 24)
        | (u32::from(color.r) << 16)
        | (u32::from(color.g) << 8)
        | u32::from(color.b)
}

/// `CoerceToZeroOneRange`.
fn coerce_zero_one(value: f64) -> f64 {
    if value.is_nan() {
        value
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Uno's `Rgb`: channels as `byte / 255.0f` widened to double.
#[derive(Clone, Copy)]
struct Rgb {
    r: f64,
    g: f64,
    b: f64,
}

impl Rgb {
    fn from_color(color: Color) -> Self {
        Self {
            r: f64::from(f32::from(color.r) / 255.0),
            g: f64::from(f32::from(color.g) / 255.0),
            b: f64::from(f32::from(color.b) / 255.0),
        }
    }

    /// Uno `implicit operator Color(Rgb)`: opaque, truncating `(byte)(c * 255.0f)`.
    fn to_color(self) -> Color {
        Color {
            a: 255,
            r: (self.r * 255.0) as u8,
            g: (self.g * 255.0) as u8,
            b: (self.b * 255.0) as u8,
        }
    }
}

#[derive(Clone, Copy)]
struct Hsv {
    h: f64,
    s: f64,
    v: f64,
}

fn rgb_to_hsv(rgb: Rgb) -> Hsv {
    let max = if rgb.r >= rgb.g {
        if rgb.r >= rgb.b { rgb.r } else { rgb.b }
    } else if rgb.g >= rgb.b {
        rgb.g
    } else {
        rgb.b
    };
    let min = if rgb.r <= rgb.g {
        if rgb.r <= rgb.b { rgb.r } else { rgb.b }
    } else if rgb.g <= rgb.b {
        rgb.g
    } else {
        rgb.b
    };
    let value = max;
    let chroma = max - min;
    if chroma == 0.0 {
        return Hsv {
            h: 0.0,
            s: 0.0,
            v: value,
        };
    }
    let mut hue = if rgb.r == max {
        60.0 * (rgb.g - rgb.b) / chroma
    } else if rgb.g == max {
        120.0 + 60.0 * (rgb.b - rgb.r) / chroma
    } else {
        240.0 + 60.0 * (rgb.r - rgb.g) / chroma
    };
    if hue < 0.0 {
        hue += 360.0;
    }
    Hsv {
        h: hue,
        s: chroma / value,
        v: value,
    }
}

fn hsv_to_rgb(hsv: Hsv) -> Rgb {
    let mut hue = hsv.h;
    while hue >= 360.0 {
        hue -= 360.0;
    }
    while hue < 0.0 {
        hue += 360.0;
    }
    let saturation = hsv.s.clamp(0.0, 1.0);
    let value = hsv.v.clamp(0.0, 1.0);
    let chroma = saturation * value;
    let min = value - chroma;
    if chroma == 0.0 {
        return Rgb {
            r: min,
            g: min,
            b: min,
        };
    }
    let sextant = (hue / 60.0) as i32;
    let fraction = hue / 60.0 - f64::from(sextant);
    let max = chroma + min;
    let (r, g, b) = match sextant {
        0 => (max, min + chroma * fraction, min),
        1 => (min + chroma * (1.0 - fraction), max, min),
        2 => (min, max, min + chroma * fraction),
        3 => (min, min + chroma * (1.0 - fraction), max),
        4 => (min + chroma * fraction, min, max),
        5 => (max, min, min + chroma * (1.0 - fraction)),
        _ => (0.0, 0.0, 0.0),
    };
    Rgb { r, g, b }
}

/// `GetTintOpacityModifier`: suppresses the maximum tint opacity by luminosity (45% at white,
/// 85% at black, 90% at mid grey), cancelled linearly as saturation rises.
fn tint_opacity_modifier(tint: Color) -> f64 {
    const MID_POINT: f64 = 0.50;
    const WHITE_MAX_OPACITY: f64 = 0.45;
    const MID_POINT_MAX_OPACITY: f64 = 0.90;
    const BLACK_MAX_OPACITY: f64 = 0.85;

    let hsv = rgb_to_hsv(Rgb::from_color(tint));
    let mut opacity_modifier = MID_POINT_MAX_OPACITY;
    if hsv.v != MID_POINT {
        let mut lowest_max_opacity = MID_POINT_MAX_OPACITY;
        let mut max_deviation = MID_POINT;
        if hsv.v > MID_POINT {
            lowest_max_opacity = WHITE_MAX_OPACITY;
            max_deviation = 1.0 - max_deviation;
        } else if hsv.v < MID_POINT {
            lowest_max_opacity = BLACK_MAX_OPACITY;
        }
        let mut max_opacity_suppression = MID_POINT_MAX_OPACITY - lowest_max_opacity;
        let normalized_deviation = (hsv.v - MID_POINT).abs() / max_deviation;
        if hsv.s > 0.0 {
            max_opacity_suppression *= (1.0 - hsv.s * 2.0).max(0.0);
        }
        opacity_modifier = MID_POINT_MAX_OPACITY - max_opacity_suppression * normalized_deviation;
    }
    opacity_modifier
}

/// `GetLuminosityColor`: `tint` carries the user's original tint opacity in its alpha.
fn luminosity_color(tint: Color, luminosity_opacity: Option<f64>) -> Color {
    if let Some(opacity) = luminosity_opacity {
        // Uno: `tintColor with { A = (byte)(Math.Clamp(opacity, 0, 1) * 255.0f) }`.
        return Color {
            a: (opacity.clamp(0.0, 1.0) * 255.0) as u8,
            ..tint
        };
    }
    const MIN_HSV_V: f64 = 0.125;
    const MAX_HSV_V: f64 = 0.965;
    let hsv = rgb_to_hsv(Rgb::from_color(tint));
    let clamped = Hsv {
        v: hsv.v.clamp(MIN_HSV_V, MAX_HSV_V),
        ..hsv
    };
    const MIN_LUMINOSITY_OPACITY: f64 = 0.15;
    const MAX_LUMINOSITY_OPACITY: f64 = 1.03;
    let range = MAX_LUMINOSITY_OPACITY - MIN_LUMINOSITY_OPACITY;
    let mapped_tint_opacity = (f64::from(tint.a) / 255.0) * range + MIN_LUMINOSITY_OPACITY;
    Color {
        a: (mapped_tint_opacity.min(1.0) * 255.0) as u8,
        ..hsv_to_rgb(clamped).to_color()
    }
}

/// `(byte)Math.Round(a * factor)` (ties to even, as .NET's `Math.Round`).
fn scale_alpha(alpha: u8, factor: f64) -> u8 {
    (f64::from(alpha) * factor).round_ties_even() as u8
}

/// Entry points for `Microsoft.UI.Xaml.Media.AcrylicBrush`.
pub struct AcrylicBrush;

impl AcrylicBrush {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ACRYLIC_BRUSH_VTABLE
    }

    /// `AcrylicBrush()`.
    pub fn create() -> Strong<DependencyObject> {
        create_acrylic_brush(TypeIndex(TYPE_ACRYLICBRUSH))
    }

    /// `TintColor` (default `#CCFFFFFF`).
    pub fn tint_color(brush: &DependencyObject) -> Color {
        match brush.get_value(PropertyIndex(PROP_ACRYLICBRUSH_TINTCOLOR)) {
            Value::Struct(StructValue::Color(color)) => color,
            _ => Color::default(),
        }
    }

    pub fn set_tint_color(brush: &DependencyObject, color: Color) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_ACRYLICBRUSH_TINTCOLOR),
            Value::Struct(StructValue::Color(color)),
        )
    }

    /// `TintOpacity` (default 1.0), coerced to [0, 1].
    pub fn tint_opacity(brush: &DependencyObject) -> f64 {
        match brush.get_value(PropertyIndex(PROP_ACRYLICBRUSH_TINTOPACITY)) {
            Value::F64(value) => coerce_zero_one(value),
            _ => 1.0,
        }
    }

    /// Sets `TintOpacity` (the generated setter coerces to [0, 1]).
    pub fn set_tint_opacity(brush: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_ACRYLICBRUSH_TINTOPACITY),
            Value::F64(coerce_zero_one(value)),
        )
    }

    /// `TintLuminosityOpacity` (`IReference<double>`, default null), coerced to [0, 1].
    pub fn tint_luminosity_opacity(brush: &DependencyObject) -> Option<f64> {
        match brush.get_value(PropertyIndex(PROP_ACRYLICBRUSH_TINTLUMINOSITYOPACITY)) {
            Value::F64(value) => Some(coerce_zero_one(value)),
            _ => None,
        }
    }

    /// Sets `TintLuminosityOpacity`; `None` clears it back to its null default (a value-typed
    /// property slot takes no null write).
    pub fn set_tint_luminosity_opacity(
        brush: &DependencyObject,
        value: Option<f64>,
    ) -> Result<(), PropertyError> {
        let property = PropertyIndex(PROP_ACRYLICBRUSH_TINTLUMINOSITYOPACITY);
        match value {
            Some(value) => brush.set_value(property, Value::F64(coerce_zero_one(value))),
            None => brush.clear_value(property),
        }
    }

    /// `AlwaysUseFallback` (default false).
    pub fn always_use_fallback(brush: &DependencyObject) -> bool {
        matches!(
            brush.get_value(PropertyIndex(PROP_ACRYLICBRUSH_ALWAYSUSEFALLBACK)),
            Value::Bool(true)
        )
    }

    pub fn set_always_use_fallback(
        brush: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_ACRYLICBRUSH_ALWAYSUSEFALLBACK),
            Value::Bool(value),
        )
    }

    /// `GetEffectiveTintColor`: the tint alpha times `TintOpacity`, and times the opacity
    /// modifier unless `TintLuminosityOpacity` is set.
    pub fn effective_tint_color(brush: &DependencyObject) -> Color {
        let tint = Self::tint_color(brush);
        let tint_opacity = Self::tint_opacity(brush);
        let factor = if Self::tint_luminosity_opacity(brush).is_some() {
            tint_opacity
        } else {
            tint_opacity * tint_opacity_modifier(tint)
        };
        Color {
            a: scale_alpha(tint.a, factor),
            ..tint
        }
    }

    /// `GetEffectiveLuminosityColor`: from the tint with its original `TintOpacity` alpha.
    pub fn effective_luminosity_color(brush: &DependencyObject) -> Color {
        let tint = Self::tint_color(brush);
        let tint = Color {
            a: scale_alpha(tint.a, Self::tint_opacity(brush)),
            ..tint
        };
        luminosity_color(tint, Self::tint_luminosity_opacity(brush))
    }
}
