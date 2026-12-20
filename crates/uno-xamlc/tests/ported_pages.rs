//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Border/Border_CornerRadius_BorderThickness.xaml.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs

#[path = "generated/ported/mod.rs"]
mod generated;

use std::rc::Rc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Page, UIElement, activate_type, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::PROP_BORDER_BORDERTHICKNESS;
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{SizeF, Thickness};

type Element = Strong<DependencyObject>;
const WIDTH: u32 = 400;
const HEIGHT: u32 = 300;

struct Window {
    root: ContentRoot,
    queue: DispatcherQueue,
}

impl Window {
    fn load<T: 'static>(register: fn() -> TypeIndex) -> (Self, Rc<T>) {
        extern "C" fn noop(_: *mut std::ffi::c_void) {}
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        generated::register_all();
        let page = activate_type(register()).expect("activate compiled page");
        let component = Page::component(&page)
            .expect("component")
            .downcast::<T>()
            .expect("page type");
        let root = ContentRoot::new();
        root.set_size(SizeF {
            width: WIDTH as f32,
            height: HEIGHT as f32,
        });
        root.set_root_visual(Some(page)).expect("attach");
        let window = Self { root, queue };
        window.layout();
        (window, component)
    }

    fn layout(&self) {
        uno_element::update_layout(&self.root).expect("layout");
        self.queue.pump(0).expect("pump");
    }

    fn screenshot(&self) -> Vec<u8> {
        self.layout();
        let factory = SkiaDrawingFactory::load_default().expect("Skia");
        let frame = composition_target::frame(&self.root, &factory, 0).expect("frame");
        let mut target = factory
            .create_software_target(WIDTH, HEIGHT)
            .expect("surface");
        uno_composition::frame_snapshot::replay(&frame, target.session());
        target.read_pixels()
    }
}

fn center(element: &Element) -> (f64, f64) {
    let size = UIElement::render_size(element);
    assert!(size.width > 0.0 && size.height > 0.0, "unarranged target");
    let origin = UIElement::transform_to_visual(element, None);
    (
        origin.offset_x + f64::from(size.width) / 2.0,
        origin.offset_y + f64::from(size.height) / 2.0,
    )
}

// ExpectedPixels.WithPixelTolerance permits a positional offset, with exact RGBA.
fn assert_pixel(pixels: &[u8], (x, y): (f64, f64), tolerance: i32, expected: [u8; 4]) {
    let (x, y) = (x as i32, y as i32);
    let sample = |x: i32, y: i32| {
        assert!((0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y));
        let i = (y as usize * WIDTH as usize + x as usize) * 4;
        &pixels[i..i + 4]
    };
    assert!(
        (y - tolerance..=y + tolerance)
            .any(|row| (x - tolerance..=x + tolerance).any(|col| sample(col, row) == expected)),
        "expected {expected:?} at ({x}, {y}) ±{tolerance}, found {:?}",
        sample(x, y)
    );
}

#[test]
fn border_corner_radius_border_thickness() {
    use generated::border_corner_radius_border_thickness::{
        BorderCornerRadiusBorderThickness, register,
    };
    let (window, sut) = Window::load::<BorderCornerRadiusBorderThickness>(register);
    let pink = [255, 127, 127, 255];
    let blue = [127, 127, 255, 255];
    for ([left, top, right, bottom], colors) in [
        ([10., 10., 10., 10.], [pink, pink, pink, pink]),
        ([10., 0., 10., 10.], [pink, blue, pink, pink]),
        ([10., 0., 0., 10.], [pink, blue, blue, pink]),
        ([10., 0., 0., 0.], [pink, blue, blue, blue]),
        ([0., 0., 0., 0.], [blue, blue, blue, blue]),
    ] {
        let thickness = Thickness {
            left,
            top,
            right,
            bottom,
        };
        sut.my_border
            .set_value(
                PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
                Value::Struct(StructValue::Thickness(thickness)),
            )
            .expect("BorderThickness");
        let pixels = window.screenshot();
        let sides = [
            &sut.left_target,
            &sut.top_target,
            &sut.right_target,
            &sut.bottom_target,
        ];
        for (side, expected) in sides.into_iter().zip(colors) {
            assert_pixel(&pixels, center(side), 1, expected);
        }
        assert_pixel(&pixels, center(&sut.center_target), 1, blue);
    }
}
