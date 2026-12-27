//! Every event of the API model is raised by the port or has a line with the reason in
//! `tracking/events-not-raised.txt` (TREE-03). Subscribing to an event that nothing raises
//! compiles, runs and does nothing, so nobody notices it (Phase 11, criterion 5).
//!
//! An event counts as raised when its id flows into the handler lists of `uno_props::events`,
//! where XAML attributes, `add_handler` and the C ABI subscribe. The scan starts at
//! `EventList::snapshot` and `take_unfired`, finds each function that passes a parameter on to
//! them, and follows each `EVENT_*` constant through `let`, `if`, `match` and `for` into such a
//! call. The name of a function proves nothing, and nor does a mention of the constant. An event
//! that the port hands to its own list of function pointers is not raised in this sense: its line
//! in the list names the function that delivers it.
//!
//! The scan reads tokens, not types. It cannot see whether a raise is ever reached at run time,
//! only that some other code names the function that contains it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LIST: &str = "tracking/events-not-raised.txt";

/// `EventList` functions that copy out the handlers of an event, in `uno-props/src/events.rs`.
/// They count where the same function runs the copy or queues it.
const COPIES: [&str; 2] = ["snapshot", "take_unfired"];
const RUNS: [&str; 2] = ["invoke_snapshot", "queued"];

/// Identifiers, `::`, `=>`, `->`, `==`, `!=` and single punctuation marks, without comments,
/// literals and lifetimes.
fn tokens(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
    let find = |from: usize, end: &str| {
        text.get(from..).and_then(|rest| rest.find(end)).map_or(text.len(), |n| from + n + end.len())
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let raw = rest.strip_prefix('r').map(|r| r.len() - r.trim_start_matches('#').len());
        let (end, keep) = if rest.starts_with("//") {
            (find(i, "\n"), false)
        } else if rest.starts_with("/*") {
            (find(i, "*/"), false)
        } else if let Some(hashes) = raw
            && rest[1 + hashes..].starts_with('"')
        {
            (find(i + hashes + 2, &format!("\"{}", "#".repeat(hashes))), false)
        } else if bytes[i] == b'"' {
            let mut end = i + 1;
            while end < text.len() && bytes[end] != b'"' {
                end += 1 + usize::from(bytes[end] == b'\\');
            }
            (end + 1, false)
        } else if rest.starts_with("'\\") {
            (find(i + 3, "'"), false)
        } else if let Some(c) = rest.strip_prefix('\'').and_then(|r| r.chars().next()) {
            let after = i + 1 + c.len_utf8();
            let lifetime = bytes[i + 1..].iter().take_while(|b| ident(**b)).count();
            (if text[after..].starts_with('\'') { after + 1 } else { i + 1 + lifetime }, false)
        } else if ident(bytes[i]) {
            (i + bytes[i..].iter().take_while(|b| ident(**b)).count(), true)
        } else if ["::", "=>", "->", "==", "!="].iter().any(|two| rest.starts_with(two)) {
            (i + 2, true)
        } else {
            (i + 1, !bytes[i].is_ascii_whitespace())
        };
        let end = end.min(text.len());
        if keep {
            found.push(text[i..end].to_owned());
        }
        i = end;
    }
    found
}

fn is_name(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && !["mut", "ref", "_"].contains(&token)
}

struct Function {
    name: String,
    /// Without `self`. Empty for a pattern.
    params: Vec<String>,
    /// From the opening to the closing brace.
    body: (usize, usize),
}

struct Source {
    file: String,
    tokens: Vec<String>,
    /// The enclosing opening bracket of each token.
    parent: Vec<Option<usize>>,
    /// The other bracket of a pair.
    pair: Vec<usize>,
    functions: Vec<Function>,
}

