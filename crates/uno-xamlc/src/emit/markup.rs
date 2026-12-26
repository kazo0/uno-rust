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

/// The argument of the helpers that add an item.
pub(super) fn item_member(member: Option<(&str, &str)>) -> String {
    member.map_or("None".into(), |(prop, name)| {
        format!("Some(({prop}, {name:?}))")
    })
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
        // The loader reports a failure in a nested extension at the outermost one.
        self.pos = e.pos;
        let result = self.attempt(|graph| graph.apply_extension(e, schema, var, prop, args));
        result.map_err(|error| CompileError::MarkupExtension {
            at: e.error(self.file, &error),
            error,
        })
    }

    /// Adds the resource that a `<StaticResource/>` element names to a collection: to the
    /// property `member` of `var` (an expression and the name in the XAML), or to `var` itself.
    pub(super) fn resource_item(
        &mut self,
        e: &Ext,
        var: &str,
        member: Option<(&str, &str)>,
    ) -> Result<(), CompileError> {
        self.pos = e.pos;
        let key = self
            .built_key(e)
            .map_err(|error| CompileError::MarkupExtension {
                at: e.error(self.file, &error),
                error,
            })?;
        let args = format!(
            "&{var}, {}, {key:?}, {}",
            item_member(member),
            self.scope_expr()
        );
        let call = self.call("static_item", &args);
        self.line(call);
        Ok(())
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
                let scope = self.scope_expr();
                if setter {
                    let key = resource_key(e)?;
                    self.setter_value(var, &format!("uno_styling::theme_resource_value({key:?})"));
                    return Ok(());
                }
                let key = self.built_key(e)?;
                if self.unit {
                    self.line(format!("helpers::theme_resource({args}, {key:?}, uno_props::BaseSource::Local, Some({scope}))"));
                } else {
                    let call = self.call("theme_resource", &format!("{args}, {key:?}, {scope}"));
                    self.line(call);
                }
            }
            Some(Builtin::StaticResource) => {
                let args = format!("{args}, {:?}, {}", self.built_key(e)?, self.scope_expr());
                let call = self.call("static_resource", &args);
                self.line(call);
            }
            Some(Builtin::CustomResource) | None => {
                let value = self.provide_value(e, schema, var, Some(prop))?;
                let assign = self.call("assign", &format!("{args}, value"));
                self.line(format!("if let Some(value) = {value} {{ {assign}; }}"));
            }
            _ => {
                let value = self.provided(e, schema, var)?;
                let call = self.call("assign", &format!("{args}, {value}"));
                self.line(call);
            }
        }
        Ok(())
    }

    /// The key of a lookup that is made while the page is built.
    fn built_key(&self, e: &Ext) -> Result<String, Error> {
        let key = resource_key(e)?;
        if self.unbuilt.contains(&key) {
            return Err(invalid(format!("the resource '{key}' must be declared before this reference")));
        }
        Ok(key)
    }

    /// An expression that is only valid in [`Graph::attempt`]: a failure leaves the closure.
    fn required(&mut self, name: &str, args: &str) -> String {
        self.fallible = true;
        self.call(name, args) + "?"
    }

    fn template_property(&mut self, e: &Ext, schema: &SchemaContext) -> Result<String, Error> {
        let name = text_argument(e, "Property", 0)?
            .ok_or_else(|| invalid("TemplateBinding needs a property"))?;
        if self.context == Context::Template && self.target.is_none() && !name.contains('.') {
            return Ok(self.required("template_source", &format!("ctx, {name:?}")));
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
                let args = format!("&{var}, {:?}, {}", self.built_key(e)?, self.scope_expr());
                self.required("resolve", &args)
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
            Some(Builtin::CustomResource) | None => self.provide_value(e, schema, var, None)?,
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
                "FallbackValue" | "TargetNullValue"
                    if let Arg::Extension(live) = arg
                        && live_theme_argument(arg).is_some() =>
                {
                    let p = if key == "FallbackValue" {
                        PROP_BINDING_FALLBACKVALUE
                    } else {
                        PROP_BINDING_TARGETNULLVALUE
                    };
                    let resource = self.built_key(live)?;
                    let args = format!("&{b}, PropertyIndex({p}), {resource:?}, {}", self.scope_expr());
                    let call = self.required("theme_resource", &args);
                    self.line(call);
                    continue;
                }
                "Converter" | "RelativeSource" | "Source" | "ConverterParameter"
                | "FallbackValue" | "TargetNullValue" => {
                    let p = match key {
                        "Converter" => PROP_BINDING_CONVERTER,
                        "RelativeSource" => PROP_BINDING_RELATIVESOURCE,
                        "Source" => PROP_BINDING_SOURCE,
                        "ConverterParameter" => PROP_BINDING_CONVERTERPARAMETER,
                        "FallbackValue" => PROP_BINDING_FALLBACKVALUE,
                        _ => PROP_BINDING_TARGETNULLVALUE,
                    };
                    let value = self.argument(arg, schema, var)?;
                    // RelativeSource and Converter have a type of their own and take no text.
                    let accepted = match arg {
                        Arg::Text(_) => !matches!(key, "RelativeSource" | "Converter"),
                        Arg::Extension(e) => {
                            key == "RelativeSource"
                                && kind(e, schema) == Some(Builtin::RelativeSource)
                        }
                    };
                    self.set_argument(&b, &format!("PropertyIndex({p})"), &value, &format!("Binding.{key}"), accepted);
                    continue;
                }
                _ => return Err(invalid(format!("Binding has no argument '{key}'"))),
            };
            self.line(format!(
                "uno_binding::Binding::{method}(&{b}, {value}).expect(\"binding argument\")"
            ));
        }
        Ok(b)
    }

    /// Sets a property of a Binding or of a custom extension. `accepted`: the property of a
    /// Binding is known to take the value.
    fn set_argument(&mut self, object: &str, prop: &str, value: &str, name: &str, accepted: bool) {
        let line = if accepted {
            format!("{object}.set_value({prop}, {value}).expect(\"literal argument\")")
        } else {
            self.required("argument", &format!("&{object}, {prop}, {value}, {name:?}"))
        };
        self.line(line);
    }

    /// The value of a custom extension: an `Option` for a member, and the value itself for an
    /// argument (no `prop`), which cannot do without one.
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
                let value = format!(
                    "uno_styling::resource_resolver::custom_resource({:?}, &{var}, {p})",
                    resource_key(e)?
                );
                return Ok(match prop {
                    Some(_) => value,
                    None => self.required("required", &format!("Ok({value}), {:?}", e.name)),
                });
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
                    let value = value::attribute(member, text)
                        .map_err(|m| invalid(format!("{key}: {m}")))?;
                    value.expression()
                }
                _ => self.argument(arg, schema, var)?,
            };
            let member = property(member).expect("resolved member");
            // The extension is a class of the app, which can refuse any value.
            self.set_argument(&obj, &member, &val, &format!("{name}.{key}"), false);
        }
        let values = e
            .positional
            .iter()
            .map(|arg| self.argument(arg, schema, var))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let root = self.root.as_deref().unwrap_or(var);
        let value = format!("helpers::provide_value(&{obj}, &{var}, {p}, &{root}, &[{values}])");
        Ok(match prop {
            Some(_) => self.call("provided", &value),
            None => self.required("required", &format!("{value}, {name:?}")),
        })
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

pub fn provide_value(extension: &DependencyObject, target: &Strong<DependencyObject>, property: Option<PropertyIndex>, root: &Strong<DependencyObject>, arguments: &[Value]) -> Result<Option<Value>, uno_props::MarkupExtensionError> {
    let Some(slot) = extension.class().find_provide_value() else {
        let ty = uno_meta::metadata_api::type_info(extension.type_index());
        return Err(uno_props::MarkupExtensionError::NotAMarkupExtension(ty.map_or_else(String::new, |t| t.name().to_owned())));
    };
    slot(extension, &mut Services { target, property, root, arguments })
}
"#;
