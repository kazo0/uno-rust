//! The frame pipeline ticks the animation time manager before layout (ANIM-01, plan 04-03):
//! `composition_target::frame(now_ns)` is the only source of storyboard time, and a value an
//! animation writes this frame is laid out in the same frame (winui@14364e6c
//! `xcpcore.cpp` `CCoreServices::Tick`: time manager before layout and drawing).

mod support;

use uno_anim::{DoubleAnimation, Storyboard};
use uno_element::{Border, Canvas, Panel, UIElement, UIElementCollection, composition_target};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TIMELINE_DURATION,
};
use uno_props::{StructValue, Value};
use uno_types::{Duration, SizeF};

#[test]
fn frame_ticks_storyboard_before_layout() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let children = Panel::children(&canvas).expect("canvas children");
    UIElementCollection::append(&children, Value::Object(border.clone())).expect("append");
    root.set_content(&canvas);

    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation
            .set_value(PropertyIndex(property), value)
            .expect("set");
    };
    set(PROP_DOUBLEANIMATION_FROM, Value::F64(50.0));
    set(PROP_DOUBLEANIMATION_TO, Value::F64(150.0));
    set(
        PROP_TIMELINE_DURATION,
        Value::Struct(StructValue::Duration(Duration::TimeSpan(10_000_000))),
    );
    // Width is a layout (dependent) property: it animates only when opted in.
    set(
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &border).expect("target");
    Storyboard::set_target_property(&animation, "Width").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    Storyboard::begin(&storyboard).expect("begin");
    composition_target::frame(&root.content_root(), &factory, 1_000_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 50.0);
    composition_target::frame(&root.content_root(), &factory, 1_500_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 100.0);

    Storyboard::stop(&storyboard).expect("stop");
    composition_target::frame(&root.content_root(), &factory, 1_600_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 50.0);
}