impl Source {
    fn new(file: &str, text: &str) -> Source {
        let mut all = tokens(text);
        // A test module comes last in its file.
        if let Some(end) = all.windows(5).position(|w| w[..4] == ["cfg", "(", "test", ")"])
            && all[end..].iter().take(8).any(|t| t == "mod")
        {
            all.truncate(end);
        }
        let mut tokens = Vec::new();
        let mut skip = false;
        for token in all {
            skip |= token == "use";
            if !skip {
                tokens.push(token);
            } else if token == ";" {
                skip = false;
            }
        }
        let (mut parent, mut pair) = (vec![None; tokens.len()], vec![0; tokens.len()]);
        let mut open: Vec<usize> = Vec::new();
        for i in 0..tokens.len() {
            if [")", "]", "}"].contains(&tokens[i].as_str())
                && let Some(start) = open.pop()
            {
                (pair[start], pair[i]) = (i, start);
            }
            parent[i] = open.last().copied();
            if ["(", "[", "{"].contains(&tokens[i].as_str()) {
                open.push(i);
            }
        }
        let mut source = Source { file: file.to_owned(), tokens, parent, pair, functions: Vec::new() };
        source.functions = (0..source.tokens.len()).filter_map(|i| source.function(i)).collect();
        source
    }

    fn is(&self, at: usize, token: &str) -> bool {
        self.tokens.get(at).is_some_and(|t| t == token)
    }

    /// The tokens between two positions that are not inside a nested bracket.
    fn level(&self, from: usize, to: usize) -> impl Iterator<Item = usize> {
        let level = self.parent.get(from).copied().flatten();
        (from..to).filter(move |i| self.parent[*i] == level)
    }

    fn function(&self, at: usize) -> Option<Function> {
        let name = self.tokens.get(at + 1)?;
        if !self.is(at, "fn") || !is_name(name) {
            return None;
        }
        let level = self.parent[at];
        let mut rest = (at..self.tokens.len()).filter(|i| self.parent[*i] == level);
        let open = rest.find(|i| self.is(*i, "("))?;
        let start = rest.find(|i| self.is(*i, "{") || self.is(*i, ";"))?;
        if self.is(start, ";") {
            return None;
        }
        let mut params = Vec::new();
        let mut from = open + 1;
        for i in self.level(open + 1, self.pair[open]) {
            // A part without a colon is `self` or the rest of a generic type.
            if self.is(i, ":") {
                let name = &self.tokens[i - 1];
                if name != "self" {
                    params.push(if is_name(name) && i - from <= 2 { name.clone() } else { String::new() });
                }
            }
            if self.is(i, ",") {
                from = i + 1;
            }
        }
        Some(Function { name: name.clone(), params, body: (start, self.pair[start]) })
    }

    /// `const NAME: T = ...;` with exactly one event in its value: owner of the impl block, name
    /// and event.
    fn aliases(&self, is_event: impl Fn(&str) -> bool) -> Vec<(String, String, String)> {
        let mut found = Vec::new();
        for at in 1..self.tokens.len() {
            if !(self.is(at, ":") && (self.is(at.wrapping_sub(2), "const") || self.is(at.wrapping_sub(2), "static"))) {
                continue;
            }
            let end = (at..self.tokens.len()).find(|i| self.is(*i, ";") && self.parent[*i] == self.parent[at]);
            let mut events = self.tokens[at..end.unwrap_or(at)].iter().filter(|t| is_event(t));
            if let (Some(event), None) = (events.next(), events.next()) {
                let owner = self.parent[at].map_or("", |open| self.tokens[open - 1].as_str());
                found.push((owner.to_owned(), self.tokens[at - 1].clone(), event.clone()));
            }
        }
        found
    }
}

/// The sources of the port, with each constant alias replaced by the event constant.
struct Scan {
    sources: Vec<Source>,
    /// (source, function, parameter) that ends in a handler list.
    raising: BTreeSet<(usize, usize, usize)>,
    /// Function name -> its definitions.
    named: BTreeMap<String, Vec<(usize, usize)>>,
}

