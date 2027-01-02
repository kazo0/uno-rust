# Deferred items of phase 15

| Found in | Item | Where |
| --- | --- | --- |
| 15-11 | WinUI holds 22 properties weakly (`IsDependencyPropertyBackReference`, PropertySystem.cpp:124-156). The store here does it for `Page.Frame` only. The others that the port has can keep their targets: `XYFocusLeft/Right/Up/Down`, `FlyoutBase.Target` and `OverlayInputPassThroughElement`, `KeyboardAcceleratorPlacementTarget`, `AccessKeyScopeOwner`, `KeyTipTarget` and more. No leak was seen from one of them in the catalog. Each one is a name in `is_weak_ref`. | crates/uno-props/src/property_system.rs, `is_weak_ref` |
| 15-11 | The parts of a ComboBox, AutoSuggestBox, Selector or CollectionViewSource that is gone (also its peer) stay in a thread-local table until the next control of that kind asks the table, or until the host ends. It does not add up. WinUI has them as fields of the control. | the tables in `drop_dead_owners`, crates/uno-element/src/host_driver.rs |
| 15-11 | `{x:Bind Frame.CanGoBack}` in a page does not compile ("unknown member"): the first step of a path has to be a member of the code-behind or a named element. `{x:Bind Root.Frame.CanGoBack}` with `x:Name="Root"` on the page works. WinUI takes any member of the page class. | crates/uno-xamlc/src/bind/validate.rs, `path` |
| 15-11 | `pending_image_releases::add` uses its thread-local after it is gone when an image source drops at the end of a thread that panicked. The process aborts then, and the message of the test is lost. **Done in `30f4c72b` (T-15-37).** | crates/uno-imaging/src/pending_image_releases.rs |
