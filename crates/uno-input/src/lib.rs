//! Input engines (TREE-05): the pure, tree-agnostic gesture recogniser.
//!
//! `uno-input` holds only engines that need no element tree; everything that walks the
//! element tree stays in `uno-element`. The recogniser reads no clock and spawns no thread:
//! time comes from sample timestamps and `uno-dispatch` timers driven by the host pump.

#![forbid(unsafe_code)]

pub mod gesture;
pub mod gesture_recognizer;
pub mod gesture_settings;
pub mod pointer_sample;
