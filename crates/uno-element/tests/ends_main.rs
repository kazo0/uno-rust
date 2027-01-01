//! The ends of `ends.rs` on the main thread. This program has no test harness (Cargo.toml), because
//! the harness runs each test on a second thread.

#[path = "ends.rs"]
#[allow(dead_code, unused_imports)]
mod ends;

fn main() {
    if !ends::run_case() {
        for (scenario, _) in ends::SCENARIOS {
            ends::assert_ends_well(scenario, &[]);
        }
    }
}
