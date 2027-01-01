//! Markup-extension suite (XAML-02): the `{...}` parser and its dispatch onto uno-styling,
//! uno-binding and uno-element. Objects are code-built; the loader-driven versions arrive in
//! 06-04.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_binding::{
    Binding, BindingMode, RelativeSource, RelativeSourceMode, UpdateSourceTrigger, ValueConverter,
    ValueConverterObject,
};
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, TemplateBinding, TemplateContext,
    TemplateFactory,
};
use uno_meta::dynamic_metadata::{register_property, register_type};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_TAG, PROP_SETTER_VALUE,
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_BUTTON, TYPE_CONTROL, TYPE_MARKUPEXTENSION, VALUE_KIND_STRING,
};
use uno_props::namescope;
use uno_props::{
    ClassVTable, DependencyObject, MarkupExtensionError, MarkupServiceProvider, SolidColorBrush,
    StructValue, Theme, Value,
};
use uno_styling::framework_theming::{self, FixedSystemSettings, register_theme_root};
use uno_styling::{ResourceDictionary, ResourceKey, ResourceScope, Setter};
use uno_types::Color;
use uno_xaml::{
    MarkupArgument, MarkupContext, MarkupExtensionValue, SourcePos, apply_markup_extension,
    parse_markup_extension, resolve_markup_extension, type_name_index,
};

const LIGHT: Color = Color { a: 0xFF, r: 0xAD, g: 0xD8, b: 0xE6 };
const DARK: Color = Color { a: 0xFF, r: 0x00, g: 0x00, b: 0x8B };

fn at(line: u32, column: u32) -> SourcePos {
    SourcePos { file: 0, line, column }
}

fn parse(text: &str) -> MarkupExtensionValue {
    parse_markup_extension(text, at(1, 1))
        .expect("parses")
        .expect("is a markup extension")
}

fn text(value: &str) -> MarkupArgument {
    MarkupArgument::Text(value.to_owned())
}

fn set_theme(theme: Theme) {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings {
        base_theme: theme,
        high_contrast: false,
        accent_color: Color { a: 0xFF, r: 0x00, g: 0x78, b: 0xD4 },
        palette: Vec::new(),
    }));
    framework_theming::notify_system_settings_changed();
}

fn brush(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("Color accepts a Color");
    brush
}

fn color_of(value: &Value) -> Color {
    let Value::Object(brush) = value else {
        panic!("not a brush: {value:?}");
    };
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("brush Color is not a Color: {other:?}"),
    }
}

/// A dictionary whose Light/Dark theme dictionaries map `AccentBrush` to different brushes.
fn themed_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light = ResourceDictionary::create();
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "AccentBrush".into(), Value::Object(brush(LIGHT)));
    ResourceDictionary::insert(&dark, "AccentBrush".into(), Value::Object(brush(DARK)));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).expect("Light");
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark).expect("Dark");
    dictionary
}

fn background() -> Option<PropertyIndex> {
    Some(PropertyIndex(PROP_BORDER_BACKGROUND))
}

// --- tracer ------------------------------------------------------------------------------

#[test]
fn tracer_parse_static_and_theme_resource() {
    let value = parse("{StaticResource AccentBrush}");
    assert_eq!(value.name, "StaticResource");
    assert_eq!(value.positional, vec![text("AccentBrush")]);
    assert!(value.named.is_empty());
    assert_eq!(value.pos, at(1, 1));
    assert_eq!(parse("{ThemeResource ResourceKey=AccentBrush}").named, vec![(
        "ResourceKey".to_owned(),
        text("AccentBrush")
    )]);
}

