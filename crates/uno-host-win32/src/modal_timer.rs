//! Thread timer for the nested message loops of Windows.

use std::cell::Cell;

use windows_sys::Win32::Foundation::HWND;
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
                Some(ms) => SetTimer(std::ptr::null_mut(), id.get(), ms, Some(timer_proc)),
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

unsafe extern "system" fn timer_proc(_: HWND, _: u32, _: usize, _: u32) {
    crate::host::wake_from_system();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WM_TIMER};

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

    #[test]
    fn nothing_due_stops_the_timer() {
        arm_timer(0, None);
        assert_eq!(TIMER_ID.get(), 0, "at rest");
        arm_timer(0, Some(16 * MS));
        assert_ne!(TIMER_ID.get(), 0, "in a pause");
        arm_timer(16 * MS, None);
        assert_eq!(TIMER_ID.get(), 0, "at rest again");
    }

    #[test]
    fn the_timer_counts_from_the_clock_of_the_host() {
        let now = 10_000 * MS;
        let asked = Instant::now();
        arm_timer(now, Some(now + 16 * MS));
        loop {
            assert!(asked.elapsed() < Duration::from_secs(5), "the timer has not come");
            // SAFETY: the messages of this thread; msg is only read after PeekMessageW has filled it.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                if PeekMessageW(&mut msg, std::ptr::null_mut(), WM_TIMER, WM_TIMER, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                    if msg.message == WM_TIMER && msg.hwnd.is_null() && msg.wParam == TIMER_ID.get() {
                        assert_eq!(msg.lParam, timer_proc as *const () as isize);
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        arm_timer(0, None);
    }

    #[test]
    fn the_modal_loop_keeps_drawing() {
        arm_timer(0, Some(200 * MS));
        assert_ne!(TIMER_ID.get(), 0);
        arm_timer(200 * MS, Some(500 * MS));
        assert_ne!(TIMER_ID.get(), 0, "the timer is set again, for the timer of the app");
        arm_timer(0, None);
        assert_eq!(TIMER_ID.get(), 0, "no timer stays after the run");
    }
}
