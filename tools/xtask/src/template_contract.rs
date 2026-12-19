//! `cargo xtask template-contract` (CTRL-04): the data-driven template-contract tooling.
//!
//! `--check` (CI) validates every `crates/uno-theme-fluent/tests/contract/*.json` against the
//! contract schema: a `type`, at least one part or state (a contract must never pass vacuously,
//! RESEARCH Pitfall 3), a cite on every entry with a `winui@14364e6c ` or `uno@2644c82a6f `
//! prefix, and no duplicate state name within one group. Problems print as `path: <problem>`.
//! CI never reads upstream clones.
//!
//! `--extract <TypeShortName> [--winui DIR] [--uno DIR] [--core <path>]` (local only) reads the
//! pinned upstream blobs through `git -C <dir> show <pin>:<path>` — never the working tree
//! (RESEARCH Pitfall 10): `src/dxaml/xcp/dxaml/lib/<Type>_Partial.cpp` (and the core element
//! file with `--core`), plus
//! `src/Uno.UI.FluentTheme/Resources/PriorityDefault/<Type>_themeresources.xaml`. It prints
//! candidate parts (`GetTemplateChild` / `STR_LEN_PAIR` literals) and states (`GoToState`
//! literals) with `file:line` citations, and flags names present in only one of the two sources
//! for a person to curate into the contract JSON.
//!
//! Exit codes: 0 clean (or extraction printed), 1 contract problems, 3 usage or I/O error.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, ExitCode};

pub(crate) const CONTRACT_DIR: &str = "crates/uno-theme-fluent/tests/contract";
const WINUI_PIN: &str = "14364e6c";
const UNO_PIN: &str = "2644c82a6f";
const DEFAULT_WINUI: &str = "X:/src/microsoft-ui-xaml";
const DEFAULT_UNO: &str = "X:/src/uno";
const CITE_PREFIXES: [&str; 2] = ["winui@14364e6c ", "uno@2644c82a6f "];

const USAGE: &str = "usage: cargo xtask template-contract --check | --extract <Type> [--winui DIR] [--uno DIR] [--core <path>]";

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("--check") if args.len() == 1 => check(root),
        Some("--extract") => extract(&args[1..]),
        _ => Err(USAGE.into()),
    }
}

fn check(root: &Path) -> Result<ExitCode, String> {
    let problems = check_contracts(&root.join(CONTRACT_DIR))?;
    for problem in &problems {
        println!("{problem}");
    }
    if problems.is_empty() {
        println!("template-contract: contracts valid");
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

/// Every contract problem in `dir`, each as `<dir-relative path>: <problem>`.
pub(crate) fn check_contracts(dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Ok(vec![format!("{}: no contract JSON files", CONTRACT_DIR)]);
    }
    let mut problems = Vec::new();
    for file in &files {
        let name = format!(
            "{CONTRACT_DIR}/{}",
            file.file_name().and_then(|name| name.to_str()).unwrap_or("?")
        );
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(json) => problems.extend(
                contract_problems(&json)
                    .into_iter()
                    .map(|problem| format!("{name}: {problem}")),
            ),
            Err(error) => problems.push(format!("{name}: invalid JSON: {error}")),
        }
    }
    Ok(problems)
}

/// Shape problems of one contract JSON value.
pub(crate) fn contract_problems(json: &serde_json::Value) -> Vec<String> {
    let Some(object) = json.as_object() else {
        return vec!["the contract must be a JSON object".into()];
    };
    let mut problems = Vec::new();
    if !is_non_empty_string(object.get("type")) {
        problems.push("missing \"type\"".into());
    }
    let parts = array_of_objects(object.get("parts"), "parts", &mut problems);
    let states = array_of_objects(object.get("states"), "states", &mut problems);
    if parts.is_empty() && states.is_empty() {
        problems.push("contract has no parts and no states (vacuous contract)".into());
    }
    for (index, part) in parts.iter().enumerate() {
        if !is_non_empty_string(part.get("name")) {
            problems.push(format!("parts[{index}]: missing \"name\""));
        }
        if !is_non_empty_string(part.get("type")) {
            problems.push(format!("parts[{index}]: missing \"type\""));
        }
        if let Some(problem) = cite_problem(part.get("cite")) {
            problems.push(format!("parts[{index}]: {problem}"));
        }
    }
    let mut seen = BTreeSet::new();
    for (index, state) in states.iter().enumerate() {
        let group = state.get("group").and_then(|v| v.as_str()).unwrap_or("");
        let name = state.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if !is_non_empty_string(state.get("group")) {
            problems.push(format!("states[{index}]: missing \"group\""));
        }
        if !is_non_empty_string(state.get("name")) {
            problems.push(format!("states[{index}]: missing \"name\""));
        }
        if let Some(problem) = cite_problem(state.get("cite")) {
            problems.push(format!("states[{index}]: {problem}"));
        }
        if !group.is_empty() && !name.is_empty() && !seen.insert((group, name)) {
            problems.push(format!(
                "states[{index}]: duplicate state \"{name}\" in group \"{group}\""
            ));
        }
    }
    let style_setters = array_of_objects(object.get("style_setters"), "style_setters", &mut problems);
    for (index, setter) in style_setters.iter().enumerate() {
        if !is_non_empty_string(setter.get("property")) {
            problems.push(format!("style_setters[{index}]: missing \"property\""));
        }
        if let Some(problem) = cite_problem(setter.get("cite")) {
            problems.push(format!("style_setters[{index}]: {problem}"));
        }
    }
    if let Some(framework_keys) = object.get("framework_keys")
        && !framework_keys
            .as_array()
            .is_some_and(|keys| keys.iter().all(|key| key.is_string()))
    {
        problems.push("\"framework_keys\" must be an array of strings".into());
    }
    problems
}

