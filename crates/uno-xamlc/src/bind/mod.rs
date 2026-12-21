//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/BindAssignment.cs
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/DefaultBindMode.cs
pub(crate) mod bindable;
pub mod parser;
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
    pub mode: Mode,
    pub bind_back: Option<Path>,
    pub options: BTreeMap<String, String>,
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
                "Path" => binding.path = parser.path(0)?,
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
    pub text: String,
    pub pos: SourcePos,
    pub target: String,
    pub prop: PropertyIndex,
}

// The IR position is the attribute QName. XML normalizes whitespace and expands
// references, so advance in the source spelling on the diagnostic path only.
fn position(source: &str, mut pos: SourcePos, text: &str, offset: usize) -> SourcePos {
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

pub(crate) fn emit(
    source: &str,
    schema: &SchemaContext,
    code: &CodeBehind,
    class: &str,
    graph: &mut crate::emit::object::Graph<'_>,
    methods: &mut String,
    root: uno_meta::metadata_api::TypeIndex,
) -> Result<String, CompileError> {
    let mut output = String::new();
    for (id, item) in std::mem::take(&mut graph.bindings).into_iter().enumerate() {
        let error = |e: BindPathError| {
            schema.error(
                position(source, item.pos, &item.text, e.offset),
                format!("x:Bind {} near '{}'", e.kind, &item.text[e.offset..]),
            )
        };
        let binding = parse_binding(&item.text).map_err(&error)?;
        let mut scope = validate::Scope {
            roots: Default::default(),
            code,
            class,
            graph,
            schema,
            root,
        };
        let mut value = scope.resolve(&binding, item.prop).map_err(error)?;
        if binding.mode == Mode::TwoWay
            || binding.bind_back.is_some()
            || binding.options.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "Converter" | "ConverterLanguage" | "ConverterParameter"
                )
            })
        {
            return Err(schema.error(
                item.pos,
                "expected a OneTime x:Bind without tracking or fallback options",
            ));
        }
        let prop =
            property(item.prop).ok_or_else(|| schema.error(item.pos, "unknown binding target"))?;
        let target = &item.target;
        if let Some(converter) = binding.options.get("Converter") {
            use uno_xaml::markup_extensions::{parse_markup_extension, resource_key};
            let ext = parse_markup_extension(converter, item.pos)
                .map_err(|e| schema.error(item.pos, e.message))?
                .filter(|e| e.name == "StaticResource")
                .ok_or_else(|| schema.error(item.pos, "expected a StaticResource converter"))?;
            let key = resource_key(&ext).map_err(|e| schema.error(item.pos, e.to_string()))?;
            let parameter = binding.options.get("ConverterParameter").map_or_else(
                || "uno_props::Value::Null".into(),
                |p| format!("uno_props::Value::Str({p:?}.into())"),
            );
            let language = binding
                .options
                .get("ConverterLanguage")
                .map_or("", String::as_str);
            let ty = uno_meta::metadata_api::property_info(item.prop)
                .expect("validated target")
                .value_type();
            let receiver = if target == "page" {
                "page".into()
            } else {
                format!("&{target}")
            };
            value = format!(
                r#"{{
            let Some(uno_props::Value::Object(resource)) = helpers::resources::lookup({receiver}, {key:?}, &uno_styling::ResourceScope::empty()) else {{ break 'binding }};
            let Some(converter) = uno_binding::ValueConverterObject::converter(&resource) else {{ break 'binding }};
            let Ok(Some(converted)) = converter.convert(&{value}, TypeIndex({ty}), &{parameter}, {language:?}) else {{ break 'binding }};
            converted
        }}"#
            );
        }
        let set = format!("{target}.set_value({prop}, {value}).expect(\"compiled x:Bind\");");
        let output = if binding.mode == Mode::OneWay {
            if scope.roots.is_empty() {
                return Err(schema.error(item.pos, "expected an observable source"));
            }
            let roots = scope.roots;
            let link = format!("__binding_{id}");
            graph
                .fields
                .push_str(&format!("    {link}: helpers::Link,\n"));
            graph
                .init
                .push_str(&format!("        {link}: helpers::Link::default(),\n"));
            graph.connect.push_str(&format!(r#"
        extern "C" fn changed_{id}(ctx: *mut std::ffi::c_void) {{
            if let Some(component) = helpers::events::owner::<{class}>(ctx as usize) {{
                component.__refresh_{id}();
            }}
        }}
        let ctx = this.{link}.connect(std::rc::Rc::downgrade(this) as std::rc::Weak<dyn std::any::Any>);
"#));
            for field in roots {
                graph.connect.push_str(&format!(
                    "        this.subscribe({field:?}, changed_{id}, ctx);\n"
                ));
            }
            graph
                .connect
                .push_str(&format!("        this.__refresh_{id}();\n"));
            methods.push_str(&format!(
                r#"
    fn __refresh_{id}(&self) {{
        let component = self;
        let Some(page) = self.page.upgrade() else {{ return }};
        let _ = &page;
"#
            ));
            &mut *methods
        } else {
            &mut output
        };
        if value.contains("break 'binding") {
            output.push_str(&format!("    'binding: {{\n        {set}\n    }}\n"));
        } else {
            output.push_str(&format!("    {set}\n"));
        }
        if binding.mode == Mode::OneWay {
            output.push_str("    }\n");
        }
    }
    Ok(output)
}