#[test]
fn tracer_static_resource_applies_one_shot_value() {
    set_theme(Theme::Light);
    let border = Border::create();
    let dictionary = themed_dictionary();
    let mut ctx = MarkupContext::new(border.clone(), background());
    ctx.resource_scope = Some(ResourceScope::from_dictionary(dictionary.clone()));
    apply_markup_extension(&parse("{StaticResource AccentBrush}"), &mut ctx).expect("resolves");
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);

    register_theme_root(&border);
    set_theme(Theme::Dark);
    assert_eq!(
        color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))),
        LIGHT,
        "a StaticResource keeps no reference, so a theme change does not touch it"
    );
}

#[test]
fn tracer_theme_resource_stays_live_across_theme_changes() {
    set_theme(Theme::Light);
    let border = Border::create();
    let mut ctx = MarkupContext::new(border.clone(), background());
    let dictionary = themed_dictionary();
    ctx.resource_scope = Some(ResourceScope::from_dictionary(dictionary.clone()));
    apply_markup_extension(&parse("{ThemeResource AccentBrush}"), &mut ctx).expect("resolves");
    register_theme_root(&border);
    set_theme(Theme::Light);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);

    set_theme(Theme::Dark);
    assert_eq!(
        color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))),
        DARK,
        "the ThemeResource reference re-resolves on the theme walk (Pitfall 2)"
    );
    set_theme(Theme::Light);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);
}

#[test]
fn tracer_theme_resource_resolves_through_the_target_resources() {
    set_theme(Theme::Light);
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(themed_dictionary()),
        )
        .expect("Resources");
    let mut ctx = MarkupContext::new(border.clone(), background());
    apply_markup_extension(&parse("{ThemeResource AccentBrush}"), &mut ctx).expect("resolves");
    register_theme_root(&border);
    set_theme(Theme::Dark);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), DARK);
}

#[test]
fn tracer_unresolved_keys_are_typed_errors() {
    set_theme(Theme::Light);
    let border = Border::create();
    let mut ctx = MarkupContext::new(border.clone(), background());
    assert_eq!(
        apply_markup_extension(&parse("{StaticResource Missing}"), &mut ctx),
        Err(MarkupExtensionError::UnresolvedResource("Missing".to_owned()))
    );
    assert_eq!(
        apply_markup_extension(&parse("{ThemeResource Missing}"), &mut ctx),
        Err(MarkupExtensionError::UnresolvedResource("Missing".to_owned()))
    );
    assert_eq!(border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)), Value::Null);
}

/// 08-39 H6: `<ColumnDefinition Width="{ThemeResource AutoSuggestBoxRightButtonMargin}"/>`
/// names an x:Double. WinUI `ValueBuffer::RepackageValue_Double` makes it a Pixel GridLength.
fn column_width_from(markup: &str) -> Value {
    set_theme(Theme::Light);
    let column = uno_element::ColumnDefinition::create();
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&dictionary, "AutoSuggestBoxRightButtonMargin".into(), Value::F64(4.0));
    let width = PropertyIndex(uno_meta::tables::PROP_COLUMNDEFINITION_WIDTH);
    let mut ctx = MarkupContext::new(column.clone(), Some(width));
    ctx.resource_scope = Some(ResourceScope::from_dictionary(dictionary.clone()));
    apply_markup_extension(&parse(markup), &mut ctx).expect("resolves");
    column.get_value(width)
}

const FOUR_PIXELS: Value = Value::Struct(StructValue::GridLength(uno_types::GridLength {
    value: 4.0,
    unit: uno_types::GridUnitType::Pixel,
}));

#[test]
fn theme_resource_double_sets_column_width_pixels() {
    assert_eq!(column_width_from("{ThemeResource AutoSuggestBoxRightButtonMargin}"), FOUR_PIXELS);
}

#[test]
fn static_resource_double_sets_column_width_pixels() {
    assert_eq!(column_width_from("{StaticResource AutoSuggestBoxRightButtonMargin}"), FOUR_PIXELS);
}

// --- Binding, TemplateBinding, RelativeSource, x:Null, x:Type ----------------------------

fn tag() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)
}

fn str_value(text: &str) -> Value {
    Value::Str(text.into())
}

