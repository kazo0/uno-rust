//! Markup extensions (XAML-02): the `{Name positional, Key=Value}` attribute syntax and its
//! dispatch onto the existing resource, binding, template and type seams.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/MePullParser.cpp
//!   winui@14364e6c src/dxaml/xcp/core/Parser/MeScanner.cpp
//!   winui@14364e6c src/dxaml/xcp/components/markup/MarkupExtension.cpp
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlObjectBuilder.cs
//!
//! Parsing is pure: [`parse_markup_extension`] turns attribute text into a
//! [`MarkupExtensionValue`] tree, bounded at 32 nested `{...}` levels (T-06-03).
//! [`resolve_markup_extension`] dispatches one value against a [`MarkupContext`]. Extensions
//! that stay live (`ThemeResource`) install their expression through `uno-styling` and return
//! `Ok(None)`; the loader never resolves a theme resource once and drops it (Pitfall 2).

use uno_base::Strong;
use uno_binding::{
    Binding, BindingMode, BindingOperations, RelativeSource, RelativeSourceMode,
    UpdateSourceTrigger,
};
use uno_element::{TemplateBinding, TemplateContext};
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BINDING_CONVERTER, PROP_BINDING_RELATIVESOURCE, PROP_SETTER_VALUE, TYPE_MARKUPEXTENSION,
};
use uno_props::namescope;
use uno_props::{
    BaseSource, DependencyObject, MarkupExtensionError, MarkupServiceProvider, Theme, Value,
};
use uno_styling::{ResourceKey, ResourceScope, framework_theming};

use crate::error::XamlParseError;
use crate::namespace::{self, XamlNamespace};
use crate::node::SourcePos;
use crate::type_registry;

/// Deepest `{...}` nesting accepted in one attribute value (T-06-03).
pub const MAX_MARKUP_NESTING: usize = 32;

/// One argument of a markup extension: plain text or a nested extension.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MarkupArgument {
    Text(String),
    Extension(MarkupExtensionValue),
}

/// A parsed `{Name positional, Key=Value}` value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MarkupExtensionValue {
    /// The extension name as written (`StaticResource`, `x:Null`, `local:My`).
    pub name: String,
    pub positional: Vec<MarkupArgument>,
    /// Named arguments in source order.
    pub named: Vec<(String, MarkupArgument)>,
    /// Position of the opening `{`.
    pub pos: SourcePos,
}

impl MarkupExtensionValue {
    /// The prefix of [`Self::name`] (`x` in `x:Null`), or `None`.
    pub fn prefix(&self) -> Option<&str> {
        self.name.split_once(':').map(|(prefix, _)| prefix)
    }

    /// The name without its prefix.
    pub fn local_name(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, local)| local)
    }

    /// The named argument `key`, else the positional argument at `index`.
    pub fn argument(&self, key: &str, index: usize) -> Option<&MarkupArgument> {
        self.named
            .iter()
            .find_map(|(name, value)| (name == key).then_some(value))
            .or_else(|| self.positional.get(index))
    }

    /// The loader-facing error for a dispatch failure of this value.
    pub fn error(&self, file: &str, error: &MarkupExtensionError) -> XamlParseError {
        XamlParseError {
            file: file.to_owned(),
            line: self.pos.line,
            column: self.pos.column,
            message: error.to_string(),
        }
    }
}

/// Parses an attribute value. Returns `Ok(None)` for plain text and for the `{}` escape
/// (`{}{0}` is the literal `{0}`), `Ok(Some)` for a markup extension, and a positioned error
/// for malformed syntax or nesting deeper than [`MAX_MARKUP_NESTING`]. `pos` is the position
/// of the value's first character; the error's `file` is left empty for the loader to fill.
pub fn parse_markup_extension(
    text: &str,
    pos: SourcePos,
) -> Result<Option<MarkupExtensionValue>, XamlParseError> {
    if !text.starts_with('{') || text.starts_with("{}") {
        return Ok(None);
    }
    let mut parser = Parser {
        chars: text.chars().collect(),
        i: 0,
        origin: pos,
    };
    let value = parser.extension(0)?;
    parser.skip_ws();
    if parser.i < parser.chars.len() {
        return Err(parser.error("unexpected text after the markup extension"));
    }
    Ok(Some(value))
}

