//! `cargo xtask corpus-unknowns [--check]` (RES-06, D-04): the ranked unknowns report for the
//! embedded Fluent corpus, gated by `tracking/xaml-unknowns-baseline.txt`.
//!
//! Parses every vendored corpus file (`uno_theme_fluent::corpus_table()` entries under
//! `Uno.UI.FluentTheme/`; the generated merged dictionary is skipped so nothing counts twice)
//! through `uno_xaml` with the untrusted limits and the current platform profile, and
//! aggregates the parser's unknown names by `(kind, name)` into
//! `count  kind  name  first-file:line`, sorted by count (descending), then name.
//!
//! `--check` compares the report's names with the baseline: a name that is unknown but not in
//! the baseline (new) or in the baseline but no longer unknown (stale) fails the gate. Baseline
//! lines are `Kind Name  # class reason`; blank lines and lines starting with `#` are ignored.
//! An entry without a class, or whose class is not one of [`CLASSES`], also fails the gate
//! (unattributed), so no name is allowlisted without an owning phase or `deferred-v2`.
//!
//! Exit codes: 0 clean (or report printed), 1 new, stale or unattributed names, 3 usage or I/O error.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::ExitCode;

pub(crate) const BASELINE: &str = "tracking/xaml-unknowns-baseline.txt";

/// The attribution classes a baseline entry may carry (first word after `#`).
pub(crate) const CLASSES: [&str; 5] = ["deferred-v2", "phase-7", "phase-8", "phase-9", "phase-10"];

/// `(kind, name)` pairs.
type Names = BTreeSet<(String, String)>;

/// One aggregated unknown name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub count: usize,
    pub kind: String,
    pub name: String,
    pub first: String,
}

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err("usage: cargo xtask corpus-unknowns [--check]".into()),
    };
    let entries: Vec<(&str, &str)> = uno_theme_fluent::corpus_table()
        .iter()
        .filter(|(path, _)| path.starts_with("Uno.UI.FluentTheme/"))
        .copied()
        .collect();
    let rows = report(&entries)?;
    if !check {
        for row in &rows {
            println!("{}\t{}\t{}\t{}", row.count, row.kind, row.name, row.first);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let path = root.join(BASELINE);
    let baseline = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (new, stale) = compare(&rows, &baseline);
    for row in rows.iter().filter(|row| new.contains(&(row.kind.clone(), row.name.clone()))) {
        println!("new unknown: {} {} ({}x, first at {})", row.kind, row.name, row.count, row.first);
    }
    for (kind, name) in &stale {
        println!("stale baseline entry: {kind} {name} (no longer unknown; remove it from {BASELINE})");
    }
    let unattributed = unattributed(&baseline);
    for (kind, name) in &unattributed {
        println!("unattributed baseline entry: {kind} {name} (class must be one of {})", CLASSES.join(", "));
    }
    if new.is_empty() && stale.is_empty() && unattributed.is_empty() {
        println!("corpus-unknowns: {} names, all in {BASELINE}", rows.len());
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

/// Parses each `(path, text)` and ranks the unknown names.
pub(crate) fn report(entries: &[(&str, &str)]) -> Result<Vec<Row>, String> {
    let mut by_name: HashMap<(String, String), Row> = HashMap::new();
    for (path, text) in entries {
        let doc = uno_xaml::parse_with_options(text, path, &uno_xaml::ParseOptions::untrusted())
            .map_err(|e| e.to_string())?;
        for unknown in doc.unknowns {
            let kind = format!("{:?}", unknown.kind);
            let row = by_name.entry((kind.clone(), unknown.raw_name.clone())).or_insert_with(|| Row {
                count: 0,
                kind,
                name: unknown.raw_name.clone(),
                first: format!("{path}:{}", unknown.pos.line),
            });
            row.count += 1;
        }
    }
    let mut rows: Vec<Row> = by_name.into_values().collect();
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)).then_with(|| a.kind.cmp(&b.kind)));
    Ok(rows)
}

/// `(new, stale)`: report names missing from the baseline, baseline names missing from the report.
pub(crate) fn compare(rows: &[Row], baseline: &str) -> (Names, Names) {
    let allowed: Names = baseline
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.to_owned(), words.next()?.to_owned()))
        })
        .collect();
    let found: Names = rows.iter().map(|row| (row.kind.clone(), row.name.clone())).collect();
    (found.difference(&allowed).cloned().collect(), allowed.difference(&found).cloned().collect())
}