/// Resolves `text` with no target property, so value-producing extensions return their object.
fn provide(text: &str, ctx: &mut MarkupContext<'_>) -> Value {
    resolve_markup_extension(&parse(text), ctx)
        .expect("resolves")
        .expect("provides a value")
}

fn object(value: Value) -> Strong<DependencyObject> {
    match value {
        Value::Object(object) => object,
        other => panic!("not an object: {other:?}"),
    }
}

struct Upper;

impl ValueConverter for Upper {
    fn convert(
        &self,
        value: &Value,
        _target_type: TypeIndex,
        _parameter: &Value,
        _language: &str,
    ) -> Result<Option<Value>, String> {
        match value {
            Value::Str(text) => Ok(Some(str_value(&text.to_uppercase()))),
            other => Ok(Some(other.clone())),
        }
    }

    fn convert_back(
        &self,
        value: &Value,
        _target_type: TypeIndex,
        _parameter: &Value,
        _language: &str,
    ) -> Result<Option<Value>, String> {
        Ok(Some(value.clone()))
    }
}

#[test]
fn binding_named_arguments_build_the_binding() {
    let border = Border::create();
    let mut ctx = MarkupContext::new(border, None);
    let binding = object(provide(
        "{Binding Path=Name, Mode=TwoWay, ConverterParameter=p, ConverterLanguage=en-US, \
         FallbackValue=f, TargetNullValue=n, UpdateSourceTrigger=Explicit}",
        &mut ctx,
    ));
    assert_eq!(&*Binding::path(&binding), "Name");
    assert_eq!(Binding::mode(&binding), BindingMode::TwoWay);
    assert_eq!(Binding::converter_parameter(&binding), str_value("p"));
    assert_eq!(&*Binding::converter_language(&binding), "en-US");
    assert_eq!(Binding::fallback_value(&binding), Some(str_value("f")));
    assert_eq!(Binding::target_null_value(&binding), Some(str_value("n")));
    assert_eq!(Binding::update_source_trigger(&binding), UpdateSourceTrigger::Explicit);

    let positional = object(provide("{Binding Title, Mode=OneTime}", &mut ctx));
    assert_eq!(&*Binding::path(&positional), "Title");
    assert_eq!(Binding::mode(&positional), BindingMode::OneTime);
}

#[test]
fn binding_nested_static_resources_supply_source_and_converter() {
    let border = Border::create();
    let source = Border::create();
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&dictionary, "Src".into(), Value::Object(source.clone()));
    ResourceDictionary::insert(
        &dictionary,
        "Conv".into(),
        Value::Object(ValueConverterObject::wrap(Rc::new(Upper))),
    );
    let mut ctx = MarkupContext::new(border.clone(), Some(tag()));
    ctx.resource_scope = Some(ResourceScope::from_dictionary(dictionary.clone()));
    source
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), str_value("source"))
        .expect("Name");
    apply_markup_extension(
        &parse("{Binding Path=Name, Source={StaticResource Src}, Converter={StaticResource Conv}}"),
        &mut ctx,
    )
    .expect("binds");
    assert_eq!(border.get_value(tag()), str_value("SOURCE"));
}

#[test]
fn binding_element_name_resolves_through_the_namescope_and_stays_live() {
    let root = Border::create();
    namescope::ensure_name_scope(&root);
    namescope::register_name(&root, "root", &root).expect("register");
    let child = Border::create();
    child.set_parent(Some(&root));
    root.set_value(tag(), str_value("first")).expect("Tag");
    let mut ctx = MarkupContext::new(child.clone(), Some(tag()));
    apply_markup_extension(&parse("{Binding ElementName=root, Path=Tag}"), &mut ctx)
        .expect("binds");
    assert_eq!(child.get_value(tag()), str_value("first"));
    root.set_value(tag(), str_value("second")).expect("Tag");
    assert_eq!(child.get_value(tag()), str_value("second"), "attached, not written once");
}

