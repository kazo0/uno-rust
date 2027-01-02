//! `cargo xtask port-status` (TOOL-02): per-file port tracking against the API model (D-10).
//!
//! `--capture` (local only) reads the pinned WinUI/Uno blobs via git and writes
//! `tracking/upstream-tests/<repo>/<path>.json` inventories. `--check` (CI) reads only
//! checked-in files (Pitfall 8), enforces the pins (D-13) and the disposition grammar,
//! and requires every `ported` upstream test to have a passing, asserting Rust test. Off
//! Windows, a ported test that is absent from the log because its whole crate is
//! `#![cfg(windows)]` is reported as not run instead of failing.
//! `--closed-phase <token>` (repeatable, needs `--check`) also fails every row still
//! `awaiting:<token>:*`, where the token is a phase (`phase7`) or a plan (`07-20`).
//! No flags: report only. Writes `target/port-status/PORTING.json` in check mode.
//!
//! Exit codes: 0 pass, 1 fail (violations), 3 usage or I/O error.

use serde_json::{Value, json};
use crate::stub_gate;
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// Pins (D-13). Any other cited SHA needs a `tracking/deviations/*.md` file listing the
/// Rust file on a `files:` line.
const WINUI_PIN: &str = "14364e6c";
const UNO_PIN: &str = "2644c82a6f";
/// Every `Implements:` type must be in the API model (plan 02-06 flipped this on once the
/// full XamlOM extraction landed; the model is now the source of truth for the tracker).
const UNKNOWN_TYPE_IS_ERROR: bool = true;
const DEFAULT_WINUI_REPO: &str = "X:/src/microsoft-ui-xaml";
const DEFAULT_UNO_REPO: &str = "X:/src/uno";

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceRef {
    repo: String,
    sha: String,
    path: String,
}

#[derive(Debug, Clone, Default)]
struct Header {
    port_of: Vec<SourceRef>,
    implements: Vec<String>,
    tests: Vec<SourceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Disposition {
    Ported,
    Undecided,
    /// Awaiting a later phase or plan; holds the `<phase-or-plan>` token.
    Awaiting(String),
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    path: String,
    members: Option<(usize, usize)>,
    tests: Option<(usize, usize)>,
    passing: Option<(usize, usize)>,
}

#[derive(Debug, Default)]
struct CheckReport {
    rows: Vec<Row>,
    violations: Vec<String>,
    warnings: Vec<String>,
    /// Ported tests this host cannot compile ([`not_compiled_on_host`]); never counted as passing.
    not_run: BTreeSet<String>,
}

struct ModelType {
    properties: Vec<String>,
    events: Vec<String>,
    methods: Vec<String>,
    overridables: Vec<String>,
}

struct PortedFile {
    rel: String,
    path: PathBuf,
    text: String,
    header: Header,
}

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    let mut capture = false;
    let mut check = false;
    let mut winui: Option<PathBuf> = std::env::var("WINUI_REPO").ok().filter(|s| !s.is_empty()).map(PathBuf::from);
    let mut uno: Option<PathBuf> = std::env::var("UNO_REPO").ok().filter(|s| !s.is_empty()).map(PathBuf::from);
    let mut test_log: Option<PathBuf> = None;
    let mut closed_phases: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("`{a}` needs a value"));
        match a.as_str() {
            "--capture" => capture = true,
            "--check" => check = true,
            "--winui" => winui = Some(PathBuf::from(value()?)),
            "--uno" => uno = Some(PathBuf::from(value()?)),
            "--test-log" => test_log = Some(PathBuf::from(value()?)),
            "--closed-phase" => closed_phases.push(value()?.clone()),
            _ => return Err(format!("unknown argument `{a}`; usage: cargo xtask port-status [--capture [--winui DIR] [--uno DIR]] [--check [--test-log FILE] [--closed-phase TOKEN]...]")),
        }
    }
    if capture && check {
        return Err("--capture and --check are mutually exclusive".into());
    }
    if !closed_phases.is_empty() && !check {
        return Err("--closed-phase needs --check".into());
    }
    if capture {
        run_capture(root, winui, uno)?;
        return Ok(ExitCode::SUCCESS);
    }
    let log = match &test_log {
        Some(p) => {
            let p = if p.is_absolute() { p.clone() } else { root.join(p) };
            Some(fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?)
        }
        None => Some(run_cargo_tests(root)?),
    };
    let report = run_check(root, log.as_deref(), &closed_phases, cfg!(windows))?;
    println!("file | members present/total | tests ported/total | ported passing/ported");
    for row in &report.rows {
        println!(
            "{} | {} | {} | {}",
            row.path,
            fmt_pair(row.members),
            fmt_pair(row.tests),
            fmt_pair(row.passing)
        );
    }
    if !report.not_run.is_empty() {
        println!(
            "port-status: {} ported test(s) not run on this host and not counted as passing: their crate is Windows-only (`#![cfg(windows)]` in src/lib.rs)",
            report.not_run.len()
        );
    }
    for w in &report.warnings {
        eprintln!("warning: {w}");
    }
    for v in &report.violations {
        eprintln!("violation: {v}");
    }
    if check {
        write_porting_json(root, &report)?;
        if !report.violations.is_empty() {
            eprintln!("port-status: {} violation(s)", report.violations.len());
            return Ok(ExitCode::from(1));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn fmt_pair(p: Option<(usize, usize)>) -> String {
    p.map_or_else(|| "-".to_string(), |(a, b)| format!("{a}/{b}"))
}

fn run_cargo_tests(root: &Path) -> Result<String, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .current_dir(root)
        .args(["test", "--workspace", "--no-fail-fast"])
        .output()
        .map_err(|e| format!("cannot run cargo test: {e}"))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(text)
}

fn write_porting_json(root: &Path, report: &CheckReport) -> Result<(), String> {
    let files: Vec<Value> = report
        .rows
        .iter()
        .map(|r| {
            json!({
                "file": r.path,
                "members_present": r.members.map(|m| m.0),
                "members_total": r.members.map(|m| m.1),
                "tests_ported": r.tests.map(|t| t.0),
                "tests_total": r.tests.map(|t| t.1),
                "ported_passing": r.passing.map(|p| p.0),
                "ported_total": r.passing.map(|p| p.1),
            })
        })
        .collect();
    let v = json!({"files": files, "violations": report.violations});
    let path = root.join("target/port-status/PORTING.json");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&path, serde_json::to_string_pretty(&v).expect("serialises") + "\n")
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_header(text: &str) -> Option<Header> {
    let mut h = Header::default();
    let mut seen = false;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim_start().strip_prefix("//!") else {
            continue;
        };
        let t = rest.trim();
        if t == "Port of:" {
            seen = true;
        } else if seen
            && rest.starts_with("  ")
            && let Some(mut r) = parse_source_ref(t)
        {
            // A long source note can wrap onto a more deeply indented doc line.
            if let Some((_, note)) = r.path.rsplit_once(" (")
                && !note.contains(')')
                && let Some(end) = lines
                    .peek()
                    .and_then(|l| l.trim_start().strip_prefix("//!     "))
                && end.trim_end().ends_with(')')
            {
                r.path.push(' ');
                r.path.push_str(end.trim());
            }
            h.port_of.push(r);
        } else if let Some(list) = t.strip_prefix("Implements:") {
            h.implements = list
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
        } else if let Some(r) = t.strip_prefix("Tests:")
            && let Some(sr) = parse_source_ref(r.trim())
        {
            h.tests.push(sr);
        }
    }
    seen.then_some(h)
}

fn parse_source_ref(t: &str) -> Option<SourceRef> {
    let (repo_sha, path) = t.split_once(' ')?;
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let (repo, sha) = repo_sha.split_once('@')?;
    if repo.is_empty() || sha.is_empty() {
        return None;
    }
    Some(SourceRef {
        repo: repo.to_string(),
        sha: sha.to_string(),
        path: path.to_string(),
    })
}

/// `When_Each_Precedence_Set_Then_Highest_Wins` -> `when_each_precedence_set_then_highest_wins`.
/// Lowercase; CamelCase boundaries become `_`; existing `_` kept single.
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
        } else if c.is_ascii_uppercase() {
            let boundary =
                i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            if boundary && !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else if c.is_ascii_alphanumeric() {
            out.push(c);
        }
    }
    out
}

