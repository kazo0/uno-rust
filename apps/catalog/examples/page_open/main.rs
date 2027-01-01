//! How long each catalog page needs to open (CTRL-07): the time from `shell::navigate` to the end
//! of the first frame, in the headless host at the size of the catalog window. The theme and the
//! shell are ready before.
//!
//! - `page_open [--runs N]`: measures each page in N fresh processes (7 without the argument),
//!   because caches stay warm in a process, and prints a table. The smallest time counts.
//! - `page_open --check [--budget FILE]`: also compares the smallest time of each page with
//!   `max_ms` of `page-open-budget.toml` (or FILE).
//! - `page_open --page NAME`: one run in this process; this is how the program starts itself.
//!
//! It ends with 1 when a page is above the limit and with 2 for every other fault. The build is the
//! one of the catalog: the loader, or the compiled pages with `--features compiled`.

#[cfg(not(target_os = "emscripten"))]
mod budget;
#[cfg(not(target_os = "emscripten"))]
#[path = "../../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[cfg(not(target_os = "emscripten"))]
#[path = "../../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[cfg(not(target_os = "emscripten"))]
#[path = "../../src/shell.rs"]
#[allow(dead_code)]
mod shell;

#[cfg(not(target_os = "emscripten"))]
mod app {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    use uno_element::VisualTreeHelper;
    use uno_host_headless::HeadlessHost;
    use uno_props::DependencyObject;

    use crate::budget::{Options, Row, Sample, child_sample, default_file, exit_code, over_limit, parse_args, read_max_ms, row};
    use crate::{pages, shell};

    /// The system allocator with a count of the allocations and of the bytes they ask for.
    struct Counting;

    static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);

    fn count(bytes: usize) {
        ALLOCATIONS.fetch_add(1, Relaxed);
        BYTES.fetch_add(bytes as u64, Relaxed);
    }

    // SAFETY: every call goes to `System` with the arguments of the caller unchanged, so the
    // contract of `GlobalAlloc` is the one of `System`; the counters change no pointer.
    #[allow(unsafe_code)]
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            count(layout.size());
            // SAFETY: see the impl.
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            count(layout.size());
            // SAFETY: see the impl.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: see the impl.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            count(new_size);
            // SAFETY: see the impl.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    fn elements(root: &DependencyObject) -> u64 {
        1 + (0..VisualTreeHelper::get_children_count(root) as i32)
            .filter_map(|index| VisualTreeHelper::get_child(root, index))
            .map(|child| elements(&child))
            .sum::<u64>()
    }

    /// One run in this process, which must be fresh.
    fn measure(page: &str) -> Result<Sample, String> {
        let (width, height) = shell::WINDOW;
        let mut host = HeadlessHost::new(width, height, 1.0).map_err(|e| e.to_string())?;
        host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
        // The shell is laid out once, before it shows a page; that is not the time of the page.
        host.run_until_idle().map_err(|e| e.to_string())?;
        if shell::current_page().is_some() {
            return Err("the shell shows a page before it is asked to".into());
        }

        let (allocations, bytes, start) = (ALLOCATIONS.load(Relaxed), BYTES.load(Relaxed), Instant::now());
        shell::navigate(page)?;
        host.pump_frames(1).map_err(|e| e.to_string())?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let (allocations, bytes) = (ALLOCATIONS.load(Relaxed) - allocations, BYTES.load(Relaxed) - bytes);

        let root = shell::current_page().ok_or("the frame shows no page")?;
        Ok(Sample { ms, allocations, bytes, elements: elements(&root) })
    }

    /// One run in a process of its own.
    fn measure_fresh(page: &str) -> Result<Sample, String> {
        let program = std::env::current_exe().map_err(|e| format!("the path of this program: {e}"))?;
        let output = Command::new(program).args(["--page", page]).output().map_err(|e| format!("start a run: {e}"))?;
        let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        child_sample(output.status.success(), &stdout, &stderr).map_err(|e| format!("{page}: {e}"))
    }

    /// Returns the lines of the pages above the limit.
    fn run(options: &Options) -> Result<Vec<String>, String> {
        if let Some(page) = &options.page {
            println!("{}", measure(page)?);
            return Ok(Vec::new());
        }
        // Before the runs: a wrong file shows at once.
        let limit = match (options.check, &options.budget) {
            (false, _) => None,
            (true, Some(file)) => read_max_ms(file)?,
            (true, None) => read_max_ms(&default_file())?,
        };

        // Round by round, so that a busy moment of the machine does not hit all runs of one page.
        let pages: Vec<&'static str> = pages::all_pages().collect();
        let mut samples = vec![Vec::new(); pages.len()];
        for _ in 0..options.runs {
            for (page, samples) in pages.iter().zip(&mut samples) {
                samples.push(measure_fresh(page)?);
            }
        }
        let rows: Vec<Row> = pages.iter().zip(&samples).map(|(page, samples)| row(page, samples)).collect();

        println!("Time to open a page; fresh processes for each page: {}\n\n{}", options.runs, Row::HEAD);
        for row in &rows {
            println!("{row}");
        }
        if !options.check {
            return Ok(Vec::new());
        }
        let Some(limit) = limit else {
            println!("\nno number set: the file has no max_ms, so nothing was compared");
            return Ok(Vec::new());
        };
        println!("\nlimit for the smallest time of each page: {limit} ms");
        Ok(over_limit(&rows, limit))
    }

    pub fn main() -> ! {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let pages: Vec<&str> = pages::all_pages().collect();
        let result = parse_args(&args, &pages).and_then(|options| run(&options));
        match &result {
            Ok(over) => over.iter().for_each(|line| println!("{line}")),
            Err(error) => eprintln!("page_open: {error}"),
        }
        std::process::exit(exit_code(&result))
    }
}

#[cfg(not(target_os = "emscripten"))]
fn main() {
    app::main()
}

#[cfg(target_os = "emscripten")]
fn main() {}
