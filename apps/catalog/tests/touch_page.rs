//! The page "Touch" (13-09), on which the owner tries the touch phase with a finger: the normal build
//! does not know it, and with the feature `touch-page` it loads in the shell, as the owner opens it.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

/// D-06: neither in the menu, nor by name, nor in the package.
#[cfg(any(not(feature = "touch-page"), feature = "compiled"))]
#[test]
fn the_normal_build_has_no_touch_page() {
    use uno_imaging::{ms_appx, package_provider};

    pages::install().expect("page registry");
    assert_eq!(
        pages::FAMILIES,
        [
            "Buttons", "Toggles", "RangeProgress", "TextInput", "Lists", "Dropdowns", "FlyoutsDialogs",
            "CommandsLayout", "NavigationView", "TabView",
        ]
    );
    assert!(pages::page_type("Lists").is_some(), "the registry answers");
    assert!(pages::page_type("Touch").is_none());
    let in_package = |name: &str| {
        let uri = format!("ms-appx:///catalog/pages/{name}.xaml");
        package_provider::lookup(&ms_appx::resolve(&uri).expect("uri")).is_some()
    };
    // The compiled build has no markup at all.
    assert_eq!(in_package("Lists"), cfg!(not(feature = "compiled")), "the package answers");
    assert!(!in_package("Touch"));
}

/// A window of the PC, and a phone.
#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
const SIZES: [(f32, f32); 2] = [shell::WINDOW, (360.0, 640.0)];

#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
#[test]
fn the_page_loads_at_both_sizes() {
    use uno_element::{ItemCollection, ItemsControl};

    for size in SIZES {
        let owner = owner::Owner::open(size);
        for name in [
            "TouchPageRoot", "TouchHoldPlain", "TouchStatus", "TouchScroll", "TouchList", "TouchFlip", "TouchButton",
            "TouchZoom", "TouchNumbers", "TouchButtonA", "TouchButtonB", "TouchButtonC", "TouchHoldInside",
        ] {
            let place = owner.place(name);
            assert!(place.width > 0.0 && place.height > 0.0, "{size:?}: {name} has no size: {place:?}");
        }
        let hold = owner.place("TouchHoldPlain");
        let pixel = 4 * ((hold.y as usize + 4) * size.0 as usize + hold.x as usize + 4);
        assert_eq!(owner.host.pixels()[pixel..pixel + 4], [176, 196, 222, 255], "{size:?}: LightSteelBlue is drawn");
        // Nothing but the picture is wider than the window.
        for name in ["TouchHoldPlain", "TouchStatus", "TouchList", "TouchFlip", "TouchButton", "TouchZoom", "TouchHoldInside"] {
            let place = owner.place(name);
            assert!(place.x >= 0.0 && place.x + place.width <= size.0, "{size:?}: {name} is cut off: {place:?}");
        }
        let (button, zoom) = (owner.place("TouchButton"), owner.place("TouchZoom"));
        let beside = zoom.x + zoom.width - (button.x + button.width);
        assert!(beside >= 100.0, "{size:?}: a finger finds only {beside} px beside the button");
        for (name, count) in [("TouchList", 1000), ("TouchFlip", 5), ("TouchNumbers", 24)] {
            assert_eq!(ItemCollection::size(&ItemsControl::items(&owner.named(name))), count, "{size:?}: {name}");
        }
    }
}

#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
mod owner {
    use uno_base::Strong;
    use uno_element::{FrameworkElement, UIElement};
    use uno_host_headless::HeadlessHost;
    use uno_props::DependencyObject;
    use uno_types::RectF;

    pub type Element = Strong<DependencyObject>;

    /// The page in the shell.
    pub struct Owner {
        pub host: HeadlessHost,
        page: Element,
    }

    impl Owner {
        pub fn open((width, height): (f32, f32)) -> Owner {
            let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
            host.set_content(crate::shell::startup().expect("the shell")).expect("content");
            crate::shell::navigate("Touch").expect("the page Touch");
            host.run_until_idle().expect("the page settles");
            Owner { host, page: crate::shell::current_page().expect("a page") }
        }

        pub fn named(&self, name: &str) -> Element {
            FrameworkElement::find_name(&self.page, name).unwrap_or_else(|| panic!("no {name}"))
        }

        pub fn place(&self, name: &str) -> RectF {
            place(&self.named(name))
        }
    }

    /// Where the element is drawn in the window.
    pub fn place(element: &Element) -> RectF {
        let matrix = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        RectF {
            x: matrix.offset_x as f32,
            y: matrix.offset_y as f32,
            width: size.width * matrix.m11 as f32,
            height: size.height * matrix.m22 as f32,
        }
    }
}