impl Scan {
    fn new(files: &[(String, String)], events: &BTreeSet<String>) -> Scan {
        let mut sources: Vec<_> = files.iter().map(|(file, text)| Source::new(file, text)).collect();
        // An alias may name another alias.
        for _ in 0..3 {
            // Name -> (source, owner, event).
            let mut aliases: BTreeMap<String, Vec<(usize, String, String)>> = BTreeMap::new();
            for (n, source) in sources.iter().enumerate() {
                for (owner, name, event) in source.aliases(|token| events.contains(token)) {
                    aliases.entry(name).or_default().push((n, owner, event));
                }
            }
            for (n, source) in sources.iter_mut().enumerate() {
                for i in 0..source.tokens.len() {
                    let Some(known) = aliases.get(&source.tokens[i]).filter(|_| !source.is(i + 1, ":")) else {
                        continue;
                    };
                    let owner = if i > 1 && source.is(i - 1, "::") { source.tokens[i - 2].as_str() } else { "" };
                    let here = |a: &&(usize, String, String)| a.0 == n && ["", "Self", a.1.as_str()].contains(&owner);
                    let imported = |a: &&(usize, String, String)| a.1.is_empty() || a.1 == owner;
                    let alias = known.iter().find(here).or_else(|| known.iter().find(imported));
                    if let Some((.., event)) = alias {
                        source.tokens[i] = event.clone();
                    }
                }
            }
        }
        let mut named: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        for (s, source) in sources.iter().enumerate() {
            for (f, function) in source.functions.iter().enumerate() {
                named.entry(function.name.clone()).or_default().push((s, f));
            }
        }
        let mut scan = Scan { sources, raising: BTreeSet::new(), named };
        loop {
            let mut found = Vec::new();
            for (s, source) in scan.sources.iter().enumerate() {
                for (f, function) in source.functions.iter().enumerate() {
                    for (p, param) in function.params.iter().enumerate() {
                        if !param.is_empty()
                            && !scan.raising.contains(&(s, f, p))
                            && scan.name_is_raised(source, param, function.body, function)
                        {
                            found.push((s, f, p));
                        }
                    }
                }
            }
            if found.is_empty() {
                return scan;
            }
            scan.raising.extend(found);
        }
    }

    /// Whether the call of `name` at a position in `source` raises its `argument`.
    fn raises(&self, source: &Source, name: &str, argument: usize, caller: &Function) -> bool {
        if COPIES.contains(&name) && argument == 0 {
            return source.tokens[caller.body.0..caller.body.1].iter().any(|t| RUNS.contains(&t.as_str()));
        }
        let all = self.named.get(name).map_or(&[][..], Vec::as_slice);
        let here: Vec<_> = all.iter().filter(|(s, _)| self.sources[*s].file == source.file).collect();
        let among = if here.is_empty() { all.iter().collect() } else { here };
        among.iter().any(|(s, f)| self.raising.contains(&(*s, *f, argument)))
    }

    /// Whether a variable is raised somewhere between two positions.
    fn name_is_raised(&self, source: &Source, name: &str, within: (usize, usize), caller: &Function) -> bool {
        (within.0 + 1..within.1).any(|i| {
            source.is(i, name) && !source.is(i - 1, ".") && !source.is(i + 1, ":") && self.is_raised(source, i, caller)
        })
    }