#[test]
fn binding_without_path_binds_the_source_itself() {
    let border = Border::create();
    border
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), str_value("context"))
        .expect("DataContext");
    let mut ctx = MarkupContext::new(border.clone(), Some(tag()));
    apply_markup_extension(&parse("{Binding}"), &mut ctx).expect("binds");
    assert_eq!(border.get_value(tag()), str_value("context"));
}

#[test]
fn relative_source_self_and_templated_parent_create_the_mode() {
    let border = Border::create();
    let mut ctx = MarkupContext::new(border.clone(), None);
    let own = object(provide("{RelativeSource Self}", &mut ctx));
    assert_eq!(RelativeSource::mode(&own), RelativeSourceMode::Self_);
    let templated = object(provide("{RelativeSource Mode=TemplatedParent}", &mut ctx));
    assert_eq!(RelativeSource::mode(&templated), RelativeSourceMode::TemplatedParent);

    border
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), str_value("me"))
        .expect("Name");
    let mut ctx = MarkupContext::new(border.clone(), Some(tag()));
    apply_markup_extension(&parse("{Binding Path=Name, RelativeSource={RelativeSource Self}}"), &mut ctx)
        .expect("binds");
    assert_eq!(border.get_value(tag()), str_value("me"));
}

#[test]
fn relative_source_templated_parent_resolves_inside_a_template() {
    let parent = Border::create();
    parent.set_value(tag(), str_value("parent")).expect("Tag");
    let member = Border::create();
    namescope::set_templated_parent(&member, &parent);
    let mut ctx = MarkupContext::new(member.clone(), Some(tag()));
    apply_markup_extension(
        &parse("{Binding Path=Tag, RelativeSource={RelativeSource TemplatedParent}}"),
        &mut ctx,
    )
    .expect("binds");
    assert_eq!(member.get_value(tag()), str_value("parent"));

    let outside = Border::create();
    let mut ctx = MarkupContext::new(outside.clone(), Some(tag()));
    apply_markup_extension(
        &parse("{Binding Path=Tag, RelativeSource={RelativeSource TemplatedParent}}"),
        &mut ctx,
    )
    .expect("binds");
    assert_eq!(outside.get_value(tag()), Value::Null, "no templated parent outside a template");
}

/// `<ControlTemplate><Border Background="{TemplateBinding Background}"/></ControlTemplate>`
fn template_bound_border(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("register");
    let mut ctx = MarkupContext::new(root.clone(), background());
    ctx.template = Some(cx);
    apply_markup_extension(&parse("{TemplateBinding Background}"), &mut ctx)
        .expect("records the template binding");
    root
}

#[test]
fn template_binding_inside_a_template_follows_the_templated_parent() {
    let control = ContentControl::create();
    let template = ControlTemplate::create(TemplateFactory::new(template_bound_border));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
        .set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(brush(LIGHT)))
        .expect("Background");
    Control::apply_template(&control).expect("apply");
    let root = Control::get_template_child(&control, "Root").expect("root");
    assert_eq!(color_of(&root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);
    control
        .set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Object(brush(DARK)))
        .expect("Background");
    assert_eq!(color_of(&root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), DARK);
}

#[test]
fn template_binding_as_setter_value_builds_the_markup_object() {
    let setter = Setter::create();
    let mut ctx = MarkupContext::new(setter, Some(PropertyIndex(PROP_SETTER_VALUE)));
    ctx.target_type = Some(TypeIndex(TYPE_CONTROL));
    let value = object(provide("{TemplateBinding Background}", &mut ctx));
    assert_eq!(TemplateBinding::property(&value), Some(PropertyIndex(PROP_CONTROL_BACKGROUND)));
}

#[test]
fn template_binding_outside_a_template_is_a_typed_error() {
    let mut ctx = MarkupContext::new(Border::create(), background());
    assert_eq!(
        apply_markup_extension(&parse("{TemplateBinding Background}"), &mut ctx),
        Err(MarkupExtensionError::NotInTemplate)
    );
}

