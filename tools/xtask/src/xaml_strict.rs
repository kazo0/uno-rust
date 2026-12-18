//! `cargo xtask xaml-strict` (XAML-07): loads the checked-in strict XAML fixtures with strict
//! diagnostics on and fails on any recorded diagnostic.
//!
//! WinUI is permissive at runtime: an unresolved `ThemeResource` key, `TemplateBinding`,
//! `Storyboard.TargetName` or visual state is silently ignored. Strictness is the host-set
//! `uno_props::diagnostics::set_strict` flag (D-11), never an environment variable; this gate
//! sets it, drives each fixture to the site where its names resolve and prints every record as
//! `file:line:column: Kind: detail`. Only some names resolve at load (`ThemeResource`); the
//! others resolve when the template is applied (`TemplateBinding`) or when a visual state is
//! entered (`VisualStateMissing`, `StoryboardTargetUnresolved`), so each fixture names the probe
//! that reaches its resolution site.
//!
//! Exit codes: 0 clean, 1 diagnostics or load errors, 3 usage or I/O error.

use std::path::Path;
use std::process::ExitCode;

use uno_element::{Control, VisualStateManager};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CONTROL;
use uno_props::diagnostics;
use uno_xaml::XamlReader;

/// How far a fixture is driven before its records are drained.
#[derive(Clone, Copy, Debug)]
enum Probe {
    /// Load only.
    LoadOnly,
    /// Load a `ControlTemplate` and apply it to a fresh `Control`.
    ApplyTemplate,
    /// Apply the template, then `VisualStateManager::go_to_state(state)`.
    ApplyThenGoToState(&'static str),
}

const FIXTURE_DIR: &str = "crates/uno-xaml/tests/fixtures/strict";

/// The fixtures CI checks. Each exercises one unresolved kind's resolution path with every
/// name resolving; the `uno-theme-fluent` corpus (06-09) is appended here once it lands.
const FIXTURES: &[(&str, Probe)] = &[
    ("theme_resource.xaml", Probe::LoadOnly),
    ("template_binding.xaml", Probe::ApplyTemplate),
    ("storyboard_target.xaml", Probe::ApplyThenGoToState("Normal")),
    ("visual_state.xaml", Probe::ApplyThenGoToState("Normal")),
];

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    if let Some(a) = args.first() {
        return Err(format!("unknown argument `{a}`; usage: cargo xtask xaml-strict"));
    }
    let mut failed = false;
    for (name, probe) in FIXTURES {
        let rel = format!("{FIXTURE_DIR}/{name}");
        let findings = check(&root.join(&rel), &rel, *probe)?;
        for finding in &findings {
            println!("{finding}");
        }
        failed |= !findings.is_empty();
    }
    Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

/// Strict mode for one probe; permissive mode and an empty record list are restored after.
struct StrictScope;

impl StrictScope {
    fn enter() -> StrictScope {
        diagnostics::set_strict(true);
        let _ = diagnostics::take_records();
        StrictScope
    }
}

impl Drop for StrictScope {
    fn drop(&mut self) {
        diagnostics::set_strict(false);
        let _ = diagnostics::take_records();
    }
}

/// Loads `path` (reported as `file`) under strict diagnostics, runs `probe`, and returns one
/// line per recorded diagnostic or load failure.
fn check(path: &Path, file: &str, probe: Probe) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let _strict = StrictScope::enter();
    let mut findings = Vec::new();
    match XamlReader::load(&text, Some(file)) {
        Err(error) => findings.push(format!("{error}")),
        Ok(loaded) => {
            if let Err(message) = drive(&loaded, probe) {
                findings.push(format!("{file}: {message}"));
            }
        }
    }
    findings.extend(diagnostics::take_records().iter().map(ToString::to_string));
    Ok(findings)
}

