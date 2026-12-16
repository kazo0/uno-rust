//! Dispatcher (OBJM-08): `DispatcherQueue`, `DispatcherTimer` and `RunAsync` driven by the host
//! pump contract in `uno-host`; core never owns a loop or reads a clock.
//!
//! Filled by plan 02-05.

#![forbid(unsafe_code)]
