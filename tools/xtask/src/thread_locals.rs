//! Part of `cargo xtask stub-gate`: a thread-local whose destructor can run code of an app (T-15-09).
//!
//! When a thread ends with an app that was never ended, such a destructor frees elements of the app. A
//! release function of the app can then use a thread-local that is gone, and that aborts the process.
//! So a `thread_local!` of `crates/*/src` and `apps/*/src` whose type can hold a `Strong`, a `dyn` or a
//! type with a `Drop` has to be in a `ManuallyDrop`, or a comment above it has to say after
//! `Thread end:` why its destructor is safe.
//!
//! ponytail: it reads names and not types. It follows a name to the types of that name in the same
//! crate, or else in all crates, so it can report too much. It does not know a type of another
//! package, what is behind a `dyn`, and a type that only a macro writes.

use std::collections::{HashMap, HashSet};

pub(crate) const KIND: &str = "thread_local! that can run code of an app when its thread ends: put it into a \
                               `ManuallyDrop`, or say why not in a comment with `Thread end:`";

const REASON: &str = "Thread end:";

struct Token<'a> {
    text: &'a str,
    line: usize,
}

/// The names and signs of `source`, without comments, strings, characters and lifetimes.
fn tokens(source: &str) -> Vec<Token<'_>> {
    let bytes = source.as_bytes();
    let (mut out, mut at, mut line) = (Vec::new(), 0, 1);
    while at < bytes.len() {
        let start = at;
        let rest = &source[at..];
        let is_name = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += rest.find("*/").map_or(rest.len(), |end| end + 2);
        } else if let Some((body, hashes)) = raw_string(rest) {
            let end = format!("\"{}", "#".repeat(hashes));
            at += rest[body..].find(&end).map_or(rest.len(), |found| body + found + end.len());
        } else if bytes[at] == b'"' {
            at += 1;
            while at < bytes.len() && bytes[at] != b'"' {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at += 1;
        } else if bytes[at] == b'\'' {
            // A character ends with a quote, a lifetime does not.
            let length = match bytes.get(at + 1) {
                Some(b'\\') => rest[3..].find('\'').map_or(1, |end| end + 4),
                _ => rest.chars().nth(1).map_or(1, |c| c.len_utf8() + 1),
            };
            at += length;
            if bytes.get(at) == Some(&b'\'') && length > 1 {
                at += 1;
            } else if bytes.get(start + 1) != Some(&b'\\') {
                at = start + 1 + bytes[start + 1..].iter().take_while(|byte| is_name(byte)).count();
            }
        } else if is_name(&bytes[at]) {
            at += bytes[at..].iter().take_while(|byte| is_name(byte)).count();
            out.push(Token { text: &source[start..at], line });
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
            if !rest.starts_with(char::is_whitespace) {
                out.push(Token { text: &source[start..at], line });
            }
        }
        at = at.min(bytes.len());
        line += bytes[start..at].iter().filter(|&&byte| byte == b'\n').count();
    }
    out
}

/// Where the text of a raw string that begins here starts, and the number of its `#`.
fn raw_string(rest: &str) -> Option<(usize, usize)> {
    let after = rest.strip_prefix('r').or_else(|| rest.strip_prefix("br"))?;
    let hashes = after.bytes().take_while(|&byte| byte == b'#').count();
    after[hashes..].starts_with('"').then_some((rest.len() - after.len() + hashes + 1, hashes))
}

/// The position after the bracket that closes the one at `open`.
fn close(tokens: &[&str], open: usize) -> usize {
    let (up, down) = match tokens[open] {
        "{" => ("{", "}"),
        "(" => ("(", ")"),
        _ => ("<", ">"),
    };
    let mut depth = 0;
    for at in open..tokens.len() {
        if tokens[at] == up {
            depth += 1;
        } else if tokens[at] == down && !(down == ">" && tokens[at - 1] == "-") {
            depth -= 1;
            if depth == 0 {
                return at + 1;
            }
        }
    }
    tokens.len()
}