fn is_non_empty_string(value: Option<&serde_json::Value>) -> bool {
    value.and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty())
}

fn array_of_objects<'a>(
    value: Option<&'a serde_json::Value>,
    key: &str,
    problems: &mut Vec<String>,
) -> Vec<&'a serde_json::Map<String, serde_json::Value>> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        problems.push(format!("\"{key}\" must be an array"));
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item.as_object() {
            Some(object) => Some(object),
            None => {
                problems.push(format!("{key}[{index}]: must be an object"));
                None
            }
        })
        .collect()
}

fn cite_problem(value: Option<&serde_json::Value>) -> Option<&'static str> {
    let Some(cite) = value.and_then(|v| v.as_str()).filter(|cite| !cite.trim().is_empty()) else {
        return Some("missing \"cite\"");
    };
    let valid = CITE_PREFIXES.iter().any(|prefix| {
        cite.strip_prefix(prefix)
            .is_some_and(|rest| !rest.trim().is_empty())
    });
    (!valid).then_some("cite must be `winui@14364e6c <path>:<line>` or `uno@2644c82a6f <path>:<line>`")
}

fn extract(args: &[String]) -> Result<ExitCode, String> {
    let mut type_name: Option<String> = None;
    let mut winui = DEFAULT_WINUI.to_string();
    let mut uno = DEFAULT_UNO.to_string();
    let mut core: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--winui" | "--uno" | "--core" => {
                let value = args
                    .get(index + 1)
                    .cloned()
                    .ok_or_else(|| format!("`{arg}` needs a value; {USAGE}"))?;
                match arg {
                    "--winui" => winui = value,
                    "--uno" => uno = value,
                    _ => core = Some(value),
                }
                index += 2;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown argument `{other}`; {USAGE}"));
            }
            other => {
                if type_name.is_some() {
                    return Err(format!("unexpected argument `{other}`; {USAGE}"));
                }
                type_name = Some(other.to_string());
                index += 1;
            }
        }
    }
    let Some(type_name) = type_name else {
        return Err(USAGE.into());
    };

    let cpp_path = format!("src/dxaml/xcp/dxaml/lib/{type_name}_Partial.cpp");
    let xaml_path = format!(
        "src/Uno.UI.FluentTheme/Resources/PriorityDefault/{type_name}_themeresources.xaml"
    );
    let mut cpp_files = vec![(cpp_path.clone(), git_show(&winui, WINUI_PIN, &cpp_path)?)];
    if let Some(core_path) = &core {
        cpp_files.push((core_path.clone(), git_show(&winui, WINUI_PIN, core_path)?));
    }
    let xaml = git_show(&uno, UNO_PIN, &xaml_path)?;

    let mut cpp_parts_named = BTreeSet::new();
    let mut cpp_states_named = BTreeSet::new();
    for (path, text) in &cpp_files {
        let cite = format!("winui@{WINUI_PIN} {path}");
        for (line, name) in cpp_parts(text) {
            if cpp_parts_named.insert(name.clone()) {
                println!("part  {cite}:{line}  \"{name}\"");
            }
        }
        for (line, name) in cpp_states(text) {
            if cpp_states_named.insert(name.clone()) {
                println!("state {cite}:{line}  \"{name}\"");
            }
        }
    }
    let xaml_cite = format!("uno@{UNO_PIN} {xaml_path}");
    let mut xaml_part_names = BTreeSet::new();
    for (line, name) in xaml_names(&xaml) {
        if xaml_part_names.insert(name.clone()) {
            println!("part  {xaml_cite}:{line}  \"{name}\"");
        }
    }
    let mut xaml_state_names = BTreeSet::new();
    for (line, name) in xaml_states(&xaml) {
        if xaml_state_names.insert(name.clone()) {
            println!("state {xaml_cite}:{line}  \"{name}\"");
        }
    }

    for name in cpp_parts_named.difference(&xaml_part_names) {
        println!("only in winui C++: part \"{name}\"");
    }
    for name in xaml_part_names.difference(&cpp_parts_named) {
        println!("only in uno XAML: part \"{name}\"");
    }
    for name in cpp_states_named.difference(&xaml_state_names) {
        println!("only in winui C++: state \"{name}\"");
    }
    for name in xaml_state_names.difference(&cpp_states_named) {
        println!("only in uno XAML: state \"{name}\"");
    }
    Ok(ExitCode::SUCCESS)
}

