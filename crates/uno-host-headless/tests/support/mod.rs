//! Shared scene builders for the headless host tests.

#![allow(dead_code)]

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ColumnDefinition, ColumnDefinitionCollection, Grid, Panel,
    RowDefinition, RowDefinitionCollection, StackPanel, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDSIZING, PROP_BORDER_BORDERBRUSH,
    PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CORNERRADIUS, PROP_BORDER_PADDING,
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_COLUMNDEFINITION_WIDTH,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GRID_COLUMN, PROP_GRID_COLUMNSPAN, PROP_GRID_ROW, PROP_ROWDEFINITION_HEIGHT,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_STACKPANEL_SPACING,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, GridLength, GridUnitType, Thickness};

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

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_i32(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("i32 property");
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn solid_border(name_width: f64, name_height: f64, argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, name_width);
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, name_height);
    border
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(solid(argb)))
        .expect("Background");
    border
}

/// Builds the `panels-basic` scene, the Rust counterpart of `PanelsScene.cs`: a 2x2 Grid
/// (Auto/1* rows and columns) with a StackPanel of three colored Borders, a Canvas with two
/// positioned Borders, and a rounded-corner Border spanning the bottom row.
pub fn build_panels_basic() -> Strong<DependencyObject> {
    let root = Grid::create();

    let rows = Grid::row_definitions(&root);
    let auto_row = RowDefinition::create();
    auto_row
        .set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Auto,
            })),
        )
        .expect("RowDefinition.Height");
    RowDefinitionCollection::append(&rows, Value::Object(auto_row)).expect("append row");
    let star_row = RowDefinition::create();
    star_row
        .set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("RowDefinition.Height");
    RowDefinitionCollection::append(&rows, Value::Object(star_row)).expect("append row");

    let columns = Grid::column_definitions(&root);
    let auto_column = ColumnDefinition::create();
    auto_column
        .set_value(
            PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Auto,
            })),
        )
        .expect("ColumnDefinition.Width");
    ColumnDefinitionCollection::append(&columns, Value::Object(auto_column)).expect("append col");
    let star_column = ColumnDefinition::create();
    star_column
        .set_value(
            PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("ColumnDefinition.Width");
    ColumnDefinitionCollection::append(&columns, Value::Object(star_column)).expect("append col");

    let stack = StackPanel::create();
    set_f64(&stack, PROP_STACKPANEL_SPACING, 4.0);
    append_child(&stack, &solid_border(40.0, 12.0, 0xFFE5_3935));
    append_child(&stack, &solid_border(40.0, 12.0, 0xFF43_A047));
    append_child(&stack, &solid_border(40.0, 12.0, 0xFF1E_88E5));
    set_i32(&stack, PROP_GRID_ROW, 0);
    set_i32(&stack, PROP_GRID_COLUMN, 0);
    append_child(&root, &stack);

    let canvas = Canvas::create();
    let canvas_a = solid_border(30.0, 18.0, 0xFFFB_8C00);
    set_f64(&canvas_a, PROP_CANVAS_LEFT, 4.0);
    set_f64(&canvas_a, PROP_CANVAS_TOP, 6.0);
    append_child(&canvas, &canvas_a);
    let canvas_b = solid_border(24.0, 22.0, 0xFF8E_24AA);
    set_f64(&canvas_b, PROP_CANVAS_LEFT, 40.0);
    set_f64(&canvas_b, PROP_CANVAS_TOP, 14.0);
    append_child(&canvas, &canvas_b);
    set_i32(&canvas, PROP_GRID_ROW, 0);
    set_i32(&canvas, PROP_GRID_COLUMN, 1);
    append_child(&root, &canvas);

    let card = Border::create();
    card.set_value(
        PropertyIndex(PROP_BORDER_CORNERRADIUS),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 6.0,
            top_right: 6.0,
            bottom_right: 6.0,
            bottom_left: 6.0,
        })),
    )
    .expect("CornerRadius");
    card.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFF37_474F)),
    )
    .expect("Background");
    set_i32(&card, PROP_GRID_ROW, 1);
    set_i32(&card, PROP_GRID_COLUMN, 0);
    set_i32(&card, PROP_GRID_COLUMNSPAN, 2);
    append_child(&root, &card);

    root
}
