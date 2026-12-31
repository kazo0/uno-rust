//! The XAML compiler (XAML-05): the second backend over the shared XAML front end (D-03).
//!
//! The runtime loader (`uno_xaml::XamlReader`) builds live objects from the IR; this crate
//! emits Rust from the very same IR. Both reach it through one function,
//! `uno_xaml::front_end::parse_and_fold`, and [`front_end`] adds nothing of its own, so the two
//! backends cannot drift at the front end (XAML-06, checked by `tests/ir_equivalence.rs`).

#![forbid(unsafe_code)]

pub mod bind;
pub mod front_end;
pub mod theme;

mod code_behind;
mod coverage;
mod emit;
mod types;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use uno_xaml::SourcePos;
use uno_xaml::namespace::PlatformProfile;

pub use uno_xaml::XamlError as CompileError;

#[derive(Clone, Copy, Default)]
pub enum ThemeMode {
    #[default]
    ByUse,
}

/// One compile set, with a dedicated directory for generated modules.
#[derive(Clone)]
pub struct Job {
    /// Directory of package inputs or a single XAML file rooted at its parent.
    pub xaml_dir: PathBuf,
    pub out_dir: PathBuf,
    /// `Some`: the files of this one platform. `None`: the target that rustc builds the files for
    /// decides, and the platforms whose files differ get a folder each.
    pub profile: Option<PlatformProfile>,
    pub code_behind_dir: Option<PathBuf>,
    pub types_file: Option<PathBuf>,
    /// None for component libraries which leave installation to the host app.
    pub theme: Option<ThemeMode>,
    /// JSON array of additional element type names activated by Rust code.
    pub rust_types_file: Option<PathBuf>,
    /// Registered type template for roots without x:Class. Defaults to "{Stem}Page".
    pub class_less_name: Option<String>,
}

fn error(path: &Path, message: impl ToString) -> CompileError {
    CompileError::at(
        &path.to_string_lossy(),
        SourcePos {
            line: 1,
            column: 1,
            file: 0,
        },
        message.to_string(),
    )
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, CompileError> {
    let mut paths = fs::read_dir(dir)
        .map_err(|e| error(dir, e))?
        .map(|entry| entry.map(|e| e.path()).map_err(|e| error(dir, e)))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    Ok(paths)
}

fn sources(job: &Job) -> Result<BTreeMap<String, String>, CompileError> {
    let mut sources = BTreeMap::new();
    // A single-file job can share a fixture directory with negative inputs.
    let (base, mut pending) = if job.xaml_dir.is_file() {
        (
            job.xaml_dir.parent().expect("file has parent"),
            vec![job.xaml_dir.clone()],
        )
    } else {
        (job.xaml_dir.as_path(), entries(&job.xaml_dir)?)
    };
    while let Some(path) = pending.pop() {
        if path.is_dir() && !path.is_symlink() && path != job.out_dir {
            pending.extend(entries(&path)?);
            continue;
        }
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("xaml"))
        {
            let name = path
                .strip_prefix(base)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| error(&path, "invalid filename"))?
                .replace('\\', "/");
            let text = fs::read_to_string(&path).map_err(|e| error(&path, e))?;
            // A UTF-8 signature is not a character in the first line of markup.
            sources.insert(name, text.trim_start_matches('\u{feff}').to_owned());
        }
    }
    Ok(sources)
}

/// Compile a set of package-relative XAML sources without writing the output.
/// Opted-out sources must also exist beneath `job.xaml_dir` when rustc builds the result.
pub fn compile(
    job: &Job,
    sources: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, CompileError> {
    for name in sources.keys() {
        if !name.to_ascii_lowercase().ends_with(".xaml")
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_./".contains(&c))
        {
            return Err(error(&job.xaml_dir.join(name), "invalid XAML package path"));
        }
    }
    if sources.is_empty() {
        return Err(error(&job.xaml_dir, "no XAML files"));
    }
    // The dynamic registry is thread-local and append-only. Give each job a fresh
    // registry so successive checks can compile different definitions of the same name.
    uno_meta::dynamic_metadata::with_compiler_registry(|| {
        emit::modules(job, job.profile.unwrap_or_default(), sources)
    })
}

/// Render the whole set before writing anything, so invalid input never produces a partial set.
/// A generated file in the output directory that is not in the set is removed.
pub fn generate(job: &Job) -> Result<(), CompileError> {
    write(job, compile(job, &sources(job)?)?)
}

fn write(job: &Job, files: BTreeMap<String, String>) -> Result<(), CompileError> {
    fs::create_dir_all(&job.out_dir).map_err(|e| error(&job.out_dir, e))?;
    for (name, source) in &files {
        let path = job.out_dir.join(name);
        fs::write(&path, source).map_err(|e| error(&path, e))?;
    }
    for path in entries(&job.out_dir)? {
        // Windows keeps the letter case of a file that it overwrites.
        let current = |name: &str| files.keys().any(|new| new.eq_ignore_ascii_case(name));
        if !path.file_name().and_then(|n| n.to_str()).is_none_or(current) && is_generated(&path) {
            fs::remove_file(&path).map_err(|e| error(&path, e))?;
        }
    }
    Ok(())
}

pub(crate) const GENERATED: &str = "// @generated by uno-xamlc";
pub(crate) const REGENERATE: &str = " — do not edit; run cargo xtask xaml-gen";

/// Whether the first line of a file is exactly the header of our output. Anything else in the
/// output directory belongs to someone else.
fn is_generated(path: &Path) -> bool {
    path.is_file()
        && !path.is_symlink()
        && fs::read_to_string(path).is_ok_and(|text| {
            text.lines()
                .next()
                .is_some_and(|line| line.starts_with(GENERATED) && line.ends_with(REGENERATE))
        })
}

/// Compare bytes, including line endings, without touching the output.
pub fn check(job: &Job) -> Result<Vec<String>, CompileError> {
    compare(job, compile(job, &sources(job)?)?)
}

fn compare(job: &Job, files: BTreeMap<String, String>) -> Result<Vec<String>, CompileError> {
    let mut drift = Vec::new();
    for (name, source) in &files {
        let path = job.out_dir.join(name);
        let reason = match fs::read(&path) {
            Ok(bytes) if bytes == source.as_bytes() => continue,
            Ok(_) => "drifted",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
            Err(e) => return Err(error(&path, e)),
        };
        drift.push(format!("{}: {reason}", path.display()));
    }
    if job.out_dir.is_dir() {
        for path in entries(&job.out_dir)? {
            if path.is_file()
                && !path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| files.contains_key(n))
            {
                drift.push(format!("{}: extra", path.display()));
            }
        }
    }
    Ok(drift)
}