/// The names in the text of a type that it owns something of, and whether it owns a `dyn`. A weak
/// reference, a `&` and a function pointer own nothing.
fn owned<'a>(tokens: &[&'a str]) -> (Vec<&'a str>, bool) {
    let (mut names, mut at) = (Vec::new(), 0);
    let skip_path = |mut at: usize| {
        while at < tokens.len() && (tokens[at] == ":" || tokens[at].starts_with(|c: char| c.is_alphabetic())) {
            at += 1;
        }
        if tokens.get(at) == Some(&"<") { close(tokens, at) } else { at }
    };
    while at < tokens.len() {
        match tokens[at] {
            "dyn" => return (names, true),
            "fn" if tokens.get(at + 1) == Some(&"(") => {
                at = close(tokens, at + 1);
                if tokens.get(at..at + 2) == Some(&["-", ">"]) {
                    at = skip_path(at + 2);
                }
            }
            "&" => at = skip_path(at + 1),
            weak if weak.ends_with("Weak") => at = skip_path(at),
            name => {
                if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    names.push(name);
                }
                at += 1;
            }
        }
    }
    (names, false)
}

/// The crate of a type, the names of the types in it, and whether it holds a `dyn`.
type Owned<'a> = (&'a str, Vec<&'a str>, bool);

#[derive(Default)]
struct Types<'a> {
    /// The types of each name.
    owned: HashMap<&'a str, Vec<Owned<'a>>>,
    with_drop: HashSet<(&'a str, &'a str)>,
}

impl<'a> Types<'a> {
    fn add(&mut self, home: &'a str, tokens: &[&'a str]) {
        for at in 0..tokens.len() {
            let Some(&name) = tokens.get(at + 1) else { break };
            match tokens[at] {
                kind @ ("struct" | "enum" | "union") => {
                    let Some(open) = tokens[at..].iter().position(|token| ["{", "(", ";"].contains(token)) else { break };
                    let open = at + open;
                    let body = if tokens[open] == ";" { &[] } else { &tokens[open + 1..close(tokens, open) - 1] };
                    // The names outside of all brackets of an enum are those of its variants.
                    let mut depth = 0;
                    let inner = body.iter().copied().filter(|token| {
                        depth += i32::from(["{", "("].contains(token)) - i32::from(["}", ")"].contains(token));
                        kind != "enum" || depth > 0
                    });
                    self.insert(home, name, &inner.collect::<Vec<_>>());
                }
                "type" => {
                    let end = tokens[at..].iter().position(|&token| token == ";").map_or(tokens.len(), |end| at + end);
                    if let Some(equals) = tokens[at..end].iter().position(|&token| token == "=") {
                        self.insert(home, name, &tokens[at + equals + 1..end]);
                    }
                }
                "Drop" if name == "for" => {
                    self.with_drop.extend(tokens.get(at + 2).map(|&name| (home, name)));
                }
                _ => {}
            }
        }
    }

    fn insert(&mut self, home: &'a str, name: &'a str, tokens: &[&'a str]) {
        let (names, has_dyn) = owned(tokens);
        self.owned.entry(name).or_default().push((home, names, has_dyn));
    }

    /// Whether a value of the type in `tokens`, used in the crate `home`, can run code of an app when it
    /// is dropped.
    fn runs_code(&self, home: &'a str, tokens: &[&'a str]) -> bool {
        let (names, has_dyn) = owned(tokens);
        if has_dyn {
            return true;
        }
        let mut seen = HashSet::new();
        let mut open: Vec<_> = names.into_iter().map(|name| (home, name)).collect();
        while let Some((home, name)) = open.pop() {
            if name == "Strong" {
                return true;
            }
            if !seen.insert((home, name)) {
                continue;
            }
            let all = self.owned.get(name).map_or(&[][..], Vec::as_slice);
            let here = all.iter().any(|(at, ..)| *at == home);
            for (at, names, has_dyn) in all.iter().filter(|(at, ..)| !here || *at == home) {
                if *has_dyn || self.with_drop.contains(&(*at, name)) {
                    return true;
                }
                open.extend(names.iter().map(|name| (*at, *name)));
            }
        }
        false
    }
}