#[test]
fn x_null_produces_null() {
    let border = Border::create();
    border.set_value(tag(), str_value("set")).expect("Tag");
    let mut ctx = MarkupContext::new(border.clone(), Some(tag()));
    apply_markup_extension(&parse("{x:Null}"), &mut ctx).expect("applies");
    assert_eq!(border.get_value(tag()), Value::Null);
}

#[test]
fn x_type_resolves_the_type_name_as_a_style_key() {
    let mut ctx = MarkupContext::new(Border::create(), None);
    let value = provide("{x:Type Button}", &mut ctx);
    assert_eq!(value, str_value("Microsoft.UI.Xaml.Controls.Button"));
    assert_eq!(type_name_index(&value), Some(TypeIndex(TYPE_BUTTON)));
    assert_eq!(
        ResourceKey::from(type_name_index(&value).expect("type")),
        ResourceKey::type_key(TypeIndex(TYPE_BUTTON))
    );

    let namespaces = [("c".to_owned(), "using:Microsoft.UI.Xaml.Controls".to_owned())];
    ctx.namespaces = &namespaces;
    assert_eq!(provide("{x:Type TypeName=c:Button}", &mut ctx), value);
    assert_eq!(
        resolve_markup_extension(&parse("{x:Type NoSuchType}"), &mut ctx),
        Err(MarkupExtensionError::UnknownType("NoSuchType".to_owned()))
    );
}

#[test]
fn malformed_markup_returns_positioned_errors() {
    let error = parse_markup_extension("{Binding Path=Missing", at(3, 10)).expect_err("unbalanced");
    assert_eq!((error.line, error.column), (3, 31));
    assert!(error.message.contains("missing '}'"), "{}", error.message);

    let deep = format!("{}{}", "{A B=".repeat(33), "}".repeat(33));
    let error = parse_markup_extension(&deep, at(1, 1)).expect_err("too deep");
    assert!(error.message.contains("32"), "{}", error.message);

    assert_eq!(parse_markup_extension("plain", at(1, 1)), Ok(None));
    assert_eq!(parse_markup_extension("{}{0}", at(1, 1)), Ok(None));

    let mut ctx = MarkupContext::new(Border::create(), None);
    assert_eq!(
        resolve_markup_extension(&parse("{UnknownExtension X}"), &mut ctx),
        Err(MarkupExtensionError::UnknownExtension("UnknownExtension".to_owned()))
    );
}

// --- custom MarkupExtension --------------------------------------------------------------

/// What the test extension saw through its service provider.
#[derive(Default)]
struct Seen {
    target: Option<Strong<DependencyObject>>,
    property: Option<PropertyIndex>,
    root: Option<Strong<DependencyObject>>,
    named: Option<Strong<DependencyObject>>,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::new(Seen::default());
}

/// `UpperExtension.ProvideValue`: upper-cases its positional argument and appends `Suffix`;
/// `fail` is an error and `unset` is `DependencyProperty.UnsetValue`.
fn upper_provide_value(
    extension: &DependencyObject,
    services: &mut dyn MarkupServiceProvider,
) -> Result<Option<Value>, MarkupExtensionError> {
    SEEN.with(|seen| {
        *seen.borrow_mut() = Seen {
            target: services.target_object(),
            property: services.target_property(),
            root: services.root_object(),
            named: services.resolve_name("root"),
        };
    });
    let argument = match services.positional_arguments().first() {
        Some(Value::Str(text)) => text.to_string(),
        _ => String::new(),
    };
    match argument.as_str() {
        "fail" => return Err(MarkupExtensionError::ProvideValueFailed("boom".to_owned())),
        "unset" => return Ok(None),
        _ => {}
    }
    let suffix = property_by_name(extension.type_index(), "Suffix")
        .map(|suffix| extension.get_value(suffix));
    let suffix = match suffix {
        Some(Value::Str(text)) => text.to_string(),
        _ => String::new(),
    };
    Ok(Some(str_value(&format!("{}{suffix}", argument.to_uppercase()))))
}

