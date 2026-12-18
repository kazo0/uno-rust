//! Markup extensions (XAML-02): the `{Name positional, Key=Value}` attribute syntax and its
//! dispatch onto the existing resource, binding, template and type seams.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/MePullParser.cpp
//!   winui@14364e6c src/dxaml/xcp/core/Parser/MeScanner.cpp
//!   winui@14364e6c src/dxaml/xcp/components/markup/MarkupExtension.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlObjectBuilder.cs
//!
//! Parsing is pure: [`parse_markup_extension`] turns attribute text into a
//! [`MarkupExtensionValue`] tree, bounded at 32 nested `{...}` levels (T-06-03).
//! [`resolve_markup_extension`] dispatches one value against a [`MarkupContext`]. Extensions
//! that stay live (`ThemeResource`) install their expression through `uno-styling` and return
//! `Ok(None)`; the loader never resolves a theme resource once and drops it (Pitfall 2).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::PROP_SETTER_VALUE;
use uno_props::{BaseSource, DependencyObject, MarkupExtensionError, Theme, Value};
use uno_styling::{ResourceKey, ResourceScope, framework_theming};
use uno_element::TemplateContext;

use crate::error::XamlParseError;
use crate::namespace::{self, XamlNamespace};
use crate::node::SourcePos;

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
    /// then the template's (or enclosing) definition scope, then the application.
    fn lookup(&self, key: &ResourceKey) -> Option<Value> {
        if let Some(template) = &self.template {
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

    fn scope(&self) -> Option<ResourceScope> {
        match &self.template {
            Some(template) => Some(template.resource_scope().clone()),
            None => self.resource_scope.clone(),
        }
    }
}

enum Builtin {
    StaticResource,
    ThemeResource,
    Null,
}

fn builtin(value: &MarkupExtensionValue, ctx: &MarkupContext<'_>) -> Option<Builtin> {
    match (ctx.namespace(value.prefix()), value.local_name()) {
        (XamlNamespace::Presentation, "StaticResource") => Some(Builtin::StaticResource),
        (XamlNamespace::Presentation, "ThemeResource") => Some(Builtin::ThemeResource),
        (XamlNamespace::Xaml, "Null") => Some(Builtin::Null),
        _ => None,
    }
}

/// Dispatches one markup extension. `Ok(Some(value))` is a value for the caller to assign;
/// `Ok(None)` means the extension applied itself (a live `ThemeResource`) or provided no value.
pub fn resolve_markup_extension(
    value: &MarkupExtensionValue,
    ctx: &mut MarkupContext<'_>,
) -> Result<Option<Value>, MarkupExtensionError> {
    match builtin(value, ctx) {
        Some(Builtin::StaticResource) => {
            let key = resource_key(value)?;
            match ctx.lookup(&ResourceKey::from(key.as_str())) {
                Some(found) => Ok(Some(found)),
                None => Err(MarkupExtensionError::UnresolvedResource(key)),
            }
        }
        Some(Builtin::ThemeResource) => theme_resource(value, ctx),
        Some(Builtin::Null) => Ok(Some(Value::Null)),
        None => Err(MarkupExtensionError::UnknownExtension(value.name.clone())),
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

fn text_argument<'v>(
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

fn resource_key(value: &MarkupExtensionValue) -> Result<String, MarkupExtensionError> {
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
