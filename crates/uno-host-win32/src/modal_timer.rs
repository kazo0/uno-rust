//! Thread timer for the nested message loops of Windows.

use std::cell::Cell;

use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

thread_local! {
    pub(crate) static TIMER_ID: Cell<usize> = const { Cell::new(0) };
}

/// The time from `now` until the thread timer fires: rounded up, so that it does not come before the
/// work is due, and never 0. `None`: nothing is due, and there is no timer (CO-73).
fn timer_ms(now: u64, next_wake: Option<u64>) -> Option<u32> {
    next_wake.map(|due| due.saturating_sub(now).div_ceil(1_000_000).clamp(1, i32::MAX as u64) as u32)
}

/// SPIKE-04 deviation (D-04): a Win32 thread timer (`hwnd = NULL`) is dispatched by the
/// system modal loops too, so the core keeps pumping during a window drag/resize (winit #3272).
pub(crate) fn arm_timer(now: u64, next_wake: Option<u64>) {
    TIMER_ID.with(|id| {
        // SAFETY: a null hwnd is a thread timer; the id is 0 or that of the timer of this thread, and
        // the proc is a valid extern "system" fn.
        let new = unsafe {
            match timer_ms(now, next_wake) {
                Some(ms) => SetTimer(std::ptr::null_mut(), id.get(), ms, Some(crate::host::timer_proc)),
                None if id.get() != 0 => {
                    KillTimer(std::ptr::null_mut(), id.get());
                    0
                }
                None => 0,
            }
        };
        id.set(new);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    #[test]
    fn the_timer_waits_as_long_as_nothing_is_due() {
        const NOW: u64 = 5_000 * MS;
        let day = 86_400_000 * MS;
        for (next_wake, expected) in [
            (None, None),
            (Some(0), Some(1)),
            (Some(NOW), Some(1)),
            (Some(NOW + 400_000), Some(1)),
            (Some(NOW + 1_400_000), Some(2)),
            (Some(NOW + 600_000 * MS), Some(600_000)),
            (Some(NOW + 60 * day), Some(i32::MAX as u32)),
            (Some(u64::MAX), Some(i32::MAX as u32)),
        ] {
            assert_eq!(timer_ms(NOW, next_wake), expected, "{next_wake:?}");
        }
    }
}
