//! `ValueBuffer::RepackageValue` (winui@14364e6c src/dxaml/xcp/components/DependencyObject/
//! ValueBuffer.cpp): a double into a GridLength property, a Color into a Brush property, on
//! every set path; every other mismatch is still rejected.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, PropertyError, SolidColorBrush, StructValue, Value,
};
use uno_types::{Color, GridLength, GridUnitType};

static ROW_DEFINITION: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ROWDEFINITION),
    ..ClassVTable::EMPTY
};

static BORDER: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BORDER),
    ..ClassVTable::EMPTY
};

const HEIGHT: PropertyIndex = PropertyIndex(PROP_ROWDEFINITION_HEIGHT);
const BACKGROUND: PropertyIndex = PropertyIndex(PROP_BORDER_BACKGROUND);
const RENDER_TRANSFORM: PropertyIndex = PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM);

fn row() -> Strong<DependencyObject> {
    DependencyObject::new(&ROW_DEFINITION)
}

fn height(row: &DependencyObject) -> GridLength {
    match row.get_value(HEIGHT) {
        Value::Struct(StructValue::GridLength(length)) => length,
        other => panic!("Height is not a GridLength: {other:?}"),
    }
}

#[test]
fn double_into_grid_length_is_pixel() {
    let pixel = GridLength {
        value: 14.0,
        unit: GridUnitType::Pixel,
    };
    // Local value.
    let local = row();
    local.set_value(HEIGHT, Value::F64(14.0)).unwrap();
    assert_eq!(height(&local), pixel);
    // Style setter / ThemeResource level.
    let styled = row();
    styled
        .set_value_with_source(HEIGHT, Value::F64(14.0), BaseSource::Style)
        .unwrap();
    assert_eq!(height(&styled), pixel);
    // Animation.
    let animated = row();
    animated.set_animated_value(HEIGHT, Value::F64(14.0)).unwrap();
    assert_eq!(height(&animated), pixel);
}

#[test]
fn nan_double_into_grid_length_is_auto() {
    let row = row();
    row.set_value(HEIGHT, Value::F64(f64::NAN)).unwrap();
    assert_eq!(height(&row).unit, GridUnitType::Auto);
}

#[test]
fn color_into_brush_property_is_solid_color_brush() {
    let color = Color {
        a: 255,
        r: 0x12,
        g: 0x34,
        b: 0x56,
    };
    let border = DependencyObject::new(&BORDER);
    border
        .set_value_with_source(
            BACKGROUND,
            Value::Struct(StructValue::Color(color)),
            BaseSource::Style,
        )
        .unwrap();
    let Value::Object(brush) = border.get_value(BACKGROUND) else {
        panic!("Background is not a brush");
    };
    assert_eq!(brush.type_index(), TypeIndex(TYPE_SOLIDCOLORBRUSH));
    assert_eq!(SolidColorBrush::color(&brush), Some(color));

    // A Color into an object property of another type is still a mismatch.
    assert_eq!(
        border.set_value(RENDER_TRANSFORM, Value::Struct(StructValue::Color(color))),
        Err(PropertyError::TypeMismatch)
    );
}

#[test]
fn string_into_grid_length_is_still_rejected() {
    let row = row();
    assert_eq!(
        row.set_value(HEIGHT, Value::Str("14".into())),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        row.set_value(HEIGHT, Value::Bool(true)),
        Err(PropertyError::TypeMismatch)
    );
    assert_eq!(
        row.set_animated_value(HEIGHT, Value::I32(14)),
        Err(PropertyError::TypeMismatch)
    );
}