fn git_show(repo: &str, pin: &str, path: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["-C", repo, "show", &format!("{pin}:{path}")])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git -C {repo} show {pin}:{path} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The quoted literal `L"..."` starting at or after `from`, as `(name, end index)`.
fn quoted_literal(line: &str, from: usize) -> Option<(String, usize)> {
    let rest = line.get(from..)?;
    let start = rest.find("L\"")? + from + 2;
    let end = line.get(start..)?.find('"')? + start;
    Some((line[start..end].to_string(), end + 1))
}

/// Part-name candidates from a C++ source: `STR_LEN_PAIR(L"...")` and `GetTemplateChild(...)`
/// string literals, with 1-based line numbers, deduplicated by name.
pub(crate) fn cpp_parts(text: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let mut push = |name: String| {
            if !found.iter().any(|(_, existing)| existing == &name) {
                found.push((line_number, name));
            }
        };
        let mut cursor = 0;
        while let Some(offset) = line[cursor..].find("STR_LEN_PAIR(") {
            let after = cursor + offset + "STR_LEN_PAIR(".len();
            match quoted_literal(line, after) {
                Some((name, _)) => push(name),
                None => break,
            }
            cursor = after;
        }
        let mut cursor = 0;
        while let Some(offset) = line[cursor..].find("GetTemplateChild(") {
            let after = cursor + offset + "GetTemplateChild(".len();
            match quoted_literal(line, after) {
                Some((name, _)) => push(name),
                None => break,
            }
            cursor = after;
        }
    }
    found
}

/// State-name candidates from a C++ source: `L"..."` literals on a `GoToState(` line, with
/// 1-based line numbers, deduplicated by name.
pub(crate) fn cpp_states(text: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let Some(call) = line.find("GoToState(") else {
            continue;
        };
        let mut cursor = call + "GoToState(".len();
        while let Some((name, end)) = quoted_literal(line, cursor) {
            if !found.iter().any(|(_, existing)| existing == &name) {
                found.push((line_number, name));
            }
            cursor = end;
        }
    }
    found
}

/// `x:Name="..."` candidates from XAML, with 1-based line numbers, deduplicated by name.
pub(crate) fn xaml_names(text: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        // `VisualState` / `VisualStateGroup` names are states, not template parts.
        if line.trim_start().starts_with("<VisualState") {
            continue;
        }
        let mut cursor = 0;
        while let Some(offset) = line[cursor..].find("x:Name=\"") {
            let start = cursor + offset + "x:Name=\"".len();
            let Some(end_offset) = line.get(start..).and_then(|rest| rest.find('"')) else {
                break;
            };
            let name = &line[start..start + end_offset];
            if !name.is_empty() && !found.iter().any(|(_, existing)| existing == name) {
                found.push((line_number, name.to_string()));
            }
            cursor = start + end_offset + 1;
        }
    }
    found
}