struct Parser {
    chars: Vec<char>,
    i: usize,
    origin: SourcePos,
}

impl Parser {
    fn pos_at(&self, index: usize) -> SourcePos {
        let mut pos = self.origin;
        for &c in &self.chars[..index.min(self.chars.len())] {
            if c == '\n' {
                pos.line += 1;
                pos.column = 1;
            } else {
                pos.column += 1;
            }
        }
        pos
    }

    fn error(&self, message: &str) -> XamlParseError {
        let pos = self.pos_at(self.i);
        XamlParseError {
            file: String::new(),
            line: pos.line,
            column: pos.column,
            message: format!("markup extension: {message}"),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    fn unbalanced(&self) -> XamlParseError {
        self.error("unbalanced braces: missing '}'")
    }

    /// `{` Name [args] `}`, starting at the `{`.
    fn extension(&mut self, depth: usize) -> Result<MarkupExtensionValue, XamlParseError> {
        if depth >= MAX_MARKUP_NESTING {
            return Err(self.error("markup extensions are nested deeper than 32 levels"));
        }
        let pos = self.pos_at(self.i);
        self.i += 1;
        self.skip_ws();
        let start = self.i;
        while self
            .peek()
            .is_some_and(|c| !c.is_whitespace() && !matches!(c, ',' | '}' | '{' | '=' | '"' | '\''))
        {
            self.i += 1;
        }
        if self.i == start {
            return Err(match self.peek() {
                None => self.unbalanced(),
                Some(_) => self.error("missing extension name"),
            });
        }
        let mut value = MarkupExtensionValue {
            name: self.chars[start..self.i].iter().collect(),
            positional: Vec::new(),
            named: Vec::new(),
            pos,
        };
        self.skip_ws();
        if self.peek() == Some('}') {
            self.i += 1;
            return Ok(value);
        }
        loop {
            self.skip_ws();
            self.argument(&mut value, depth)?;
            self.skip_ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some('}') => {
                    self.i += 1;
                    return Ok(value);
                }
                None => return Err(self.unbalanced()),
                Some(c) => return Err(self.error(&format!("unexpected '{c}'"))),
            }
        }
    }

    fn argument(
        &mut self,
        value: &mut MarkupExtensionValue,
        depth: usize,
    ) -> Result<(), XamlParseError> {
        match self.peek() {
            None => Err(self.unbalanced()),
            Some('{') => {
                let nested = self.extension(depth + 1)?;
                value.positional.push(MarkupArgument::Extension(nested));
                Ok(())
            }
            Some('"' | '\'') => {
                let text = self.quoted()?;
                value.positional.push(MarkupArgument::Text(text));
                Ok(())
            }
            Some(_) => {
                let text = self.bare(true)?;
                if self.peek() != Some('=') {
                    if text.is_empty() {
                        return Err(self.error("empty argument"));
                    }
                    value.positional.push(MarkupArgument::Text(text));
                    return Ok(());
                }
                if text.is_empty() {
                    return Err(self.error("missing argument name before '='"));
                }
                self.i += 1;
                self.skip_ws();
                let argument = match self.peek() {
                    Some('{') => MarkupArgument::Extension(self.extension(depth + 1)?),
                    Some('"' | '\'') => MarkupArgument::Text(self.quoted()?),
                    _ => MarkupArgument::Text(self.bare(false)?),
                };
                if value.named.iter().any(|(name, _)| *name == text) {
                    return Err(self.error(&format!("duplicate argument '{text}'")));
                }
                value.named.push((text, argument));
                Ok(())
            }
        }
    }

    /// A `'...'` or `"..."` string; `\` escapes the next character.
    fn quoted(&mut self) -> Result<String, XamlParseError> {
        let quote = self.chars[self.i];
        self.i += 1;
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return Err(self.error("unterminated quoted string")),
                Some('\\') => {
                    self.i += 1;
                    let Some(c) = self.peek() else {
                        return Err(self.error("unterminated quoted string"));
                    };
                    text.push(c);
                    self.i += 1;
                }
                Some(c) if c == quote => {
                    self.i += 1;
                    return Ok(text);
                }
                Some(c) => {
                    text.push(c);
                    self.i += 1;
                }
            }
        }
    }

    /// Unquoted text up to `,` or `}` (and `=` for a possible argument name); `\` escapes the
    /// next character. Surrounding whitespace is trimmed.
    fn bare(&mut self, stop_at_equals: bool) -> Result<String, XamlParseError> {
        let mut text = String::new();
        loop {
            match self.peek() {
                None | Some(',' | '}') => break,
                Some('=') if stop_at_equals => break,
                Some('{') => return Err(self.error("unexpected '{' inside an argument")),
                Some('\\') => {
                    self.i += 1;
                    let Some(c) = self.peek() else {
                        return Err(self.unbalanced());
                    };
                    text.push(c);
                    self.i += 1;
                }
                Some(c) => {
                    text.push(c);
                    self.i += 1;
                }
            }
        }
        Ok(text.trim().to_owned())
    }
}

