//! `CommonStylesApiTests` rows (CTRL-02): `primitives:CornerRadiusFilterConverter` loaded from XAML
//! and used as a `Binding.Converter`.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Common/CornerRadiusFilterConverter.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/CommonStyles/CommonStylesTests.mux.cs

mod support;

use uno_base::Strong;
use uno_element::corner_radius_filter_converter::convert_value;
use uno_element::{CornerRadiusFilterConverter, CornerRadiusFilterKind, FrameworkElement};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_GRID_CORNERRADIUS;
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::CornerRadius;

fn radius(top_left: f64, top_right: f64, bottom_right: f64, bottom_left: f64) -> CornerRadius {
    CornerRadius { top_left, top_right, bottom_right, bottom_left }
}

fn grid_radius(root: &Strong<DependencyObject>, name: &str) -> CornerRadius {
    let grid = FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"));
    match grid.get_value(PropertyIndex(PROP_GRID_CORNERRADIUS)) {
        Value::Struct(StructValue::CornerRadius(radius)) => radius,
        other => panic!("{name}.CornerRadius: {other:?}"),
    }
}

/// `CornerRadiusFilterConverterTest`.
#[test]
fn corner_radius_filter_converter_test() {
    let (_host, root) = support::load_page(
        r#"<StackPanel xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                             xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
                             xmlns:primitives='using:Microsoft.UI.Xaml.Controls.Primitives'>
                            <StackPanel.Resources>
                                <primitives:CornerRadiusFilterConverter x:Key='TopCornerRadiusFilterConverter' Filter='Top' Scale='2'/>
                                <primitives:CornerRadiusFilterConverter x:Key='RightCornerRadiusFilterConverter' Filter='Right'/>
                                <primitives:CornerRadiusFilterConverter x:Key='BottomCornerRadiusFilterConverter' Filter='Bottom'/>
                                <primitives:CornerRadiusFilterConverter x:Key='LeftCornerRadiusFilterConverter' Filter='Left'/>
                            </StackPanel.Resources>
                            <Grid x:Name='SourceGrid' CornerRadius='6,6,6,6' />
                            <Grid x:Name='TopRadiusGrid'
                                CornerRadius='{Binding ElementName=SourceGrid, Path=CornerRadius, Converter={StaticResource TopCornerRadiusFilterConverter}}'>
                            </Grid>
                            <Grid x:Name='RightRadiusGrid'
                                CornerRadius='{Binding ElementName=SourceGrid, Path=CornerRadius, Converter={StaticResource RightCornerRadiusFilterConverter}}'>
                            </Grid>
                            <Grid x:Name='BottomRadiusGrid'
                                CornerRadius='{Binding ElementName=SourceGrid, Path=CornerRadius, Converter={StaticResource BottomCornerRadiusFilterConverter}}'>
                            </Grid>
                            <Grid x:Name='LeftRadiusGrid'
                                CornerRadius='{Binding ElementName=SourceGrid, Path=CornerRadius, Converter={StaticResource LeftCornerRadiusFilterConverter}}'>
                            </Grid>
                       </StackPanel>"#,
        (400.0, 400.0),
    );

    assert_eq!(grid_radius(&root, "TopRadiusGrid"), radius(12.0, 12.0, 0.0, 0.0));
    assert_eq!(grid_radius(&root, "RightRadiusGrid"), radius(0.0, 6.0, 6.0, 0.0));
    assert_eq!(grid_radius(&root, "BottomRadiusGrid"), radius(0.0, 0.0, 6.0, 6.0));
    assert_eq!(grid_radius(&root, "LeftRadiusGrid"), radius(6.0, 0.0, 0.0, 6.0));
}

/// `CornerRadiusFilterConverter.cpp:47-72` for the kinds the Uno row does not cover: `None` keeps
/// the radius, the `*Value` kinds return the scaled corner as a double, a NaN scale is ignored.
#[test]
fn corner_radius_filter_converter_value_kinds() {
    let source = radius(1.0, 2.0, 3.0, 4.0);
    assert_eq!(
        convert_value(source, CornerRadiusFilterKind::None, 1.0),
        Value::Struct(StructValue::CornerRadius(source))
    );
    assert_eq!(convert_value(source, CornerRadiusFilterKind::TopLeftValue, 2.0), Value::F64(2.0));
    assert_eq!(convert_value(source, CornerRadiusFilterKind::BottomRightValue, 2.0), Value::F64(6.0));
    assert_eq!(
        convert_value(source, CornerRadiusFilterKind::Top, f64::NAN),
        Value::Struct(StructValue::CornerRadius(radius(1.0, 2.0, 0.0, 0.0)))
    );

    let converter = CornerRadiusFilterConverter::create();
    assert_eq!(CornerRadiusFilterConverter::filter(&converter), CornerRadiusFilterKind::None);
    assert_eq!(CornerRadiusFilterConverter::scale(&converter), 1.0);
}
