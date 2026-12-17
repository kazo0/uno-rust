//! Shared strict-diagnostics harness (D-06, TMPL-04): every healthy scenario runs with the
//! sink's strict flag on and asserts `take_records()` is empty; negative scenarios collect the
//! records and assert exactly their own diagnostic. Strict mode only records — the permissive
//! default behaviour is never weakened (D-06).

use uno_props::diagnostics::{DiagnosticRecord, set_strict, take_records};

/// Clears the strict flag and drains any leftover records when a scenario unwinds, so a panic
/// in one test cannot leak strict mode or records into the next test on the same thread.
struct StrictGuard;

impl StrictGuard {
    fn enter() -> Self {
        take_records();
        set_strict(true);
        StrictGuard
    }
}

impl Drop for StrictGuard {
    fn drop(&mut self) {
        set_strict(false);
        let _ = take_records();
    }
}

/// Runs `scenario` with strict diagnostics on and asserts nothing was recorded. Returns the
/// scenario's result.
pub fn strict_clean<R>(scenario: impl FnOnce() -> R) -> R {
    let (result, records) = strict_records(scenario);
    assert!(
        records.is_empty(),
        "strict diagnostics recorded in a healthy scenario: {records:?}"
    );
    result
}

/// Runs `scenario` with strict diagnostics on and returns its result plus every diagnostic it
/// recorded. A negative scenario asserts the exact record list itself.
pub fn strict_records<R>(scenario: impl FnOnce() -> R) -> (R, Vec<DiagnosticRecord>) {
    let guard = StrictGuard::enter();
    let result = scenario();
    let records = take_records();
    // Disarm the guard now that the records were taken.
    std::mem::forget(guard);
    set_strict(false);
    (result, records)
}