    /// Follows the value at a position outwards, to the call or the binding that takes it.
    fn is_raised(&self, source: &Source, at: usize, caller: &Function) -> bool {
        let (mut start, mut end) = (at, at);
        loop {
            while start > 1 && source.is(start - 1, "::") {
                start -= 2;
            }
            // Compared, a pattern of a match, or the field of a value.
            if ["==", "!=", "|", ":"].iter().any(|t| source.is(start - 1, t))
                || ["==", "!=", "|", "=>"].iter().any(|t| source.is(end + 1, t))
            {
                return false;
            }
            let Some(open) = source.parent[start].filter(|open| *open >= caller.body.0) else {
                return false;
            };
            let mut argument = 0;
            let mut statement = true;
            let mut i = start;
            while i > open + 1 {
                i -= 1;
                match source.tokens[i].as_str() {
                    "}" if statement && !["else", ")", ".", ",", "?"].iter().any(|t| source.is(i + 1, t)) => {
                        statement = false;
                        i = source.pair[i];
                    }
                    ")" | "]" | "}" => i = source.pair[i],
                    ";" => statement = false,
                    "," => {
                        argument += 1;
                        statement = false;
                    }
                    "let" | "for" if statement => {
                        let names: Vec<_> = (i + 1..start)
                            .take_while(|n| {
                                source.parent[*n] != source.parent[i]
                                    || !["=", ":", "in"].contains(&source.tokens[*n].as_str())
                            })
                            .filter(|n| is_name(&source.tokens[*n]))
                            .collect();
                        let scope = (end, source.pair[open]);
                        return names.iter().any(|n| self.name_is_raised(source, &source.tokens[*n], scope, caller));
                    }
                    _ => {}
                }
            }
            end = source.pair[open];
            start = open;
            let callee = source.tokens[open - 1].as_str();
            let call = source.is(open, "(")
                && callee.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '!' || c == '>')
                && !["if", "in", "match", "return", "else", "let", "mut"].contains(&callee);
            if call && ["EventIndex", "Some"].contains(&callee) {
                start = open - 1;
            } else if call {
                return self.raises(source, callee, argument, caller);
            }
        }
    }

    /// The functions that some other code names, in a call or as a value.
    fn used(&self) -> BTreeSet<&str> {
        let mut used = BTreeSet::new();
        for source in &self.sources {
            for (i, token) in source.tokens.iter().enumerate().skip(1) {
                let inside = |(s, f): &(usize, usize)| {
                    let function = &self.sources[*s].functions[*f];
                    self.sources[*s].file == source.file && (function.body.0..function.body.1).contains(&i)
                };
                if let Some(named) = self.named.get(token)
                    && !source.is(i - 1, "fn")
                    && !named.iter().any(inside)
                {
                    used.insert(token.as_str());
                }
            }
        }
        used
    }

    /// Each raised event with the places that raise it, `file:function`.
    fn raised(&self, events: &BTreeSet<String>) -> BTreeMap<String, BTreeSet<String>> {
        let used = self.used();
        let mut found: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
        for source in &self.sources {
            for function in source.functions.iter().filter(|f| used.contains(f.name.as_str())) {
                for i in function.body.0..function.body.1 {
                    if events.contains(&source.tokens[i]) && self.is_raised(source, i, function) {
                        let place = format!("{}:{}", source.file, function.name);
                        found.entry(source.tokens[i].clone()).or_default().insert(place);
                    }
                }
            }
        }
        found
    }

    /// Whether `file:function` exists.
    fn has(&self, place: &str) -> bool {
        place.split_once(':').is_some_and(|(file, function)| {
            self.sources.iter().any(|s| s.file == file && s.functions.iter().any(|f| f.name == function))
        })
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

/// The sources of the crates that can raise an event.
fn port() -> Vec<(String, String)> {
    let crates = root().join("crates");
    let mut pending: Vec<_> = std::fs::read_dir(&crates)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        // The tables name every event, and the other two only pass on what an app names.
        .filter(|path| !["uno-meta", "uno-capi", "uno-xamlc"].iter().any(|name| path.ends_with(name)))
        .map(|path| path.join("src"))
        .collect();
    let mut files = Vec::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(std::fs::read_dir(path).unwrap().map(|entry| entry.unwrap().path()));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let file = path.strip_prefix(&crates).unwrap().to_str().unwrap().replace('\\', "/");
            files.push((file, std::fs::read_to_string(&path).unwrap()));
        }
    }
    files
}

/// `Type.Event` of the API model -> its constant in the generated tables.
fn model() -> BTreeMap<String, String> {
    let constants: BTreeMap<u64, String> = read("crates/uno-meta/src/generated.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("pub const EVENT_")?.strip_suffix(';')?.split_once(": u32 = "))
        .map(|(name, id)| (id.parse().unwrap(), format!("EVENT_{name}")))
        .collect();
    let model: serde_json::Value = serde_json::from_str(&read("api/model/uno-api.json")).unwrap();
    let mut events = BTreeMap::new();
    for ty in model["types"].as_array().unwrap() {
        let short = ty["name"].as_str().unwrap().rsplit('.').next().unwrap();
        for event in ty["events"].as_array().unwrap() {
            let name = format!("{short}.{}", event["name"].as_str().unwrap());
            let constant = constants[&event["id"].as_u64().unwrap()].clone();
            assert_eq!(events.insert(name.clone(), constant), None, "two events are called {name}");
        }
    }
    assert_eq!(events.len(), constants.len());
    events
}

/// Everything that is wrong with the list, for these events and sources.
fn problems(events: &BTreeMap<String, String>, scan: &Scan, list: &str) -> Vec<String> {
    let raised = scan.raised(&events.values().cloned().collect());
    let mut found = Vec::new();
    let mut listed = BTreeSet::new();
    for line in list.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let (name, reason) = line.split_once(": ").unwrap_or((line.trim_end_matches(':'), ""));
        if reason.trim().is_empty() {
            found.push(format!("{name} has no reason"));
        }
        if !listed.insert(name) {
            found.push(format!("{name} is listed twice"));
        }
        match events.get(name).map(|constant| raised.get(constant)) {
            None => found.push(format!("{name} is not an event of the API model")),
            Some(Some(places)) => found.push(format!("{name} is listed, but {places:?} raises it")),
            Some(None) => {}
        }
        for place in reason.split_whitespace().filter(|word| word.contains(".rs:")) {
            if !scan.has(place.trim_end_matches([',', ';', '.'])) {
                found.push(format!("{name}: there is no {place}"));
            }
        }
    }
    for (name, constant) in events {
        if !raised.contains_key(constant) && !listed.contains(name.as_str()) {
            found.push(format!("nothing raises {name}"));
        }
    }
    found
}

