kind: test
files: crates/uno-dispatch/src/dispatcher_timer.rs, crates/uno-dispatch/tests/upstream_timers.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs:140
reason: Uno lets any thread call `DispatcherQueueTimer.Start` and `Stop`, and `IsRunning` is true at once. In the port a timer is not `Send`, so the compiler refuses such a call. The other thread posts the call through `DispatcherQueueHandle`, and the timer runs from the next pump on. The test is ported with that difference: it pumps once between the post and the question. A front end in C# has to post the call in the same way.
evidence: crates/uno-dispatch/tests/upstream_timers.rs, given_dispatcher_queue_timer::when_start_and_stop_from_background_thread