/// The lines of the thread-locals that need a `ManuallyDrop` or a reason, as `(path, line)`. `files` are
/// the paths from the root of the repository, with `/`, and the texts.
pub(crate) fn scan(files: &[(String, String)]) -> Vec<(&str, usize)> {
    let sources: Vec<_> = files
        .iter()
        .filter(|(path, _)| path.contains("/src/") && (path.starts_with("crates/") || path.starts_with("apps/")))
        .map(|(path, text)| {
            let home = path.split('/').nth(1).unwrap_or_default();
            let end = text.find("#[cfg(test)]\nmod ").or_else(|| text.find("#[cfg(test)]\r\nmod "));
            (path.as_str(), home, text, tokens(&text[..end.unwrap_or(text.len())]))
        })
        .collect();
    let mut types = Types::default();
    for (_, home, _, tokens) in &sources {
        types.add(home, &tokens.iter().map(|token| token.text).collect::<Vec<_>>());
    }
    let mut found = Vec::new();
    for (path, home, text, tokens) in &sources {
        let lines: Vec<&str> = text.lines().collect();
        let names: Vec<&str> = tokens.iter().map(|token| token.text).collect();
        for at in 0..names.len().saturating_sub(2) {
            if names[at] != "thread_local" || names[at + 1] != "!" {
                continue;
            }
            let end = close(&names, at + 2);
            for start in (at..end).filter(|&start| names[start] == "static") {
                let length = names[start..end].iter().position(|&token| token == "=").unwrap_or(end - start);
                let held = &names[(start + 2).min(start + length)..start + length];
                let line = tokens[start].line;
                let mut above = lines[..line - 1].iter().rev().take_while(|line| line.trim_start().starts_with("//"));
                if !held.contains(&"ManuallyDrop")
                    && types.runs_code(home, held)
                    && !above.any(|line| line.contains(REASON))
                {
                    found.push((*path, line));
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines that the scan finds in a file of the crate `a`, beside a crate `b`.
    fn lines(text: &str) -> Vec<usize> {
        let other = "pub struct Timer(u32);\nimpl Drop for Timer { fn drop(&mut self) {} }\npub struct Mine(Strong<Object>);\n";
        let files = [("crates/a/src/lib.rs", text), ("crates/b/src/lib.rs", other)];
        let files = files.map(|(path, text)| (path.to_string(), text.to_string()));
        scan(&files).into_iter().map(|(_, line)| line).collect()
    }

    fn local(held: &str, types: &str) -> Vec<usize> {
        lines(&format!("thread_local! {{\n    static IT: {held} = const {{ X }};\n}}\n{types}"))
    }

    #[test]
    fn what_can_run_code_of_an_app_is_found() {
        for (held, types) in [
            ("RefCell<Option<Strong<Object>>>", ""),
            ("RefCell<Vec<Box<dyn Fn()>>>", ""),
            ("RefCell<HashMap<u64, Load>>", "enum Load { Image(Request), None }\nstruct Request { image: Strong<Object> }"),
            ("Cell<Option<Alias>>", "type Alias = (u32, Strong<Object>);"),
            ("RefCell<Option<Timer>>", ""),
            ("RefCell<Option<Here>>", "struct Here<T> where T: Copy { x: T }\nimpl<T> Drop for Here<T> {}"),
        ] {
            assert_eq!(local(held, types), [2], "{held}");
        }
    }

    #[test]
    fn what_runs_no_code_is_not_found() {
        for (held, types) in [
            ("Cell<u64>", ""),
            ("RefCell<Vec<(u64, Weak<Object>)>>", ""),
            ("RefCell<Vec<RcWeak<dyn Any>>>", ""),
            ("Cell<Option<fn(&Strong<Object>) -> Option<Strong<Object>>>>", ""),
            ("RefCell<Vec<&'static Table>>", "struct Table { make: Box<dyn Fn()> }"),
            ("RefCell<Kind>", "enum Kind { Strong, Timer }"),
            ("RefCell<Mine>", "struct Mine { text: String, quote: char }"),
            ("ManuallyDrop<RefCell<Option<Strong<Object>>>>", ""),
        ] {
            assert_eq!(local(held, types), [0; 0], "{held}");
        }
    }

    #[test]
    fn a_reason_above_the_static_counts() {
        let with = |comment: &str| lines(&format!("thread_local! {{\n{comment}    static IT: Strong<Object> = X;\n}}\n"));
        assert_eq!(with(concat!("    /// The one. Thread", " end: it is empty by then.\n    // More.\n")), [0; 0]);
        assert_eq!(with("    /// The one.\n"), [3]);
    }

    #[test]
    fn strings_characters_and_tests_are_no_code() {
        let text = "const A: &str = \"thread_local! { static IT: Strong<O> = X; }\";\nconst B: char = '\"';\nconst C: char = '\\'';\n\
                    const D: &str = r#\"{\"#;\nthread_local!(static IT: Strong<O> = X);\n#[cfg(test)]\nmod tests {\n\
                    thread_local! { static IT: Strong<O> = X; }\n}\n";
        assert_eq!(lines(text), [5]);
    }

    #[test]
    fn other_folders_are_not_read() {
        let text = "thread_local! { static IT: Strong<O> = X; }".to_string();
        let files = ["crates/a/tests/it.rs", "tools/a/src/lib.rs"].map(|path| (path.to_string(), text.clone()));
        assert_eq!(scan(&files), []);
    }
}
