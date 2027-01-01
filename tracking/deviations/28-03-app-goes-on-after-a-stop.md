kind: behaviour
files: crates/uno-props/src/handler_nesting.rs, crates/uno-styling/src/application.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ErrorHelper.cpp:523-562
reason: WinUI raises Application.UnhandledException for an error, and the app ends when no handler sets Handled. The port raises the same event for a chain of handlers that it stopped, but it goes on whether or not the error was handled. The chain has ended at that moment and no control is in the middle of a change, so nothing is broken that an end of the app would protect. In WinUI this error does not exist at all; there the process is already gone.
evidence: crates/uno-element/tests/app_faults.rs (runaway_tool_tip_is_stopped_and_works_again, runaway_without_an_application_ends_too, runaway_report_handler_loops)

This is for this one error only. Code that raises the event for another error still gets the answer whether it was handled, and decides by itself.

The app gets the event once for each outermost handler, after that handler has returned. A line on the error output and a diagnostic record say the same for an app without a handler for it.