fn parse_disposition(d: &str) -> Result<Disposition, String> {
    if d == "ported" {
        return Ok(Disposition::Ported);
    }
    if d == "undecided" {
        return Ok(Disposition::Undecided);
    }
    if let Some(rest) = d.strip_prefix("awaiting:") {
        let mut parts = rest.splitn(2, ':');
        let phase = parts.next().unwrap_or("");
        let reason = parts.next().unwrap_or("").trim();
        if phase.is_empty() || reason.is_empty() {
            return Err(format!("awaiting needs <phase-or-plan>:<reason>, got `{d}`"));
        }
        return Ok(Disposition::Awaiting(phase.to_string()));
    }
    if let Some(reason) = d.strip_prefix("n/a:") {
        if reason.trim().is_empty() {
            return Err(format!("n/a needs a reason, got `{d}`"));
        }
        return Ok(Disposition::NotApplicable);
    }
    Err(format!("unknown disposition `{d}`"))
}

/// Track block comments and verbatim/raw strings so a line of example C# inside
/// one cannot start a test. Ordinary quoted literals only span the current line.
fn csharp_multiline_end<'a>(mut line: &'a str, mut end: Option<&'a str>) -> Option<&'a str> {
    while !line.is_empty() {
        if let Some(delimiter) = end {
            let Some((_, rest)) = line.split_once(delimiter) else {
                return end;
            };
            if delimiter == "\""
                && let Some(rest) = rest.strip_prefix('"')
            {
                // Doubled quote inside a verbatim string.
                line = rest;
                continue;
            }
            line = rest;
            end = None;
            continue;
        }
        let i = line.find(['/', '"', '\''])?;
        let (prefix, token) = line.split_at(i);
        if token.starts_with("//") {
            break;
        } else if let Some(rest) = token.strip_prefix("/*") {
            end = Some("*/");
            line = rest;
        } else if let Some(rest) = token.strip_prefix('/') {
            line = rest;
        } else if token.starts_with('"') && (prefix.ends_with('@') || prefix.ends_with("@$")) {
            end = Some("\"");
            line = &token[1..];
        } else if token.starts_with("\"\"\"") {
            let quotes = token.len() - token.trim_start_matches('"').len();
            end = Some(&token[..quotes]);
            line = &token[quotes..];
        } else {
            let mut chars = token.chars();
            let quote = chars.next()?;
            while let Some(c) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == quote {
                    break;
                }
            }
            line = chars.as_str();
        }
    }
    end
}

fn extract_csharp_tests(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut end = None;
    for (i, line) in lines.iter().enumerate() {
        let in_code = end.is_none();
        end = csharp_multiline_end(line, end);
        if !in_code {
            continue;
        }
        let t = line.split_once("//").map_or(*line, |(code, _)| code).trim();
        if t == "[TestMethod]" || t == "[DataTestMethod]" {
            for l in lines.iter().skip(i + 1) {
                let lt = l.trim();
                // Preprocessor directives (`#if !__SKIA__`, `#endif`, ...) can sit between the
                // attributes and the signature; skip them like attribute and comment lines.
                if lt.is_empty()
                    || lt.starts_with('[')
                    || lt.starts_with("//")
                    || lt.starts_with('#')
                {
                    continue;
                }
                if let Some(n) = parse_method_name(lt) {
                    out.push(n);
                }
                break;
            }
        }
    }
    out
}

/// `public [static] [async] (void|Task) Name(` -> `Name`.
fn parse_method_name(t: &str) -> Option<String> {
    let mut t = t.strip_prefix("public ")?;
    loop {
        if let Some(r) = t.strip_prefix("static ") {
            t = r;
        } else if let Some(r) = t.strip_prefix("async ") {
            t = r;
        } else {
            break;
        }
    }
    let t = t.strip_prefix("void ").or_else(|| t.strip_prefix("Task "))?;
    let name: String = t
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return None;
    }
    t[name.len()..].trim_start().starts_with('(').then_some(name)
}

fn ported_files(root: &Path) -> Result<Vec<PortedFile>, String> {
    let mut out = Vec::new();
    for path in stub_gate::scan_files(root)? {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(header) = parse_header(&text) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(PortedFile {
                rel,
                path,
                text,
                header,
            });
        }
    }
    Ok(out)
}

fn load_model(root: &Path) -> Result<BTreeMap<String, ModelType>, String> {
    let path = root.join("api/model/uno-api.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let types = v["types"]
        .as_array()
        .ok_or_else(|| format!("{}: `types` is not an array", path.display()))?;
    let mut m = BTreeMap::new();
    for t in types {
        let Some(name) = t["name"].as_str() else {
            return Err(format!("{}: type without a name", path.display()));
        };
        let names = |k: &str| -> Vec<String> {
            t[k].as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x["name"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        m.insert(
            name.to_string(),
            ModelType {
                properties: names("properties"),
                events: names("events"),
                methods: names("methods"),
                overridables: names("overridables"),
            },
        );
    }
    Ok(m)
}

/// Rust paths listed on `files:` lines in `tracking/deviations/*.md` (the README's
/// format example is not a deviation entry).
fn deviation_files(root: &Path) -> Result<BTreeSet<String>, String> {
    let dir = root.join("tracking/deviations");
    let mut set = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(set);
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|e| e == "md")
                && p.file_name().is_some_and(|n| n != "README.md")
        })
        .collect();
    entries.sort();
    for path in entries {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("files:") {
                for f in rest.split(',') {
                    let f = f.trim().replace('\\', "/");
                    if !f.is_empty() {
                        set.insert(f);
                    }
                }
            }
        }
    }
    Ok(set)
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn contains_ident(text: &str, ident: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = text[from..].find(ident) {
        let start = from + pos;
        let end = start + ident.len();
        let before_ok = text[..start].chars().last().is_none_or(|c| !is_ident_char(c));
        let after_ok = text[end..].chars().next().is_none_or(|c| !is_ident_char(c));
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

fn defines_fn(text: &str, name: &str) -> bool {
    let needle = format!("fn {name}");
    let mut from = 0;
    while let Some(pos) = text[from..].find(&needle) {
        let start = from + pos;
        let end = start + needle.len();
        let before_ok = text[..start].chars().last().is_none_or(|c| !is_ident_char(c));
        if before_ok {
            let rest = text[end..].trim_start();
            if rest.starts_with('(') || rest.starts_with('<') {
                return true;
            }
        }
        from = end;
    }
    false
}

/// The body of `fn <name>` (brace-counted; good enough for a text scan).
fn fn_body(text: &str, name: &str) -> Option<String> {
    let needle = format!("fn {name}");
    let mut from = 0;
    while let Some(pos) = text[from..].find(&needle) {
        let start = from + pos;
        let end = start + needle.len();
        let before_ok = text[..start].chars().last().is_none_or(|c| !is_ident_char(c));
        if before_ok {
            let rest = &text[end..];
            if let Some(open) = rest.find('{') {
                let mut depth = 0usize;
                for (i, c) in rest[open..].char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                return Some(rest[open + 1..open + i].to_string());
                            }
                        }
                        _ => {}
                    }
                }
                return None;
            }
        }
        from = end;
    }
    None
}

/// Nearest ancestor of `file` whose `Cargo.toml` declares a `[package]`, bounded by `root`.
fn crate_of(root: &Path, file: &Path) -> Option<PathBuf> {
    let mut dir = file.parent();
    while let Some(d) = dir {
        let manifest = d.join("Cargo.toml");
        if let Ok(text) = fs::read_to_string(&manifest)
            && text.contains("[package]")
        {
            return Some(d.to_path_buf());
        }
        if d == root {
            break;
        }
        dir = d.parent();
    }
    None
}

#[derive(Default)]
struct CrateTestIndex {
    sources: Vec<String>,
    candidates: BTreeMap<String, Vec<usize>>,
}

impl CrateTestIndex {
    fn load(crate_dir: &Path) -> Result<Self, String> {
        let mut files = Vec::new();
        stub_gate::collect_rs(crate_dir, crate_dir, &mut files)?;
        files.sort();
        let mut index = Self::default();
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            // snake_case emits only ASCII identifier characters. Keep candidate files
            // in path order and leave exact signature and body matching to the scanners.
            let id = index.sources.len();
            for (pos, _) in text.match_indices("fn ") {
                let rest = &text[pos + "fn ".len()..];
                let end = rest.find(|c| !is_ident_char(c)).unwrap_or(rest.len());
                let ids = index.candidates.entry(rest[..end].to_owned()).or_default();
                if ids.last() != Some(&id) {
                    ids.push(id);
                }
            }
            index.sources.push(text);
        }
        Ok(index)
    }

    fn status(&self, test_fn: &str) -> (bool, bool) {
        for &id in self.candidates.get(test_fn).into_iter().flatten() {
            let text = &self.sources[id];
            if defines_fn(text, test_fn) {
                let asserts = fn_body(text, test_fn).is_some_and(|b| b.contains("assert"));
                return (true, asserts);
            }
        }
        (false, false)
    }
}

