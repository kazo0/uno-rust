kind: behaviour
files: crates/uno-element/src/ui_element.rs, crates/uno-element/src/layout_manager.rs, crates/uno-element/src/content_root.rs, crates/uno-element/src/composition_target.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:4405,4545-4566,4645-4670 and UIElementLayout.cpp:351-362
reason: WinUI invalidates the effective viewport on arrange and scroll. The port also refreshes it after a render transform moves a listener or one of its ancestors. Otherwise the first opening of a translated phone pane can leave its repeater with only one item.
evidence: crates/uno-element/tests/effective_viewport.rs, crates/uno-theme-fluent/tests/navigation_phone.rs, apps/catalog/tests/phone_width.rs

Each window keeps one weak reference per moved element while there are listeners. After the animation tick, the first layout pass takes those changes. It walks the viewport only if a listener's parent chain intersects the changes or ordinary layout needs a walk. A sibling animation alone does no viewport work beyond that ancestry check. Calling UpdateLayout does not take changes.

A handler can move itself again on every event. That change waits for the next frame, even if a Rendering handler causes another layout pass. Such a handler can keep requesting frames indefinitely. Each frame ends and can serve input. The normal limits on handlers that dirty measure or arrange still apply.

The D-05 fallback if a release page takes over 5% longer is to remove the transform rule and request an arrange of the SplitView pane when opening ends.