/// The type an `{x:Type}` value names. `{x:Type}` provides the full type name as a string,
/// WinUI's `TypeName.Name` (the value system has no `TypeName` struct).
pub fn type_name_index(value: &Value) -> Option<TypeIndex> {
    match value {
        Value::Str(name) => uno_meta::metadata_api::type_by_name(name),
        _ => None,
    }
}

/// What a markup extension is applied to.
pub struct MarkupContext<'a> {
    /// The object whose property receives the value.
    pub target: Strong<DependencyObject>,
    /// The target property; `None` when the value is not assigned to a property.
    pub property: Option<PropertyIndex>,
    /// The precedence a resolved value is written at (`Local` for markup, `Style` for setters).
    pub base_source: BaseSource,
    /// The enclosing resource scope (dictionaries of the elements being loaded around the
    /// target, which may not be parented yet).
    pub resource_scope: Option<ResourceScope>,
    /// The root object of the document being loaded.
    pub root: Option<Strong<DependencyObject>>,
    /// The template instance being built, when the target is a template member.
    pub template: Option<&'a mut TemplateContext>,
    /// `Style.TargetType` / `ControlTemplate.TargetType`: resolves `{TemplateBinding}` names.
    pub target_type: Option<TypeIndex>,
    /// `(prefix, uri)` declarations in scope (an empty prefix is the default namespace).
    pub namespaces: &'a [(String, String)],
}

impl<'a> MarkupContext<'a> {
    /// A context for `target.property` with `Local` precedence and nothing else in scope.
    pub fn new(target: Strong<DependencyObject>, property: Option<PropertyIndex>) -> Self {
        Self {
            target,
            property,
            base_source: BaseSource::Local,
            resource_scope: None,
            root: None,
            template: None,
            target_type: None,
            namespaces: &[],
        }
    }

    fn is_setter_value(&self) -> bool {
        self.property == Some(PropertyIndex(PROP_SETTER_VALUE))
    }

