//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/BindAssignment.cs
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/DefaultBindMode.cs
pub(crate) mod bindable;
pub mod parser;
pub(crate) mod phase;
mod validate;

use crate::{CompileError, code_behind::CodeBehind, emit::object::property};
use parser::{BindPathError, Parser, Path};
use std::collections::BTreeMap;
use uno_meta::metadata_api::PropertyIndex;
use uno_xaml::{SchemaContext, SourcePos, markup_extensions::MAX_MARKUP_NESTING};

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    OneTime,
    OneWay,
    TwoWay,
}

#[derive(Debug, Default)]
pub struct Binding {
    pub path: Path,
    /// The path as it is written, which names the binding in a diagnostic.
    pub path_text: String,
    pub mode: Mode,
    pub bind_back: Option<Path>,
    pub options: BTreeMap<String, String>,
    option_offsets: BTreeMap<String, usize>,
}

pub(crate) fn is_binding(text: &str) -> bool {
    text.strip_prefix("{x:Bind").is_some_and(|tail| {
        tail.is_empty() || tail.starts_with('}') || tail.starts_with(char::is_whitespace)
    })
}

fn option_value(parser: &mut Parser<'_>) -> Result<String, BindPathError> {
    if parser.rest().starts_with(['\'', '"']) {
        return parser.quoted();
    }
    let text = parser.rest();
    let start = parser.offset;
    let mut depth = 0;
    while let Some(ch) = parser.rest().chars().next() {
        match ch {
            ',' | '}' if depth == 0 => break,
            '{' if depth >= MAX_MARKUP_NESTING => {
                return Err(parser.error("markup nesting limit exceeded"));
            }
            '{' => depth += 1,
            '}' => depth -= 1,
            '\'' | '"' => {
                parser.quoted()?;
                continue;
            }
            _ => {}
        }
        parser.offset += ch.len_utf8();
    }
    if start == parser.offset || depth != 0 {
        return Err(parser.error("expected binding argument"));
    }
    Ok(text[..parser.offset - start].trim_end().into())
}

/// Parse paths in place so commas in calls, quoted literals and resources never
/// become separators between binding options.
pub fn parse_binding(text: &str) -> Result<Binding, BindPathError> {
    let mut parser = Parser::new(text);
    if !is_binding(text) || !parser.take("{x:Bind") {
        return Err(parser.error("expected x:Bind"));
    }
    let mut binding = Binding::default();
    let mut seen = std::collections::BTreeSet::new();
    if !parser.take("}") {
        loop {
            let start = parser.offset;
            let key = match parser.name() {
                Ok(key) if parser.take("=") => key,
                _ if seen.is_empty() => {
                    parser.offset = start;
                    "Path"
                }
                _ => return Err(parser.error("expected named argument")),
            };
            if !seen.insert(key) {
                return Err(BindPathError {
                    kind: "duplicate binding argument",
                    offset: start,
                });
            }
            match key {
                "Path" => {
                    let start = parser.offset;
                    binding.path = parser.path(0)?;
                    binding.path_text = text[start..parser.offset].trim().into();
                }
                "BindBack" => binding.bind_back = Some(parser.path(0)?),
                "Mode" => {
                    let offset = parser.offset;
                    binding.mode = match option_value(&mut parser)?.to_ascii_lowercase().as_str() {
                        "onetime" => Mode::OneTime,
                        "oneway" => Mode::OneWay,
                        "twoway" => Mode::TwoWay,
                        _ => {
                            return Err(BindPathError {
                                kind: "invalid binding mode",
                                offset,
                            });
                        }
                    };
                }
                "Converter"
                | "ConverterParameter"
                | "ConverterLanguage"
                | "FallbackValue"
                | "TargetNullValue"
                | "UpdateSourceTrigger" => {
                    binding.option_offsets.insert(key.into(), start);
                    binding
                        .options
                        .insert(key.into(), option_value(&mut parser)?);
                }
                _ => {
                    return Err(BindPathError {
                        kind: "unknown binding argument",
                        offset: start,
                    });
                }
            }
            if !parser.take(",") {
                break;
            }
        }
        parser.expect("}")?;
    }
    if !parser.rest().is_empty() {
        return Err(parser.error("unexpected text after x:Bind"));
    }
    Ok(binding)
}

