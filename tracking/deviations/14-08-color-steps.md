kind: behaviour
files: crates/uno-anim/src/color_animation.rs
upstream: winui@14364e6c src/dxaml/xcp/core/animation/ColorAnimation.cpp:51; winui@14364e6c src/dxaml/xcp/components/animation/ColorAnimation.cpp:282
reason: `CColorAnimation::InterpolateCurrentValue` cuts the low bits of the From part and of the To part before it adds them. So each channel of a step can be one level too low, the alpha too: an animation between two equal opaque colors gives a color that is darker and not opaque. In WinUI the screen does not show these values, because the compositor runs the animation of a brush color (`MakeCompositionKeyFrameAnimationVirtual`). In the port the tick of the timeline is what the screen shows. So the port adds both parts first and cuts once. The ends of an animation are the same as in WinUI, and a step differs by one level at most.
evidence: crates/uno-anim/src/color_animation.rs#a_step_between_two_colors_stays_between_them