    fn namespace(&self, prefix: Option<&str>) -> XamlNamespace<'a> {
        let wanted = prefix.unwrap_or("");
        let namespaces: &'a [(String, String)] = self.namespaces;
        match namespaces.iter().find(|(p, _)| p == wanted) {
            Some((_, uri)) => namespace::classify(Some(uri)),
            None => match prefix {
                None => XamlNamespace::Presentation,
                Some("x") => XamlNamespace::Xaml,
                Some(_) => XamlNamespace::Unresolved,
            },
        }
    }

    /// One-shot resource lookup in WinUI order: the target's own and ancestor dictionaries,
    /// then the object writer's in-scope dictionaries, then the template's definition scope,
    /// then the application.
    ///
    /// `ResourceResolver::ResolveStaticResource` (ResourceResolver.cpp:55-151) reads the
    /// ambient `Resources` of every object on the writer stack (`GetAmbientValues`, :486). Inside
    /// a template that includes the template root's `Resources`, already populated when the
    /// root's children are written but not yet reachable from a child that is not parented:
    /// the Fluent Slider's `{StaticResource SliderThumbStyle}`. The writer's scope ends with the
    /// template's definition scope, so it replaces that scope here.
    fn lookup(&self, key: &ResourceKey) -> Option<Value> {
        if let Some(template) = &self.template
            && self.resource_scope.is_none()
        {
            return template.lookup_resource(&self.target, key);
        }
        let theme = match uno_props::effective_theme(&self.target) {
            Theme::None => framework_theming::effective_base_theme(),
            theme => theme,
        };
        uno_styling::lookup_with_scope(
            &self.target,
            self.resource_scope.as_ref(),
            key,
            theme,
            framework_theming::high_contrast(),
        )
    }

    /// The scope a live `ThemeResource` re-resolves through: the writer's in-scope dictionaries
    /// (which end with a template's definition scope), as [`Self::lookup`].
    fn scope(&self) -> Option<ResourceScope> {
        match (&self.resource_scope, &self.template) {
            (Some(scope), _) => Some(scope.clone()),
            (None, Some(template)) => Some(template.resource_scope().clone()),
            (None, None) => None,
        }
    }
}

/// Shared by the object writer and compiler so aliases use the same dispatch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    CustomResource,
    StaticResource,
    ThemeResource,
    Binding,
    TemplateBinding,
    RelativeSource,
    Null,
    Type,
}

pub fn builtin(value: &MarkupExtensionValue, namespace: XamlNamespace<'_>) -> Option<Builtin> {
    match (namespace, value.local_name()) {
        (XamlNamespace::Presentation, "CustomResource") => Some(Builtin::CustomResource),
        (XamlNamespace::Presentation, "StaticResource") => Some(Builtin::StaticResource),
        (XamlNamespace::Presentation, "ThemeResource") => Some(Builtin::ThemeResource),
        (XamlNamespace::Presentation, "Binding") => Some(Builtin::Binding),
        (XamlNamespace::Presentation, "TemplateBinding") => Some(Builtin::TemplateBinding),
        (XamlNamespace::Presentation, "RelativeSource") => Some(Builtin::RelativeSource),
        (XamlNamespace::Xaml, "Null") => Some(Builtin::Null),
        (XamlNamespace::Xaml, "Type") => Some(Builtin::Type),
        _ => None,
    }
}

/// Dispatches one markup extension. `Ok(Some(value))` is a value for the caller to assign;
/// `Ok(None)` means the extension applied itself (a live `ThemeResource`, an attached `Binding`,
/// a recorded `TemplateBinding`) or provided no value.
pub fn resolve_markup_extension(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    match builtin(value, ctx.namespace(value.prefix())) {
        Some(Builtin::CustomResource) => Ok(uno_styling::resource_resolver::custom_resource(
            &resource_key(value)?, &ctx.target, ctx.property,
        )),
        Some(Builtin::StaticResource) => {
            let key = resource_key(value)?;
            match ctx.lookup(&ResourceKey::from(key.as_str())) {
                Some(found) => Ok(Some(found)),
                None => Err(MarkupExtensionError::UnresolvedResource(key)),
            }
        }
        Some(Builtin::ThemeResource) => theme_resource(value, ctx),
        Some(Builtin::Binding) => binding(value, ctx),
        Some(Builtin::TemplateBinding) => template_binding(value, ctx),
        Some(Builtin::RelativeSource) => relative_source(value),
        Some(Builtin::Null) => Ok(Some(Value::Null)),
        Some(Builtin::Type) => x_type(value, ctx),
        None => custom_extension(value, ctx),
    }
}