fn parse_test_log(log: &str) -> BTreeMap<String, String> {
    // libtest writes the result and newline separately. A concurrent diagnostic on
    // stderr can follow the result directly in the combined CI log.
    fn before_report(s: &str) -> &str {
        match s.split_once("uno: handlers stopped: ") {
            Some((status @ ("ok" | "FAILED"), _)) => status,
            _ => s,
        }
    }

    let mut m = BTreeMap::new();
    // A test whose line was cut by output of another thread: its result stands on a line of its own.
    let mut cut: Option<String> = None;
    for line in log.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("test ") else {
            if let status @ ("ok" | "FAILED") = before_report(t)
                && let Some(short) = cut.take()
            {
                m.insert(short, status.to_string());
            }
            continue;
        };
        let Some((name, status)) = rest.split_once(" ... ") else {
            continue;
        };
        let status = before_report(status).split_whitespace().next().unwrap_or("").to_string();
        let short = name.rsplit("::").next().unwrap_or(name).to_string();
        cut = (!matches!(status.as_str(), "ok" | "FAILED" | "ignored" | "ignored,")).then(|| short.clone());
        m.insert(short, status);
    }
    m
}

/// Whether a `src/lib.rs` compiles to nothing off Windows: `#![cfg(windows)]` on a line of its
/// own among the leading inner attributes, not in a comment. Anything unusual reads as `false`,
/// which keeps the strict check.
fn is_windows_only(lib_rs: &str) -> bool {
    let mut comment_depth = 0usize;
    for line in lib_rs.lines().map(str::trim) {
        if comment_depth == 0 {
            if line == "#![cfg(windows)]" {
                return true;
            }
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            // Inner attributes end at the first item.
            if !line.starts_with("#![") && !line.starts_with("/*") {
                return false;
            }
        }
        comment_depth += line.matches("/*").count();
        comment_depth = comment_depth.saturating_sub(line.matches("*/").count());
    }
    false
}

/// Whether ported test `name` is missing from `log` only because this host never compiles it: the
/// host is not Windows, every crate that defines the test (`holder_libs`, their `src/lib.rs`
/// texts) is Windows-only, and the log does not mention the test. Any mention, a failed or
/// ignored run included, keeps the strict check.
fn not_compiled_on_host(windows_host: bool, log: &str, name: &str, holder_libs: &[String]) -> bool {
    !windows_host
        && !holder_libs.is_empty()
        && holder_libs.iter().all(|lib| is_windows_only(lib))
        && !contains_ident(log, name)
}

fn is_ok(log: &BTreeMap<String, String>, name: &str) -> bool {
    log.get(name).is_some_and(|s| s == "ok")
}

/// Plan ids with a `<id>-SUMMARY.md` (for example `02-13`) under `.planning/phases/*` or, for a
/// closed milestone, under `.planning/milestones/<version>-phases/*`. A missing directory adds
/// nothing.
fn completed_plan_ids(root: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut parents = vec![root.join(".planning/phases")];
    if let Ok(milestones) = fs::read_dir(root.join(".planning/milestones")) {
        parents.extend(
            milestones
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().ends_with("-phases"))
                .map(|e| e.path()),
        );
    }
    for parent in parents {
        let Ok(phases) = fs::read_dir(parent) else {
            continue;
        };
        for dir in phases.filter_map(|e| e.ok().map(|e| e.path())) {
            if !dir.is_dir() {
                continue;
            }
            let Ok(files) = fs::read_dir(&dir) else {
                continue;
            };
            for file in files.filter_map(|e| e.ok().map(|e| e.path())) {
                if let Some(name) = file.file_name().and_then(|n| n.to_str())
                    && let Some(id) = name.strip_suffix("-SUMMARY.md")
                {
                    ids.insert(id.to_string());
                }
            }
        }
    }
    ids
}

