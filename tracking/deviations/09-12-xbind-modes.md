# Compiled page bindings (BIND-03)

## Observing nested sources

At winui@14364e6c, `src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CodeGenerators/BindPathStepCodeGenerators.cs` distinguishes field, property, dependency property and function steps (lines 39–73, 288–350 and 459). The generated Rust component has one `BindableObject` subscription list. Plain helper structs are owned snapshots without individual notification contracts. For `Model.Name`, use `set_model` or `notify_model_changed` after editing the root. TwoWay writes to nested fields replace that root through its setter. The dynamic `BindableObject` value surface covers fields representable by `uno_props::Value`. Helper structs remain typed.

Every dependency property read along a tracked path registers a weak observer through `DependencyObject::register_property_changed_callback`, the same seam used by `crates/uno-binding/src/bindable_object.rs`. Re-evaluation removes the previous path observers, including after a failed cast or null step. Collection indexes are evaluated on refresh. Mutating a collection alone does not trigger a refresh.

## Source updates

In the same pinned compiler directory, `BindAssignment.cs` lines 205–222 select LostFocus for TextBox.Text by default. Specify PropertyChanged for immediate typing feedback. Lines 549–599 reject Explicit. Plan 09-12 requires Explicit, so the generated component supports `update_source(&target, property)` and skips automatic write-back on those assignments. Line 458 restricts BindBack to TwoWay function results. The plan also allows an explicit method for field paths. Both forms validate a single compatible argument and a unit return. A generated setter can be named directly.

Forward conversion, fallback on an unresolved step or conversion failure, final-null substitution and reverse conversion follow `crates/uno-binding/src/binding_expression.rs` lines 411–519. The link owns weak dependency-property and focus registrations. Its callback context indexes the generated event table. The page owns the link and subscribers. When wrapping the component as a strong external DataContext, clear that context before teardown to detach the runtime binding.

A binding with the LostFocus trigger also writes when its target leaves the live tree while a LostFocus is owed to it. WinUI raises that event after the leave; `09-26-binding-lost-focus.md` lists what differs. After `stop_tracking()` nothing is written.

A value that the target property refuses does not stop the page. `Place::set` in `crates/uno-xamlc/src/bind/mod.rs` records a `BindingSetterFailed` diagnostic with the path and the place in the XAML, as `{Binding}` does, the target keeps its value, and the next binding is evaluated. In WinUI the setter throws out of the generated code.

`stop_tracking()` can be called while a binding is refreshed, from a callback of the target or from a method of the path. That refresh ends after its current write and observes nothing more. Called inside `update_bindings()`, it does not end that call: the bindings that follow are evaluated and observed, and the page counts as initialised at the end. WinUI's `Update` sets its flag at the end in the same way (`CSharpPagePass2.tt` 879-895).

## Timing

The rules below are those of winui@14364e6c, `CodeGenerators/CSharpPagePass2.tt` in the same pinned compiler directory. The tests are in `crates/uno-xamlc/tests/xbind.rs`.

| Rule | WinUI lines | Test |
| --- | --- | --- |
| Every binding of a page, OneTime included, is evaluated when the page raises `Loading`. Activation and navigation evaluate nothing. | 300, 990 | `tracer_state_set_after_navigation_reaches_a_one_time_target` |
| This happens once per initialisation. A page that leaves the tree and comes back is not evaluated again, and it keeps tracking. | 870-877 | `a_page_that_re_enters_the_tree_keeps_one_time_values_and_tracking` |
| The bindings run before the `Loading` handlers that the app adds in code, and a parent page runs before its child. | 300 | `bindings_initialise_before_app_handlers_and_a_parent_before_its_child` |
| `update_bindings()` evaluates everything again. Called before `Loading`, it initialises the page. | 879-886 | `update_bindings_before_loading_initialises_the_page` |
| `stop_tracking()` releases the sources and ends write-back until the next `update_bindings()` or `Loading`. | 888-895 | `stop_tracking_ends_both_directions_until_the_next_initialisation` |
| A target change writes nothing back before the page is initialised. | 1400-1428 | `nothing_moves_between_source_and_target_before_loading` |

A `Loading="..."` attribute on the root is the exception to the handler order. WinUI connects the plain event attributes of the root before the bindings object (`binaryformatobjectwriter.cpp:597-660`), so such a handler runs before the bindings. A `Loading="{x:Bind ...}"` handler is connected by the bindings and runs after them. The generated code connects them in the same order.

All other events, plain and `{x:Bind}`, are connected before the properties of their element are set, as in WinUI (`binaryformatobjectwriter.cpp:597-660`). A handler can therefore run while its page is half built, and it can use the component. An `update_bindings()` from such a handler skips the targets that do not exist yet, where WinUI throws. It does not count as the initialisation of the page: `Loading` evaluates every binding, also a OneTime one (`a_handler_during_the_load_can_use_the_component`).

Write-back and refresh open at different moments. Write-back waits for the end of `update_bindings()`. A tracked binding observes its source when it is evaluated, so a later getter that changes an earlier source refreshes that target within the same pass (`a_getter_that_changes_an_earlier_source_refreshes_its_target`).

Uno differs. At uno@2644c82a6f, `XamlFileGenerator.cs` lines 1182-1215 call `Bindings.Update()` on every `Loading` and `Bindings.StopTracking()` on `Unloaded`. This port follows WinUI and does neither.