#[test]
fn every_event_of_the_model_is_raised_or_listed() {
    let events = model();
    let scan = Scan::new(&port(), &events.values().cloned().collect());
    let found = problems(&events, &scan, &read(LIST));
    assert!(
        found.is_empty(),
        "{}\nRaise the event through the event manager. If that must wait, add a line to {LIST} with \
         the requirement that defers it, the function that is missing, or the function that delivers \
         it in another way.",
        found.join("\n")
    );
}

/// The handler lists and the raising functions, as the port has them.
const CORE: &str = "
impl EventList { pub fn snapshot(&self, event: EventIndex) -> Vec<HandlerSnapshot> { self.records.iter().filter(|r| r.event == event).collect() } }
pub fn invoke_handlers(element: &DependencyObject, event: EventIndex, args: &mut RoutedEventArgs) {
    if let Some(snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(event)) { invoke_snapshot(element, snapshot, args); }
}
pub fn raise_direct_event(element: &DependencyObject, event: EventIndex, args: &mut RoutedEventArgs) -> bool {
    invoke_handlers(element, event, args); args.handled()
}
";

fn events(names: &[&str]) -> BTreeMap<String, String> {
    names.iter().map(|name| (format!("T.{name}"), format!("EVENT_{name}"))).collect()
}

/// The events of A to D that `text` raises. `main` uses the function `f` of the text.
fn raises(text: &str) -> String {
    let events = events(&["A", "B", "C", "D"]).into_values().collect();
    let main = "fn main() { f(); }";
    let files = [("core.rs", CORE), ("a.rs", text), ("main.rs", main)].map(|(f, t)| (f.to_owned(), t.to_owned()));
    let raised = Scan::new(&files, &events).raised(&events);
    raised.into_keys().map(|event| event.replace("EVENT_", "")).collect()
}

#[test]
fn every_form_of_raise_is_seen() {
    for text in [
        "fn f() { raise_direct_event(x, EventIndex(EVENT_A), &mut args); }",
        "fn f() { uno_props::events::invoke_handlers(&x, uno_props::EventIndex(tables::EVENT_A), args) }",
        "fn f() { if raise_direct_event(x, EventIndex(EVENT_A), &mut new(b, c)) { return; } }",
        // Through a constant, also one of a type or of another constant.
        "const CHANGED: EventIndex = EventIndex(EVENT_A);\nfn f() { raise_direct_event(x, CHANGED, a); }",
        "fn f() { raise_direct_event(x, T::CHANGED, a); }\nimpl T { pub const CHANGED: EventIndex =\n EventIndex(EVENT_A); }",
        "const OWN: EventIndex = T::CHANGED;\nfn f() { raise_direct_event(x, OWN, a); }\nimpl T { const CHANGED: u32 = EVENT_A; }",
        // Through a variable.
        "fn f() { let event = EventIndex(EVENT_A); let mut args = new(); raise_direct_event(x, event, &mut args); }",
        "fn f() { let event = if up { log(1); EVENT_A } else { return }; raise_direct_event(x, EventIndex(event), a); }",
        "fn f() { let event = match kind { Up => { note(); EventIndex(EVENT_A) } _ => return }; raise_direct_event(x, event, a); }",
        "fn f() { let (event, y) = (EVENT_A, 1); raise_direct_event(x, EventIndex(event), a); }",
        "fn f() { for event in [EVENT_A] { raise_direct_event(x, EventIndex(event), a); } }",
        "fn f() { raise_direct_event(x, if up { EVENT_A } else { return }, a); }",
        // Through a function, whatever its name.
        "fn f() { click(1, EVENT_A) }\nfn click(n: Map<u8, u8>, event: u32) { raise_direct_event(x, EventIndex(event), a); }",
        "impl T { fn f(&self) { self.click(EVENT_A) }\nfn click(&self, event: u32) { raise_direct_event(x, EventIndex(event), a); } }",
        "fn f() { list.queued.push(e.event_list::<EventList, _>(|list| list.snapshot(EVENT_A))); }",
    ] {
        assert_eq!(raises(text), "A", "{text}");
    }
}

