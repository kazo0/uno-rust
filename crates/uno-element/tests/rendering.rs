//! `CompositionTarget.Rendering` and the phased-work hook in the frame pipeline (LAYT-05,
//! LAYT-04): winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp `CCoreServices::Tick` raises
//! Rendering after layout, lays out again, then runs phased work and lays out again.

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_element::{Border, Canvas, UIElement, composition_target};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH};
use uno_props::DependencyObject;
use uno_types::SizeF;

const MS: u64 = 1_000_000;

fn root_with_border() -> (support::TestRoot, Strong<DependencyObject>) {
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
    support::append_child(&canvas, &border);
    root.set_content(&canvas);
    (root, border)
}

thread_local! {
    static BORDER: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static SEEN: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn widen_border(_ctx: usize, rendering_time_ns: u64) {
    SEEN.with(|s| s.borrow_mut().push(rendering_time_ns));
    BORDER.with(|b| {
        let border = b.borrow().clone().expect("border");
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    });
}

#[test]
fn rendering_handler_runs_between_layout_passes() {
    let (root, border) = root_with_border();
    BORDER.with(|b| *b.borrow_mut() = Some(border.clone()));
    let token = composition_target::add_rendering_handler(widen_border, 0);

    composition_target::prepare_frame(&root.content_root(), 16 * MS).expect("frame");

    assert_eq!(SEEN.with(|s| s.borrow().clone()), vec![16 * MS]);
    // The handler's Width change is arranged in the same frame (second layout pass).
    assert_eq!(UIElement::render_size(&border).width, 120.0);
    composition_target::remove_rendering_handler(token);
    BORDER.with(|b| b.borrow_mut().take());
}
