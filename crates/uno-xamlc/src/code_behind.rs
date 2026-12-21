//! Restricted Rust source scanner. Record named fields and inherent component methods.
//! Bodies are opaque balanced groups. Never expand a macro or execute app code.
use crate::CompileError;
use std::{collections::BTreeMap, path::Path};
use uno_xaml::SourcePos;

pub struct Method {
    pub parameters: Vec<String>,
    pub result: String,
    pub pos: SourcePos,
}

pub struct Field {
    pub ty: String,
    pub pos: SourcePos,
}

pub type Fields = BTreeMap<String, Field>;

#[derive(Default)]
pub struct CodeBehind {
    pub methods: BTreeMap<String, Method>,
    pub helper_methods: BTreeMap<String, BTreeMap<String, Method>>,
    pub structs: BTreeMap<String, Fields>,
    pub private_fields: BTreeMap<String, SourcePos>,
}

pub fn read(dir: Option<&Path>, file: &str, class: &str) -> Result<CodeBehind, CompileError> {
    let Some(dir) = dir else {
        return Ok(CodeBehind::default());
    };
    let path = dir.join(format!("{file}.rs"));
    match std::fs::read_to_string(&path) {
        Ok(source) => scan(&path.to_string_lossy(), &source, class),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(CodeBehind::default()),
        Err(e) => Err(crate::error(&path, e)),
    }
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    pos: SourcePos,
    // First token after this token or its entire delimited group.
    next: usize,
}

fn tokens<'a>(file: &str, mut source: &'a str) -> Result<Vec<Token<'a>>, CompileError> {
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut groups = Vec::new();
    let mut pos = SourcePos {
        line: 1,
        column: 1,
        file: 0,
    };
    while let Some(c) = source.chars().next() {
        let error = |msg| CompileError::at(file, pos, msg);
        let mut len = c.len_utf8();
        let mut skip = c.is_whitespace();
        if source.starts_with("//") {
            len = source.find('\n').unwrap_or(source.len());
            skip = true;
        } else if source.starts_with("/*") {
            let mut depth = 1;
            len = 2;
            while depth != 0 {
                let tail = &source[len..];
                if tail.starts_with("/*") {
                    depth += 1;
                    len += 2;
                } else if tail.starts_with("*/") {
                    depth -= 1;
                    len += 2;
                } else {
                    len += tail
                        .chars()
                        .next()
                        .ok_or_else(|| error("unclosed comment"))?
                        .len_utf8();
                }
            }
            skip = true;
        } else if let Some(raw) = source
            .strip_prefix("br")
            .or_else(|| source.strip_prefix('r'))
            && let Some(body) = raw.trim_start_matches('#').strip_prefix('"')
        {
            let hashes = &raw[..raw.len() - body.len() - 1];
            let end = format!("\"{hashes}");
            len = source.len() - body.len()
                + body
                    .find(&end)
                    .ok_or_else(|| error("unclosed raw string"))?
                + end.len();
        } else if c == '"'
            || (c == '\'' && (source[1..].starts_with('\\') || source.chars().nth(2) == Some('\'')))
        {
            let mut chars = source[1..].char_indices();
            loop {
                let (i, ch) = chars.next().ok_or_else(|| error("unclosed literal"))?;
                if ch == c {
                    len = i + 2;
                    break;
                }
                if ch == '\\' {
                    chars.next();
                }
            }
        } else if c.is_alphanumeric() || c == '_' {
            len = source
                .find(|ch: char| !ch.is_alphanumeric() && ch != '_')
                .unwrap_or(source.len());
        } else if source.starts_with("->") || source.starts_with("::") {
            len = 2;
        }
        let (text, rest) = source.split_at(len);
        if !skip {
            match text {
                "(" | "[" | "{" => groups.push((tokens.len(), text)),
                ")" | "]" | "}" => {
                    let Some((start, open)) = groups.pop() else {
                        return Err(error("unexpected closing delimiter"));
                    };
                    if !matches!((open, text), ("(", ")") | ("[", "]") | ("{", "}")) {
                        return Err(error("mismatched delimiter"));
                    }
                    tokens[start].next = tokens.len() + 1;
                }
                _ => {}
            }
            tokens.push(Token {
                text,
                pos,
                next: tokens.len() + 1,
            });
        }
        for ch in text.chars() {
            if ch == '\n' {
                pos.line += 1;
                pos.column = 1;
            } else {
                pos.column += 1;
            }
        }
        source = rest;
    }
    if let Some((index, _)) = groups.pop() {
        return Err(CompileError::at(
            file,
            tokens[index].pos,
            "unclosed delimiter",
        ));
    }
    Ok(tokens)
}