#[test]
fn a_mention_is_not_a_raise() {
    for text in [
        "fn f() { add_handler_record(&x, EventIndex(EVENT_A), on_a, null_mut(), None, false); }",
        "fn f() { for (event, handler) in [(EVENT_A, on_a as H), (EVENT_B, on_b as H)] { add_handler_record(&x, EventIndex(event), handler); } }",
        "static HANDLERS: [(u32, H); 1] = [(EVENT_A, on_a)];\nfn f() { attach(&HANDLERS) }",
        "fn f() { remove_handler(&x, EVENT_A); has_handler(&x, EVENT_A) }",
        "// raise_direct_event(x, EVENT_A, a)\n/* raise_direct_event(x, EVENT_A, a) */ fn f() {}",
        "fn f() { log(\"raise_direct_event(x, EVENT_A, a)\", r#\"raise_direct_event(x, EVENT_A, a)\"#) }",
        "use uno_meta::tables::{EVENT_A, EVENT_B};\nfn f() {}",
        "const CHANGED: EventIndex = EventIndex(EVENT_A);\nfn f() {}",
        // Next to the raise of another event.
        "fn f() { add_handler(x, EVENT_A, h); raise_direct_event(x, EventIndex(event_of(x)), a); }",
        "fn f() { let event = pick(); if event == EventIndex(EVENT_A) { raise_direct_event(x, event, a); } }",
        "fn f() { let own = EVENT_A; raise_direct_event(x, event, own); }",
        "fn f() { let quiet = has_handler(x, EVENT_A); raise_direct_event(x, quiet, a); }",
        // The raise was deleted, and the name and the constant were left.
        "fn f() { raise_a(&x) }\nfn raise_a(x: &T) { let event = EventIndex(EVENT_A); if !has_handler(x, event) { return; } let args = new(); }",
        "fn f() { raise_a(EVENT_A) }\nfn raise_a(event: u32) { log(event); }",
        "fn f() { x.event_list(|list| list.snapshot(EVENT_A)); }",
        // Only tests call it.
        "fn f() {}\npub fn raise_a() { raise_direct_event(x, EVENT_A, a); }",
        "fn f() {}\n#[cfg(test)] mod tests { fn t() { raise_direct_event(x, EVENT_A, a); } fn u() { t() } }",
    ] {
        assert_eq!(raises(text), "", "{text}");
    }
}

#[test]
fn a_subscription_beside_a_raise_does_not_count() {
    let text = "fn f() { add_handler(x, EventIndex(EVENT_A), h); raise_direct_event(x, EventIndex(EVENT_B), a); }";
    assert_eq!(raises(text), "B");
}

#[test]
fn every_mistake_in_the_list_is_named() {
    let events = events(&["A", "B"]);
    let files = [
        ("core.rs".to_owned(), CORE.to_owned()),
        ("b.rs".to_owned(), "fn f() { raise_direct_event(x, EVENT_B, a); }\nfn main() { f(); }".to_owned()),
    ];
    let scan = Scan::new(&files, &events.values().cloned().collect());
    for (list, expected) in [
        ("# comment\n\nT.A: CTRL-05", vec![]),
        ("T.A: b.rs:f delivers it.", vec![]),
        ("", vec!["nothing raises T.A"]),
        ("T.A: x\nT.B: x", vec!["T.B is listed, but {\"b.rs:f\"} raises it"]),
        ("T.A: ", vec!["T.A has no reason"]),
        ("T.A", vec!["T.A has no reason"]),
        ("T.A: x\nT.A: y", vec!["T.A is listed twice"]),
        ("T.A: x\nT.C: x", vec!["T.C is not an event of the API model"]),
        ("T.A: b.rs:gone delivers it", vec!["T.A: there is no b.rs:gone"]),
    ] {
        assert_eq!(problems(&events, &scan, list), expected, "{list}");
    }
}
