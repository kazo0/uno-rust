//! `cargo xtask core-purity` (D-18): no thread, sleep or clock in core crate sources.

use std::path::Path;
use std::process::ExitCode;

pub fn run(_args: &[String], _root: &Path) -> Result<ExitCode, String> {
    Ok(ExitCode::from(1))
}

pub fn scan(_text: &str) -> Vec<(usize, &'static str)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_spawn_outside_a_test_module_is_flagged() {
        let text = "fn f() {\n    std::thread::spawn(|| {});\n}\n";
        assert_eq!(scan(text), vec![(2, "thread::spawn")]);
    }

    #[test]
    fn clock_read_is_flagged() {
        let text = "fn f() { let _ = std::time::Instant::now(); }\n";
        assert_eq!(scan(text), vec![(1, "Instant::now")]);
    }

    #[test]
    fn thread_builder_sleep_and_system_time_are_flagged() {
        let text = "let b = std::thread::Builder::new();\nstd::thread::sleep(d);\nlet t = std::time::SystemTime::now();\n";
        assert_eq!(
            scan(text),
            vec![(1, "thread::Builder"), (2, "thread::sleep"), (3, "SystemTime")]
        );
    }

    #[test]
    fn call_after_cfg_test_is_ignored() {
        let text = "fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { std::thread::spawn(|| {}); }\n}\n";
        assert!(scan(text).is_empty());
    }
}