fn drive(loaded: &uno_base::Strong<uno_props::DependencyObject>, probe: Probe) -> Result<(), String> {
    let state = match probe {
        Probe::LoadOnly => return Ok(()),
        Probe::ApplyTemplate => None,
        Probe::ApplyThenGoToState(state) => Some(state),
    };
    let control = Control::create_derived(TypeIndex(TYPE_CONTROL), Control::class_vtable());
    Control::set_template(&control, Some(loaded)).map_err(|e| format!("Template: {e:?}"))?;
    if !Control::apply_template(&control).map_err(|e| format!("ApplyTemplate: {e:?}"))? {
        return Err("the template produced no visuals".into());
    }
    if let Some(state) = state {
        // A missing state is reported through its VisualStateMissing record.
        VisualStateManager::go_to_state(&control, state, false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        crate::workspace_root()
    }

    /// Each unresolved fixture, run through the same probe as its clean counterpart, fails with
    /// its kind at a real position: the gate cannot pass vacuously for any of the four kinds.
    fn expect_kind(name: &str, probe: Probe, kind: &str, line: u32) {
        let rel = format!("{FIXTURE_DIR}/{name}");
        let findings = check(&root().join(&rel), &rel, probe).unwrap();
        assert_eq!(findings.len(), 1, "{findings:?}");
        let prefix = format!("{rel}:{line}:");
        assert!(findings[0].starts_with(&prefix), "{findings:?}");
        assert!(findings[0].contains(&format!(": {kind}: ")), "{findings:?}");
    }

    #[test]
    fn unresolved_theme_resource_fails_at_load() {
        expect_kind("unresolved_theme_resource.xaml", Probe::LoadOnly, "ThemeResourceUnresolved", 5);
    }

    #[test]
    fn unresolved_template_binding_fails_on_apply() {
        expect_kind("unresolved_template_binding.xaml", Probe::ApplyTemplate, "TemplateBindingUnresolved", 2);
    }

    #[test]
    fn unresolved_storyboard_target_fails_on_go_to_state() {
        expect_kind(
            "unresolved_storyboard_target.xaml",
            Probe::ApplyThenGoToState("Normal"),
            "StoryboardTargetUnresolved",
            1,
        );
    }

    #[test]
    fn unresolved_visual_state_fails_on_go_to_state() {
        expect_kind(
            "unresolved_visual_state.xaml",
            Probe::ApplyThenGoToState("NoSuchState"),
            "VisualStateMissing",
            1,
        );
    }

    #[test]
    fn checked_in_fixtures_are_clean() {
        for (name, probe) in FIXTURES {
            let rel = format!("{FIXTURE_DIR}/{name}");
            assert_eq!(check(&root().join(&rel), &rel, *probe).unwrap(), Vec::<String>::new(), "{name}");
        }
        assert_eq!(run(&[], &root()).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn a_temp_fixture_with_a_missing_key_fails_and_a_load_error_is_a_finding() {
        let dir = std::env::temp_dir().join(format!("xtask-xaml-strict-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ns = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation""#;
        let missing = dir.join("missing.xaml");
        std::fs::write(
            &missing,
            format!("<Border {ns}>\n<Border.Style><Style TargetType=\"Border\"><Setter Property=\"Background\" Value=\"{{ThemeResource Nope}}\"/></Style></Border.Style></Border>"),
        )
        .unwrap();
        let findings = check(&missing, "missing.xaml", Probe::LoadOnly).unwrap();
        assert!(findings.iter().any(|f| f.starts_with("missing.xaml:2:") && f.contains("ThemeResourceUnresolved")), "{findings:?}");

        let broken = dir.join("broken.xaml");
        std::fs::write(&broken, format!("<Border {ns}><Nope/></Border>")).unwrap();
        let findings = check(&broken, "broken.xaml", Probe::LoadOnly).unwrap();
        assert!(findings.iter().any(|f| f.starts_with("broken.xaml:1:")), "{findings:?}");

        assert!(!diagnostics::strict(), "strictness is restored");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extra_arguments_are_a_usage_error() {
        assert!(run(&["--bogus".into()], &root()).is_err());
    }
}