/// [`resolve_markup_extension`], then writes a provided value to `ctx.target.ctx.property` at
/// `ctx.base_source`. A value the property refuses is a typed error (T-06-04).
pub fn apply_markup_extension(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<(), MarkupExtensionError> {
    let provided = resolve_markup_extension(value, ctx)?;
    if let (Some(provided), Some(property)) = (provided, ctx.property) {
        ctx.target
            .set_value_with_source(property, provided, ctx.base_source)
            .map_err(|error| {
                MarkupExtensionError::ProvideValueFailed(format!(
                    "{} refused by the target property: {error:?}",
                    value.name
                ))
            })?;
    }
    Ok(())
}

pub fn text_argument<'v>(
    value: &'v MarkupExtensionValue,
    key: &str,
    index: usize,
) -> Result<Option<&'v str>, MarkupExtensionError> {
    match value.argument(key, index) {
        None => Ok(None),
        Some(MarkupArgument::Text(text)) => Ok(Some(text)),
        Some(MarkupArgument::Extension(_)) => Err(MarkupExtensionError::InvalidArgument(format!(
            "{}: {key} must be text",
            value.name
        ))),
    }
}

pub fn resource_key(value: &MarkupExtensionValue) -> Result<String, MarkupExtensionError> {
    text_argument(value, "ResourceKey", 0)?
        .filter(|key| !key.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            MarkupExtensionError::InvalidArgument(format!("{} needs a resource key", value.name))
        })
}

/// `{ThemeResource Key}`: a live reference on a property, a `ThemeResource` markup object on a
/// `Setter.Value` (resolved live when the setter applies), a one-shot lookup elsewhere.
fn theme_resource(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    let key = resource_key(value)?;
    if ctx.is_setter_value() {
        return Ok(Some(uno_styling::theme_resource_value(key.as_str())));
    }
    let Some(property) = ctx.property else {
        return ctx
            .lookup(&ResourceKey::from(key.as_str()))
            .map(Some)
            .ok_or(MarkupExtensionError::UnresolvedResource(key));
    };
    let scope = ctx.scope();
    let resolved = uno_styling::set_theme_resource_with_scope(
        &ctx.target,
        property,
        key.as_str(),
        ctx.base_source,
        scope.as_ref(),
    );
    if !resolved {
        // WinUI fails the load on an unknown key; do not leave a dangling live reference.
        uno_styling::clear_theme_resource(&ctx.target, property);
        return Err(MarkupExtensionError::UnresolvedResource(key));
    }
    Ok(None)
}

fn invalid(message: String) -> MarkupExtensionError {
    MarkupExtensionError::InvalidArgument(message)
}

pub fn argument_text<'v>(
    value: &MarkupExtensionValue,
    key: &str,
    argument: &'v MarkupArgument,
) -> Result<&'v str, MarkupExtensionError> {
    match argument {
        MarkupArgument::Text(text) => Ok(text),
        MarkupArgument::Extension(_) => Err(invalid(format!("{}: {key} must be text", value.name))),
    }
}

/// The value of one argument: text as a string, a nested extension through its own dispatch.
/// A nested extension provides a value; it never applies itself to the outer target.
fn argument_value(
    argument: &MarkupArgument,
    ctx: &mut MarkupContext<'_>,
) -> Result<Value, MarkupExtensionError> {
    match argument {
        MarkupArgument::Text(text) => Ok(Value::Str(text.as_str().into())),
        MarkupArgument::Extension(nested) => {
            let property = ctx.property.take();
            let provided = resolve_markup_extension(nested, ctx);
            ctx.property = property;
            provided?.ok_or_else(|| invalid(format!("{} provides no value", nested.name)))
        }
    }
}