/// Baseline entries whose comment is missing or whose class (first word after `#`) is not in [`CLASSES`].
pub(crate) fn unattributed(baseline: &str) -> Names {
    baseline
        .lines()
        .filter_map(|line| {
            let (entry, comment) = line.split_once('#').unwrap_or((line, ""));
            let mut words = entry.split_whitespace();
            let key = (words.next()?.to_owned(), words.next()?.to_owned());
            let class = comment.split_whitespace().next().unwrap_or("");
            (!CLASSES.contains(&class)).then_some(key)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

    fn fixture(name: &str, baseline: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-corpus-unknowns-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("tracking")).unwrap();
        std::fs::write(root.join(BASELINE), baseline).unwrap();
        root
    }

    #[test]
    fn report_ranks_by_count_then_name_with_the_first_position() {
        let a = format!("<ResourceDictionary {NS}>\n<Zeta x:Key=\"a\"/>\n<Alpha x:Key=\"b\"/>\n<Zeta x:Key=\"c\"/>\n</ResourceDictionary>");
        let b = format!("<ResourceDictionary {NS}>\n<Alpha x:Key=\"d\" Nope=\"1\"/>\n<Border Bogus=\"1\"/>\n</ResourceDictionary>");
        let rows = report(&[("a.xaml", &a), ("b.xaml", &b)]).unwrap();
        let summary: Vec<(usize, &str, &str, &str)> =
            rows.iter().map(|r| (r.count, r.kind.as_str(), r.name.as_str(), r.first.as_str())).collect();
        assert_eq!(
            summary,
            [
                (2, "Type", "Alpha", "a.xaml:3"),
                (2, "Type", "Zeta", "a.xaml:2"),
                (1, "Property", "Bogus", "b.xaml:3"),
                (1, "Property", "Nope", "b.xaml:2"),
            ]
        );
    }

    #[test]
    fn compare_reports_new_and_stale_names() {
        let rows = vec![
            Row { count: 2, kind: "Type".into(), name: "Alpha".into(), first: "a:1".into() },
            Row { count: 1, kind: "Property".into(), name: "Nope".into(), first: "a:2".into() },
        ];
        let baseline = "# header\n\nType Alpha # deferred-v2\nType Gone # stale\n";
        let (new, stale) = compare(&rows, baseline);
        assert_eq!(new.into_iter().collect::<Vec<_>>(), [("Property".to_owned(), "Nope".to_owned())]);
        assert_eq!(stale.into_iter().collect::<Vec<_>>(), [("Type".to_owned(), "Gone".to_owned())]);
        let exact = "Type Alpha\nProperty Nope # reason\n";
        let (new, stale) = compare(&rows, exact);
        assert!(new.is_empty() && stale.is_empty());
    }

    #[test]
    fn check_fails_on_a_baseline_that_does_not_match_the_corpus() {
        let root = fixture("mismatch", "Type NotInTheCorpus # stale\n");
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::from(1));
    }

    #[test]
    fn check_fails_on_an_unattributed_baseline_entry() {
        let attributed = ["deferred-v2", "phase-7", "phase-8", "phase-9", "phase-10"]
            .iter()
            .map(|class| format!("Type A{}  # {class} reason\n", class.replace('-', "")))
            .collect::<String>();
        let baseline = format!("# header\n\n{attributed}Type Bad  # unscheduled reason\nProperty Bare\n");
        let found = unattributed(&baseline);
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            [("Property".to_owned(), "Bare".to_owned()), ("Type".to_owned(), "Bad".to_owned())]
        );

        // Baseline matches the corpus exactly, so only the attribution check can fail it.
        let corpus = uno_theme_fluent::corpus_table()
            .iter()
            .filter(|(path, _)| path.starts_with("Uno.UI.FluentTheme/"))
            .copied()
            .collect::<Vec<_>>();
        let rows = report(&corpus).unwrap();
        let mut baseline: String = rows.iter().map(|r| format!("{} {}  # phase-7 reason\n", r.kind, r.name)).collect();
        let root = fixture("attributed", &baseline);
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::SUCCESS);
        baseline = baseline.replacen("# phase-7 reason", "# unscheduled reason", 1);
        baseline = baseline.replacen("  # phase-7 reason", "", 1);
        let root = fixture("unattributed", &baseline);
        assert_eq!(run(&["--check".into()], &root).unwrap(), ExitCode::from(1));
    }

    #[test]
    fn check_passes_on_the_checked_in_baseline() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
        assert_eq!(run(&["--check".into()], root).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn usage_errors_and_missing_baseline_are_errors() {
        assert!(run(&["--bogus".into()], Path::new(".")).is_err());
        let root = std::env::temp_dir().join(format!("xtask-corpus-unknowns-{}-missing", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(run(&["--check".into()], &root).is_err());
    }
}
