//! Checked-in XAML compiler jobs, shared by generation and CI.
use std::path::Path;
use std::process::ExitCode;
use uno_xaml::namespace::PlatformProfile;
use uno_xamlc::Job;

fn jobs(root: &Path) -> [Job; 16] {
    let tests = root.join("crates/uno-xamlc/tests");
    [
        Job {
            xaml_dir: root.join("apps/catalog/pages"),
            out_dir: root.join("apps/catalog/src/generated"),
            profile: None,
            code_behind_dir: Some(root.join("apps/catalog/pages")),
            types_file: None,
            theme: Some(Default::default()),
            class_less_name: Some("catalog.{Stem}Page".into()),
            rust_types_file: Some(root.join("apps/catalog/xamlc-rust-types.json")),
        },
        Job {
            xaml_dir: tests.join("fixtures/catalog_regressions"),
            out_dir: tests.join("generated/catalog_regressions"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: None,
            class_less_name: Some("fixtures.{Stem}Page".into()),
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/byuse/KeyRefs.xaml"),
            out_dir: tests.join("generated/byuse_keys"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: Some(Default::default()),
            class_less_name: None,
            rust_types_file: Some(tests.join("fixtures/byuse/byuse-rust-types.json")),
        },
        Job {
            xaml_dir: tests.join("fixtures/byuse/ComboBoxPage.xaml"),
            out_dir: tests.join("generated/byuse_combo"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: Some(Default::default()),
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/byuse/ButtonOnly.xaml"),
            out_dir: tests.join("generated/byuse"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: Some(Default::default()),
            class_less_name: None,
            rust_types_file: None,
        },
        // Theme selection and code-behind together, as the CLI runs them.
        Job {
            xaml_dir: tests.join("fixtures/parity"),
            out_dir: tests.join("generated/parity"),
            profile: None,
            code_behind_dir: Some(tests.join("fixtures/parity")),
            types_file: None,
            theme: Some(Default::default()),
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/build_modes"),
            out_dir: tests.join("generated/build_modes"),
            // Its tests compare the output of named platforms.
            profile: Some(PlatformProfile::SkiaDesktop),
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/build_modes/xamlc-types.json")),
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        // The one job whose pages have platform prefixes: a variant for each platform.
        Job {
            xaml_dir: tests.join("fixtures/platforms"),
            out_dir: tests.join("generated/platforms"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/pages"),
            out_dir: tests.join("generated/pages"),
            profile: None,
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/pages/xamlc-types.json")),
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/templates"),
            out_dir: tests.join("generated/templates"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/markup"),
            out_dir: tests.join("generated/markup"),
            profile: None,
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/markup/xamlc-types.json")),
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/ported_resources"),
            out_dir: tests.join("generated/ported_resources"),
            profile: Some(PlatformProfile::UnitTests),
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/ported_resources/xamlc-types.json")),
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/ported"),
            out_dir: tests.join("generated/ported"),
            profile: None,
            code_behind_dir: None,
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/events"),
            out_dir: tests.join("generated/events"),
            profile: None,
            code_behind_dir: Some(tests.join("fixtures/events")),
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/xbind"),
            out_dir: tests.join("generated/xbind"),
            profile: None,
            code_behind_dir: Some(tests.join("fixtures/xbind")),
            types_file: None,
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/xbind_templates"),
            out_dir: tests.join("generated/xbind_templates"),
            profile: None,
            code_behind_dir: Some(tests.join("fixtures/xbind_templates")),
            types_file: Some(tests.join("fixtures/xbind_templates/xamlc-types.json")),
            theme: None,
            class_less_name: None,
            rust_types_file: None,
        },
    ]
}

fn theme_job(root: &Path) -> Job {
    let theme = root.join("crates/uno-theme-fluent");
    Job {
        xaml_dir: theme.join("corpus/Resources"),
        out_dir: theme.join("src/compiled"),
        profile: None,
        code_behind_dir: None,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
    }
}

pub fn run_gen(root: &Path) -> Result<ExitCode, String> {
    uno_xamlc::theme::generate(&theme_job(root)).map_err(|e| e.to_string())?;
    for job in jobs(root) {
        uno_xamlc::generate(&job).map_err(|e| e.to_string())?;
    }
    Ok(ExitCode::SUCCESS)
}

pub fn run_check(root: &Path) -> Result<ExitCode, String> {
    let mut code = ExitCode::SUCCESS;
    for line in uno_xamlc::theme::check(&theme_job(root)).map_err(|e| e.to_string())? {
        println!("{line}");
        code = ExitCode::FAILURE;
    }
    for job in jobs(root) {
        for line in uno_xamlc::check(&job).map_err(|e| e.to_string())? {
            println!("{line}");
            code = ExitCode::FAILURE;
        }
    }
    Ok(code)
}