/// `<VisualState x:Name="...">` candidates from XAML, with 1-based line numbers, deduplicated by
/// name.
pub(crate) fn xaml_states(text: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let Some(open) = line.find("<VisualState") else {
            continue;
        };
        let after = open + "<VisualState".len();
        if !line[after..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
            continue;
        }
        let Some(offset) = line[after..].find("x:Name=\"") else {
            continue;
        };
        let start = after + offset + "x:Name=\"".len();
        let Some(end_offset) = line.get(start..).and_then(|rest| rest.find('"')) else {
            continue;
        };
        let name = &line[start..start + end_offset];
        if !name.is_empty() && !found.iter().any(|(_, existing)| existing == name) {
            found.push((line_number, name.to_string()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VALID: &str = r#"{
        "type": "Microsoft.UI.Xaml.Controls.Button",
        "style_key": "DefaultButtonStyle",
        "parts": [{ "name": "ContentPresenter", "type": "Microsoft.UI.Xaml.Controls.ContentPresenter",
                    "cite": "uno@2644c82a6f src/Uno.UI.FluentTheme/Resources/PriorityDefault/Button_themeresources.xaml:173" }],
        "states": [{ "group": "CommonStates", "name": "Normal",
                     "cite": "winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp:43" }]
    }"#;

    fn fixture(name: &str, contract: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "xtask-template-contract-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(CONTRACT_DIR)).unwrap();
        std::fs::write(root.join(CONTRACT_DIR).join("Button.json"), contract).unwrap();
        root
    }

    #[test]
    fn check_exits_0_for_a_valid_contract() {
        let root = fixture("valid", VALID);
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn check_rejects_an_empty_contract() {
        let root = fixture("empty", r#"{"type": "X", "parts": [], "states": []}"#);
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::from(1));
        let problems = check_contracts(&root.join(CONTRACT_DIR)).unwrap();
        assert!(
            problems.iter().any(|p| p.starts_with("crates/uno-theme-fluent/tests/contract/Button.json: ")
                && p.contains("no parts and no states")),
            "{problems:?}"
        );
    }

    #[test]
    fn check_rejects_a_missing_or_unprefixed_cite() {
        let root = fixture(
            "cite",
            r#"{"type": "X", "parts": [{"name": "P", "type": "T"}],
                "states": [{"group": "G", "name": "S", "cite": "somewhere:1"}]}"#,
        );
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::from(1));
        let problems = check_contracts(&root.join(CONTRACT_DIR)).unwrap();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("parts[0]: missing \"cite\""), "{problems:?}");
        assert!(problems[1].contains("states[0]: cite must be"), "{problems:?}");
    }

    #[test]
    fn check_rejects_a_duplicate_state_within_a_group() {
        let contract = json!({
            "type": "X",
            "states": [
                { "group": "G", "name": "S", "cite": "winui@14364e6c a.cpp:1" },
                { "group": "G", "name": "S", "cite": "winui@14364e6c a.cpp:2" }
            ]
        });
        let problems = contract_problems(&contract);
        assert!(
            problems.iter().any(|p| p.contains("duplicate state \"S\" in group \"G\"")),
            "{problems:?}"
        );
    }

    #[test]
    fn extract_parses_cpp_parts_and_states_from_fixture_text() {
        let fixture = r#"
    IFC(GetTemplateChildHelper<xaml::IFrameworkElement>(STR_LEN_PAIR(L"HorizontalRoot"), sp.ReleaseAndGetAddressOf()));
    IFC(GetTemplateChild(HStringReference(L"ContentPresenter").Get(), &part));
    if (!enabled) IFC(GoToState(useTransitions, L"Disabled", &ignored));
    IFC(GoToState(true /* useTransitions */, isEnabled ? L"Expanded" : L"Collapsed", &ignored));
"#;
        let parts: Vec<String> = cpp_parts(fixture).into_iter().map(|(_, name)| name).collect();
        assert_eq!(parts, ["HorizontalRoot", "ContentPresenter"]);
        let states: Vec<String> = cpp_states(fixture).into_iter().map(|(_, name)| name).collect();
        assert_eq!(states, ["Disabled", "Expanded", "Collapsed"]);
        assert_eq!(cpp_parts(fixture)[0].0, 2);
        assert_eq!(cpp_states(fixture)[0].0, 4);
    }

    #[test]
    fn extract_parses_xaml_names_and_visual_states() {
        let xaml = "<Border x:Name=\"Root\">\n<VisualStateGroup x:Name=\"CommonStates\">\n<VisualState x:Name=\"Normal\" />\n<VisualState x:Name=\"PointerOver\">";
        let names: Vec<String> = xaml_names(xaml).into_iter().map(|(_, name)| name).collect();
        assert_eq!(names, ["Root"]);
        let states: Vec<String> = xaml_states(xaml).into_iter().map(|(_, name)| name).collect();
        assert_eq!(states, ["Normal", "PointerOver"]);
    }

    #[test]
    fn unknown_arguments_exit_3() {
        let root = fixture("usage", VALID);
        assert!(run(&["--bogus".into()], &root).is_err());
        assert!(run(&[], &root).is_err());
        assert!(run(&["--check".into(), "extra".into()], &root).is_err());
    }
}
