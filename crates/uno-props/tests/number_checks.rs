//! Numbers that a property refuses (D-03, OBJM-10): one table of property, value and result, after
//! the checks of WinUI.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp:3178-3405
//!
//! WinUI looks at a number as a float, so 1e300 is infinity and -1e-300 is 0 for the checks.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, declaring_type, property_info};
use uno_meta::tables::*;
use uno_props::{
    ANY_PROPERTY, BaseSource, ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyError,
    PropertyMetadata, StructValue, Value,
};
use uno_types::{CornerRadius, Thickness};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;
/// The largest float, and the first double that is infinite as a float.
const LARGEST: f64 = f32::MAX as f64;
const TOO_LARGE: f64 = LARGEST + 10_141_204_801_825_835_211_973_625_643_008.0;
/// The smallest float above 0.
const SMALLEST: f64 = 1.401_298_464_324_817e-45;

const NUMBERS: [f64; 13] =
    [NAN, INF, -INF, 1e300, TOO_LARGE, -1.0, -1e-300, -0.0, 0.0, 1e-300, SMALLEST, 1.0, LARGEST];

/// Width and Height: infinity and below 0. NaN means auto.
fn size(number: f64) -> bool {
    [INF, -INF, 1e300, TOO_LARGE, -1.0].contains(&number)
}

/// The limits of a size: NaN and below 0.
fn limit(number: f64) -> bool {
    number.is_nan() || [-INF, -1.0].contains(&number)
}

/// Every other number that WinUI keeps as a float: NaN and infinity.
fn finite(number: f64) -> bool {
    number.is_nan() || [INF, -INF, 1e300, TOO_LARGE].contains(&number)
}

/// Font sizes: as `finite`, and 0 and below.
fn font_size(number: f64) -> bool {
    finite(number) || [-1.0, -1e-300, 0.0, 1e-300].contains(&number)
}

type Refused = fn(f64) -> bool;
type Group = (&'static str, Refused, &'static [(u32, u32)]);

const GROUPS: &[Group] = &[
    ("sizes", size, &[
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_WIDTH),
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_HEIGHT),
    ]),
    ("limits of sizes", limit, &[
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_MINWIDTH),
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_MINHEIGHT),
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_MAXWIDTH),
        (TYPE_FRAMEWORKELEMENT, PROP_FRAMEWORKELEMENT_MAXHEIGHT),
        (TYPE_ROWDEFINITION, PROP_ROWDEFINITION_MAXHEIGHT),
        (TYPE_COLUMNDEFINITION, PROP_COLUMNDEFINITION_MAXWIDTH),
    ]),
    ("lower limits of rows and columns", finite, &[
        (TYPE_ROWDEFINITION, PROP_ROWDEFINITION_MINHEIGHT),
        (TYPE_COLUMNDEFINITION, PROP_COLUMNDEFINITION_MINWIDTH),
    ]),
    ("opacities and gradient stops", finite, &[
        (TYPE_UIELEMENT, PROP_UIELEMENT_OPACITY),
        (TYPE_BRUSH, PROP_BRUSH_OPACITY),
        (TYPE_GRADIENTSTOP, PROP_GRADIENTSTOP_OFFSET),
        (TYPE_LISTVIEWITEMPRESENTER, PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY),
        (TYPE_LISTVIEWITEMPRESENTER, PROP_LISTVIEWITEMPRESENTER_DRAGOPACITY),
        (TYPE_LISTVIEWITEMPRESENTER, PROP_LISTVIEWITEMPRESENTER_REORDERHINTOFFSET),
        (TYPE_GRIDVIEWITEMPRESENTER, PROP_GRIDVIEWITEMPRESENTER_DISABLEDOPACITY),
        (TYPE_GRIDVIEWITEMPRESENTER, PROP_GRIDVIEWITEMPRESENTER_DRAGOPACITY),
        (TYPE_GRIDVIEWITEMPRESENTER, PROP_GRIDVIEWITEMPRESENTER_REORDERHINTOFFSET),
    ]),
    ("font sizes", font_size, &[
        (TYPE_TEXTBLOCK, PROP_TEXTBLOCK_FONTSIZE),
        (TYPE_RICHTEXTBLOCK, PROP_RICHTEXTBLOCK_FONTSIZE),
        (TYPE_TEXTELEMENT, PROP_TEXTELEMENT_FONTSIZE),
        (TYPE_CONTROL, PROP_CONTROL_FONTSIZE),
        (TYPE_CONTENTPRESENTER, PROP_CONTENTPRESENTER_FONTSIZE),
    ]),
    ("lines of text", finite, &[
        (TYPE_TEXTBLOCK, PROP_TEXTBLOCK_LINEHEIGHT),
        (TYPE_RICHTEXTBLOCK, PROP_RICHTEXTBLOCK_LINEHEIGHT),
        (TYPE_RICHTEXTBLOCK, PROP_RICHTEXTBLOCK_TEXTINDENT),
        (TYPE_CONTENTPRESENTER, PROP_CONTENTPRESENTER_LINEHEIGHT),
        (TYPE_BLOCK, PROP_BLOCK_LINEHEIGHT),
        (TYPE_PARAGRAPH, PROP_PARAGRAPH_TEXTINDENT),
    ]),
    ("shapes", finite, &[
        (TYPE_SHAPE, PROP_SHAPE_STROKETHICKNESS),
        (TYPE_SHAPE, PROP_SHAPE_STROKEMITERLIMIT),
        (TYPE_SHAPE, PROP_SHAPE_STROKEDASHOFFSET),
        (TYPE_LINE, PROP_LINE_X1),
        (TYPE_LINE, PROP_LINE_Y1),
        (TYPE_LINE, PROP_LINE_X2),
        (TYPE_LINE, PROP_LINE_Y2),
        (TYPE_RECTANGLE, PROP_RECTANGLE_RADIUSX),
        (TYPE_RECTANGLE, PROP_RECTANGLE_RADIUSY),
    ]),
    ("spacing, popups and projections", finite, &[
        (TYPE_STACKPANEL, PROP_STACKPANEL_SPACING),
        (TYPE_GRID, PROP_GRID_ROWSPACING),
        (TYPE_GRID, PROP_GRID_COLUMNSPACING),
        (TYPE_POPUP, PROP_POPUP_HORIZONTALOFFSET),
        (TYPE_POPUP, PROP_POPUP_VERTICALOFFSET),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_LOCALOFFSETX),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_LOCALOFFSETY),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_LOCALOFFSETZ),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_ROTATIONX),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_ROTATIONY),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_ROTATIONZ),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_CENTEROFROTATIONX),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_CENTEROFROTATIONY),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_CENTEROFROTATIONZ),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_GLOBALOFFSETX),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_GLOBALOFFSETY),
        (TYPE_PLANEPROJECTION, PROP_PLANEPROJECTION_GLOBALOFFSETZ),
    ]),
];

