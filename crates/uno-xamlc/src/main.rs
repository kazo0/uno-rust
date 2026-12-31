use std::process::ExitCode;
use uno_xaml::namespace::{PLATFORMS, PlatformProfile};
use uno_xamlc::{Job, check, generate};

const USAGE: &str = "usage: uno-xamlc gen|check --xaml DIR --out DIR [--profile skia-desktop|wasm|android|ios] [--types FILE] [--rust-types FILE] [--class-less-name TEMPLATE] [--code-behind DIR]";

fn run() -> Result<Vec<String>, String> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().ok_or(USAGE)?;
    let (mut xaml, mut out, mut types_file) = (None, None, None);
    let mut code_behind_dir = None;
    let mut class_less_name = None;
    let mut rust_types_file = None;
    // Without the option the target that rustc builds for decides.
    let mut profile = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--xaml" => xaml = Some(value.into()),
            "--out" => out = Some(value.into()),
            "--code-behind" => code_behind_dir = Some(value.into()),
            "--types" => types_file = Some(value.into()),
            "--class-less-name" => class_less_name = Some(value),
            "--rust-types" => rust_types_file = Some(value.into()),
            "--profile" => {
                profile = Some(match PLATFORMS.iter().find(|(_, name, _)| *name == value) {
                    Some((_, _, profile)) => *profile,
                    None if value == "skia-desktop" => PlatformProfile::SkiaDesktop,
                    None => return Err(USAGE.into()),
                });
            }
            _ => return Err(USAGE.into()),
        }
    }
    let job = Job {
        xaml_dir: xaml.ok_or(USAGE)?,
        out_dir: out.ok_or(USAGE)?,
        profile,
        types_file,
        theme: Some(Default::default()),
        rust_types_file,
        class_less_name,
        code_behind_dir,
    };
    match cmd.as_str() {
        "gen" => generate(&job).map(|()| Vec::new()),
        "check" => check(&job),
        _ => return Err(USAGE.into()),
    }
    .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(lines) if lines.is_empty() => ExitCode::SUCCESS,
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
