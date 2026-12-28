//! Convert with the loader at compile time. Only object-valued conversions are replayed
//! at activation, since DependencyObjects cannot be shared across instances.
use uno_meta::metadata_api::{PropertyIndex, type_info};
use uno_meta::tables::*;
use uno_props::{StructValue, Value};
use uno_xaml::{
    front_end::convert_attribute,
    object_writer::ObjectNode,
    type_registry::{self, Converter},
};

fn number(v: f64) -> String {
    if v.is_nan() {
        "f64::NAN".into()
    } else if v == f64::INFINITY {
        "f64::INFINITY".into()
    } else if v == f64::NEG_INFINITY {
        "f64::NEG_INFINITY".into()
    } else {
        format!("{v:?}")
    }
}

fn structure(s: &StructValue) -> String {
    // Spell out numeric fields so even NaN and infinity are valid Rust expressions.
    macro_rules! fields {
        ($v:ident, $ty:ident, $($field:ident),+) => {{
            let fields = [$(format!("{}: {}",stringify!($field),number($v.$field))),+].join(", ");
            format!("{0}(uno_types::{0} {{ {fields} }})",stringify!($ty))
        }}
    }
    let expr = match s {
        StructValue::Thickness(v) => fields!(v, Thickness, left, top, right, bottom),
        StructValue::Point(v) => fields!(v, Point, x, y),
        StructValue::Size(v) => fields!(v, Size, width, height),
        StructValue::Rect(v) => fields!(v, Rect, x, y, width, height),
        StructValue::CornerRadius(v) => fields!(
            v,
            CornerRadius,
            top_left,
            top_right,
            bottom_right,
            bottom_left
        ),
        StructValue::Matrix(v) => fields!(v, Matrix, m11, m12, m21, m22, offset_x, offset_y),
        StructValue::GridLength(v) => format!(
            "GridLength(uno_types::GridLength {{ value: {}, unit: uno_types::GridUnitType::{:?} }})",
            number(v.value),
            v.unit
        ),
        StructValue::Color(v) => format!("Color(uno_types::{v:?})"),
        StructValue::KeyTime(v) => format!("KeyTime(uno_types::{v:?})"),
        StructValue::FontWeight(v) => format!("FontWeight(uno_types::{v:?})"),
        StructValue::TimeSpan(v) => format!("TimeSpan({v})"),
        StructValue::Duration(v) => format!("Duration(uno_types::Duration::{v:?})"),
        StructValue::RepeatBehavior(v) => {
            format!("RepeatBehavior(uno_types::RepeatBehavior::{v:?})")
        }
    };
    format!("uno_props::StructValue::{expr}")
}

pub struct Literal {
    kind: &'static str,
    arg: String,
}

impl Literal {
    pub fn into_object(self) -> Option<String> {
        (self.kind == "Object").then_some(self.arg)
    }

    pub fn object(arg: String) -> Self {
        Self {
            kind: "Object",
            arg,
        }
    }
    pub fn expression(&self) -> String {
        match self.kind {
            "Null" => "uno_props::Value::Null".into(),
            "Str" => format!("uno_props::Value::Str({}.into())", self.arg),
            k => format!("uno_props::Value::{k}({})", self.arg),
        }
    }
    pub fn set(&self, args: &str) -> String {
        if self.kind == "Null" {
            return format!("set_null({args})");
        }
        format!("set_{}({args}, {})", self.kind.to_lowercase(), self.arg)
    }
}

pub fn literal(value: &Value) -> Result<Literal, String> {
    let (kind, arg) = match value {
        Value::Null => ("Null", String::new()),
        Value::Bool(v) => ("Bool", v.to_string()),
        Value::I32(v) => ("I32", v.to_string()),
        Value::I64(v) => ("I64", v.to_string()),
        Value::F64(v) => ("F64", number(*v)),
        Value::Str(v) => ("Str", format!("{v:?}")),
        Value::Enum(v) => ("Enum", v.to_string()),
        Value::Struct(v) => ("Struct", structure(v)),
        _ => return Err("expected a literal value".into()),
    };
    Ok(Literal { kind, arg })
}