/// `closed_phases` are awaiting owner tokens (`phase7`, `07-20`) whose rows must all be gone.
/// `windows_host` says which host wrote `test_log` (see [`not_compiled_on_host`]).
fn run_check(
    root: &Path,
    test_log: Option<&str>,
    closed_phases: &[String],
    windows_host: bool,
) -> Result<CheckReport, String> {
    let model = load_model(root)?;
    let deviations = deviation_files(root)?;
    let log = test_log.map(parse_test_log);
    let ported = ported_files(root)?;
    let completed_plans = completed_plan_ids(root);
    let mut report = CheckReport::default();

    // Every crate that cites an upstream test file: a `ported` row is satisfied by a mapped
    // test in any of them (a test file ported across layers, e.g. a resource dictionary whose
    // code-built tests live in uno-styling and whose XAML-built tests live in uno-xaml).
    let mut citing_crates: BTreeMap<(String, String), BTreeSet<PathBuf>> = BTreeMap::new();
    for f in &ported {
        if let Some(crate_dir) = crate_of(root, &f.path) {
            for r in &f.header.tests {
                citing_crates
                    .entry((r.repo.clone(), r.path.clone()))
                    .or_default()
                    .insert(crate_dir.clone());
            }
        }
    }

    let mut citing: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, f) in ported.iter().enumerate() {
        for t in &f.header.implements {
            citing.entry(t.clone()).or_default().push(i);
        }
    }

    let mut presence: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (t, idxs) in &citing {
        match model.get(t.as_str()) {
            None => {
                for &i in idxs {
                    report
                        .warnings
                        .push(format!("not in model: {t} ({})", ported[i].rel));
                }
                if UNKNOWN_TYPE_IS_ERROR {
                    report.violations.push(format!("{t}: not in the API model"));
                }
                presence.insert(t.clone(), (0, 0));
            }
            Some(mt) => {
                let texts: Vec<&str> = idxs.iter().map(|&i| ported[i].text.as_str()).collect();
                let short_upper = t.rsplit('.').next().unwrap_or(t).to_ascii_uppercase();
                let mut present = 0;
                let mut total = 0;
                for p in &mt.properties {
                    total += 1;
                    let c = format!("PROP_{short_upper}_{}", p.to_ascii_uppercase());
                    if texts.iter().any(|x| contains_ident(x, &c))
                        || texts.iter().any(|x| defines_fn(x, &snake_case(p)))
                    {
                        present += 1;
                    }
                }
                for e in &mt.events {
                    total += 1;
                    let c = format!("EVENT_{short_upper}_{}", e.to_ascii_uppercase());
                    if texts.iter().any(|x| contains_ident(x, &c)) {
                        present += 1;
                    }
                }
                for m in mt.methods.iter().chain(&mt.overridables) {
                    total += 1;
                    if texts.iter().any(|x| defines_fn(x, &snake_case(m))) {
                        present += 1;
                    }
                }
                presence.insert(t.clone(), (present, total));
            }
        }
    }

    let mut indexes = BTreeMap::new();
    let mut crate_test_status = |dir: &Path, name: &str| -> Result<_, String> {
        let index = match indexes.entry(dir.to_path_buf()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(CrateTestIndex::load(dir)?),
        };
        Ok(index.status(name))
    };
    for f in &ported {
        for r in f.header.port_of.iter().chain(&f.header.tests) {
            let pin = match r.repo.as_str() {
                "winui" => WINUI_PIN,
                "uno" => UNO_PIN,
                other => {
                    report
                        .violations
                        .push(format!("{}: unknown repo `{other}`", f.rel));
                    continue;
                }
            };
            if r.sha != pin && !deviations.contains(&f.rel) {
                report.violations.push(format!(
                    "{}: {}@{} is not the pin {}@{}; record it in tracking/deviations/ (D-13)",
                    f.rel, r.repo, r.sha, r.repo, pin
                ));
            }
        }

        let members = if f.header.implements.is_empty() {
            None
        } else {
            Some(
                f.header
                    .implements
                    .iter()
                    .map(|ty| presence.get(ty).copied().unwrap_or((0, 0)))
                    .fold((0, 0), |(a, b), (c, d)| (a + c, b + d)),
            )
        };

        let mut ported_count = 0usize;
        let mut total_tests = 0usize;
        let mut passing = 0usize;
        for r in &f.header.tests {
            let inv_path = root
                .join("tracking/upstream-tests")
                .join(&r.repo)
                .join(format!("{}.json", r.path));
            let text = match fs::read_to_string(&inv_path) {
                Ok(t) => t,
                Err(_) => {
                    report.violations.push(format!(
                        "{}: missing inventory {} (run --capture)",
                        f.rel,
                        inv_path
                            .strip_prefix(root)
                            .unwrap_or(&inv_path)
                            .to_string_lossy()
                            .replace('\\', "/")
                    ));
                    continue;
                }
            };
            let v: Value = serde_json::from_str(&text)
                .map_err(|e| format!("{}: {e}", inv_path.display()))?;
            let Some(tests) = v["tests"].as_array() else {
                return Err(format!("{}: `tests` is not an array", inv_path.display()));
            };
            let inv_rel = inv_path
                .strip_prefix(root)
                .unwrap_or(&inv_path)
                .to_string_lossy()
                .replace('\\', "/");
            let crate_dir = crate_of(root, &f.path);
            for t in tests {
                let Some(name) = t["name"].as_str() else {
                    continue;
                };
                total_tests += 1;
                let Some(d) = t["disposition"].as_str() else {
                    report
                        .violations
                        .push(format!("{}: {name}: missing disposition", f.rel));
                    continue;
                };
                match parse_disposition(d) {
                    Err(e) => report
                        .violations
                        .push(format!("{}: {name}: {e}", f.rel)),
                    Ok(Disposition::Undecided) => report
                        .violations
                        .push(format!("{}: {name} is undecided", f.rel)),
                    Ok(Disposition::Ported) => {
                        ported_count += 1;
                        let mapped = snake_case(name);
                        let Some(crate_dir) = &crate_dir else {
                            report.violations.push(format!(
                                "{}: no crate manifest found for ported test {name}",
                                f.rel
                            ));
                            continue;
                        };
                        let mut status = crate_test_status(crate_dir, &mapped)?;
                        for other in citing_crates
                            .get(&(r.repo.clone(), r.path.clone()))
                            .into_iter()
                            .flatten()
                        {
                            if status.0 && status.1 {
                                break;
                            }
                            if other != crate_dir {
                                let found = crate_test_status(other, &mapped)?;
                                if found.0 && (found.1 || !status.0) {
                                    status = found;
                                }
                            }
                        }
                        let (exists, asserts) = status;
                        if !exists {
                            report.violations.push(format!(
                                "{}: ported {name} has no Rust test `{mapped}` in crate {}",
                                f.rel,
                                crate_dir
                                    .strip_prefix(root)
                                    .unwrap_or(crate_dir)
                                    .to_string_lossy()
                                    .replace('\\', "/")
                            ));
                        } else if !asserts {
                            report.violations.push(format!(
                                "{}: ported {name} (`{mapped}`) asserts nothing",
                                f.rel
                            ));
                        } else if let Some(l) = &log {
                            if is_ok(l, &mapped) {
                                passing += 1;
                                continue;
                            }
                            let mut holder_libs = Vec::new();
                            for dir in citing_crates
                                .get(&(r.repo.clone(), r.path.clone()))
                                .into_iter()
                                .flatten()
                            {
                                if crate_test_status(dir, &mapped)?.0 {
                                    holder_libs.push(
                                        fs::read_to_string(dir.join("src/lib.rs")).unwrap_or_default(),
                                    );
                                }
                            }
                            let raw_log = test_log.unwrap_or_default();
                            if not_compiled_on_host(windows_host, raw_log, &mapped, &holder_libs) {
                                report.not_run.insert(format!("{inv_rel}: {name}"));
                            } else {
                                report.violations.push(format!(
                                    "{}: ported {name} (`{mapped}`) is not passing",
                                    f.rel
                                ));
                            }
                        }
                    }
                    Ok(Disposition::Awaiting(token)) => {
                        if completed_plans.contains(&token) {
                            report.violations.push(format!(
                                "{inv_rel}: {name}: awaiting:{token} names a completed plan ({token}-SUMMARY.md exists); port or re-disposition it"
                            ));
                        }
                        if closed_phases.contains(&token) {
                            report.violations.push(format!(
                                "{inv_rel}: {name}: awaiting:{token} names closed phase {token}; port or re-disposition it"
                            ));
                        }
                    }
                    Ok(Disposition::NotApplicable) => {}
                }
            }
        }

        let tests = if f.header.tests.is_empty() {
            None
        } else {
            Some((ported_count, total_tests))
        };
        let passing_cell = if f.header.tests.is_empty() {
            None
        } else {
            Some((passing, ported_count))
        };
        report.rows.push(Row {
            path: f.rel.clone(),
            members,
            tests,
            passing: passing_cell,
        });
    }

    report.violations.sort();
    report.violations.dedup();
    report.warnings.sort();
    report.warnings.dedup();
    report.rows.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(report)
}

/// Alternate spelling for a Port of citation: path[:line[-line]] [(note)].
fn annotated_source_path(citation: &str) -> Option<&str> {
    let mut path = citation;
    if let Some((base, note)) = citation.strip_suffix(')').and_then(|s| s.rsplit_once(" ("))
        && !note.trim().is_empty()
        && !note.contains(['(', ')'])
    {
        path = base;
    }
    if let Some((base, range)) = path.rsplit_once(':') {
        let (start, end) = range.split_once('-').unwrap_or((range, range));
        let is_line = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if is_line(start) && is_line(end) {
            path = base;
        }
    }
    (!path.is_empty() && path != citation).then_some(path)
}

fn run_capture(root: &Path, winui: Option<PathBuf>, uno: Option<PathBuf>) -> Result<(), String> {
    let files = ported_files(root)?;
    let winui_dir = winui.unwrap_or_else(|| PathBuf::from(DEFAULT_WINUI_REPO));
    let uno_dir = uno.unwrap_or_else(|| PathBuf::from(DEFAULT_UNO_REPO));
    let dir_for = |repo: &str| -> Result<&Path, String> {
        match repo {
            "winui" => Ok(winui_dir.as_path()),
            "uno" => Ok(uno_dir.as_path()),
            other => Err(format!("unknown repo `{other}`")),
        }
    };

    // Pitfall 1: every cited path must exist at the cited commit, never the working tree.
    for f in &files {
        let sources = f
            .header
            .port_of
            .iter()
            .map(|r| (r, annotated_source_path(&r.path)));
        let tests = f.header.tests.iter().map(|r| (r, None));
        for (r, alternate) in sources.chain(tests) {
            let dir = dir_for(&r.repo)?;
            let spec = format!("{}:{}", r.sha, r.path);
            let ok = Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(["cat-file", "-e", &spec])
                .output()
                .map_err(|e| format!("cannot run git: {e}"))?;
            if !ok.status.success() {
                // Prefer the literal path, including any spaces or parentheses.
                if let Some(path) = alternate
                    && git_output(dir, &["cat-file", "-t", &format!("{}:{path}", r.sha)])
                        .is_ok_and(|kind| kind.trim() == "blob")
                {
                    continue;
                }
                return Err(format!(
                    "{}: {}@{} {} does not exist at that commit in {}",
                    f.rel,
                    r.repo,
                    r.sha,
                    r.path,
                    dir.display()
                ));
            }
        }
    }

    for f in &files {
        for r in &f.header.tests {
            let dir = dir_for(&r.repo)?;
            let spec = format!("{}:{}", r.sha, r.path);
            let text = git_output(dir, &["show", &spec])?;
            let blob = git_output(dir, &["rev-parse", &spec])?;
            let names = extract_csharp_tests(&text);
            let inv_path = root
                .join("tracking/upstream-tests")
                .join(&r.repo)
                .join(format!("{}.json", r.path));
            let mut dispositions: BTreeMap<String, String> = names
                .iter()
                .map(|n| (n.clone(), "undecided".to_string()))
                .collect();
            if let Ok(existing) = fs::read_to_string(&inv_path)
                && let Ok(v) = serde_json::from_str::<Value>(&existing)
                && let Some(arr) = v["tests"].as_array()
            {
                for t in arr {
                    if let (Some(n), Some(d)) = (t["name"].as_str(), t["disposition"].as_str())
                        && let Some(slot) = dispositions.get_mut(n)
                    {
                        *slot = d.to_string();
                    }
                }
            }
            let tests: Vec<Value> = dispositions
                .into_iter()
                .map(|(name, disposition)| json!({"name": name, "disposition": disposition}))
                .collect();
            let inv = json!({
                "repo": r.repo,
                "sha": r.sha,
                "path": r.path,
                "blob": blob.trim(),
                "tests": tests,
            });
            let out = serde_json::to_string_pretty(&inv).expect("serialises") + "\n";
            if let Some(parent) = inv_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            fs::write(&inv_path, out).map_err(|e| format!("{}: {e}", inv_path.display()))?;
        }
    }
    Ok(())
}

