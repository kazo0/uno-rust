kind: behaviour
files: crates/uno-element/src/border.rs, crates/uno-element/tests/panels_border.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/Border.cpp:216-254, :356-389; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Layout.cs:14-40
reason: D-02 f32-vs-f64 rounding. WinUI computes the border combined thickness and desired size in f32; Uno computes the same steps in f64. In the border-thickness-padding scene the asymmetric Border (BorderThickness 1.5/2.5/3.5/4.5, Padding 2.25/1.25/3.25/0.75, child 30x15) lands on a rounding tie at 1.25, so WinUI's f32 chain rounds one device pixel differently from Uno's f64 chain. The WinUI C++ value wins and the oracle's Uno value is recorded here.
evidence: border-thickness-padding@1.25 asymmetric DesiredSize.Height: WinUI f32 24.8 vs Uno f64 24.0. WinUI: rounded thickness top LayoutRound(2.5, 1.25) = 3/1.25 = 2.4f, bottom LayoutRound(4.5, 1.25) = 6/1.25 = 4.8f; combined height = 2.4f + 4.8f + 1.25f + 0.75f = 9.2000003f; child desired height LayoutRound(15, 1.25) = 19/1.25 = 15.2f; desired = 15.2f + 9.2000003f = 24.400001f; LayoutRound(24.400001, 1.25) = floor(24.400001 * 1.25 + 0.5) = floor(31.000001) = 31 -> 31/1.25 = 24.8. Uno f64: 15.2 + 9.2 = 24.4; 24.4 * 1.25 = 30.499999999999996 -> floor(30.999999999999996) = 30 -> 30/1.25 = 24.0. crates/uno-element/tests/panels_border.rs#border_thickness_padding_matches_oracle asserts the WinUI value (assert_node_override at scale 1.25).

---

kind: behaviour
files: crates/uno-element/src/border.rs, crates/uno-element/tests/panels_border.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/Border.cpp:325-354, :392-410; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Helpers.cs:58-80
reason: D-02 f32-vs-f64 rounding. In the same asymmetric Border case at 1.75, the inner rect height is a f32/f64 tie: WinUI's f32 subtraction yields 124 device pixels where Uno's f64 yields 125. The WinUI C++ value wins for both the child's layout slot height and its centered offset.
evidence: border-thickness-padding@1.75 asym_child LayoutSlot.Height and ActualOffset.Y: WinUI 70.85714 / 31.428572 vs Uno 71.42857 / 32.0. WinUI: rounded thickness top 2.2857144f, bottom 4.5714288f; inner height 80 - 6.857143 = 73.142853f; padding height 2.0f; child slot height 71.142853f; LayoutRound(71.142853, 1.75) = floor(124.499992 + 0.5) = 124 -> 124/1.75 = 70.85714. Offset y = (70.85714 - 14.857142) / 2 + 3.4285715 = 31.428570; LayoutRound(31.428570, 1.75) = floor(54.999998 + 0.5) = 55 -> 55/1.75 = 31.428572. Uno f64: 80 - 6.857142857 - 2 = 71.142857143; * 1.75 = 124.5 -> floor(125.0) = 125 -> 71.428571; offset (71.428571 - 14.857143)/2 + 3.428571 = 31.714286 -> *1.75 = 55.5 -> 56 -> 32.0. crates/uno-element/tests/panels_border.rs#border_thickness_padding_matches_oracle asserts the WinUI values (assert_node_override at scale 1.75).

---

kind: behaviour
files: crates/uno-element/src/ui_element.rs, crates/uno-element/tests/panels_stack.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:4245-4249, :4365-4371; uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.Layout.crossruntime.cs:355-365
reason: D-02 rounding order for a collapsed (layout-suspended) child. WinUI layout-rounds the Arrange rect before ArrangeInternal checks IsLayoutSuspended and records FinalRect; Uno's Arrange returns for a collapsed element before DoArrange rounds the rect. The WinUI C++ value wins for the collapsed child's recorded layout slot.
evidence: stackpanel-orientation-spacing v_collapsed LayoutSlot.Y at the four scales: the oracle records the unrounded 36.599998; WinUI records LayoutRound(36.599998, scale) = 37.0 (1.00), 36.8 (1.25), 36.666668 (1.50), 36.57143 (1.75). DesiredSize (0x0), RenderSize (0x0) and ActualOffset (0,0) agree at every scale. crates/uno-element/tests/panels_stack.rs#stackpanel_orientation_spacing_matches_oracle asserts the WinUI slot values.

---

kind: behaviour
files: crates/uno-element/src/canvas.rs, crates/uno-element/src/ui_element.rs, crates/uno-element/tests/panels_canvas.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp:43-78, src/dxaml/xcp/core/core/elements/uielement.cpp:821-825; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.cs:23-33, :40-50, src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.Layout.cs:37-62
reason: Changing Canvas.Left/Canvas.Top. Uno's OnLeftChanged/OnTopChanged invalidates the parent's arrange (no measure), and Uno's Canvas.ArrangeOverride arranges every child. WinUI's C++ has no arrange invalidation for Canvas_Left/Canvas_Top (UIElement::SetValue only calls OnActualOffsetChanged, a composition update) and its Canvas.ArrangeOverride skips children that are neither arrange-dirty nor on an arrange-dirty path. The port follows Uno so a Canvas.Left/Top change re-arranges the child at its new offset; the Canvas arrange override visits every child (UIElement::arrange early-outs a clean child whose slot is unchanged).
evidence: crates/uno-element/tests/panels_canvas.rs#changing_canvas_left_invalidates_arrange_only asserts the canvas is arrange-dirty and not measure-dirty after a Canvas.Left change, that the child is not re-measured, and that it is arranged at the new Left.

---

kind: behaviour
files: crates/uno-element/src/canvas.rs, crates/uno-element/tests/panels_canvas.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp:55-67; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.Layout.cs:37-62
reason: T-03-20 mitigation (plan 03-09 threat register). Neither WinUI nor Uno guards a NaN Canvas.Left/Canvas.Top: the NaN flows into the child's arrange rect and offset. The port treats a NaN Left/Top as 0 so a child can never be arranged at a NaN position (a NaN reaching rendering is a denial-of-service/crash hazard in the layout arithmetic).
evidence: crates/uno-element/tests/panels_canvas.rs#nan_canvas_left_and_top_treated_as_zero asserts the child's slot is (0, 0, 40, 20) and its offset (0, 0) with NaN Left/Top.