pub fn attribute(prop: PropertyIndex, text: &str) -> Result<Literal, String> {
    let value = convert_attribute(prop, text, None)?;
    let Value::Object(obj) = value else {
        return literal(&value);
    };
    let expr = match type_registry::converter_for(prop) {
        Some(Converter::Brush) => {
            format!("uno_props::SolidColorBrush::from_string({text:?}).expect(\"compiled brush\")")
        }
        Some(Converter::FontFamily) => format!("uno_element::FontFamily::create({text:?})"),
        Some(Converter::Geometry) => {
            format!("uno_element::PathGeometry::parse({text:?}).expect(\"compiled geometry\")")
        }
        Some(Converter::ImageSource) => image(text),
        Some(Converter::IconElement) => {
            let symbol = literal(&obj.get_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)))?;
            format!(
                "{{ let icon = uno_element::SymbolIcon::create(); helpers::{}; icon }}",
                symbol.set("&icon, PropertyIndex(uno_meta::tables::PROP_SYMBOLICON_SYMBOL)")
            )
        }
        Some(Converter::KeySpline) => {
            format!("uno_anim::KeySpline::from_string({text:?}).expect(\"compiled spline\")")
        }
        Some(Converter::Collection { value_type }) => collection(value_type, text),
        _ => return Err("unsupported object conversion".into()),
    };
    Ok(Literal::object(expr))
}

/// A PointCollection or DoubleCollection from text that the loader's converter took.
fn collection(ty: u32, text: &str) -> String {
    let name = if ty == TYPE_POINTCOLLECTION { "PointCollection" } else { "DoubleCollection" };
    format!("uno_element::{name}::from_string({text:?}).expect(\"compiled collection\")")
}

fn image(text: &str) -> String {
    format!(
        "{{ let image = uno_imaging::BitmapImage::create(); uno_imaging::BitmapImage::set_uri_source_from_string(&image, Some({text:?})); image }}"
    )
}

/// Value elements have initialization text instead of a content property.
pub fn element(node: &ObjectNode) -> Result<Option<Literal>, String> {
    let Some(value) = element_value(node)? else {
        return Ok(None);
    };
    if !matches!(value, Value::Object(_)) {
        return literal(&value).map(Some);
    }
    let text = node.text_content().unwrap_or("");
    Ok(Some(Literal::object(match node.ty.map(|ty| ty.0) {
        Some(TYPE_FONTFAMILY) => format!("uno_element::FontFamily::create({text:?})"),
        Some(ty @ (TYPE_POINTCOLLECTION | TYPE_DOUBLECOLLECTION)) => collection(ty, text),
        _ => image(text),
    })))
}

/// The value of such an element, as the loader builds it.
pub fn element_value(node: &ObjectNode) -> Result<Option<Value>, String> {
    let text = node.text_content().unwrap_or("");
    let bad = || format!("'{text}' is not a valid {}", node.name);
    let Some(ty) = node.ty else {
        let value = match node.local_name() {
            "String" => Value::Str(text.into()),
            "Double" | "Single" => Value::F64(text.trim().parse().map_err(|_| bad())?),
            "Int32" => Value::I32(text.trim().parse().map_err(|_| bad())?),
            "Int64" => Value::I64(text.trim().parse().map_err(|_| bad())?),
            "Boolean" => Value::Bool(
                text.trim()
                    .to_ascii_lowercase()
                    .parse()
                    .map_err(|_| bad())?,
            ),
            _ => return Err(format!("unknown type '{}'", node.name)),
        };
        return Ok(Some(value));
    };
    if ty.0 == TYPE_FONTFAMILY && node.text_content().is_some() {
        return Ok(Some(Value::Object(uno_element::FontFamily::create(text))));
    }
    if ty.0 == TYPE_IMAGESOURCE && node.text_content().is_some() {
        return type_registry::convert_image_source(text).map(Some);
    }
    if type_registry::takes_collection_text(ty) && node.only_text().is_some() {
        return type_registry::convert_string_to_object(text, ty.0).ok_or_else(bad).map(Some);
    }
    let kind = match type_info(ty).map(|info| info.kind()) {
        Some(TypeKind::Struct) => VALUE_KIND_STRUCT,
        Some(TypeKind::Enum) => VALUE_KIND_ENUM,
        _ => return Ok(None),
    };
    uno_binding::default_value_converter::convert(&Value::Str(text.into()), kind, ty.0)
        .map(Some)
        .map_err(|_| bad())
}
