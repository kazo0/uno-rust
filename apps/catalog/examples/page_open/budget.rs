//! What `page_open` can decide without a window: its arguments, the line that one run prints, the
//! file with the owner's number, the comparison and the exit code. `tests/page_open.rs` covers it.

use std::fmt;
use std::path::{Path, PathBuf};

/// The file in the root of the repository that holds the owner's number.
const BUDGET_FILE: &str = "page-open-budget.toml";
/// What the line of one run starts with.
const PREFIX: &str = "page_open:";

/// The command line.
#[derive(Debug, PartialEq)]
pub struct Options {
    /// Compare with the owner's number.
    pub check: bool,
    /// Fresh processes for each page.
    pub runs: usize,
    /// Another file than [`BUDGET_FILE`].
    pub budget: Option<PathBuf>,
    /// Measure this page once, in this process.
    pub page: Option<String>,
}

/// Reads the command line; `pages` are the names that `--page` may have.
pub fn parse_args(args: &[String], pages: &[&str]) -> Result<Options, String> {
    let mut options = Options { check: false, runs: 7, budget: None, page: None };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--check" => options.check = true,
            "--runs" => {
                let text = value()?;
                options.runs = text.parse().ok().filter(|runs| *runs > 0).ok_or_else(|| format!("bad --runs value {text}"))?;
            }
            "--budget" => options.budget = Some(value()?.into()),
            "--page" => {
                let name = value()?;
                if !pages.contains(&name.as_str()) {
                    return Err(format!("unknown page {name}"));
                }
                options.page = Some(name.clone());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if options.budget.is_some() && !options.check {
        return Err("--budget does nothing without --check".into());
    }
    Ok(options)
}

/// One run of one page. Its text is the line that the child prints and the parent reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// From `shell::navigate` to the end of the first frame.
    pub ms: f64,
    /// Allocations in this time.
    pub allocations: u64,
    /// Bytes that these allocations asked for.
    pub bytes: u64,
    /// Elements of the page after the frame.
    pub elements: u64,
}

impl fmt::Display for Sample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{PREFIX} {} {} {} {}", self.ms, self.allocations, self.bytes, self.elements)
    }
}

/// Reads what a child printed. A child that failed or printed no result is an error with its output.
pub fn child_sample(success: bool, stdout: &str, stderr: &str) -> Result<Sample, String> {
    let read = |line: &str| {
        let fields: Vec<&str> = line.strip_prefix(PREFIX)?.split_whitespace().collect();
        let [ms, allocations, bytes, elements] = fields[..] else { return None };
        Some(Sample {
            ms: ms.parse().ok().filter(|ms: &f64| ms.is_finite())?,
            allocations: allocations.parse().ok()?,
            bytes: bytes.parse().ok()?,
            elements: elements.parse().ok()?,
        })
    };
    success
        .then(|| stdout.lines().find_map(read))
        .flatten()
        .ok_or_else(|| format!("the run gave no result; its output:\n{stdout}{stderr}"))
}

/// The row of one page in the table.
#[derive(Debug)]
pub struct Row {
    pub page: &'static str,
    /// The run with the smallest time.
    pub best: Sample,
    pub middle_ms: f64,
}

/// The smallest and the middle of `samples`, which are not empty.
pub fn row(page: &'static str, samples: &[Sample]) -> Row {
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.ms.total_cmp(&b.ms));
    Row { page, best: sorted[0], middle_ms: sorted[sorted.len() / 2].ms }
}

impl Row {
    /// The head of the table, in Markdown for the summary of the CI job.
    pub const HEAD: &str = "\
| Page           | Smallest, ms | Middle, ms | Allocations |      KB | Elements |\n\
|----------------|-------------:|-----------:|------------:|--------:|---------:|";
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Sample { ms, allocations, bytes, elements } = self.best;
        write!(
            f,
            "| {:<14} | {ms:>12.1} | {:>10.1} | {allocations:>11} | {:>7} | {elements:>8} |",
            self.page,
            self.middle_ms,
            bytes / 1024
        )
    }
}

/// [`BUDGET_FILE`] in the root of the repository.
pub fn default_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(BUDGET_FILE)
}

/// [`max_ms`] of the file at `path`.
pub fn read_max_ms(path: &Path) -> Result<Option<f64>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    max_ms(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// The one value of the file, `max_ms = <number>`, or `None` while the owner has not set it. Each
/// line that is not this one, a comment or empty is an error.
pub fn max_ms(text: &str) -> Result<Option<f64>, String> {
    let mut found = None;
    for (index, line) in text.lines().enumerate() {
        let content = line.split('#').next().unwrap_or_default().trim();
        if content.is_empty() {
            continue;
        }
        let number = content
            .split_once('=')
            .filter(|(key, _)| key.trim() == "max_ms")
            .and_then(|(_, value)| value.trim().parse::<f64>().ok())
            .filter(|number| number.is_finite() && *number > 0.0);
        if number.is_none() || found.is_some() {
            return Err(format!("line {}: expected one `max_ms = <number above 0>`, found `{line}`", index + 1));
        }
        found = number;
    }
    Ok(found)
}

/// One line for each page whose smallest time is above `limit`.
pub fn over_limit(rows: &[Row], limit: f64) -> Vec<String> {
    rows.iter()
        .filter(|row| row.best.ms > limit)
        .map(|row| format!("over the limit: {} took {:.3} ms, the limit is {limit} ms", row.page, row.best.ms))
        .collect()
}

/// 0 when no page is above the limit, 1 when one is, 2 for every other fault.
pub fn exit_code(result: &Result<Vec<String>, String>) -> i32 {
    match result {
        Ok(over) => i32::from(!over.is_empty()),
        Err(_) => 2,
    }
}
