# Compiled template bindings (BIND-03)

## Data roots and lifetime

At winui@14364e6c, `src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CodeGenerators/CSharpPagePass2.tt` lines 270–310, 758–808 and 969–985 register a DataContextChanged handler, replace the data root and detach the handler when a host starts phasing. The generated Rust recipes share one component implementation. Each instance gets its own weak targets, checked metadata accessors and phase list. The root owns its component in UIElement storage. The former weak-key Phaser table retained the last component until another lookup. Callback contexts are IDs in the existing weak event table. Dropping the component releases the slot and observers.

`DataTypeAssignment.cs` and `PhaseAssignment.cs` in that compiler directory retain the directive positions. Rust accepts DependencyObject types from the API model, app manifest and compiled classes. The item collections and DataContext carry `uno_props::Value`. A native Rust struct has no object metadata or typed property access through that representation, so its use as x:DataType is a positioned error. A runtime item of the wrong type selects the fallback or target default. Template paths use dependency properties. Rust methods, event binding and explicit source updates belong to the page or UserControl code-behind.

## Container phasing

WinUI's `src/dxaml/xcp/dxaml/lib/ListViewBase_Partial_ContainerPhase.cpp` calls ProcessBindings at realization and while draining requested phases. Plan 08-07's `crates/uno-element/src/selectors/list_view_base.rs` prepares containers through the item generator without that queue. ListView and GridView therefore follow ContentPresenter and evaluate all phases in ascending order on DataContext changes. The same compiler output already implements DataTemplateComponent for a future container queue.

ItemsRepeater runs phase zero in `repeater/view_manager.rs` and later phases in `repeater/phaser.rs`. The item template wrapper releases subscriptions when parking a root in the pool. Recycle also re-arms DataContext for subsequent non-phasing use. The renderer lacks the SuspendRendering operation at CSharpPagePass2.tt lines 824–850, so recycle clears the old target values until the new item reaches their phase.
