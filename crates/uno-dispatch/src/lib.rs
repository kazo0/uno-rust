//! Dispatcher (OBJM-08): `DispatcherQueue`, `DispatcherTimer` and `RunAsync` driven by the host
//! pump contract in `uno-host`; core never owns a loop or reads a clock.

#![forbid(unsafe_code)]

mod dispatcher_queue;
mod dispatcher_timer;

pub use dispatcher_queue::{
    CoreDispatcherPriority, DispatchError, DispatcherQueue, DispatcherQueueHandle,
    DispatcherQueuePriority, run_async,
};
pub use dispatcher_timer::{DispatcherQueueTimer, DispatcherTimer, EventToken, TickFn};
pub use uno_host::{HostCallbacks, WorkFn};
