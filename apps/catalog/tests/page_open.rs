//! The part of `examples/page_open` that needs no window: the file with the owner's number, the
//! comparison with it, and the exit codes. Cargo does not run a `#[test]` inside an example.

#[path = "../examples/page_open/budget.rs"]
#[allow(dead_code)]
mod budget;

use budget::{Options, Row, Sample, child_sample, exit_code, max_ms, over_limit, parse_args, read_max_ms, row};

fn sample(ms: f64) -> Sample {
    Sample { ms, allocations: 10, bytes: 2_048, elements: 3 }
}

/// A table with these pages and smallest times.
fn rows(pages: &[(&'static str, f64)]) -> Vec<Row> {
    pages.iter().map(|(page, ms)| row(page, &[sample(*ms)])).collect()
}

fn args(text: &str) -> Result<Options, String> {
    let args: Vec<String> = text.split_whitespace().map(String::from).collect();
    parse_args(&args, &["Buttons", "Lists"])
}

#[test]
fn the_number_is_read_from_its_one_line() {
    assert_eq!(max_ms(""), Ok(None));
    assert_eq!(max_ms("# max_ms = (waits for the owner)\n\n  # more\n"), Ok(None));
    assert_eq!(max_ms("# history\nmax_ms = 120\n"), Ok(Some(120.0)));
    assert_eq!(max_ms("max_ms=0.5 # a comment behind it\r\n"), Ok(Some(0.5)));
}

#[test]
fn every_other_line_is_an_error_that_names_the_line() {
    for bad in [
        "max_ms = fast", "max_ms = nan", "max_ms = inf", "max_ms = 0", "max_ms = -3", "max_ms =", "max_ms",
        "max_ms = 1 2", "max_MS = 120", "[pages]", "other = 1",
    ] {
        let error = max_ms(&format!("# first\n\n{bad}\n")).expect_err(bad);
        assert!(error.contains("line 3") && error.contains(bad), "{bad}: {error}");
    }
    let twice = max_ms("max_ms = 120\nmax_ms = 130\n").expect_err("twice");
    assert!(twice.contains("line 2"), "{twice}");
}

#[test]
fn smallest_and_middle_of_the_runs() {
    let seven = row("Lists", &[41.0, 38.0, 90.0, 39.0, 40.0, 44.0, 52.0].map(sample));
    assert_eq!((seven.best.ms, seven.middle_ms), (38.0, 41.0));
    let one = row("Lists", &[sample(7.0)]);
    assert_eq!((one.best.ms, one.middle_ms), (7.0, 7.0));
}

#[test]
fn a_page_above_a_small_number_fails() {
    let table = rows(&[("Buttons", 16.0), ("Lists", 38.0)]);
    let over = over_limit(&table, 0.001);
    assert_eq!(over.len(), 2, "{over:?}");
    for (line, page) in over.iter().zip(["Buttons", "Lists"]) {
        assert!(line.starts_with("over the limit:") && line.contains(page) && line.contains("0.001"), "{line}");
    }
    assert!(over_limit(&table, 100.0).is_empty());
    assert!(over_limit(&table, 38.0).is_empty(), "a time that equals the limit is good");
    assert_eq!(over_limit(&table, 37.9).len(), 1);
}

#[test]
fn only_a_page_above_the_limit_ends_with_one() {
    let table = rows(&[("Lists", 38.0)]);
    assert_eq!(exit_code(&Ok(over_limit(&table, 100.0))), 0);
    assert_eq!(exit_code(&Ok(over_limit(&table, 1.0))), 1);

    let missing = read_max_ms(std::path::Path::new("no/such/file.toml")).map(|_| Vec::new());
    assert_eq!(exit_code(&missing), 2, "{missing:?}");
    for error in [
        max_ms("max_ms = fast").map(|_| Vec::new()),
        args("--what").map(|_| Vec::new()),
        child_sample(false, "page_open: 1.5 10 2048 3", "it failed").map(|_| Vec::new()),
        child_sample(true, "no line of the program", "").map(|_| Vec::new()),
    ] {
        assert_eq!(exit_code(&error), 2, "{error:?}");
    }
}

#[test]
fn arguments() {
    assert_eq!(args(""), Ok(Options { check: false, runs: 7, budget: None, page: None }));
    let all = args("--check --runs 1 --budget target/x.toml").expect("valid");
    assert_eq!((all.check, all.runs, all.budget), (true, 1, Some("target/x.toml".into())));
    assert_eq!(args("--page Lists").expect("valid").page.as_deref(), Some("Lists"));
    // A limit that nothing is compared with is a mistake, and so are these.
    for bad in ["--budget x.toml", "--budget", "--runs 0", "--runs many", "--page Nowhere", "--page", "Lists"] {
        assert!(args(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_line_of_a_child() {
    let text = format!("other output\n{}\n", sample(1.5));
    assert_eq!(child_sample(true, &text, ""), Ok(sample(1.5)));
    let error = child_sample(false, "", "the page is gone").expect_err("failed");
    assert!(error.contains("the page is gone"), "{error}");
    assert!(child_sample(true, "page_open: 1.5 10", "").is_err());
    assert!(child_sample(true, "page_open: nan 10 2048 3", "").is_err());
}

/// The number is the owner's (D-02). When they set it, this test changes with it: then the file
/// has to give that number.
#[test]
fn the_file_of_the_repo_can_be_read_and_has_no_number_yet() {
    assert_eq!(read_max_ms(&budget::default_file()), Ok(None));
}
