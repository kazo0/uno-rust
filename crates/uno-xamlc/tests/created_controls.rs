//! Every control that uno-element creates in Rust must have a row in `theme/created.rs`.
//! Without one, by-use trimming drops its style and the control draws nothing (CR-01, D-08).
use std::collections::BTreeMap;
use uno_meta::{
    metadata_api::{TypeIndex, is_assignable_from},
    tables::*,
};
use uno_xamlc::theme::created::{ROWS, Row};

/// Functions that hand a new control to other files: module or type, name, and what they
/// create. A reference to one counts as a creation in the file that contains it.
const HELPERS: &[(&str, &str, &[u32])] = &[
    (
        "text_command_bar_flyout",
        "default_flyout",
        &[TYPE_TEXTCOMMANDBARFLYOUT],
    ),
    ("tool_tip_service", "set_tool_tip", &[TYPE_TOOLTIP]),
    (
        "command_bar_flyout",
        "create_presenter",
        &[TYPE_FLYOUTPRESENTER],
    ),
    ("flyout", "create_presenter", &[TYPE_FLYOUTPRESENTER]),
    (
        "menu_flyout",
        "create_presenter",
        &[TYPE_MENUFLYOUTPRESENTER],
    ),
    (
        "ListViewBase",
        "prepare_group_header",
        &[TYPE_LISTVIEWHEADERITEM, TYPE_GRIDVIEWHEADERITEM],
    ),
];

/// (file, created type) -> number of sites
type Sites = BTreeMap<(String, u32), usize>;

fn short_name(ty: &'static TypeInfo) -> &'static str {
    ty.name.rsplit('.').next().unwrap()
}

/// The control or flyout type whose short name satisfies `matches`.
fn control(matches: impl Fn(&str) -> bool) -> Option<u32> {
    TYPES
        .iter()
        .filter(|ty| matches(short_name(ty)))
        .find(|ty| {
            [TYPE_CONTROL, TYPE_FLYOUTBASE]
                .iter()
                .any(|base| is_assignable_from(TypeIndex(*base), TypeIndex(ty.id)))
        })
        .map(|ty| ty.id)
}

/// Identifiers, `::` and single punctuation marks, without comments and literals.
fn tokens(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
    let find = |from: usize, end: &str| {
        text[from..]
            .find(end)
            .map_or(text.len(), |n| from + n + end.len())
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let start = i;
        let rest = &text[i..];
        i = if rest.starts_with("//") {
            find(i, "\n")
        } else if rest.starts_with("/*") {
            find(i, "*/")
        } else if let Some(hashes) = rest
            .strip_prefix('r')
            .map(|r| r.len() - r.trim_start_matches('#').len())
            && rest[1 + hashes..].starts_with('"')
        {
            find(i + hashes + 2, &format!("\"{}", "#".repeat(hashes)))
        } else if bytes[i] == b'"' {
            i += 1;
            while i < text.len() && bytes[i] != b'"' {
                i += 1 + usize::from(bytes[i] == b'\\');
            }
            i + 1
        } else if rest.starts_with("'\\") {
            find(i + 3, "'")
        } else if bytes[i] == b'\''
            && rest[1..]
                .chars()
                .next()
                .is_some_and(|c| rest[1 + c.len_utf8()..].starts_with('\''))
        {
            find(i + 1, "'").max(i + 3)
        } else if ident(bytes[i]) {
            i + bytes[i..].iter().take_while(|b| ident(**b)).count()
        } else if rest.starts_with("::") {
            i + 2
        } else {
            i + 1
        };
        i = i.min(text.len());
        let token = &text[start..i];
        if (ident(token.as_bytes()[0]) || token.len() <= 2)
            && !token.trim().is_empty()
            && !token.contains(['"', '\''])
        {
            found.push(token);
        }
    }
    found
}

/// The controls that `text` creates: `Type::create` as a call or a function path,
/// `activate_type` of a TYPE_ constant, references to [`HELPERS`], and a value for
/// `ToolTipService.ToolTip`, which makes the service create a ToolTip.
fn scan(file: &str, text: &str, sites: &mut Sites) {
    let tokens = tokens(text);
    // Every #[cfg(test)] in uno-element marks a test module, and those come last.
    let end = tokens
        .windows(4)
        .position(|w| w == ["cfg", "(", "test", ")"])
        .unwrap_or(tokens.len());
    let tokens = &tokens[..end];
    let mut renamed = BTreeMap::new();
    let mut code = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "use" {
            while i < tokens.len() && tokens[i] != ";" {
                if tokens[i] == "as" {
                    renamed.insert(tokens[i + 1], tokens[i - 1]);
                }
                i += 1;
            }
        } else {
            code.push(*renamed.get(tokens[i]).unwrap_or(&tokens[i]));
        }
        i += 1;
    }
    let mut add = |ty| *sites.entry((file.to_owned(), ty)).or_default() += 1;
    for (i, token) in code.iter().enumerate() {
        let before = |n: usize| i.checked_sub(n).map_or("", |i| code[i]);
        if before(1) == "fn" {
            continue;
        }
        let owner = if before(1) == "::" { before(2) } else { "" };
        if *token == "create"
            && let Some(ty) = control(|name| name == owner)
        {
            add(ty);
        }
        if *token == "activate_type" {
            let argument = code[i + 1..].iter().take_while(|t| **t != ")");
            for name in argument.filter_map(|t| t.strip_prefix("TYPE_")) {
                control(|n| n.eq_ignore_ascii_case(name))
                    .into_iter()
                    .for_each(&mut add);
            }
        }
        if *token == "set_value"
            && code[i + 1..].iter().take(8).any(|t| *t == "PROP_TOOLTIPSERVICE_TOOLTIP")
        {
            add(TYPE_TOOLTIP);
        }
        // An unqualified or renamed path may be any helper of that name.
        let named = || HELPERS.iter().filter(|(_, name, _)| name == token);
        let known = named().any(|(module, ..)| *module == owner);
        for (module, _, types) in named() {
            if !known || *module == owner {
                types.iter().copied().for_each(&mut add);
            }
        }
    }
}