fn scan(file: &str, source: &str, class: &str) -> Result<CodeBehind, CompileError> {
    let tokens = tokens(file, source)?;
    let at = |i: usize| tokens.get(i).map_or("", |t| t.text);
    let join = |start: usize, end| {
        tokens[start..end]
            .iter()
            // Keep the keyword distinct from a type named mutFoo.
            .map(|t| if t.text == "mut" { "mut " } else { t.text })
            .collect::<String>()
    };
    // A helper's inherent impl may precede its declaration. Skip nested groups,
    // including macros and method bodies, just like the declaration scan below.
    let mut helpers = std::collections::BTreeSet::new();
    let mut i = 0;
    while i < tokens.len() {
        if at(i) == "pub" && at(i + 1) == "struct" && at(i + 3) == "{" {
            helpers.insert(at(i + 2));
        }
        i = tokens[i].next;
    }
    let mut code = CodeBehind::default();
    let mut i = 0;
    while i < tokens.len() {
        if at(i) == "pub" && at(i + 1) == "struct" && at(i + 3) == "{" {
            let name = at(i + 2);
            let pos = tokens[i + 2].pos;
            let end = tokens[i + 3].next - 1;
            i += 4;
            let mut fields = Fields::new();
            while i < end {
                while at(i) == "#" && at(i + 1) == "[" {
                    i = tokens[i + 1].next;
                }
                let public = at(i) == "pub" && at(i + 1) != "(";
                if public {
                    i += 1;
                }
                if !public && i < end {
                    code.private_fields
                        .entry(name.into())
                        .or_insert(tokens[i].pos);
                }
                let field = at(i);
                let start = i;
                let mut depth = 0usize;
                while i < end {
                    match at(i) {
                        "," if depth == 0 => break,
                        "<" => depth += 1,
                        ">" => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    i = tokens[i].next;
                }
                if public {
                    let pos = tokens[start].pos;
                    if start + 2 >= i
                        || at(start + 1) != ":"
                        || crate::emit::ident::snake(field).is_none()
                    {
                        return Err(CompileError::at(
                            file,
                            pos,
                            format!("expected pub {field}: Type"),
                        ));
                    }
                    let ty = join(start + 2, i);
                    if fields.insert(field.into(), Field { ty, pos }).is_some() {
                        return Err(CompileError::at(
                            file,
                            pos,
                            format!("duplicate field '{field}'"),
                        ));
                    }
                }
                i += 1;
            }
            if crate::emit::ident::snake(name).is_none()
                || code.structs.insert(name.into(), fields).is_some()
            {
                return Err(CompileError::at(
                    file,
                    pos,
                    format!("invalid or duplicate struct '{name}'"),
                ));
            }
            i = end + 1;
            continue;
        }
        let owner = at(i + 1);
        if at(i) != "impl" || (owner != class && !(at(i + 2) == "{" && helpers.contains(owner))) {
            i = tokens[i].next;
            continue;
        }
        if at(i + 2) != "{" {
            return Err(CompileError::at(
                file,
                tokens[i].pos,
                "expected component impl body",
            ));
        }
        let end = tokens[i + 2].next - 1;
        i += 3;
        while i < end {
            let pos = tokens[i].pos;
            let error = |msg| CompileError::at(file, pos, msg);
            while at(i) == "#" && at(i + 1) == "[" {
                i = tokens[i + 1].next;
            }
            if at(i) == "pub" {
                i += 1;
                if at(i) == "(" {
                    i = tokens[i].next;
                }
            }
            if at(i) != "fn" || at(i + 2) != "(" {
                return Err(error("expected a non-generic component method"));
            }
            let name = at(i + 1);
            if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                return Err(error("expected a method identifier"));
            }
            i += 2;
            let close = tokens[i].next - 1;
            i += 1;
            let mut parameters = Vec::new();
            while i < close {
                let start = i;
                let mut depth = 0usize;
                while i < close {
                    match at(i) {
                        "," if depth == 0 => break,
                        "<" => depth += 1,
                        ">" => {
                            depth = depth
                                .checked_sub(1)
                                .ok_or_else(|| error("invalid parameter type"))?
                        }
                        _ => {}
                    }
                    i = tokens[i].next;
                }
                if depth != 0 || start == i {
                    return Err(error("invalid parameter"));
                }
                let ty = if start + 2 < i && at(start + 1) == ":" {
                    join(start + 2, i)
                } else {
                    let receiver = join(start, i);
                    if !matches!(receiver.as_str(), "&self" | "&mut self" | "self") {
                        return Err(error("expected name: type or self parameter"));
                    }
                    receiver
                };
                parameters.push(ty);
                if i < close {
                    i += 1;
                }
            }
            i = close + 1;
            let result = if at(i) == "->" {
                i += 1;
                let start = i;
                while i < end && at(i) != "{" {
                    i = tokens[i].next;
                }
                if start == i {
                    return Err(error("expected return type"));
                }
                join(start, i)
            } else {
                "()".into()
            };
            if at(i) != "{" {
                return Err(error("expected method body"));
            }
            i = tokens[i].next;
            let methods = if owner == class {
                &mut code.methods
            } else {
                code.helper_methods.entry(owner.to_owned()).or_default()
            };
            if methods
                .insert(
                    name.to_owned(),
                    Method {
                        parameters,
                        result,
                        pos,
                    },
                )
                .is_some()
            {
                return Err(error("duplicate component method"));
            }
        }
        i = end + 1;
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_component_impl_methods_are_visible() {
        let source = r###"
            // impl Page { fn fake(&self) {} }
            impl Other { fn fake(&self) {} }
            impl Page {
                /* { /* nested */ } */
                pub(crate) fn one(&self) { let _ = (r#"}"#, '{', "\""); }
            }
            impl Page { fn two(&self, x: Result<u32, ()>) -> u32 { 3 } }
        "###;
        let methods = scan("Page.xaml.rs", source, "Page").unwrap().methods;
        assert_eq!(methods.len(), 2);
        assert_eq!(methods["one"].pos.line, 6);
        assert_eq!(methods["two"].parameters, ["&self", "Result<u32,()>"]);
        assert_eq!(methods["two"].result, "u32");
        for end in source.char_indices().map(|(i, _)| i) {
            let _ = scan("Page.xaml.rs", &source[..end], "Page");
        }
    }
}
