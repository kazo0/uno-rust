//! Only validated, ASCII identifiers reach generated source. Reject keywords even when
//! a raw identifier would be legal, keeping the field spellings usable at call sites.
fn valid(s: &str) -> bool {
    s != "_"
        && s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !matches!(
            s,
            "as" | "break"
                | "const"
                | "continue"
                | "crate"
                | "else"
                | "enum"
                | "extern"
                | "false"
                | "fn"
                | "for"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "self"
                | "Self"
                | "static"
                | "struct"
                | "super"
                | "trait"
                | "true"
                | "type"
                | "unsafe"
                | "use"
                | "where"
                | "while"
                | "async"
                | "await"
                | "dyn"
                | "abstract"
                | "become"
                | "box"
                | "do"
                | "final"
                | "gen"
                | "macro"
                | "override"
                | "priv"
                | "try"
                | "typeof"
                | "unsized"
                | "virtual"
                | "yield"
        )
}

pub fn snake(name: &str) -> Option<String> {
    if !valid(name) {
        return None;
    }
    let mut result = String::new();
    let mut prev = '_';
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_uppercase()
            && prev != '_'
            && (!prev.is_ascii_uppercase() || chars.peek().is_some_and(char::is_ascii_lowercase))
        {
            result.push('_');
        }
        result.push(c.to_ascii_lowercase());
        prev = c;
    }
    // A legal XAML name such as Box can become a Rust keyword after folding.
    if !valid(&result) {
        result.push('_');
    }
    Some(result)
}

pub fn class(name: &str) -> Option<String> {
    if !name.split('.').all(valid) {
        return None;
    }
    let mut ty = String::new();
    for part in name
        .rsplit('.')
        .next()?
        .split('_')
        .filter(|p| !p.is_empty())
    {
        let mut chars = part.chars();
        ty.push(chars.next()?.to_ascii_uppercase());
        ty.push_str(chars.as_str());
    }
    (valid(&ty)
        && !matches!(
            ty.as_str(),
            "Strong"
                | "Weak"
                | "DependencyObject"
                | "PageOverrides"
                | "ClassVTable"
                | "PropertyIndex"
                | "TypeIndex"
        ))
    .then_some(ty)
}
