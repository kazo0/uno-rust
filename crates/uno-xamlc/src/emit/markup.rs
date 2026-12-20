//! Lower the loader's parsed extension tree. Only compiler-selected method and
//! variant names are emitted as identifiers. All markup strings are Rust literals.
use super::{
    object::{Context, Graph, property},
    resources::type_expr,
    value,
};
use crate::CompileError;
use uno_meta::{
    metadata_api::{self, PropertyIndex, TypeIndex},
    tables::*,
};
use uno_props::MarkupExtensionError as Error;
use uno_xaml::{
    SchemaContext,
    markup_extensions::{
        Builtin, MarkupArgument as Arg, MarkupExtensionValue as Ext, argument_text, builtin,
        live_theme_argument, resource_key, text_argument,
    },
    type_registry,
};

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

fn kind(e: &Ext, schema: &SchemaContext) -> Option<Builtin> {
    builtin(e, schema.namespace(e.prefix()))
}

impl Graph<'_> {
    pub(super) fn extension(
        &mut self,
        e: &Ext,
        schema: &SchemaContext,
        var: &str,
        prop: PropertyIndex,
        args: &str,
    ) -> Result<(), CompileError> {
        let result = self.apply_extension(e, schema, var, prop, args);
        result.map_err(|error| CompileError::MarkupExtension {
            at: e.error(self.file, &error),
            error,
        })
    }

    fn apply_extension(
        &mut self,
        e: &Ext,
        schema: &SchemaContext,
        var: &str,
        prop: PropertyIndex,
        args: &str,
    ) -> Result<(), Error> {
        let setter = prop.0 == PROP_SETTER_VALUE;
        match kind(e, schema) {
            Some(Builtin::Binding) if !setter => {
                let binding = self.binding(e, schema, var)?;
                self.line(format!(
                    "uno_binding::BindingOperations::set_binding({args}, &{binding})"
                ));
            }
            Some(Builtin::TemplateBinding) if !setter => {
                if self.context != Context::Template {
                    return Err(Error::NotInTemplate);
                }
                let source = self.template_property(e, schema)?;
                self.line(format!("ctx.template_bind({args}, {source})"));
            }
            Some(Builtin::ThemeResource) => {
                let key = resource_key(e)?;
                if setter {
                    self.assign(
                        var,
                        prop,
                        args,
                        &format!("uno_styling::theme_resource_value({key:?})"),
                    );
                } else if self.context == Context::Template && self.scope.is_none() {
                    self.template_theme(args, &key);
                } else {
                    let scope = self.scope_expr();
                    self.line(format!("assert!(uno_styling::set_theme_resource_with_scope({args}, {key:?}, uno_props::BaseSource::Local, Some({scope})), \"theme resource\")"));
                }
            }
            Some(Builtin::CustomResource) | None => {
                let call = self.provide_value(e, schema, var, Some(prop))?;
                let assign = if setter {
                    format!(
                        "uno_styling::Setter::set_value(&{var}, value).expect(\"setter value\")"
                    )
                } else {
                    format!("helpers::resources::assign({args}, value)")
                };
                self.line(format!("if let Some(value) = {call} {{ {assign}; }}"));
            }
            _ => {
                let value = self.provided(e, schema, var)?;
                self.assign(var, prop, args, &value);
            }
        }
        Ok(())
    }

    fn template_property(&self, e: &Ext, schema: &SchemaContext) -> Result<String, Error> {
        let name = text_argument(e, "Property", 0)?
            .ok_or_else(|| invalid("TemplateBinding needs a property"))?;
        if self.context == Context::Template && self.target.is_none() && !name.contains('.') {
            return Ok(format!(
                "uno_meta::metadata_api::property_by_name(ctx.templated_parent().expect(\"templated parent\").type_index(), {name:?}).expect(\"template source\")"
            ));
        }
        if let Some((owner, _)) = name.rsplit_once('.')
            && schema.resolve_type_name(owner).is_none()
        {
            return Err(invalid(format!("TemplateBinding: unknown type '{owner}'")));
        }
        self.resolve(schema, name)
            .and_then(property)
            .ok_or_else(|| invalid(format!("TemplateBinding: unknown property '{name}'")))
    }

    fn argument(&mut self, arg: &Arg, schema: &SchemaContext, var: &str) -> Result<String, Error> {
        match arg {
            Arg::Text(text) => Ok(format!("uno_props::Value::Str({text:?}.into())")),
            Arg::Extension(e) => self.provided(e, schema, var),
        }
    }

    // Nested extensions produce values without attaching anything to the outer target.
    fn provided(&mut self, e: &Ext, schema: &SchemaContext, var: &str) -> Result<String, Error> {
        Ok(match kind(e, schema) {
            Some(Builtin::StaticResource | Builtin::ThemeResource) => {
                let key = resource_key(e)?;
                let lookup = if self.context == Context::Template && self.scope.is_none() {
                    format!(
                        "ctx.lookup_resource(&{var}, &uno_styling::ResourceKey::string({key:?}))"
                    )
                } else {
                    format!(
                        "helpers::resources::lookup(&{var}, {key:?}, {})",
                        self.scope_expr()
                    )
                };
                format!("{lookup}.expect(\"static resource\")")
            }
            Some(Builtin::Binding) => format!(
                "uno_props::Value::Object({})",
                self.binding(e, schema, var)?
            ),
            Some(Builtin::TemplateBinding) => format!(
                "uno_props::Value::Object(uno_element::TemplateBinding::create({}))",
                self.template_property(e, schema)?
            ),
            Some(Builtin::Null) => "uno_props::Value::Null".into(),
            Some(Builtin::Type) => {
                let name = text_argument(e, "TypeName", 0)?
                    .ok_or_else(|| invalid("x:Type needs a type name"))?;
                let ty = schema
                    .resolve_type_name(name)
                    .and_then(metadata_api::type_info)
                    .ok_or_else(|| Error::UnknownType(name.into()))?;
                format!("uno_props::Value::Str({:?}.into())", ty.name())
            }
            Some(Builtin::RelativeSource) => {
                if let Some((key, _)) = e.named.iter().find(|(key, _)| key != "Mode") {
                    return Err(invalid(format!(
                        "Property '{key}' is not supported on 'RelativeSource'"
                    )));
                }
                let mode = match text_argument(e, "Mode", 0)? {
                    Some("Self") => "Self_",
                    Some("TemplatedParent") => "TemplatedParent",
                    Some(other) => {
                        return Err(invalid(format!("RelativeSource: unknown mode '{other}'")));
                    }
                    None => return Err(invalid("RelativeSource needs a mode")),
                };
                format!(
                    "uno_props::Value::Object(uno_binding::RelativeSource::create(uno_binding::RelativeSourceMode::{mode}))"
                )
            }
            Some(Builtin::CustomResource) | None => format!(
                "{}.expect(\"nested extension value\")",
                self.provide_value(e, schema, var, None)?
            ),
        })
    }

    fn binding(&mut self, e: &Ext, schema: &SchemaContext, var: &str) -> Result<String, Error> {
        let b = self.variable();
        self.line(format!("let {b} = uno_binding::Binding::create()"));
        if e.positional.len() > 1 {
            return Err(invalid("Binding takes at most one positional argument"));
        }
        for (key, arg) in e
            .positional
            .iter()
            .map(|a| ("Path", a))
            .chain(e.named.iter().map(|(k, a)| (k.as_str(), a)))
        {
            if key.contains(char::is_whitespace) {
                return Err(invalid("Missing comma between members of 'Binding'"));
            }
            let text = || argument_text(e, key, arg);
            let (method, value) = match key {
                "Path" => ("set_path", format!("{:?}", text()?)),
                "ElementName" => ("set_element_name", format!("{:?}", text()?)),
                "ConverterLanguage" => ("set_converter_language", format!("{:?}", text()?)),
                "Mode" | "UpdateSourceTrigger" => {
                    let (setter, ty, variants): (_, _, &[&str]) = if key == "Mode" {
                        ("set_mode", "BindingMode", &["OneWay", "OneTime", "TwoWay"])
                    } else {
                        (
                            "set_update_source_trigger",
                            "UpdateSourceTrigger",
                            &["Default", "PropertyChanged", "Explicit", "LostFocus"],
                        )
                    };
                    let name = text()?;
                    let variant = variants
                        .iter()
                        .find(|v| v.eq_ignore_ascii_case(name))
                        .ok_or_else(|| invalid(format!("Binding.{key}: unknown value '{name}'")))?;
                    (setter, format!("uno_binding::{ty}::{variant}"))
                }
                "Converter" | "RelativeSource" => {
                    let p = if key == "Converter" {
                        PROP_BINDING_CONVERTER
                    } else {
                        PROP_BINDING_RELATIVESOURCE
                    };
                    let value = self.argument(arg, schema, var)?;
                    self.line(format!(
                        "{b}.set_value(PropertyIndex({p}), {value}).expect(\"binding argument\")"
                    ));
                    continue;
                }
                "FallbackValue" | "TargetNullValue" if live_theme_argument(arg).is_some() => {
                    let p = if key == "FallbackValue" {
                        PROP_BINDING_FALLBACKVALUE
                    } else {
                        PROP_BINDING_TARGETNULLVALUE
                    };
                    let resource = live_theme_argument(arg).expect("checked");
                    self.line(format!("assert!(uno_styling::set_theme_resource_with_scope(&{b}, PropertyIndex({p}), {resource:?}, uno_props::BaseSource::Local, Some({})), \"binding theme resource\")", self.scope_expr()));
                    continue;
                }
                "Source" => ("set_source", self.argument(arg, schema, var)?),
                "ConverterParameter" => {
                    ("set_converter_parameter", self.argument(arg, schema, var)?)
                }
                "FallbackValue" => ("set_fallback_value", self.argument(arg, schema, var)?),
                "TargetNullValue" => ("set_target_null_value", self.argument(arg, schema, var)?),
                _ => return Err(invalid(format!("Binding has no argument '{key}'"))),
            };
            self.line(format!(
                "uno_binding::Binding::{method}(&{b}, {value}).expect(\"binding argument\")"
            ));
        }
        Ok(b)
    }

    pub(super) fn provide_value(
        &mut self,
        e: &Ext,
        schema: &SchemaContext,
        var: &str,
        prop: Option<PropertyIndex>,
    ) -> Result<String, Error> {
        let p = prop
            .and_then(property)
            .map_or("None".into(), |p| format!("Some({p})"));
        match kind(e, schema) {
            Some(Builtin::CustomResource) => {
                return Ok(format!(
                    "uno_styling::resource_resolver::custom_resource({:?}, &{var}, {p})",
                    resource_key(e)?
                ));
            }
            Some(_) => return Ok(format!("Some({})", self.provided(e, schema, var)?)),
            None => {}
        }
        let name = &e.name;
        let ty = schema
            .resolve_type_name(name)
            .or_else(|| schema.resolve_type_name(&format!("{name}Extension")))
            .ok_or_else(|| Error::UnknownExtension(name.clone()))?;
        if !metadata_api::is_assignable_from(TypeIndex(TYPE_MARKUPEXTENSION), ty) {
            return Err(Error::NotAMarkupExtension(name.clone()));
        }
        let obj = self.variable();
        self.line(format!("let {obj} = helpers::activate({})", type_expr(ty)));
        for (key, arg) in &e.named {
            let member = type_registry::resolve_property(ty, key)
                .ok_or_else(|| invalid(format!("{name} has no property '{key}'")))?;
            let val = match arg {
                Arg::Text(text) if type_registry::converter_for(member).is_some() => {
                    value::attribute(member, text)
                        .map_err(|m| invalid(format!("{key}: {m}")))?
                        .expression()
                }
                _ => self.argument(arg, schema, var)?,
            };
            self.line(format!(
                "{obj}.set_value({}, {val}).expect(\"extension property\")",
                property(member).expect("resolved member")
            ));
        }
        let values = e
            .positional
            .iter()
            .map(|arg| self.argument(arg, schema, var))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let root = self.root.as_deref().unwrap_or(var);
        Ok(format!(
            "helpers::provide_value(&{obj}, &{var}, {p}, &{root}, &[{values}])"
        ))
    }
}

pub(super) const HELPERS: &str = r#"
struct Services<'a> {
    target: &'a Strong<DependencyObject>,
    property: Option<PropertyIndex>,
    root: &'a Strong<DependencyObject>,
    arguments: &'a [Value],
}

impl uno_props::MarkupServiceProvider for Services<'_> {
    fn target_object(&self) -> Option<Strong<DependencyObject>> { Some(self.target.clone()) }
    fn target_property(&self) -> Option<PropertyIndex> { self.property }
    fn root_object(&self) -> Option<Strong<DependencyObject>> { Some(self.root.clone()) }
    fn resolve_name(&self, name: &str) -> Option<Strong<DependencyObject>> {
        uno_props::namescope::find_name(self.target, name)
            .or_else(|| uno_props::namescope::find_name(self.root, name))
    }
    fn positional_arguments(&self) -> &[Value] { self.arguments }
}

pub fn provide_value(extension: &DependencyObject, target: &Strong<DependencyObject>, property: Option<PropertyIndex>, root: &Strong<DependencyObject>, arguments: &[Value]) -> Option<Value> {
    let slot = extension.class().find_provide_value().expect("registered markup extension");
    slot(extension, &mut Services { target, property, root, arguments }).expect("ProvideValue")
}
"#;
