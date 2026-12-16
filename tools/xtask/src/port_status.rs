//! `cargo xtask port-status` (TOOL-02): per-file port tracking against the API model.
//!
//! Exit codes: 0 pass, 1 fail (violations), 3 usage or I/O error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Pins (D-13). Any other cited SHA needs a `tracking/deviations/*.md` file listing the
/// Rust file on a `files:` line.
const WINUI_PIN: &str = "14364e6c";
const UNO_PIN: &str = "2644c82a6f";
/// The SPIKE-08 model has 21 types; plan 02-06 lands the full model and flips this to `true`.
const UNKNOWN_TYPE_IS_ERROR: bool = false;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Disposition {
    Ported,
    Undecided,
    Awaiting,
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
}

pub fn run(_args: &[String], _root: &Path) -> Result<ExitCode, String> {
    Err("not implemented".into())
}

fn parse_header(_text: &str) -> Option<Header> {
    None
}

fn snake_case(name: &str) -> String {
    name.to_string()
}

fn parse_disposition(_d: &str) -> Result<Disposition, String> {
    Err("not implemented".into())
}

fn extract_csharp_tests(_text: &str) -> Vec<String> {
    Vec::new()
}

fn run_check(_root: &Path, _test_log: Option<&str>) -> Result<CheckReport, String> {
    Err("not implemented".into())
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
        run_check(root, Some(log)).unwrap()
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
        let text = "\
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject, Microsoft.UI.Xaml.UIElement
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs

pub fn f() {}
";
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
    fn unknown_type_warns_without_failing() {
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
        assert!(report.violations.is_empty(), "{:?}", report.violations);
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
                    "public class Given_Foo {\n  [TestMethod]\n  public void When_A() { }\n  [TestMethod]\n  public void When_B() { }\n}\n",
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
            format!(
                "{{\"repo\":\"uno\",\"sha\":\"{sha}\",\"path\":\"src/Uno.UI.UnitTests/Given_Foo.cs\",\"blob\":\"old\",\"tests\":[{{\"name\":\"When_A\",\"disposition\":\"awaiting:phase3:host\"}},{{\"name\":\"When_Gone\",\"disposition\":\"n/a:removed\"}}]}}\n"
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
                ("When_A".to_string(), "awaiting:phase3:host".to_string()),
                ("When_B".to_string(), "undecided".to_string()),
            ]
        );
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
