//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Border/Border_CornerRadius_BorderThickness.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Border/Border_CornerRadius.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Border/Border_CornerRadius_Clipping.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Canvas/Canvas_In_Canvas.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Canvas/Canvas_With_Outer_Clip.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Controls/When_NameScope.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Controls/When_NameScope_DataTemplate.xaml.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Controls/When_NameScope_Inner.xaml.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/NameScope.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs

#[path = "generated/ported/mod.rs"]
mod generated;

use generated::canvas_in_canvas::CanvasInCanvas;
use generated::canvas_with_outer_clip::CanvasWithOuterClip;
use generated::when_name_scope_data_template::WhenNameScopeDataTemplate;
use std::cell::RefCell;
use std::rc::Rc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    ContentControl, ContentRoot, FrameworkElement, Page, RoutedEventArgs, UIElement, UserControl,
    activate_type, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BORDERTHICKNESS, PROP_FRAMEWORKELEMENT_NAME};
use uno_props::{DependencyObject, StructValue, Value, namescope};
use uno_types::{SizeF, Thickness};

type Element = Strong<DependencyObject>;
const WIDTH: u32 = 400;
const HEIGHT: u32 = 300;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

struct Window {
    root: ContentRoot,
    queue: DispatcherQueue,
}

impl Window {
    fn load<T: 'static>(register: fn() -> TypeIndex) -> (Self, Rc<T>) {
        Self::load_with(register, |_| {})
    }

    fn load_with<T: 'static>(
        register: fn() -> TypeIndex,
        setup: impl FnOnce(&Element),
    ) -> (Self, Rc<T>) {
        extern "C" fn noop(_: *mut std::ffi::c_void) {}
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        generated::register_all();
        let page = activate_type(register()).expect("activate compiled page");
        setup(&page);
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

#[test]
fn border_corner_radius_clipping() {
    use generated::border_corner_radius_clipping::{BorderCornerRadiusClipping, register};
    let (window, sut) = Window::load::<BorderCornerRadiusClipping>(register);
    let pixels = window.screenshot();
    for corner in [
        &sut.top_left_target,
        &sut.top_right_target,
        &sut.bottom_left_target,
        &sut.bottom_right_target,
    ] {
        assert_pixel(&pixels, center(corner), 1, RED);
    }
}

#[test]
fn check_corner_radius_border_basic() {
    use generated::border_corner_radius::{BorderCornerRadius, register};
    uno_theme_fluent::install().expect("ScrollViewer template");
    let (window, sut) = Window::load::<BorderCornerRadius>(register);
    let pixels = window.screenshot();
    let (cx, cy) = center(&sut.sample1);
    let size = UIElement::render_size(&sut.sample1);
    let eighth = f64::from(size.width) / 8.0;
    let dx = f64::from(size.width) / 2.0 - eighth;
    let dy = f64::from(size.height) / 2.0 - eighth;
    for x in [cx - dx, cx + dx] {
        for y in [cy - dy, cy + dy] {
            assert_pixel(&pixels, (x, y), 2, [255; 4]);
        }
    }
}

impl CanvasInCanvas {
    fn get_canvas_border_blue1(&self) -> &Element {
        &self.canvas_border_blue1
    }
}

impl CanvasWithOuterClip {
    fn get_locator_border1(&self) -> &Element {
        &self.locator_border1
    }

    fn get_locator_border2(&self) -> &Element {
        &self.locator_border2
    }
}

#[test]
fn when_verify_canvas_in_canvas() {
    let (window, canvas) = Window::load::<CanvasInCanvas>(generated::canvas_in_canvas::register);
    let pixels = window.screenshot();
    assert_pixel(&pixels, center(canvas.get_canvas_border_blue1()), 0, BLUE);
}

#[test]
fn when_verify_canvas_with_outer_clip() {
    let (window, canvas) =
        Window::load::<CanvasWithOuterClip>(generated::canvas_with_outer_clip::register);
    let pixels = window.screenshot();
    assert_pixel(&pixels, center(canvas.get_locator_border1()), 0, RED);
    assert_pixel(&pixels, center(canvas.get_locator_border2()), 0, BLUE);
}

// Uno NameScope.FindInNamescopes walks outward when a nested UserControl's
// own scope does not contain the requested name.
fn find_in_namescopes(caller: &Element, name: &str) -> Element {
    std::iter::successors(Some(caller.clone()), |e| e.parent())
        .find_map(|element| FrameworkElement::find_name(&element, name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn assert_namescopes(outer: &Element, border: &Element, nested: &Element) {
    use generated::when_name_scope_inner::WhenNameScopeInner;
    let outer_border = find_in_namescopes(outer, "OuterBorder");
    assert!(outer_border.ptr_eq(border));
    assert!(find_in_namescopes(&outer_border, "OuterElementTopLevel").ptr_eq(outer));
    assert!(find_in_namescopes(nested, "OuterElementTopLevel").ptr_eq(outer));
    assert!(find_in_namescopes(nested, "OuterBorder").ptr_eq(border));

    let component = Page::component(nested).expect("nested component");
    let inner = component
        .downcast_ref::<WhenNameScopeInner>()
        .expect("When_NameScope_Inner");
    assert!(find_in_namescopes(nested, "InnerBorder").ptr_eq(&inner.inner_border));
    let Value::Object(content) = UserControl::content(nested) else {
        panic!("nested content")
    };
    let inner_border = find_in_namescopes(&content, "InnerBorder");
    assert!(inner_border.ptr_eq(&inner.inner_border));
    let top_level = find_in_namescopes(&inner_border, "InnerElementTopLevel");
    assert!(top_level.ptr_eq(&inner.inner_element_top_level.upgrade().expect("inner root")));
    assert_eq!(
        top_level.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)),
        Value::Str("OuterElementName".into())
    );
}

#[test]
fn when_name_scope() {
    use generated::when_name_scope::{WhenNameScope, register};
    let (_window, sut) = Window::load::<WhenNameScope>(register);
    let outer = sut.outer_element_top_level.upgrade().expect("outer root");
    let nested = find_in_namescopes(&outer, "OuterElementName");
    assert!(nested.ptr_eq(&sut.outer_element_name));
    assert_namescopes(&outer, &sut.outer_border, &nested);
}

thread_local! {
    static OUTER_ELEMENT_NAME: RefCell<Option<Element>> = const { RefCell::new(None) };
}

impl WhenNameScopeDataTemplate {
    // A UserControl owns a standard scope. Its name in the DataTemplate is
    // registered in the ContentPresenter's template scope.
    fn outer_element_name(&self) -> Option<Element> {
        let root = ContentControl::content_template_root(&self.content01)?;
        let presenter = namescope::templated_parent(&root)?;
        namescope::find_template_name(&presenter, "OuterElementName")
    }

    extern "C" fn loaded(
        _: *mut std::ffi::c_void,
        sender: &DependencyObject,
        _: &mut RoutedEventArgs,
    ) {
        let nested = Page::component(sender)
            .and_then(|component| component.downcast_ref::<Self>()?.outer_element_name());
        OUTER_ELEMENT_NAME.set(nested);
    }
}

#[test]
fn when_name_scope_data_template() {
    let (_window, sut) = Window::load_with::<WhenNameScopeDataTemplate>(
        generated::when_name_scope_data_template::register,
        |page| {
            UIElement::add_handler(
                page,
                FrameworkElement::LOADED,
                WhenNameScopeDataTemplate::loaded,
                std::ptr::null_mut(),
                None,
                false,
            );
        },
    );
    let nested = OUTER_ELEMENT_NAME
        .take()
        .expect("OuterElementName at Loaded");
    assert!(
        nested
            .ptr_eq(&ContentControl::content_template_root(&sut.content01).expect("template root"))
    );
    let outer = sut.outer_element_top_level.upgrade().expect("outer root");
    assert_namescopes(&outer, &sut.outer_border, &nested);
}