pub(crate) struct Assignment {
    pub phase: i32,
    pub text: String,
    pub pos: SourcePos,
    pub target: String,
    pub prop: PropertyIndex,
    pub weak: bool,
    pub target_type: uno_meta::metadata_api::TypeIndex,
    pub load_names: Vec<String>,
}

// The IR position is the attribute QName. XML normalizes whitespace and expands
// references, so advance in the source spelling on the diagnostic path only.
pub(crate) fn position(source: &str, mut pos: SourcePos, text: &str, offset: usize) -> SourcePos {
    if source.is_empty() {
        return pos;
    }
    let line = source
        .split_inclusive('\n')
        .take((pos.line - 1) as usize)
        .map(str::len)
        .sum::<usize>();
    let mut chars = source[line..]
        .chars()
        .skip((pos.column - 1) as usize)
        .peekable();
    let mut advance = |ch| {
        if ch == '\n' {
            pos.line += 1;
            pos.column = 1;
        } else {
            pos.column += 1;
        }
    };
    for c in chars.by_ref() {
        advance(c);
        if matches!(c, '"' | '\'') {
            break;
        }
    }
    for _ in text[..offset].chars() {
        let Some(c) = chars.next() else { break };
        advance(c);
        if c == '&' {
            for ch in chars.by_ref() {
                advance(ch);
                if ch == ';' {
                    break;
                }
            }
        } else if c == '\r' && chars.peek() == Some(&'\n') {
            advance('\n');
            chars.next();
        }
    }
    pos
}

pub(crate) fn syntax_error(
    source: &str,
    schema: &SchemaContext,
    pos: SourcePos,
    text: &str,
    e: BindPathError,
) -> CompileError {
    schema.error(
        position(source, pos, text, e.offset),
        format!("x:Bind {} near '{}'", e.kind, &text[e.offset..]),
    )
}