fn git_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git -C {} {:?} failed: {}",
            dir.display(),
            args,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "xtask-port-status-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (rel, contents) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        root
    }

    const MODEL_EMPTY: &str =
        r#"{"format":"uno-api/1","abi_version":1,"fingerprint":"0","types":[]}"#;
    const CRATE_TOML: &str = "[package]\nname = \"demo\"\nversion = \"0.0.0\"\n";

    fn inventory(repo: &str, path: &str, tests: &[(&str, &str)]) -> String {
        let mut entries: Vec<String> = tests
            .iter()
            .map(|(n, d)| format!("{{\"name\":\"{n}\",\"disposition\":\"{d}\"}}"))
            .collect();
        entries.sort();
        format!(
            "{{\"repo\":\"{repo}\",\"sha\":\"{sha}\",\"path\":\"{path}\",\"blob\":\"b\",\"tests\":[{tests}]}}\n",
            sha = if repo == "winui" { WINUI_PIN } else { UNO_PIN },
            tests = entries.join(",")
        )
    }

    fn check(root: &Path, log: &str) -> CheckReport {
        run_check(root, Some(log), &[], true).unwrap()
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn git_repo(dir: &Path, files: &[(&str, &str)]) -> String {
        std::fs::create_dir_all(dir).unwrap();
        git(dir, &["init", "-q"]);
        for (rel, contents) in files {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        git(dir, &["add", "."]);
        git(
            dir,
            &[
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "user.name=t",
                "commit",
                "-q",
                "-m",
                "init",
            ],
        );
        git(dir, &["rev-parse", "HEAD"])
    }

    #[test]
    fn snake_case_maps_upstream_names() {
        assert_eq!(
            snake_case("When_Each_Precedence_Set_Then_Highest_Wins"),
            "when_each_precedence_set_then_highest_wins"
        );
        assert_eq!(snake_case("When_GetDefaultValue"), "when_get_default_value");
        assert_eq!(
            snake_case("HorizontalScrollBarVisibility"),
            "horizontal_scroll_bar_visibility"
        );
    }

    #[test]
    fn header_parses_port_of_implements_and_tests() {
        // Built with `concat!` lines so this file's own source has no `//!` header lines
        // the scanner would mistake for a port header.
        let text = concat!(
            "//! Port of:\n",
            "//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp\n",
            "//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs\n",
            "//! Implements: Microsoft.UI.Xaml.DependencyObject, Microsoft.UI.Xaml.UIElement\n",
            "//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs\n",
            "\npub fn f() {}\n",
        );
        let h = parse_header(text).unwrap();
        assert_eq!(h.port_of.len(), 2);
        assert_eq!(
            h.port_of[0],
            SourceRef {
                repo: "winui".into(),
                sha: "14364e6c".into(),
                path: "src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp".into(),
            }
        );
        assert_eq!(
            h.implements,
            vec![
                "Microsoft.UI.Xaml.DependencyObject",
                "Microsoft.UI.Xaml.UIElement"
            ]
        );
        assert_eq!(h.tests.len(), 1);
        assert_eq!(h.tests[0].repo, "uno");
        assert_eq!(
            h.tests[0].path,
            "src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs"
        );
    }

    #[test]
    fn header_optional_fields_and_unported_files() {
        let text = "//! Port of:\n//!   winui@14364e6c src/a.cpp\n\npub fn f() {}\n";
        let h = parse_header(text).unwrap();
        assert!(h.implements.is_empty());
        assert!(h.tests.is_empty());
        assert!(parse_header("//! just a doc comment\npub fn f() {}").is_none());
    }

    #[test]
    fn unpinned_sha_fails_check_and_deviation_allows_it() {
        let root = fixture(
            "pin",
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   winui@deadbeef src/a.cpp\n\npub fn f() {}\n",
                ),
            ],
        );
        let report = check(&root, "");
        assert!(!report.violations.is_empty(), "unpinned sha must fail");
        assert!(
            report.violations.iter().any(|v| v.contains("deadbeef")),
            "{:?}",
            report.violations
        );

        let dev = root.join("tracking/deviations/02-01-pin.md");
        std::fs::create_dir_all(dev.parent().unwrap()).unwrap();
        std::fs::write(
            &dev,
            "kind: pin\nfiles: crates/demo/src/lib.rs\nupstream: winui@deadbeef src/a.cpp\nreason: test\nevidence: none\n",
        )
        .unwrap();
        let report = check(&root, "");
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }

    #[test]
    fn undecided_disposition_fails_check() {
        let root = fixture(
            "undecided",
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\npub fn f() {}\n",
                ),
                (
                    "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                    &inventory(
                        "uno",
                        "src/Uno.UI.UnitTests/Foo.cs",
                        &[("When_A", "undecided")],
                    ),
                ),
            ],
        );
        let report = check(&root, "");
        assert!(
            report.violations.iter().any(|v| v.contains("undecided")),
            "{:?}",
            report.violations
        );
    }

    #[test]
    fn invalid_disposition_or_empty_reason_fails_check() {
        let root = fixture(
            "bad-disposition",
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\npub fn f() {}\n",
                ),
                (
                    "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                    &inventory(
                        "uno",
                        "src/Uno.UI.UnitTests/Foo.cs",
                        &[("When_A", "awaiting:phase3:"), ("When_B", "n/a:"), ("When_C", "bogus")],
                    ),
                ),
            ],
        );
        let report = check(&root, "");
        assert_eq!(report.violations.len(), 3, "{:?}", report.violations);
        assert!(parse_disposition("awaiting:phase3:host").is_ok());
        assert!(parse_disposition("n/a:uno-only").is_ok());
        assert!(parse_disposition("ported").is_ok());
        assert!(parse_disposition("undecided").is_ok());
        assert!(parse_disposition("awaiting:phase3:").is_err());
        assert!(parse_disposition("n/a:").is_err());
        assert!(parse_disposition("bogus").is_err());
    }

    #[test]
    fn ported_requires_existing_passing_rust_test() {
        let files = [
            ("api/model/uno-api.json", MODEL_EMPTY),
            ("crates/demo/Cargo.toml", CRATE_TOML),
            (
                "crates/demo/src/lib.rs",
                "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\n#[test]\nfn when_alpha() { assert_eq!(1, 1); }\n",
            ),
            (
                "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                &inventory("uno", "src/Uno.UI.UnitTests/Foo.cs", &[("When_Alpha", "ported")]),
            ),
        ];
        let root = fixture("ported", &files);
        let ok = check(&root, "test port_status::tests::when_alpha ... ok\n");
        assert!(ok.violations.is_empty(), "{:?}", ok.violations);
        assert_eq!(ok.rows[0].tests, Some((1, 1)));
        assert_eq!(ok.rows[0].passing, Some((1, 1)));

        let failed = check(&root, "test when_alpha ... FAILED\n");
        assert!(!failed.violations.is_empty());

        let not_run = check(&root, "");
        assert!(!not_run.violations.is_empty());

        // A test whose body asserts nothing must not count as ported.
        let root_no_assert = fixture(
            "ported-no-assert",
            &[
                files[0],
                files[1],
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\n#[test]\nfn when_alpha() {}\n",
                ),
                files[3],
            ],
        );
        let report = check(&root_no_assert, "test when_alpha ... ok\n");
        assert!(!report.violations.is_empty(), "empty body must not count");

        // A missing Rust test function fails too.
        let root_missing = fixture(
            "ported-missing",
            &[
                files[0],
                files[1],
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\npub fn f() {}\n",
                ),
                files[3],
            ],
        );
        let report = check(&root_missing, "test when_alpha ... ok\n");
        assert!(!report.violations.is_empty(), "missing fn must not count");
    }

    /// A one-test ported file in a crate whose src/lib.rs starts with `attribute`.
    fn host_fixture(name: &str, attribute: &str) -> PathBuf {
        fixture(
            name,
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                ("crates/demo/src/lib.rs", &format!("//! Demo.\n\n{attribute}\n\nmod foo;\n")),
                (
                    "crates/demo/src/foo.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\n#[test]\nfn when_alpha() { assert_eq!(1, 1); }\n",
                ),
                (
                    "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                    &inventory("uno", "src/Uno.UI.UnitTests/Foo.cs", &[("When_Alpha", "ported")]),
                ),
            ],
        )
    }

    #[test]
    fn absent_test_is_excused_only_in_a_windows_only_crate_off_windows() {
        let on = |root: &Path, log: &str, windows| run_check(root, Some(log), &[], windows).unwrap();
        let windows_only = host_fixture("windows_only", "#![cfg(windows)]");
        let ordinary = host_fixture("ordinary", "#![allow(dead_code)]");
        let other_log = "test when_beta ... ok\n";

        let excused = on(&windows_only, other_log, false);
        assert!(excused.violations.is_empty(), "{:?}", excused.violations);
        assert_eq!(excused.not_run.len(), 1);
        assert_eq!(excused.rows[0].passing, Some((0, 1)), "not counted as passing");

        for (root, windows) in [(&windows_only, true), (&ordinary, false), (&ordinary, true)] {
            let report = on(root, other_log, windows);
            assert_eq!(report.violations.len(), 1, "{} windows={windows}", root.display());
            assert!(report.not_run.is_empty());
        }
    }

    #[test]
    fn a_result_that_other_output_cut_off_is_found() {
        let cut = "test a::when_alpha ... uno: handlers stopped: endless\n";
        for (rest, status) in [
            ("ok\n", "ok"),
            ("more output\nok\n", "ok"),
            ("FAILED\n", "FAILED"),
            // The result of another test, or none at all.
            ("test a::when_beta ... ok\nok\n", "uno:"),
            ("test result: ok. 1 passed\n", "uno:"),
        ] {
            assert_eq!(parse_test_log(&format!("{cut}{rest}"))["when_alpha"], status, "{rest}");
        }
    }

    #[test]
    fn a_handler_report_can_arrive_before_the_result_newline() {
        let report = "uno: handlers stopped: endless\n";
        for prefix in ["test a::when_alpha ... ".to_owned(), format!("test a::when_alpha ... {report}")] {
            for status in ["ok", "FAILED"] {
                let log = format!("{prefix}{status}{report}\n");
                assert_eq!(parse_test_log(&log)["when_alpha"], status, "{log}");
            }
        }
        for status in ["", "ignored", "okish", "FAILED"] {
            let log = format!("test a::when_alpha ... {status}{report}\n");
            assert!(!is_ok(&parse_test_log(&log), "when_alpha"), "{log}");
        }
    }

    #[test]
    fn test_in_the_log_is_never_excused() {
        let root = host_fixture("windows_only_ran", "#![cfg(windows)]");
        for line in [
            "test foo::tests::when_alpha ... FAILED",
            "test foo::tests::when_alpha ... ignored",
            "test foo::tests::when_alpha ... ignored, needs a host",
            // Not a line parse_test_log understands, but the test did start.
            "stray outputtest foo::tests::when_alpha ... FAILED",
        ] {
            for windows in [false, true] {
                let report = run_check(&root, Some(line), &[], windows).unwrap();
                assert_eq!(report.violations.len(), 1, "{line} windows={windows}");
                assert!(report.not_run.is_empty(), "{line} windows={windows}");
            }
        }
    }

    #[test]
    fn test_also_defined_in_an_ordinary_citing_crate_is_not_excused() {
        let root = host_fixture("windows_only_and_ordinary", "#![cfg(windows)]");
        fs::create_dir_all(root.join("crates/b/src")).unwrap();
        fs::write(root.join("crates/b/Cargo.toml"), CRATE_TOML).unwrap();
        fs::copy(root.join("crates/demo/src/foo.rs"), root.join("crates/b/src/lib.rs")).unwrap();
        let report = run_check(&root, Some(""), &[], false).unwrap();
        assert_eq!(report.violations.len(), 2, "{:?}", report.violations);
        assert!(report.not_run.is_empty());
    }

    #[test]
    fn windows_only_needs_a_real_attribute_line() {
        for lib in [
            "#![cfg(windows)]\n",
            "//! Doc.\r\n\r\n#![cfg(windows)]\r\nmod a;\r\n",
            "/* note */\n#![allow(dead_code)]\n  #![cfg(windows)]\n",
        ] {
            assert!(is_windows_only(lib), "{lib}");
        }
        for lib in [
            "",
            "mod a;\n",
            "// #![cfg(windows)]\nmod a;\n",
            "//! #![cfg(windows)]\nmod a;\n",
            "/*\n#![cfg(windows)]\n*/\nmod a;\n",
            "/* a /* b */\n#![cfg(windows)]\n*/\nmod a;\n",
            "#[cfg(windows)]\nmod a;\n",
            "#![cfg(not(windows))]\nmod a;\n",
            "#![cfg_attr(windows, allow(dead_code))]\nmod a;\n",
            "const S: &str = r\"\n#![cfg(windows)]\n\";\n",
        ] {
            assert!(!is_windows_only(lib), "{lib}");
        }
    }

    #[test]
    fn crate_index_preserves_first_definition_and_body_lookup() {
        let root = fixture(
            "first_definition",
            &[
                ("z.rs", "fn duplicate() { assert!(true); }"),
                (
                    "a.rs",
                    "fn duplicate() {}\n\
                     fn prefix_long() {}\n\
                     fn prefix() { assert!(true); }\n\
                     fn generic <T>() { assert!(true); }\n\
                     xfn embedded() { assert!(true); }",
                ),
            ],
        );
        let index = CrateTestIndex::load(&root).unwrap();
        assert_eq!(index.status("duplicate"), (true, false));
        // defines_fn requires an exact name, but fn_body takes the first prefix in that file.
        assert_eq!(index.status("pre"), (false, false));
        assert_eq!(index.status("prefix"), (true, false));
        assert_eq!(index.status("generic"), (true, true));
        assert_eq!(index.status("embedded"), (false, false));
    }

    #[test]
    fn crate_index_skips_unreadable_sources_and_propagates_walk_errors() {
        let root = fixture("index_errors", &[("b.rs", "fn found() { assert!(true); }")]);
        fs::write(root.join("a.rs"), [0xff]).unwrap();
        let index = CrateTestIndex::load(&root).unwrap();
        assert_eq!(index.status("found"), (true, true));
        assert!(CrateTestIndex::load(&root.join("missing")).is_err());
    }

    #[test]
    fn ported_test_may_live_in_any_crate_citing_the_inventory() {
        let tests_line = "//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs";
        let inv = inventory(
            "uno",
            "src/Uno.UI.UnitTests/Foo.cs",
            &[("When_Alpha", "ported"), ("When_Beta", "ported")],
        );
        let root = fixture(
            "multi_crate_citation",
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/a/Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.0.0\"\n"),
                (
                    "crates/a/src/lib.rs",
                    &format!("//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n{tests_line}\n\n#[test]\nfn when_alpha() {{ assert_eq!(1, 1); }}\n"),
                ),
                ("crates/b/Cargo.toml", "[package]\nname = \"b\"\nversion = \"0.0.0\"\n"),
                (
                    "crates/b/src/lib.rs",
                    &format!("//! Port of:\n//!   uno@2644c82a6f src/Bar.cs\n{tests_line}\n\n#[test]\nfn when_beta() {{ assert_eq!(2, 2); }}\n"),
                ),
                ("tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json", &inv),
            ],
        );
        let report = check(&root, "test when_alpha ... ok\ntest when_beta ... ok\n");
        assert!(report.violations.is_empty(), "{:?}", report.violations);

        // A local definition without assertions still permits a passing sibling.
        fs::write(root.join("crates/a/src/local.rs"), "fn when_beta() {}").unwrap();
        let report = check(&root, "test when_alpha ... ok\ntest when_beta ... ok\n");
        assert!(report.violations.is_empty(), "{:?}", report.violations);
        assert!(report.rows.iter().all(|row| row.passing == Some((2, 2))));

        // A new check must see edits in both crates.
        fs::write(root.join("crates/b/src/a.rs"), "fn when_beta() {}").unwrap();
        let report = check(&root, "test when_alpha ... ok\ntest when_beta ... ok\n");
        assert_eq!(report.violations.len(), 2);
        assert!(report.violations.iter().all(|v| v.contains("asserts nothing")));
    }

    #[test]
    fn members_present_counts_constants_and_fns() {
        let model = r#"{"format":"uno-api/1","abi_version":1,"fingerprint":"0","types":[
            {"id":1,"name":"Microsoft.UI.Xaml.DependencyObject","kind":"class","base":null,
             "properties":[{"id":1,"name":"Opacity","value_type":"f64","default":"0","flags":[]},
                           {"id":2,"name":"Name","value_type":"string","default":"","flags":[]}],
             "events":[{"id":3,"name":"Tapped","value_type":"x","default":"","flags":[]}],
             "methods":[{"id":4,"name":"ClearValue","value_type":"void","default":"","flags":[]}],
             "overridables":[{"id":5,"name":"OnCreateAutomationPeer","value_type":"x","default":"","flags":[]}]}]}"#;
        let root = fixture(
            "members",
            &[
                ("api/model/uno-api.json", model),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   winui@14364e6c src/a.cpp\n//! Implements: Microsoft.UI.Xaml.DependencyObject\n\n\
                     pub fn f() -> u32 { PROP_DEPENDENCYOBJECT_OPACITY }\n\
                     fn name() {}\n\
                     fn clear_value() {}\n\
                     const E: u32 = EVENT_DEPENDENCYOBJECT_TAPPED;\n",
                ),
            ],
        );
        let report = check(&root, "");
        assert!(report.violations.is_empty(), "{:?}", report.violations);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0].members, Some((4, 5)));
    }

    #[test]
    fn unknown_type_fails_check() {
        let root = fixture(
            "unknown-type",
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   winui@14364e6c src/a.cpp\n//! Implements: Microsoft.UI.Xaml.NotInModel\n\npub fn f() {}\n",
                ),
            ],
        );
        let report = check(&root, "");
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.contains("Microsoft.UI.Xaml.NotInModel") && v.contains("not in the API model")),
            "{:?}",
            report.violations
        );
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.contains("not in model") && w.contains("NotInModel")),
            "{:?}",
            report.warnings
        );
        assert_eq!(report.rows[0].members, Some((0, 0)));
    }

    #[test]
    fn extract_csharp_tests_parses_testmethod_shapes() {
        let text = r#"
public class Given_Foo
{
    [TestMethod]
    public void When_B()
    {
        Assert.IsTrue(true);
    }

    [DataTestMethod]
    [DataRow(1)]
    public async Task When_A()
    {
    }
}
"#;
        assert_eq!(extract_csharp_tests(text), vec!["When_B", "When_A"]);
    }

    #[test]
    fn extracts_annotated_view_manager_and_data_tests() {
        // ViewManagerTests.mux.cs at uno@2644c82a6f.
        let text = r#"
    [TestMethod] // Issue #1018
    [Ignore]
    public async Task CanPinFocusedElements() { }
    [TestMethod] // Issue 1018
    [Ignore]
    public async Task CanReuseElementsDuringUniqueIdReset() { }
    [TestMethod] // Issue 1018
    [Ignore]
    public async Task ValidateFocusMoveOnElementCleared() { }
    [TestMethod] // Issue 1018
    [Ignore]
    public async Task ValidateFocusMoveOnElementClearedWithUniqueIds() { }
    [DataTestMethod]// data
    [DataRow(1)]
    public void When_Data(int value) { }
"#;
        assert_eq!(
            extract_csharp_tests(text),
            vec![
                "CanPinFocusedElements",
                "CanReuseElementsDuringUniqueIdReset",
                "ValidateFocusMoveOnElementCleared",
                "ValidateFocusMoveOnElementClearedWithUniqueIds",
                "When_Data",
            ]
        );
    }

    #[test]
    fn rejects_test_attributes_in_comments_strings_and_with_extra_tokens() {
        let text = r#"
    // [TestMethod] // disabled
    public void Comment() { }
    const string Example = "[DataTestMethod] // text";
    public void Literal() { }
    /*
    [TestMethod] // disabled
    public void BlockComment() { }
    */
    const string Verbatim = @"""example""
    [DataTestMethod] // text
    public void InVerbatim() { }
    ";
    const string Raw = """
    [TestMethod] // text
    public void InRaw() { }
    """;
    [TestMethod]Extra // suffix
    public void Extra() { }
    [DataTestMethod] [Ignore] // another attribute
    public void ExtraAttribute() { }
    [TestMethod] /* block */ // suffix
    public void BlockSuffix() { }
    [TestMethod] / / malformed
    public void Malformed() { }
    [TestMethod] // actual test
    public void Real() { }
"#;
        assert_eq!(extract_csharp_tests(text), vec!["Real"]);
    }

    #[test]
    fn extracts_test_after_many_attribute_lines() {
        let text = r#"
public class Given_Foo
{
    [TestMethod]
    [GitHubWorkItem("https://x")]
    [DataRow(1)]
    [DataRow(1)]
    [DataRow(1)]
    [DataRow(1)]
    [DataRow(1)]
    // comment
    public void When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated(int a)
    {
    }
}
"#;
        assert_eq!(
            extract_csharp_tests(text),
            vec!["When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated"]
        );
    }

    #[test]
    fn extracts_test_with_preprocessor_lines_between_attribute_and_method() {
        let text = r#"
public class Given_Foo
{
    [TestMethod]
    [RunsOnUIThread]
#if !UNO_HAS_MANAGED_POINTERS
    [Ignore("managed only")]
#endif
    public async Task When_Guarded()
    {
    }

    [TestMethod]
#if HAS_UNO
    public void When_OnlyUno()
    {
    }
#endif
}
"#;
        assert_eq!(
            extract_csharp_tests(text),
            vec!["When_Guarded", "When_OnlyUno"]
        );
    }

    fn closed_phase_fixture(name: &str, disposition: &str) -> PathBuf {
        fixture(
            name,
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\npub fn f() {}\n",
                ),
                (
                    "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                    &inventory("uno", "src/Uno.UI.UnitTests/Foo.cs", &[("When_A", disposition)]),
                ),
            ],
        )
    }

    fn closed(root: &Path, phases: &[&str]) -> Vec<String> {
        let phases: Vec<String> = phases.iter().map(|p| p.to_string()).collect();
        run_check(root, Some(""), &phases, true).unwrap().violations
    }

    #[test]
    fn closed_phase_flags_awaiting_rows_for_that_phase() {
        let root = closed_phase_fixture("closed-phase7", "awaiting:phase7:x");
        let v = closed(&root, &["phase7"]);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("Foo.cs.json") && v[0].contains("When_A") && v[0].contains("closed phase phase7"), "{v:?}");
        assert!(closed(&root, &[]).is_empty());
        assert!(closed(&root, &["phase8"]).is_empty());
    }

    #[test]
    fn closed_phase_matches_a_plan_token_exactly() {
        let root = closed_phase_fixture("closed-plan", "awaiting:07-20:x");
        assert_eq!(closed(&root, &["07-20"]).len(), 1);
        assert!(closed(&root, &["07-2"]).is_empty(), "prefix must not match");
        let moved = closed_phase_fixture("closed-moved", "awaiting:07-06:x");
        assert!(closed(&moved, &["phase7", "07-20"]).is_empty());
    }

    #[test]
    fn closed_phase_without_check_is_a_usage_error() {
        let root = closed_phase_fixture("closed-usage", "awaiting:phase7:x");
        let args = vec!["--closed-phase".to_string(), "phase7".to_string()];
        let err = run(&args, &root).unwrap_err();
        assert!(err.contains("--closed-phase"), "{err}");
    }

    /// Rows that await plan 02-13, whose SUMMARY is at `summary`, plan 02-99 and phase 4.
    fn completed_plan_fixture(name: &str, summary: &str) -> PathBuf {
        fixture(
            name,
            &[
                ("api/model/uno-api.json", MODEL_EMPTY),
                ("crates/demo/Cargo.toml", CRATE_TOML),
                (
                    "crates/demo/src/lib.rs",
                    "//! Port of:\n//!   uno@2644c82a6f src/Foo.cs\n//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Foo.cs\n\npub fn f() {}\n",
                ),
                (
                    "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Foo.cs.json",
                    &inventory(
                        "uno",
                        "src/Uno.UI.UnitTests/Foo.cs",
                        &[
                            ("When_A", "awaiting:02-13:tree"),
                            ("When_B", "awaiting:02-99:later"),
                            ("When_C", "awaiting:phase4:binding"),
                        ],
                    ),
                ),
                (summary, "---\nstatus: complete\n---\n"),
            ],
        )
    }

    #[test]
    fn awaiting_a_completed_plan_is_a_violation() {
        let root = completed_plan_fixture(
            "awaiting-completed",
            ".planning/phases/02-x/02-13-SUMMARY.md",
        );
        let report = check(&root, "");
        assert_eq!(report.violations.len(), 1, "{:?}", report.violations);
        assert!(
            report.violations[0].contains("02-13"),
            "{:?}",
            report.violations
        );
    }

    #[test]
    fn awaiting_a_plan_of_a_closed_milestone_is_a_violation() {
        let root = completed_plan_fixture(
            "awaiting-archived",
            ".planning/milestones/v1.0-phases/02-x/02-13-SUMMARY.md",
        );
        let v = check(&root, "").violations;
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("02-13"), "{v:?}");
    }

    #[test]
    fn capture_writes_sorted_inventory_and_is_idempotent() {
        let root = std::env::temp_dir().join(format!("xtask-port-status-{}-capture", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        std::fs::create_dir_all(root.join("api/model")).unwrap();
        std::fs::write(root.join("api/model/uno-api.json"), MODEL_EMPTY).unwrap();
        std::fs::write(root.join("crates/demo/Cargo.toml"), CRATE_TOML).unwrap();

        let repo = root.join("upstream-uno");
        let sha = git_repo(
            &repo,
            &[
                ("src/Uno.UI/UI/Xaml/Foo.cs", "// source\n"),
                (
                    "src/Uno.UI.UnitTests/Given_Foo.cs",
                    "public class Given_Foo {\n  [TestMethod]\n  public void When_B() { Assert.IsTrue(true); }\n  [TestMethod]\n  public void When_A() { Assert.IsTrue(true); }\n}\n",
                ),
            ],
        );
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            format!(
                "//! Port of:\n//!   uno@{sha} src/Uno.UI/UI/Xaml/Foo.cs\n//! Tests: uno@{sha} src/Uno.UI.UnitTests/Given_Foo.cs\n\npub fn f() {{}}\n"
            ),
        )
        .unwrap();

        let args = vec![
            "--capture".to_string(),
            "--uno".to_string(),
            repo.display().to_string(),
            "--winui".to_string(),
            repo.display().to_string(),
        ];
        assert_eq!(run(&args, &root).unwrap(), ExitCode::SUCCESS);
        let inv_path = root.join("tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Given_Foo.cs.json");
        let first = std::fs::read_to_string(&inv_path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(v["repo"], "uno");
        assert_eq!(v["sha"], sha);
        assert_eq!(v["path"], "src/Uno.UI.UnitTests/Given_Foo.cs");
        assert_eq!(v["blob"], git(&repo, &["rev-parse", &format!("{sha}:src/Uno.UI.UnitTests/Given_Foo.cs")]));
        assert_eq!(v["tests"][0]["name"], "When_A");
        assert_eq!(v["tests"][0]["disposition"], "undecided");
        assert_eq!(v["tests"][1]["name"], "When_B");
        assert!(first.ends_with('\n'));

        assert_eq!(run(&args, &root).unwrap(), ExitCode::SUCCESS);
        let second = std::fs::read_to_string(&inv_path).unwrap();
        assert_eq!(first, second, "capture must be byte-identical on repeat");
    }

    #[test]
    fn capture_merges_existing_dispositions() {
        let root = std::env::temp_dir().join(format!("xtask-port-status-{}-merge", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        std::fs::create_dir_all(root.join("api/model")).unwrap();
        std::fs::write(root.join("api/model/uno-api.json"), MODEL_EMPTY).unwrap();
        std::fs::write(root.join("crates/demo/Cargo.toml"), CRATE_TOML).unwrap();

        let repo = root.join("upstream-uno");
        let sha = git_repo(
            &repo,
            &[
                ("src/Uno.UI/UI/Xaml/Foo.cs", "// source\n"),
                (
                    "src/Uno.UI.UnitTests/Given_Foo.cs",
                    r#"public class Given_Foo {
    [DataTestMethod] // data
    public void When_A() { }
    [TestMethod]
    public void When_B() { }
    [TestMethod] // Issue 1018
    [Ignore]
    public async Task CanPinFocusedElements() { }
}
"#,
                ),
            ],
        );
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            format!(
                "//! Port of:\n//!   uno@{sha} src/Uno.UI/UI/Xaml/Foo.cs\n//! Tests: uno@{sha} src/Uno.UI.UnitTests/Given_Foo.cs\n\npub fn f() {{}}\n"
            ),
        )
        .unwrap();
        let inv_path = root.join("tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Given_Foo.cs.json");
        std::fs::create_dir_all(inv_path.parent().unwrap()).unwrap();
        std::fs::write(
            &inv_path,
            json!({
                "repo": "uno", "sha": sha, "path": "src/Uno.UI.UnitTests/Given_Foo.cs", "blob": "old",
                "tests": [
                    {"name": "CanPinFocusedElements", "disposition": "ported"},
                    {"name": "When_A", "disposition": "awaiting:phase3:host"},
                    {"name": "When_Gone", "disposition": "n/a:removed"}
                ]
            }).to_string(),
        )
        .unwrap();
        let args = vec![
            "--capture".to_string(),
            "--uno".to_string(),
            repo.display().to_string(),
            "--winui".to_string(),
            repo.display().to_string(),
        ];
        assert_eq!(run(&args, &root).unwrap(), ExitCode::SUCCESS);
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&inv_path).unwrap()).unwrap();
        let tests: Vec<(String, String)> = v["tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["name"].as_str().unwrap().to_string(),
                    t["disposition"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(
            tests,
            vec![
                ("CanPinFocusedElements".to_string(), "ported".to_string()),
                ("When_A".to_string(), "awaiting:phase3:host".to_string()),
                ("When_B".to_string(), "undecided".to_string()),
            ]
        );
    }

    #[test]
    fn capture_accepts_source_annotations_and_literal_paths() {
        let root = fixture("source-notes", &[("crates/demo/Cargo.toml", CRATE_TOML)]);
        let repo = root.join("upstream");
        let sha = git_repo(
            &repo,
            &[
                ("src/ValueBuffer.cpp", "// x\n"),
                ("src/My File (v2).cpp", "// x\n"),
                ("src/File (literal)", "// x\n"),
            ],
        );
        let header = format!(
            concat!(
                "//! Port of:\n",
                "//!   winui@{sha} src/ValueBuffer.cpp (RepackageValue_String)\n",
                "//!   winui@{sha} src/ValueBuffer.cpp (SomeMethod,\n",
                "//!     another method)\n",
                "//!   winui@{sha} src/ValueBuffer.cpp:18 (hover time)\n",
                "//!   winui@{sha} src/My File (v2).cpp:46-72\n",
                "//!   winui@{sha} src/File (literal)\n",
            ),
            sha = sha
        );
        fs::write(root.join("crates/demo/lib.rs"), header).unwrap();
        run_capture(&root, Some(repo), None).unwrap();
    }

    #[test]
    fn capture_rejects_invalid_annotated_citations() {
        let root = fixture("invalid-notes", &[("crates/demo/Cargo.toml", CRATE_TOML)]);
        let repo = root.join("upstream");
        let sha = git_repo(&repo, &[("src/Foo.cs", "// x\n")]);
        for citation in [
            format!("  uno@{sha} src/Missing.cs:18 (method)"),
            format!("  uno@{sha} src/Foo.cs (missing).cs"),
            format!("  uno@{sha} src/Foo.cs (unclosed"),
            format!("  uno@{sha} src/Foo.cs:18-bad (method)"),
            format!("  other@{sha} src/Foo.cs (method)"),
            "  uno@deadbeef src/Foo.cs (method)".into(),
            format!("Tests: uno@{sha} src/Foo.cs (method)"),
        ] {
            fs::write(
                root.join("crates/demo/lib.rs"),
                format!("//! Port of:\n//! {citation}\n"),
            )
            .unwrap();
            let err = run_capture(&root, None, Some(repo.clone())).unwrap_err();
            let expected = citation.trim_start_matches("Tests:").trim();
            assert!(
                err.contains(expected) || err == "unknown repo `other`",
                "{err}"
            );
        }
    }

    #[test]
    fn capture_fails_on_missing_pinned_path() {
        let root = std::env::temp_dir().join(format!("xtask-port-status-{}-missing", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        std::fs::create_dir_all(root.join("api/model")).unwrap();
        std::fs::write(root.join("api/model/uno-api.json"), MODEL_EMPTY).unwrap();
        std::fs::write(root.join("crates/demo/Cargo.toml"), CRATE_TOML).unwrap();
        let repo = root.join("upstream-uno");
        let sha = git_repo(&repo, &[("src/Other.cs", "// x\n")]);
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            format!("//! Port of:\n//!   uno@{sha} src/Missing.cs\n\npub fn f() {{}}\n"),
        )
        .unwrap();
        let args = vec![
            "--capture".to_string(),
            "--uno".to_string(),
            repo.display().to_string(),
            "--winui".to_string(),
            repo.display().to_string(),
        ];
        assert!(run(&args, &root).is_err());
    }
}
