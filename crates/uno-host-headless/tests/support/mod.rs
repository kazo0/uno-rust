//! Shared scene builders for the headless host tests.

use uno_base::Strong;
use uno_element::Border;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDSIZING, PROP_BORDER_BORDERBRUSH,
    PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CORNERRADIUS, PROP_BORDER_PADDING,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_SOLIDCOLORBRUSH_COLOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, Thickness};

fn thickness(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    };
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("SolidColorBrush.Color");
    brush
}

/// Builds the `border-basic` scene, the Rust counterpart of `BorderScene.cs`: a 200x120 Border
/// with Background #FF2E7D32, BorderBrush #FF1565C0, BorderThickness 3.5, CornerRadius 8,4,12,0
/// and Padding 4 around a smaller Border with Background #80FF0000 and Margin 6.
pub fn build_border_basic() -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFF2E_7D32)),
    )
    .expect("Background");
    root.set_value(
        PropertyIndex(PROP_BORDER_BORDERBRUSH),
        Value::Object(solid(0xFF15_65C0)),
    )
    .expect("BorderBrush");
    root.set_value(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        Value::Struct(StructValue::Thickness(thickness(3.5))),
    )
    .expect("BorderThickness");
    root.set_value(
        PropertyIndex(PROP_BORDER_CORNERRADIUS),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 8.0,
            top_right: 4.0,
            bottom_right: 12.0,
            bottom_left: 0.0,
        })),
    )
    .expect("CornerRadius");
    root.set_value(
        PropertyIndex(PROP_BORDER_PADDING),
        Value::Struct(StructValue::Thickness(thickness(4.0))),
    )
    .expect("Padding");
    // InnerBorderEdge is the default; set explicitly so the tree states what it renders.
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUNDSIZING), Value::Enum(0))
        .expect("BackgroundSizing");

    let child = Border::create();
    child
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(0x80FF_0000)),
        )
        .expect("child Background");
    child
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(thickness(6.0))),
        )
        .expect("child Margin");
    Border::set_child(&root, Some(&child)).expect("Child");
    root
}
