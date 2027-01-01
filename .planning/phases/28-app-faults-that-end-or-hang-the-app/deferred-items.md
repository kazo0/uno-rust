# Deferred items of phase 28

| Found in | Item | Where |
| --- | --- | --- |
| 28-02 | A line with flat dash caps and more than 1,000,000 dashes draws nothing; with other caps the same line is solid. Skia refuses so many dashes, and for flat caps it leaves the line without a stroke. It was so before the plan. A pattern below a thousandth of the thickness is solid now; the rest stays, for example [8, 8] on 17,000,000 px. | crates/uno-gfx-skia/src/skia_geometry_factory.rs, `get_stroke_fill_geometry` |
| 28-02 | The four effects of D-09 (Contrast, LinearTransfer, GammaTransfer, CrossFade) need more than a new program text. The port compiles them with `sk_runtimeeffect_make_for_shader`, and this Skia makes no colour filter of such an effect, also when its numbers have the right size. They need `sk_runtimeeffect_make_for_color_filter`. | crates/uno-gfx-skia/src/skia_effect_filter.rs, `compile_runtime_effect` |
| 28-04 | `NavigationView.PaneClosing` ignores `Cancel`: the port raises the event and closes the pane all the same. WinUI has `AttemptClosePaneLightly` and reads `Cancel` in `OnSplitViewPaneClosing` too (NavigationView.cpp:1690-1757). Goes to phase 26, which changes how back closes a pane. | crates/uno-element/src/navigation/navigation_view.rs, near 2337 |
| 28-04 | A StackLayout with `VerticalCacheLength` 0 leaves a gap after two removals at the front. It was so before the plan. | crates/uno-element/src/repeater/ |
| 28-04 | A LinedFlowLayout given to a second repeater fails a debug assertion, where WinUI throws. | crates/uno-element/src/repeater/ |
| 28-05 | A click on more than about 1,500 nested elements (2,000 in release) fills the stack in the hit test, outside the layout. Goes to 28-08, Task 2. | crates/uno-element/src/hit_test.rs |
| 28-05 | Dropping more than about 300 panels of an app inside each other fills the stack in debug builds, when their class has no `drain_class_data`. Goes to 28-08, Task 2. | crates/uno-props/src/dependency_object.rs |