/// The key of a nested `{ThemeResource Key}` argument.
pub fn live_theme_argument(argument: &MarkupArgument) -> Option<&str> {
    match argument {
        MarkupArgument::Extension(nested) if nested.name == "ThemeResource" => {
            text_argument(nested, "ResourceKey", 0).ok().flatten().filter(|key| !key.is_empty())
        }
        _ => None,
    }
}

/// A `prefix:Name` or bare type name resolved in the namespaces in scope.
fn resolve_type_name(name: &str, ctx: &MarkupContext<'_>) -> Option<TypeIndex> {
    let (prefix, local) = match name.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, name),
    };
    type_registry::resolve_element(ctx.namespace(prefix), local)
}

fn parse_enum<T: Copy>(
    key: &str,
    text: &str,
    names: &[(&str, T)],
) -> Result<T, MarkupExtensionError> {
    names
        .iter()
        .find_map(|(name, item)| name.eq_ignore_ascii_case(text).then_some(*item))
        .ok_or_else(|| invalid(format!("Binding.{key}: unknown value '{text}'")))
}

/// `{Binding ...}`: builds a `Binding` with every argument applied through its own setters,
/// then attaches it through `BindingOperations` (never writes the value once). On a
/// `Setter.Value` or with no target property the `Binding` object is the provided value.
fn binding(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    let binding = Binding::create();
    let wrap = |key: &str, result: Result<(), uno_props::PropertyError>| {
        result.map_err(|error| invalid(format!("Binding.{key}: {error:?}")))
    };
    match value.positional.as_slice() {
        [] => {}
        [path] => wrap("Path", Binding::set_path(&binding, argument_text(value, "Path", path)?))?,
        _ => return Err(invalid("Binding takes at most one positional argument".to_owned())),
    }
    for (key, argument) in &value.named {
        let result = match key.as_str() {
            "Path" => Binding::set_path(&binding, argument_text(value, key, argument)?),
            "Mode" => Binding::set_mode(
                &binding,
                parse_enum(key, argument_text(value, key, argument)?, &[
                    ("OneWay", BindingMode::OneWay),
                    ("OneTime", BindingMode::OneTime),
                    ("TwoWay", BindingMode::TwoWay),
                ])?,
            ),
            "UpdateSourceTrigger" => Binding::set_update_source_trigger(
                &binding,
                parse_enum(key, argument_text(value, key, argument)?, &[
                    ("Default", UpdateSourceTrigger::Default),
                    ("PropertyChanged", UpdateSourceTrigger::PropertyChanged),
                    ("Explicit", UpdateSourceTrigger::Explicit),
                    ("LostFocus", UpdateSourceTrigger::LostFocus),
                ])?,
            ),
            "ElementName" => Binding::set_element_name(&binding, argument_text(value, key, argument)?),
            "ConverterLanguage" => {
                Binding::set_converter_language(&binding, argument_text(value, key, argument)?)
            }
            "Source" => Binding::set_source(&binding, argument_value(argument, ctx)?),
            "RelativeSource" => binding.set_value(
                PropertyIndex(PROP_BINDING_RELATIVESOURCE),
                argument_value(argument, ctx)?,
            ),
            "Converter" => binding.set_value(
                PropertyIndex(PROP_BINDING_CONVERTER),
                argument_value(argument, ctx)?,
            ),
            "ConverterParameter" => {
                Binding::set_converter_parameter(&binding, argument_value(argument, ctx)?)
            }
            // A `{ThemeResource}` TargetNullValue/FallbackValue stays live on the Binding object
            // (Uno `Binding.TargetNullValueThemeResource`/`FallbackValueThemeResource`); the
            // binding expression re-resolves it on a theme walk.
            "FallbackValue" | "TargetNullValue" if live_theme_argument(argument).is_some() => {
                let property = if key == "FallbackValue" {
                    uno_meta::tables::PROP_BINDING_FALLBACKVALUE
                } else {
                    uno_meta::tables::PROP_BINDING_TARGETNULLVALUE
                };
                let resource = live_theme_argument(argument).expect("checked").to_owned();
                let scope = ctx.scope();
                if uno_styling::set_theme_resource_with_scope(
                    &binding,
                    PropertyIndex(property),
                    resource.as_str(),
                    BaseSource::Local,
                    scope.as_ref(),
                ) {
                    Ok(())
                } else {
                    return Err(MarkupExtensionError::UnresolvedResource(resource));
                }
            }
            "FallbackValue" => Binding::set_fallback_value(&binding, argument_value(argument, ctx)?),
            "TargetNullValue" => {
                Binding::set_target_null_value(&binding, argument_value(argument, ctx)?)
            }
            other => return Err(invalid(format!("Binding has no argument '{other}'"))),
        };
        wrap(key, result)?;
    }
    match ctx.property {
        Some(property) if !ctx.is_setter_value() => {
            BindingOperations::set_binding(&ctx.target, property, &binding);
            Ok(None)
        }
        _ => Ok(Some(Value::Object(binding))),
    }
}

