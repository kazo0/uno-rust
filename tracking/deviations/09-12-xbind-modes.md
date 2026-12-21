# Compiled page bindings (BIND-03)

## Observing nested sources

At winui@14364e6c, `src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CodeGenerators/BindPathStepCodeGenerators.cs` distinguishes field, property, dependency property and function steps (lines 39–73, 288–350 and 459). The generated Rust component has one `BindableObject` subscription list. Plain helper structs are owned snapshots without individual notification contracts. For `Model.Name`, use `set_model` or `notify_model_changed` after editing the root. TwoWay writes to nested fields replace that root through its setter. The dynamic `BindableObject` value surface covers fields representable by `uno_props::Value`. Helper structs remain typed.

Every dependency property read along a tracked path registers a weak observer through `DependencyObject::register_property_changed_callback`, the same seam used by `crates/uno-binding/src/bindable_object.rs`. Re-evaluation removes the previous path observers, including after a failed cast or null step. Collection indexes are evaluated on refresh. Mutating a collection alone does not trigger a refresh.

## Source updates

In the same pinned compiler directory, `BindAssignment.cs` lines 205–222 select LostFocus for TextBox.Text by default. Specify PropertyChanged for immediate typing feedback. Lines 549–599 reject Explicit. Plan 09-12 requires Explicit, so the generated component supports `update_source(&target, property)` and skips automatic write-back on those assignments. Line 458 restricts BindBack to TwoWay function results. The plan also allows an explicit method for field paths. Both forms validate a single compatible argument and a unit return. A generated setter can be named directly.

Forward conversion, fallback on an unresolved step or conversion failure, final-null substitution and reverse conversion follow `crates/uno-binding/src/binding_expression.rs` lines 411–519. The link owns weak dependency-property and focus registrations. Its callback context indexes the generated event table. The page owns the link and subscribers. When wrapping the component as a strong external DataContext, clear that context before teardown to detach the runtime binding.