/// Registers a host `MarkupExtension` subclass with its own vtable (ABI-04: the foreign-vtable
/// hook in `activation::find_vtable`), as a projection would for its own type.
fn register_upper_extension(name: &str) {
    let ty = register_type(name, TypeIndex(TYPE_MARKUPEXTENSION)).expect("type");
    register_property(ty, "Suffix", VALUE_KIND_STRING, 0, 0).expect("Suffix");
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        provide_value: Some(upper_provide_value),
        ..ClassVTable::EMPTY
    })));
}

#[test]
fn custom_extension_receives_the_service_provider_and_arguments() {
    register_upper_extension("Tests.Markup.UpperExtension");
    let root = Border::create();
    namescope::ensure_name_scope(&root);
    namescope::register_name(&root, "root", &root).expect("register");
    let target = Border::create();
    target.set_parent(Some(&root));
    let namespaces = [("local".to_owned(), "using:Tests.Markup".to_owned())];
    let mut ctx = MarkupContext::new(target.clone(), Some(tag()));
    ctx.root = Some(root.clone());
    ctx.namespaces = &namespaces;
    apply_markup_extension(&parse("{local:Upper hello, Suffix=!}"), &mut ctx).expect("applies");
    assert_eq!(target.get_value(tag()), str_value("HELLO!"));

    SEEN.with(|seen| {
        let seen = seen.borrow();
        assert!(seen.target.as_ref().is_some_and(|t| t.ptr_eq(&target)));
        assert_eq!(seen.property, Some(tag()));
        assert!(seen.root.as_ref().is_some_and(|r| r.ptr_eq(&root)));
        assert!(seen.named.as_ref().is_some_and(|n| n.ptr_eq(&root)));
    });

    // The full type name with its `Extension` suffix resolves too.
    apply_markup_extension(&parse("{local:UpperExtension again}"), &mut ctx).expect("applies");
    assert_eq!(target.get_value(tag()), str_value("AGAIN"));
}

#[test]
fn custom_extension_in_the_default_namespace_resolves_by_bare_name() {
    register_upper_extension("Microsoft.UI.Xaml.Markup.BareUpperExtension");
    let target = Border::create();
    let mut ctx = MarkupContext::new(target.clone(), Some(tag()));
    apply_markup_extension(&parse("{BareUpper x}"), &mut ctx).expect("applies");
    assert_eq!(target.get_value(tag()), str_value("X"));
}

#[test]
fn custom_extension_errors_and_unset_values() {
    register_upper_extension("Tests.Errors.UpperExtension");
    let target = Border::create();
    target.set_value(tag(), str_value("before")).expect("Tag");
    let namespaces = [("local".to_owned(), "using:Tests.Errors".to_owned())];
    let mut ctx = MarkupContext::new(target.clone(), Some(tag()));
    ctx.namespaces = &namespaces;
    assert_eq!(
        apply_markup_extension(&parse("{local:Upper fail}"), &mut ctx),
        Err(MarkupExtensionError::ProvideValueFailed("boom".to_owned()))
    );
    apply_markup_extension(&parse("{local:Upper unset}"), &mut ctx).expect("unset is not an error");
    assert_eq!(target.get_value(tag()), str_value("before"), "UnsetValue leaves the property");
    assert!(matches!(
        apply_markup_extension(&parse("{local:Upper x, NoSuchArgument=1}"), &mut ctx),
        Err(MarkupExtensionError::InvalidArgument(_))
    ));
}