/// `{RelativeSource Self}` / `{RelativeSource Mode=TemplatedParent}`. The mode resolves when
/// the binding attaches: `TemplatedParent` finds a source only on a template member.
fn relative_source(value: &MarkupExtensionValue) -> Result<Option<Value>, MarkupExtensionError> {
    let mode = match text_argument(value, "Mode", 0)? {
        Some("Self") => RelativeSourceMode::Self_,
        Some("TemplatedParent") => RelativeSourceMode::TemplatedParent,
        Some(other) => return Err(invalid(format!("RelativeSource: unknown mode '{other}'"))),
        None => return Err(invalid("RelativeSource needs a mode".to_owned())),
    };
    Ok(Some(Value::Object(RelativeSource::create(mode))))
}

/// The templated-parent property a `{TemplateBinding}` follows: `Owner.Property`, or a name on
/// the template's target type (or the templated parent's type).
fn template_source_property(
    name: &str,
    ctx: &MarkupContext<'_>,
) -> Result<PropertyIndex, MarkupExtensionError> {
    let (owner, property) = match name.rsplit_once('.') {
        Some((owner, property)) => (
            resolve_type_name(owner, ctx)
                .ok_or_else(|| invalid(format!("TemplateBinding: unknown type '{owner}'")))?,
            property,
        ),
        None => (
            ctx.target_type
                .or_else(|| ctx.template.as_ref()?.templated_parent().map(|p| p.type_index()))
                .ok_or(MarkupExtensionError::NotInTemplate)?,
            name,
        ),
    };
    type_registry::resolve_property(owner, property)
        .ok_or_else(|| invalid(format!("TemplateBinding: unknown property '{name}'")))
}

/// `{TemplateBinding Property}`: recorded on the template instance (attached once the tree is
/// wired), or a `TemplateBinding` markup object on a `Setter.Value`.
fn template_binding(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    let name = text_argument(value, "Property", 0)?
        .ok_or_else(|| invalid("TemplateBinding needs a property".to_owned()))?;
    let source = template_source_property(name, ctx)?;
    let property = match ctx.property {
        Some(property) if !ctx.is_setter_value() => property,
        _ => return Ok(Some(Value::Object(TemplateBinding::create(source)))),
    };
    let Some(template) = ctx.template.as_mut() else {
        return Err(MarkupExtensionError::NotInTemplate);
    };
    template.template_bind(&ctx.target, property, source);
    Ok(None)
}