fn uno_element() -> Sites {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../uno-element/src");
    let mut sites = Sites::new();
    let mut pending = vec![root.clone()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(
                std::fs::read_dir(path)
                    .unwrap()
                    .map(|entry| entry.unwrap().path()),
            );
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let file = path
                .strip_prefix(&root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            scan(&file, &std::fs::read_to_string(&path).unwrap(), &mut sites);
        }
    }
    sites
}

/// Every difference between the table and the source, in both directions, counts included.
fn differences(rows: &[Row], found: &Sites) -> Vec<String> {
    let mut declared = Sites::new();
    for &(file, ty, count) in rows.iter().flat_map(|row| row.sites) {
        *declared.entry((file.into(), ty)).or_default() += count;
    }
    let keys: std::collections::BTreeSet<_> = declared.keys().chain(found.keys()).collect();
    keys.into_iter()
        .filter_map(|key| {
            let count = |sites: &Sites| sites.get(key).copied().unwrap_or(0);
            let (table, source) = (count(&declared), count(found));
            let name = short_name(TYPES.iter().find(|t| t.id == key.1).unwrap());
            (table != source).then(|| {
                format!(
                    "{} creates {name} at {source} sites, but the table declares {table}",
                    key.0
                )
            })
        })
        .collect()
}

#[test]
fn every_control_that_uno_element_creates_is_declared() {
    let found = differences(ROWS, &uno_element());
    assert!(
        found.is_empty(),
        "{}\nUpdate ROWS in crates/uno-xamlc/src/theme/created.rs: name the type or property that \
         makes uno-element create the control, then run `cargo xtask xaml-gen`. If the new code is \
         a function that returns the control to other files, add it to HELPERS in this test too, \
         so that its callers are counted.",
        found.join("\n")
    );
}