static EMPTY: ClassVTable = ClassVTable { type_index: TypeIndex(TYPE_DEPENDENCYOBJECT), ..ClassVTable::EMPTY };

fn object_of(ty: u32) -> Strong<DependencyObject> {
    DependencyObject::with_type(TypeIndex(ty), &EMPTY)
}

thread_local! {
    static EVENTS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_event(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    EVENTS.set(EVENTS.get() + 1);
}

type Write = fn(&DependencyObject, PropertyIndex, Value) -> Result<(), PropertyError>;

/// Writes `value` at each level and as an animated value. Returns what is wrong, if anything.
fn check(ty: u32, property: u32, before: &Value, value: &Value, refused: bool) -> Option<String> {
    let property = PropertyIndex(property);
    let writes: [(&str, Write); 3] = [
        ("local", DependencyObject::set_value),
        ("style", |object, property, value| object.set_value_with_source(property, value, BaseSource::Style)),
        ("animated", DependencyObject::set_animated_value),
    ];
    for (level, write) in writes {
        let object = object_of(ty);
        write(&object, property, before.clone()).expect("the value from before");
        object.register_property_changed_callback(ANY_PROPERTY, count_event, ptr::null_mut());
        EVENTS.set(0);
        let result = write(&object, property, value.clone());
        let (expected, kept) = if refused { (Err(PropertyError::InvalidValue), before) } else { (Ok(()), value) };
        // As text, because a thickness with NaN is not equal to itself.
        let now = format!("{:?}", object.get_value(property));
        if result != expected || now != format!("{kept:?}") {
            let name = property_info(property).map(|info| info.name().to_string()).unwrap_or_default();
            return Some(format!("{name}, {level}, {value:?}: {result:?}"));
        }
        assert!(!refused || EVENTS.get() == 0, "a refused write raises no event");
    }
    None
}

#[test]
fn the_numbers_are_at_the_edge() {
    assert!((TOO_LARGE as f32).is_infinite());
    assert_eq!(TOO_LARGE.next_down() as f32, f32::MAX);
    assert_eq!(SMALLEST as f32, f32::from_bits(1));
}

#[test]
fn a_number_is_refused_where_winui_refuses_it() {
    let mut wrong = Vec::new();
    let mut rows = 0;
    for (group, refused, properties) in GROUPS {
        for (ty, property) in *properties {
            for number in NUMBERS {
                rows += 1;
                let found = check(*ty, *property, &Value::F64(5.0), &Value::F64(number), refused(number));
                wrong.extend(found.map(|found| format!("{group}: {found}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {rows} rows are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn rows_columns_and_spans_of_a_grid() {
    let numbers = [i32::MIN, -1, 0, 1, i32::MAX];
    let mut wrong = Vec::new();
    for (properties, lowest) in
        [([PROP_GRID_ROW, PROP_GRID_COLUMN], 0), ([PROP_GRID_ROWSPAN, PROP_GRID_COLUMNSPAN], 1)]
    {
        for property in properties {
            for number in numbers {
                wrong.extend(check(TYPE_BORDER, property, &Value::I32(5), &Value::I32(number), number < lowest));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 20 rows are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn sides_and_corners() {
    let sides = [
        (TYPE_TEXTBLOCK, PROP_TEXTBLOCK_PADDING),
        (TYPE_RICHTEXTBLOCK, PROP_RICHTEXTBLOCK_PADDING),
        (TYPE_BORDER, PROP_BORDER_PADDING),
        (TYPE_BORDER, PROP_BORDER_BORDERTHICKNESS),
        (TYPE_GRID, PROP_GRID_BORDERTHICKNESS),
        (TYPE_CONTENTPRESENTER, PROP_CONTENTPRESENTER_BORDERTHICKNESS),
        (TYPE_STACKPANEL, PROP_STACKPANEL_BORDERTHICKNESS),
        (TYPE_RELATIVEPANEL, PROP_RELATIVEPANEL_BORDERTHICKNESS),
    ];
    let thickness =
        |[left, top, right, bottom]: [f64; 4]| Value::Struct(StructValue::Thickness(Thickness { left, top, right, bottom }));
    let corners = |[top_left, top_right, bottom_right, bottom_left]: [f64; 4]| {
        Value::Struct(StructValue::CornerRadius(CornerRadius { top_left, top_right, bottom_right, bottom_left }))
    };
    let mut wrong = Vec::new();
    for number in NUMBERS {
        for place in 0..4 {
            let mut numbers = [1.0; 4];
            numbers[place] = number;
            for (ty, property) in sides {
                let refused = [-INF, -1.0].contains(&number);
                wrong.extend(check(ty, property, &thickness([2.0; 4]), &thickness(numbers), refused));
            }
            let refused = finite(number) || number == -1.0;
            wrong.extend(check(TYPE_BORDER, PROP_BORDER_CORNERRADIUS, &corners([2.0; 4]), &corners(numbers), refused));
        }
    }
    assert!(wrong.is_empty(), "{} rows are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The table is complete in both ways: no number property that is not in it refuses NaN or infinity.
#[test]
fn a_property_that_is_not_in_the_table_takes_every_number() {
    let listed: Vec<u32> = GROUPS.iter().flat_map(|(.., properties)| properties.iter().map(|(_, id)| *id)).collect();
    let mut others = 0;
    for (id, _) in PROPS_BY_ID {
        let property = PropertyIndex(*id);
        let info = property_info(property).expect("a property of the model");
        if info.value_kind() != VALUE_KIND_F64 || info.flags() & PROP_FLAG_READ_ONLY != 0 || listed.contains(id) {
            continue;
        }
        let owner = declaring_type(property).expect("an owner").0;
        let object = if info.flags() & PROP_FLAG_ATTACHED == 0 { object_of(owner) } else { object_of(TYPE_BORDER) };
        for number in NUMBERS {
            assert_eq!(object.set_value(property, Value::F64(number)), Ok(()), "{}.{number}", info.name());
        }
        others += 1;
    }
    for id in [
        PROP_NUMBERBOX_VALUE,
        PROP_PROGRESSRING_VALUE,
        PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH,
        PROP_ITEMSWRAPGRID_ITEMWIDTH,
        PROP_COMBOBOX_MAXDROPDOWNHEIGHT,
        PROP_CANVAS_LEFT,
    ] {
        assert!(!listed.contains(&id));
    }
    assert!(others > 50, "{others} properties");
}

#[test]
fn a_property_of_the_app_takes_every_number() {
    let ty = register_type("Uno.Props.Tests.NumberChecks.Element", TypeIndex(TYPE_BORDER)).expect("a type");
    let number = DependencyProperty::register(ty, "Number", VALUE_KIND_F64, PropertyMetadata::default(), 0);
    let number = number.expect("a property");
    let object = DependencyObject::with_type(ty, &EMPTY);
    for value in NUMBERS {
        assert_eq!(object.set_value(number, Value::F64(value)), Ok(()));
        assert_eq!(object.set_animated_value(number, Value::F64(value)), Ok(()));
    }
    // What the class of the app has from its base is still checked.
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    assert_eq!(object.set_value(width, Value::F64(INF)), Err(PropertyError::InvalidValue));
}

#[test]
fn a_refused_number_leaves_the_rest_as_it_was() {
    let object = object_of(TYPE_RECTANGLE);
    let thickness = PropertyIndex(PROP_SHAPE_STROKETHICKNESS);
    let radius = PropertyIndex(PROP_RECTANGLE_RADIUSX);
    object.set_value(radius, Value::F64(4.0)).unwrap();
    let default = object.get_value(thickness);
    object.register_property_changed_callback(ANY_PROPERTY, count_event, ptr::null_mut());
    EVENTS.set(0);

    assert_eq!(object.set_value(thickness, Value::F64(NAN)), Err(PropertyError::InvalidValue));
    assert_eq!(object.set_animated_value(thickness, Value::F64(NAN)), Err(PropertyError::InvalidValue));
    assert_eq!(object.get_value(thickness), default);
    assert!(!object.is_animated(thickness), "nothing was stored");
    assert_eq!(object.get_value(radius), Value::F64(4.0));
    // Nothing is no number: it is another fault, as before.
    assert_eq!(object.set_value(thickness, Value::Null), Err(PropertyError::TypeMismatch));
    object.clear_value(thickness).expect("unset");
    assert_eq!(EVENTS.get(), 0);
}