/// `{x:Type Name}`: the full type name (see [`type_name_index`]).
fn x_type(
    value: &MarkupExtensionValue,
    ctx: &MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    let name = text_argument(value, "TypeName", 0)?
        .ok_or_else(|| invalid("x:Type needs a type name".to_owned()))?;
    let ty = resolve_type_name(name, ctx)
        .ok_or_else(|| MarkupExtensionError::UnknownType(name.to_owned()))?;
    let info = metadata_api::type_info(ty)
        .ok_or_else(|| MarkupExtensionError::UnknownType(name.to_owned()))?;
    Ok(Some(Value::Str(info.name().into())))
}

/// The service provider a custom extension's `provide_value` slot receives, built over the
/// current [`MarkupContext`].
pub struct XamlServiceProvider {
    target: Strong<DependencyObject>,
    property: Option<PropertyIndex>,
    root: Option<Strong<DependencyObject>>,
    positional: Vec<Value>,
}

impl MarkupServiceProvider for XamlServiceProvider {
    fn target_object(&self) -> Option<Strong<DependencyObject>> {
        Some(self.target.clone())
    }

    fn target_property(&self) -> Option<PropertyIndex> {
        self.property
    }

    fn root_object(&self) -> Option<Strong<DependencyObject>> {
        self.root.clone()
    }

    fn resolve_name(&self, name: &str) -> Option<Strong<DependencyObject>> {
        namescope::find_name(&self.target, name)
            .or_else(|| namescope::find_name(self.root.as_ref()?, name))
    }

    fn positional_arguments(&self) -> &[Value] {
        &self.positional
    }
}

/// Text written for a named argument, converted through the member's type converter (the
/// same one attribute values use, so enums, structs and brushes convert too, 06-REVIEW WR-10).
fn typed_argument(
    value: Value,
    property: PropertyIndex,
    key: &str,
) -> Result<Value, MarkupExtensionError> {
    let Value::Str(text) = &value else {
        return Ok(value);
    };
    if type_registry::converter_for(property).is_none() {
        return Ok(value);
    }
    type_registry::convert_string(property, text).map_err(|message| invalid(format!("{key}: {message}")))
}

/// A custom `MarkupExtension`: resolve the type (`Name`, then `NameExtension`), activate it,
/// set its named arguments as properties, and call its `provide_value` slot.
fn custom_extension(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    let name = &value.name;
    let ty = resolve_type_name(name, ctx)
        .or_else(|| resolve_type_name(&format!("{name}Extension"), ctx))
        .ok_or_else(|| MarkupExtensionError::UnknownExtension(name.clone()))?;
    if !metadata_api::is_assignable_from(TypeIndex(TYPE_MARKUPEXTENSION), ty) {
        return Err(MarkupExtensionError::NotAMarkupExtension(name.clone()));
    }
    // A subclass with no activatable vtable has no reachable `provide_value` slot either. A host
    // subclass (Rust or foreign) registers its vtable with `register_foreign_vtable` (ABI-04).
    let (extension, provide_value) = uno_element::activate_type(ty)
        .ok()
        .and_then(|extension| {
            let slot = extension.class().find_provide_value()?;
            Some((extension, slot))
        })
        .ok_or_else(|| MarkupExtensionError::NotAMarkupExtension(name.clone()))?;
    for (key, argument) in &value.named {
        let property = type_registry::resolve_property(ty, key)
            .ok_or_else(|| invalid(format!("{name} has no property '{key}'")))?;
        let provided = typed_argument(argument_value(argument, ctx)?, property, key)?;
        extension
            .set_value(property, provided)
            .map_err(|error| invalid(format!("{name}.{key}: {error:?}")))?;
    }
    let positional = value
        .positional
        .iter()
        .map(|argument| argument_value(argument, ctx))
        .collect::<Result<Vec<_>, _>>()?;
    let mut services = XamlServiceProvider {
        target: ctx.target.clone(),
        property: ctx.property,
        root: ctx.root.clone(),
        positional,
    };
    provide_value(&extension, &mut services)
}