pub(crate) fn emit(
    source: &str,
    schema: &SchemaContext,
    code: &CodeBehind,
    class: &str,
    graph: &mut crate::emit::object::Graph<'_>,
    methods: &mut String,
    root: uno_meta::metadata_api::TypeIndex,
) -> Result<(), CompileError> {
    if graph.bindings.is_empty() {
        return Ok(());
    }
    reserve(schema, code, graph, &["update_bindings", "__initialized"])?;
    let mut stop = String::new();
    // One statement or block for each binding, in the order of the XAML.
    let mut evaluate = String::new();
    let mut updates = String::new();
    for (id, item) in std::mem::take(&mut graph.bindings).into_iter().enumerate() {
        let error = |e| syntax_error(source, schema, item.pos, &item.text, e);
        let binding = parse_binding(&item.text).map_err(&error)?;
        let tracked = binding.mode != Mode::OneTime;
        let mut scope = validate::Scope {
            roots: Default::default(),
            tracking: tracked,
            observes_dp: false,
            code,
            class,
            graph,
            schema,
            root,
        };
        let resolved = scope.resolve(&binding, item.prop).map_err(&error)?;
        let prop =
            property(item.prop).ok_or_else(|| schema.error(item.pos, "unknown binding target"))?;
        let focus = lost_focus(&binding, &item).map_err(&error)?;
        let trigger = binding
            .options
            .get("UpdateSourceTrigger")
            .map(String::as_str);
        let transfer = transfer(&binding, &item, schema, source)?;
        let value = optional(&resolved.value);
        let mut assign = format!(
            "let value = {transfer}.forward(target, {prop}, {value});\n            {}.set(target, {prop}, value);",
            place(&binding, &item)
        );
        if let Some(name) = item.load_names.first() {
            // A real element may outlive removal. Clear the entire old namescope
            // contribution before registering the placeholder for the next cycle.
            let names: String = item
                .load_names
                .iter()
                .map(|name| {
                    format!("uno_props::namescope::unregister_name(&page, {name:?});\n                    ")
                })
                .collect();
            assign.push_str(&format!(
                r#"
            if !uno_element::element_stub::ElementStub::load(target) {{
                uno_element::element_stub::ElementStub::dematerialize(target);
                if !uno_element::element_stub::ElementStub::is_materialized(target) {{
                    {names}helpers::register_name(&page, {name:?}, target);
                }}
            }}"#
            ));
        }
        let target = &item.target;
        if !tracked {
            // The app may have removed an unnamed target before this runs.
            let open = if item.weak {
                format!("if let Some(ref target) = {target} {{")
            } else {
                format!("{{\n            let target = &{target};")
            };
            evaluate.push_str(&format!(
                "        {open}\n            {assign}\n        }}\n"
            ));
            continue;
        }
        if scope.roots.is_empty() && !scope.observes_dp && resolved.write.is_none() {
            return Err(schema.error(item.pos, "expected an observable source"));
        }
        let roots = scope.roots;
        let owner = if roots.is_empty() {
            "None"
        } else {
            "Some(self)"
        };
        let link = format!("__binding_{id}");
        stop.push_str(&format!("        self.{link}.stop({owner});\n"));
        if !graph.names.insert(link.clone()) {
            return Err(schema.error(item.pos, "duplicate binding field"));
        }
        graph
            .fields
            .push_str(&format!("    {link}: helpers::Link,\n"));
        graph
            .init
            .push_str(&format!("        {link}: helpers::Link::default(),\n"));
        let target = if item.weak {
            target.to_owned()
        } else if target == "page" {
            "component.page.upgrade()".into()
        } else {
            format!("Some({target}.clone())")
        };
        let dispatch = |method: &str| {
            format!(
                "|owner| owner.downcast_ref::<{class}>().expect(\"binding owner\").__{method}_{id}()"
            )
        };
        let refresh = dispatch("refresh");
        let reverse = if let Some(write) = resolved.write {
            let kind = resolved.kind;
            let ty = resolved.ty;
            methods.push_str(&format!(
                r#"
    fn __write_{id}(&self) -> bool {{
        if !self.__initialized.get() {{ return false; }}
        let component = self;
        let Some(page) = component.page.upgrade() else {{ return false }};
        let _ = &page;
        let Some(ref target) = self.__target_{id}() else {{ return false }};
        self.{link}.write(|| {{
            let Some(value) = {transfer}.reverse(target, {prop}, {kind}, {ty}) else {{ return false }};
            {write}
        }})
    }}
"#
            ));
            updates.push_str(&format!(r#"        if property == {prop} && self.__target_{id}().is_some_and(|obj| obj.ptr_eq(target)) {{
            self.__write_{id}();
            return true;
        }}
"#));
            format!("Some({})", dispatch("write"))
        } else {
            "None".to_string()
        };
        graph.connect.push_str(&format!(
            "        self.{link}.connect(std::rc::Rc::downgrade(self) as std::rc::Weak<dyn std::any::Any>, {refresh}, {reverse});\n"
        ));
        for field in roots {
            evaluate.push_str(&format!("        self.{link}.observe(self, {field:?});\n"));
        }
        if binding.mode == Mode::TwoWay && trigger != Some("Explicit") {
            graph.finish.push_str(&format!("        if let Some(target) = self.__target_{id}() {{ self.{link}.watch_target(&target, {prop}, {focus}); }}\n"));
        }
        evaluate.push_str(&format!("        self.__refresh_{id}();\n"));
        methods.push_str(&format!(
            r#"
    fn __target_{id}(&self) -> Option<Strong<DependencyObject>> {{
        let component = self;
        {target}
    }}

    fn __refresh_{id}(&self) {{
        let component = self;
        let Some(page) = component.page.upgrade() else {{ return }};
        let _ = &page;
        let Some(ref target) = self.__target_{id}() else {{ return }};
        let link = &self.{link};
        link.refresh(|| {{
            {assign}
        }});
    }}
"#
        ));
    }
    if !updates.is_empty() {
        methods.push_str(&format!(r#"
    #[allow(dead_code)]
    pub fn update_source(&self, target: &Strong<DependencyObject>, property: PropertyIndex) -> bool {{
{updates}        false
    }}
"#));
    }
    graph
        .fields
        .push_str("    __initialized: std::cell::Cell<bool>,\n");
    graph
        .init
        .push_str("        __initialized: std::cell::Cell::new(false),\n");
    // CSharpPagePass2.tt:879-886. The flag is set last, so a target that changes while the
    // bindings are evaluated does not write back.
    methods.push_str(&format!(
        r#"
    /// Evaluates every binding of the page, OneTime included.
    pub fn update_bindings(&self) {{
        let component = self;
        let Some(page) = component.page.upgrade() else {{ return }};
        let _ = &page;
{evaluate}        self.__initialized.set(true);
    }}
"#
    ));
    if !stop.is_empty() {
        reserve(schema, code, graph, &["stop_tracking"])?;
        methods.push_str(&format!(
            r#"
    /// Releases the sources and ends write-back until the page is initialised again, by
    /// `update_bindings` or by its next Loading (CSharpPagePass2.tt:888-895).
    #[allow(dead_code)]
    pub fn stop_tracking(&self) {{
{stop}        self.__initialized.set(false);
    }}
"#
        ));
    }
    Ok(())
}

/// Fails when the page or its code-behind declares a name that the generated code adds.
pub(crate) fn reserve(
    schema: &SchemaContext,
    code: &CodeBehind,
    graph: &crate::emit::object::Graph<'_>,
    names: &[&str],
) -> Result<(), CompileError> {
    for name in names {
        let message = format!("'{name}' is reserved for generated code");
        if let Some(method) = code.methods.get(*name) {
            return Err(CompileError::at(
                &format!("{}.rs", graph.file),
                method.pos,
                message,
            ));
        }
        for (element, (.., pos)) in &graph.elements {
            if crate::emit::ident::snake(element).as_deref() == Some(name) {
                return Err(schema.error(*pos, format!("x:Name '{element}': {message}")));
            }
        }
    }
    Ok(())
}

/// The path and the position of a binding, for the setter of its target.
fn place(binding: &Binding, item: &Assignment) -> String {
    let SourcePos { line, column, .. } = item.pos;
    format!(
        "helpers::Place({:?}, FILE, {line}, {column})",
        binding.path_text
    )
}

fn lost_focus(binding: &Binding, item: &Assignment) -> Result<bool, BindPathError> {
    use uno_meta::tables::PROP_TEXTBOX_TEXT;
    let trigger = binding
        .options
        .get("UpdateSourceTrigger")
        .map(String::as_str);
    if trigger.is_some() && binding.mode != Mode::TwoWay {
        return Err(BindPathError {
            kind: "UpdateSourceTrigger requires TwoWay",
            offset: binding.option_offsets["UpdateSourceTrigger"],
        });
    }
    let focus = match trigger {
        Some("LostFocus") => true,
        Some("PropertyChanged" | "Explicit") => false,
        None | Some("Default") => item.prop.0 == PROP_TEXTBOX_TEXT,
        _ => {
            return Err(BindPathError {
                kind: "unknown UpdateSourceTrigger",
                offset: binding.option_offsets["UpdateSourceTrigger"],
            });
        }
    };
    if trigger == Some("LostFocus")
        && !uno_meta::metadata_api::is_assignable_from(
            uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_UIELEMENT),
            item.target_type,
        )
    {
        return Err(BindPathError {
            kind: "UpdateSourceTrigger requires a LostFocus event",
            offset: binding.option_offsets["UpdateSourceTrigger"],
        });
    }
    Ok(focus)
}

fn optional(value: &str) -> String {
    if value.contains("break 'binding") {
        format!("'binding: {{ Some({value}) }}")
    } else {
        format!("Some({value})")
    }
}

fn transfer(
    binding: &Binding,
    item: &Assignment,
    schema: &SchemaContext,
    source: &str,
) -> Result<String, CompileError> {
    use uno_xaml::markup_extensions::{parse_markup_extension, resource_key};
    let options = &binding.options;
    if options.keys().all(|key| key == "UpdateSourceTrigger") {
        return Ok("helpers::Transfer::PLAIN".into());
    }
    let pos = |key: &str| position(source, item.pos, &item.text, binding.option_offsets[key]);
    let converter = if let Some(converter) = options.get("Converter") {
        let ext = parse_markup_extension(converter, pos("Converter"))
            .map_err(|e| schema.error(pos("Converter"), e.message))?
            .filter(|e| e.name == "StaticResource")
            .ok_or_else(|| schema.error(pos("Converter"), "Converter requires a StaticResource"))?;
        let key = resource_key(&ext).map_err(|e| schema.error(pos("Converter"), e.to_string()))?;
        let prop =
            property(item.prop).ok_or_else(|| schema.error(item.pos, "unknown binding target"))?;
        let SourcePos { line, column, .. } = pos("Converter");
        format!(
            "Some(helpers::Converter::find(target, {prop}, {key:?}, helpers::resources::lookup(target, {key:?}, &uno_styling::ResourceScope::empty()), FILE, {line}, {column}))"
        )
    } else {
        if let Some(key) = ["ConverterParameter", "ConverterLanguage"]
            .into_iter()
            .find(|k| options.contains_key(*k))
        {
            return Err(schema.error(pos(key), format!("{key} requires a Converter")));
        }
        "None".into()
    };
    let literal = |key: &str| -> Result<String, CompileError> {
        let Some(text) = options.get(key) else {
            return Ok("None".into());
        };
        if text == "{x:Null}" {
            return Ok("Some(uno_props::Value::Null)".into());
        }
        if text.starts_with('{') {
            return Err(schema.error(pos(key), format!("invalid {key}")));
        }
        let expr = crate::emit::value::attribute(item.prop, text)
            .map_err(|msg| schema.error(pos(key), format!("{key}: {msg}")))?
            .expression();
        Ok(format!("Some({expr})"))
    };
    let fallback = literal("FallbackValue")?;
    let null = literal("TargetNullValue")?;
    let parameter = options.get("ConverterParameter").map_or_else(
        || "uno_props::Value::Null".into(),
        |p| format!("uno_props::Value::Str({p:?}.into())"),
    );
    let language = options.get("ConverterLanguage").map_or("", String::as_str);
    Ok(format!(
        "(helpers::Transfer {{ converter: {converter}, parameter: {parameter}, language: {language:?}, fallback: {fallback}, null: {null} }})"
    ))
}

pub(crate) const TRANSFER: &str = r#"
/// The path of a binding, and the file, line and column of its attribute.
#[derive(Clone, Copy)]
pub struct Place(pub &'static str, pub &'static str, pub u32, pub u32);

impl Place {
    /// Sets the target. The app supplies the value and the property can refuse it, which is
    /// recorded as `{Binding}` does.
    pub fn set(self, target: &DependencyObject, property: PropertyIndex, value: Value) {
        use uno_props::diagnostics::{DiagnosticKind, XamlPosition, record_always, with_position};
        let Err(error) = target.set_value(property, value) else { return };
        let Self(path, file, line, column) = self;
        with_position(Some(XamlPosition { file: file.into(), line, column }), || {
            record_always(DiagnosticKind::BindingSetterFailed, target, Some(property), path, &format!("cannot set target: {error}"));
        });
    }
}

/// The converter resource of one evaluation, and its place in the XAML.
pub struct Converter {
    // None after a failed lookup, which has been recorded.
    converter: Option<std::rc::Rc<dyn uno_binding::ValueConverter>>,
    key: &'static str,
    file: &'static str,
    line: u32,
    column: u32,
}

impl Converter {
    pub fn find(target: &DependencyObject, property: PropertyIndex, key: &'static str, resource: Option<Value>,
        file: &'static str, line: u32, column: u32) -> Self {
        let converter = match &resource {
            Some(Value::Object(obj)) => uno_binding::ValueConverterObject::converter(obj),
            _ => None,
        };
        let found = Self { converter, key, file, line, column };
        if found.converter.is_none() {
            found.failed(target, property, if resource.is_none() {
                "the converter resource was not found"
            } else {
                "the resource is not a value converter"
            });
        }
        found
    }

    fn failed(&self, target: &DependencyObject, property: PropertyIndex, reason: &str) {
        use uno_props::diagnostics::{DiagnosticKind, XamlPosition, record_positioned, strict};
        // Only strict mode reads the position.
        let position = strict().then(|| XamlPosition { file: self.file.into(), line: self.line, column: self.column });
        record_positioned(DiagnosticKind::BindingConvertFailed, target, Some(property), self.key, reason, position);
    }
}

pub struct Transfer {
    pub converter: Option<Converter>,
    pub parameter: Value,
    pub language: &'static str,
    pub fallback: Option<Value>,
    pub null: Option<Value>,
}

impl Transfer {
    pub const PLAIN: Self = Self {
        converter: None, parameter: Value::Null, language: "", fallback: None, null: None,
    };

    fn convert(&self, target: &DependencyObject, property: PropertyIndex, value: Value, ty: u32, back: bool) -> Option<Value> {
        let Some(resource) = &self.converter else { return Some(value) };
        let converter = resource.converter.as_ref()?;
        if back {
            converter.convert_back(&value, TypeIndex(ty), &self.parameter, self.language)
        } else {
            converter.convert(&value, TypeIndex(ty), &self.parameter, self.language)
        }.unwrap_or_else(|reason| {
            resource.failed(target, property, &reason);
            None
        })
    }

    // The converter can return a value that the property or the source does not take.
    fn converted(&self, target: &DependencyObject, property: PropertyIndex, result: Result<Value, String>) -> Option<Value> {
        result.map_err(|reason| if let Some(converter) = &self.converter {
            converter.failed(target, property, &reason);
        }).ok()
    }

    pub fn forward(&self, target: &DependencyObject, property: PropertyIndex, raw: Option<Value>) -> Value {
        let info = uno_meta::metadata_api::property_info(property).expect("binding property");
        let ty = info.value_type();
        raw.and_then(|v| self.convert(target, property, v, ty, false))
            .and_then(|v| if v == Value::Null {
                self.null.clone().map_or_else(|| Some(target.default_value_for(property)), |v| self.convert(target, property, v, ty, false))
            } else { Some(v) })
            .and_then(|v| self.converted(target, property,
                uno_binding::dynamic_value_converter::convert(&v, info.value_kind(), ty)
                    .map_err(|_| format!("cannot convert value '{v:?}' to the target type"))))
            .or_else(|| self.fallback.clone())
            .unwrap_or_else(|| target.default_value_for(property))
    }

    pub fn reverse(&self, target: &DependencyObject, property: PropertyIndex, kind: i32, ty: u32) -> Option<Value> {
        let mut value = target.get_value(property);
        if let Some(null) = &self.null
            && self.forward(target, property, Some(null.clone())) == value {
            value = Value::Null;
        }
        let converted = self.convert(target, property, value, ty, true)?;
        self.converted(target, property,
            uno_binding::dynamic_value_converter::convert_back(&converted, kind, ty)
                .map_err(|_| format!("cannot convert value '{converted:?}' back to the source type")))
    }
}
"#;