thread_local! {
    static TYPED: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

/// `TypedExtension.ProvideValue`: records its `Mode`, `Margin` and `Fill` property values.
fn typed_provide_value(
    extension: &DependencyObject,
    _services: &mut dyn MarkupServiceProvider,
) -> Result<Option<Value>, MarkupExtensionError> {
    let values = ["Mode", "Margin", "Fill", "Count"]
        .map(|name| extension.get_value(property_by_name(extension.type_index(), name).expect(name)));
    TYPED.with(|typed| *typed.borrow_mut() = values.to_vec());
    Ok(Some(str_value("typed")))
}

/// 06-REVIEW WR-10: named arguments go through the member's type converter, so enum, struct
/// and brush properties accept their XAML text forms.
#[test]
fn custom_extension_named_arguments_convert_enum_struct_and_object_values() {
    use uno_meta::tables::{TYPE_BRUSH, TYPE_THICKNESS, TYPE_VISIBILITY, VALUE_KIND_ENUM, VALUE_KIND_I32, VALUE_KIND_OBJECT, VALUE_KIND_STRUCT};
    let ty = register_type("Tests.Typed.TypedExtension", TypeIndex(TYPE_MARKUPEXTENSION)).expect("type");
    register_property(ty, "Mode", VALUE_KIND_ENUM, TYPE_VISIBILITY, 0).expect("Mode");
    register_property(ty, "Margin", VALUE_KIND_STRUCT, TYPE_THICKNESS, 0).expect("Margin");
    register_property(ty, "Fill", VALUE_KIND_OBJECT, TYPE_BRUSH, 0).expect("Fill");
    register_property(ty, "Count", VALUE_KIND_I32, 0, 0).expect("Count");
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        provide_value: Some(typed_provide_value),
        ..ClassVTable::EMPTY
    })));
    let target = Border::create();
    let namespaces = [("local".to_owned(), "using:Tests.Typed".to_owned())];
    let mut ctx = MarkupContext::new(target.clone(), Some(tag()));
    ctx.namespaces = &namespaces;
    apply_markup_extension(&parse("{local:Typed Mode=Collapsed, Margin=4, Fill=Red, Count=3}"), &mut ctx)
        .expect("applies");
    let values = TYPED.with(|typed| typed.borrow().clone());
    assert_eq!(values[0], Value::Enum(1), "Visibility.Collapsed");
    assert!(matches!(values[1], Value::Struct(_)), "Thickness: {:?}", values[1]);
    assert!(
        matches!(&values[2], Value::Object(brush) if SolidColorBrush::color(brush) == Some(Color { a: 255, r: 255, g: 0, b: 0 })),
        "SolidColorBrush Red: {:?}",
        values[2]
    );
    assert_eq!(values[3], Value::I32(3));
    assert!(matches!(
        apply_markup_extension(&parse("{local:Typed Mode=Sideways}"), &mut ctx),
        Err(MarkupExtensionError::InvalidArgument(_))
    ));
}

#[test]
fn types_that_are_not_markup_extensions_are_typed_errors() {
    let mut ctx = MarkupContext::new(Border::create(), Some(tag()));
    assert_eq!(
        apply_markup_extension(&parse("{Border}"), &mut ctx),
        Err(MarkupExtensionError::NotAMarkupExtension("Border".to_owned()))
    );

    // A MarkupExtension subclass with no provide_value slot (no host vtable).
    register_type("Tests.NoSlot.PlainExtension", TypeIndex(TYPE_MARKUPEXTENSION)).expect("type");
    let namespaces = [("local".to_owned(), "using:Tests.NoSlot".to_owned())];
    ctx.namespaces = &namespaces;
    assert_eq!(
        apply_markup_extension(&parse("{local:Plain}"), &mut ctx),
        Err(MarkupExtensionError::NotAMarkupExtension("local:Plain".to_owned()))
    );
    assert_eq!(
        apply_markup_extension(&parse("{local:Missing}"), &mut ctx),
        Err(MarkupExtensionError::UnknownExtension("local:Missing".to_owned()))
    );
}