#[test]
fn removing_any_row_is_noticed() {
    let sites = uno_element();
    for (i, row) in ROWS.iter().enumerate() {
        let rows: Vec<_> = ROWS
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != i)
            .map(|(_, r)| *r)
            .collect();
        let found = differences(&rows, &sites).join("\n");
        for (file, ty, _) in row.sites {
            let name = short_name(TYPES.iter().find(|t| t.id == *ty).unwrap());
            assert!(
                found.contains(&format!("{file} creates {name} ")),
                "{row:?}: {found}"
            );
        }
    }
}

#[test]
fn every_form_of_creation_is_seen() {
    let count = |text: &str| -> Vec<(u32, usize)> {
        let mut sites = Sites::new();
        scan("new.rs", text, &mut sites);
        sites.into_iter().map(|((_, ty), n)| (ty, n)).collect()
    };
    for (text, expected) in [
        (
            "fn f() { let b = crate::Button::create(); }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "fn f() { x.get_or_insert_with(Button::create) }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "fn f() { crate::button::\n    Button::create(); }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "fn f() { MenuFlyout::create() }",
            vec![(TYPE_MENUFLYOUT, 1)],
        ),
        (
            "fn f() { activate_type(TypeIndex(TYPE_BUTTON)) }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "fn f() { activate_type(TypeIndex(tables::TYPE_BUTTON)) }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "fn f() { default_flyout(o, p) }",
            vec![(TYPE_TEXTCOMMANDBARFLYOUT, 1)],
        ),
        (
            "fn f() { super::text_command_bar_flyout::default_flyout(o, p) }",
            vec![(TYPE_TEXTCOMMANDBARFLYOUT, 1)],
        ),
        (
            "fn f() { let _ = crate::set_tool_tip(&e, v); }",
            vec![(TYPE_TOOLTIP, 1)],
        ),
        (
            "fn f() { b.set_value(PropertyIndex(tables::PROP_TOOLTIPSERVICE_TOOLTIP), v) }",
            vec![(TYPE_TOOLTIP, 1)],
        ),
        (
            "static A: F = crate::text_editing::command_bar_flyout::create_presenter;",
            vec![(TYPE_FLYOUTPRESENTER, 1)],
        ),
        (
            "static A: F = crate::menu_flyout::create_presenter;",
            vec![(TYPE_MENUFLYOUTPRESENTER, 1)],
        ),
        (
            "use a::{\n    B, Button as Key,\n};\nfn f() { Key::create() }",
            vec![(TYPE_BUTTON, 1)],
        ),
        (
            "use crate::set_tool_tip as attach;\nfn f() { attach(&e, v) }",
            vec![(TYPE_TOOLTIP, 1)],
        ),
        (
            "fn f() { a('\"', '\\'', \"\\\"\"); Button::create() }",
            vec![(TYPE_BUTTON, 1)],
        ),
        // None of these creates a control.
        (
            "fn f() { b.clear_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP)); b.get_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP)) }",
            vec![],
        ),
        (
            "// Button::create()\n/* Button::create() */ /// Button::create",
            vec![],
        ),
        (
            "fn f() { log(\"Button::create()\", r#\"\"Button::create()\"#) }",
            vec![],
        ),
        (
            "pub(crate) use crate::tool_tip_service::{\n    get_tool_tip, set_tool_tip,\n};",
            vec![],
        ),
        (
            "pub(crate) fn create_presenter(f: &F) {}\npub fn set_tool_tip() {}",
            vec![],
        ),
        (
            "fn f() { Button::create_derived(ty, v); Border::create(); activate_type(ty) }",
            vec![],
        ),
        (
            "#[cfg(test)]\nmod tests { fn f() { Button::create(); } }",
            vec![],
        ),
    ] {
        assert_eq!(count(text), expected, "{text}");
    }
}

#[test]
fn a_second_site_in_a_listed_file_is_noticed() {
    let mut sites = uno_element();
    scan(
        "flyout.rs",
        "fn again() { FlyoutPresenter::create() }",
        &mut sites,
    );
    let found = differences(ROWS, &sites);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("flyout.rs creates FlyoutPresenter at 2 sites"),
        "{found:?}"
    );
}
