//! Checked-in XAML compiler jobs, shared by generation and CI.
use std::path::Path;
use std::process::ExitCode;
use uno_xaml::namespace::PlatformProfile;
use uno_xamlc::Job;

fn jobs(root: &Path) -> [Job; 6] {
    let tests = root.join("crates/uno-xamlc/tests");
    [
        Job {
            xaml_dir: tests.join("fixtures/build_modes"),
            out_dir: tests.join("generated/build_modes"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: None,
            types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/pages"),
            out_dir: tests.join("generated/pages"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/pages/xamlc-types.json")),
        },
        Job {
            xaml_dir: tests.join("fixtures/templates"),
            out_dir: tests.join("generated/templates"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: None,
            types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/markup"),
            out_dir: tests.join("generated/markup"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: None,
            types_file: Some(tests.join("fixtures/markup/xamlc-types.json")),
        },
        Job {
            xaml_dir: tests.join("fixtures/ported"),
            out_dir: tests.join("generated/ported"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: None,
            types_file: None,
        },
        Job {
            xaml_dir: tests.join("fixtures/events"),
            out_dir: tests.join("generated/events"),
            profile: PlatformProfile::SkiaDesktop,
            code_behind_dir: Some(tests.join("fixtures/events")),
            types_file: None,
        },
    ]
}

pub fn run_gen(root: &Path) -> Result<ExitCode, String> {
    for job in jobs(root) {
        uno_xamlc::generate(&job).map_err(|e| e.to_string())?;
    }
    Ok(ExitCode::SUCCESS)
}

pub fn run_check(root: &Path) -> Result<ExitCode, String> {
    let mut code = ExitCode::SUCCESS;
    for job in jobs(root) {
        for line in uno_xamlc::check(&job).map_err(|e| e.to_string())? {
            println!("{line}");
            code = ExitCode::FAILURE;
        }
    }
    Ok(code)
}
