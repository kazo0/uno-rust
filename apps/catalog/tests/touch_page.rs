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

/// The five points of the owner, by finger, and the arrow and the track of the list by mouse.
#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
#[test]
fn every_check_of_the_owner_works_headless() {
    // Each window on a thread of its own, as the host belongs to one thread. Its name is in the message
    // of a failure.
    let windows = SIZES.map(|size| {
        let checks = move || {
            let mut owner = owner::Owner::open(size);
            owner.a_hold_opens_the_menu("TouchHoldPlain", "(plain page)");
            owner.the_list_follows_the_finger();
            owner.a_flick_glides_and_stops();
            owner.the_mouse_clicks_the_scroll_bar();
            owner.one_swipe_turns_one_page();
            owner.a_button_counts_only_over_it();
            owner.two_fingers_zoom();
            owner.a_hold_opens_the_menu("TouchHoldInside", "(inside)");
        };
        std::thread::Builder::new().name(format!("window {size:?}")).spawn(checks).expect("thread")
    });
    assert!(windows.map(|window| window.join().is_ok()).iter().all(|ok| *ok), "see the message of the window");
}

#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
mod owner {
    use uno_base::Strong;
    use uno_element::scrolling::ScrollViewer;
    use uno_element::selectors::selector::Selector;
    use uno_element::{
        ButtonBase, ContentControl, FrameworkElement, ItemsControl, MenuFlyoutItem, UIElement, VisualTreeHelper,
    };
    use uno_host_headless::{Finger, HeadlessHost};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_NAME, PROP_TEXTBLOCK_TEXT, TYPE_MENUFLYOUTITEM, TYPE_SCROLLVIEWER, TYPE_TEXTBLOCK,
    };
    use uno_props::{DependencyObject, Value};
    use uno_types::RectF;

    pub type Element = Strong<DependencyObject>;
    type Point = (f64, f64);

    /// The page in the shell.
    pub struct Owner {
        pub host: HeadlessHost,
        page: Element,
        width: usize,
    }

    impl Owner {
        pub fn open((width, height): (f32, f32)) -> Owner {
            let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
            host.set_content(crate::shell::startup().expect("the shell")).expect("content");
            crate::shell::navigate("Touch").expect("the page Touch");
            host.run_until_idle().expect("the page settles");
            Owner { host, page: crate::shell::current_page().expect("a page"), width: width as usize }
        }

        pub fn named(&self, name: &str) -> Element {
            FrameworkElement::find_name(&self.page, name).unwrap_or_else(|| panic!("no {name}"))
        }

        pub fn place(&self, name: &str) -> RectF {
            place(&self.named(name))
        }

        fn text(&self, name: &str) -> String {
            text_of(&self.named(name))
        }

        fn frames(&mut self, count: u32) {
            self.host.pump_frames(count).expect("frames");
        }

        /// Waits until nothing moves. A tap on content that still glides is no check of the owner.
        fn rest(&mut self) {
            for _ in 0..600 {
                self.frames(1);
                let viewers = descendants(&self.page, TYPE_SCROLLVIEWER);
                if !viewers.iter().any(|viewer| ScrollViewer::is_in_manipulation(viewer)) {
                    return;
                }
            }
            panic!("the page does not come to rest");
        }

        /// Scrolls the page until all of the part can be seen.
        fn bring(&mut self, name: &str) {
            let scroll = self.named("TouchScroll");
            let offset = ScrollViewer::vertical_offset(&scroll) + f64::from(self.place(name).y - place(&scroll).y);
            ScrollViewer::scroll_to_vertical_offset(&scroll, offset).expect("scroll");
            self.rest();
            let (part, view) = (self.place(name), place(&scroll));
            assert!(part.y >= view.y && part.y + part.height <= view.y + view.height, "{name}: {part:?} in {view:?}");
        }

        fn press(&mut self, at: Point) -> Finger {
            let mut finger = self.host.finger();
            finger.press(&mut self.host, at.0, at.1).expect("press");
            self.frames(1);
            finger
        }

        /// Moves in ten steps, one in each frame.
        fn slide(&mut self, finger: &mut Finger, from: Point, to: Point) {
            for step in 1..=10 {
                let part = f64::from(step) / 10.0;
                let at = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
                finger.move_to(&mut self.host, at.0, at.1).expect("move");
                self.frames(1);
            }
        }

        fn lift(&mut self, mut finger: Finger) {
            finger.release(&mut self.host).expect("release");
        }

        /// Lifts a finger that stood still, so that nothing glides.
        fn stop_and_lift(&mut self, finger: Finger) {
            self.frames(30);
            self.lift(finger);
            self.rest();
        }

        fn tap(&mut self, at: Point) {
            let finger = self.press(at);
            self.lift(finger);
            self.frames(30);
        }

        fn menus(&self) -> usize {
            VisualTreeHelper::get_open_popups(self.host.content_root()).len()
        }

        /// Check 2: a hold opens the menu, it stays open after the release, and each item runs.
        pub fn a_hold_opens_the_menu(&mut self, name: &str, menu: &str) {
            if name == "TouchHoldInside" {
                self.bring(name);
            }
            for (index, item) in ["First", "Second"].into_iter().enumerate() {
                let before = self.text("TouchStatus");
                let finger = self.press(center(self.place(name)));
                self.frames(60);
                if name == "TouchHoldInside" {
                    // WinUI waits 500 ms more in something that can pan, so that a pan can still start
                    // (winui@14364e6c ContextMenuProcessor.cpp:21, 78-113).
                    assert_eq!(self.menus(), 0, "{name}: not open yet after one second");
                    self.frames(24);
                }
                assert_eq!(self.menus(), 1, "{name}: open before the release");
                self.lift(finger);
                self.frames(30);
                assert_eq!(self.menus(), 1, "{name}: still open after the release");
                assert_eq!(self.text("TouchStatus"), before, "{name}: nothing ran yet");
                let popup = VisualTreeHelper::get_open_popups(self.host.content_root()).remove(0);
                let child = uno_element::Popup::child(&popup).expect("the menu");
                let label = format!("{item} {menu}");
                let items = descendants(&child, TYPE_MENUFLYOUTITEM);
                assert_eq!(MenuFlyoutItem::text(&items[index]), label);
                self.tap(center(place(&items[index])));
                assert_eq!(self.menus(), 0, "{name}: closed after the tap");
                assert!(self.text("TouchStatus").ends_with(&format!(": {label}")), "{}", self.text("TouchStatus"));
                assert_ne!(self.text("TouchStatus"), before);
            }
        }

        fn viewer_of(&self, name: &str) -> Element {
            descendants(&self.named(name), TYPE_SCROLLVIEWER).remove(0)
        }

        /// The row that is drawn at this height, and its top.
        fn row_at(&self, y: f64) -> (u32, f64) {
            let list = self.named("TouchList");
            (0..1000)
                .filter_map(|row| Some((row, place(&ItemsControl::container_from_index(&list, row)?))))
                .find(|(_, place)| f64::from(place.y) <= y && y < f64::from(place.y + place.height))
                .map(|(row, place)| (row, f64::from(place.y)))
                .expect("a row under the finger")
        }

        /// The color of a row, beside its text.
        fn color_of(&self, row: u32) -> [u8; 4] {
            let row = place(&ItemsControl::container_from_index(&self.named("TouchList"), row).expect("the row is near"));
            let (x, y) = ((row.x + row.width * 0.8) as usize, (row.y + row.height / 2.0) as usize);
            let at = (y * self.width + x) * 4;
            self.host.pixels()[at..at + 4].try_into().expect("a pixel")
        }

        /// Point 1: the row stays under the finger.
        pub fn the_list_follows_the_finger(&mut self) {
            self.bring("TouchList");
            let page = ScrollViewer::vertical_offset(&self.named("TouchScroll"));
            let (x, y) = center(self.place("TouchList"));
            let pressed = self.row_at(y).0;
            let mut finger = self.press((x, y));
            // The first 10 px decide that it is a pan; they move nothing.
            self.slide(&mut finger, (x, y), (x, y - 20.0));
            let (row, top) = self.row_at(y - 20.0);
            for (from, to) in [(-20.0, -120.0), (-120.0, -60.0)] {
                self.slide(&mut finger, (x, y + from), (x, y + to));
                let (now, at) = self.row_at(y + to);
                assert_eq!(now, row, "the row stays under the finger");
                let moved = at - top;
                assert!((moved - (to + 20.0)).abs() <= 1.0, "the finger moved {} px, the row {moved}", to + 20.0);
            }
            self.stop_and_lift(finger);
            assert_eq!(self.row_at(y - 60.0).0, row, "it stays where the finger left it");
            // The row where the drag began looks like the one below it (the text is at the left).
            assert_eq!(self.color_of(pressed), self.color_of(pressed + 1), "row {pressed} goes back to rest");
            assert_eq!(ScrollViewer::vertical_offset(&self.named("TouchScroll")), page, "the page stands still");
        }

        /// Point 1: a flick goes on after the finger, and ends.
        pub fn a_flick_glides_and_stops(&mut self) {
            self.bring("TouchList");
            let viewer = self.viewer_of("TouchList");
            let (x, y) = center(self.place("TouchList"));
            let mut finger = self.press((x, y));
            self.slide(&mut finger, (x, y), (x, y - 100.0));
            let released = ScrollViewer::vertical_offset(&viewer);
            self.lift(finger);
            self.rest();
            let rested = ScrollViewer::vertical_offset(&viewer);
            assert!(rested > released, "it glides on from {released} to {rested}");
            self.frames(30);
            assert_eq!(ScrollViewer::vertical_offset(&viewer), rested, "it stands still");
        }

        /// Point 1, on Windows: the arrow moves the list by 16 px, the track by a page.
        pub fn the_mouse_clicks_the_scroll_bar(&mut self) {
            self.bring("TouchList");
            let list = self.place("TouchList");
            let part = |owner: &Owner, name: &str| {
                let viewer = owner.viewer_of("TouchList");
                let bar = all(&viewer).into_iter().find(|part| name_of(part) == "VerticalScrollBar").expect("the bar");
                all(&bar).into_iter().find(|part| name_of(part) == name).unwrap_or_else(|| panic!("no {name}"))
            };
            let bar = f64::from(list.x + list.width) - 6.0;
            let mut mouse = self.host.mouse();
            for (name, expected) in [("VerticalSmallIncrease", 16.0), ("VerticalLargeIncrease", f64::from(list.height))] {
                // The bar grows under the mouse before its parts can be hit.
                mouse.move_to(&mut self.host, bar, center(list).1).expect("move");
                self.frames(60);
                let at = center(place(&part(self, name)));
                let (row, top) = self.row_at(center(list).1);
                mouse.move_to(&mut self.host, at.0, at.1).expect("move");
                mouse.press(&mut self.host, at.0, at.1).expect("press");
                mouse.release(&mut self.host).expect("release");
                self.rest();
                let row = ItemsControl::container_from_index(&self.named("TouchList"), row).expect("the row is near");
                let moved = top - f64::from(place(&row).y);
                assert!((moved - expected).abs() <= 1.0, "{name}: moved by {moved} instead of {expected}");
            }
            mouse.move_to(&mut self.host, 1.0, 1.0).expect("move away");
            self.frames(60);
        }

        /// Point 2: five slow swipes and five fast ones, each turns one page.
        pub fn one_swipe_turns_one_page(&mut self) {
            self.bring("TouchFlip");
            let flip = self.named("TouchFlip");
            let view = self.place("TouchFlip");
            let (middle, y) = center(view);
            let mut page = 0;
            // The part of the page that the finger crosses, and the frames between two moves.
            for (part, wait) in [(0.7, 8), (0.3, 1)] {
                for forward in [true, true, false, true, false] {
                    page += if forward { 1 } else { -1 };
                    let way = f64::from(view.width) * if forward { part } else { -part };
                    let mut finger = self.press((middle + way / 2.0, y));
                    for step in 1..=6 {
                        let x = middle + way / 2.0 - way * f64::from(step) / 6.0;
                        finger.move_to(&mut self.host, x, y).expect("move");
                        self.frames(wait);
                    }
                    self.lift(finger);
                    self.rest();
                    let swipe = format!("{part} of a page, {wait} frames for each move, to page {page}");
                    assert_eq!(Selector::selected_index(&flip), page, "{swipe}");
                    let shown = ItemsControl::container_from_index(&flip, page as u32).expect("the page");
                    assert!((place(&shown).x - view.x).abs() < 1.0, "{swipe}: it stands at {:?}", place(&shown));
                }
            }
        }

        /// Point 3: let go beside the button it does not count, back on the button it does.
        pub fn a_button_counts_only_over_it(&mut self) {
            self.bring("TouchButton");
            let button = self.named("TouchButton");
            let at = center(self.place("TouchButton"));
            // To the side: up or down, the page would take the finger.
            let beside = (at.0 + f64::from(self.place("TouchButton").width), at.1);
            let mut finger = self.press(at);
            assert!(ButtonBase::is_pressed(&button), "pressed");
            self.slide(&mut finger, at, beside);
            assert!(!ButtonBase::is_pressed(&button), "at rest as soon as the finger is beside it");
            assert_eq!(UIElement::pointer_captures(&button).len(), 1, "no pan has taken the finger");
            self.lift(finger);
            self.frames(30);
            assert_eq!(text_of(&button), "Clicked 0 times", "let go beside it");

            let mut finger = self.press(at);
            self.slide(&mut finger, at, beside);
            self.slide(&mut finger, beside, at);
            assert!(ButtonBase::is_pressed(&button), "pressed again");
            self.lift(finger);
            self.frames(30);
            assert_eq!(text_of(&button), "Clicked 1 times", "let go back on it");
            self.tap(at);
            assert_eq!(text_of(&button), "Clicked 2 times", "a tap");
        }

        /// Point 4: the number stays between the fingers, one finger goes on moving the picture, and a
        /// button in it can be tapped.
        pub fn two_fingers_zoom(&mut self) {
            self.bring("TouchZoom");
            let zoom = self.named("TouchZoom");
            let number = descendants(&self.named("TouchNumbers"), TYPE_TEXTBLOCK)
                .into_iter()
                .find(|text| text_of(text) == "8")
                .expect("the number 8");
            let (x, y) = center(place(&number));
            let mut left = self.host.finger_with_id(1);
            let mut right = self.host.finger_with_id(2);
            left.press(&mut self.host, x - 30.0, y).expect("press");
            right.press(&mut self.host, x + 30.0, y).expect("press");
            self.frames(1);
            let spread = |owner: &mut Owner, left: &mut Finger, right: &mut Finger, half: f64| {
                left.move_to(&mut owner.host, x - half, y).expect("move");
                right.move_to(&mut owner.host, x + half, y).expect("move");
                owner.frames(1);
            };
            // A pinch starts after 10 px; they are not made up for.
            spread(self, &mut left, &mut right, 40.0);
            let (start, from) = (ScrollViewer::zoom_factor(&zoom), center(place(&number)));
            for step in 1..=10 {
                spread(self, &mut left, &mut right, 40.0 + 4.0 * f64::from(step));
            }
            let (factor, to) = (ScrollViewer::zoom_factor(&zoom), center(place(&number)));
            assert!(factor > start * 1.5, "twice as far apart: zoom from {start} to {factor}");
// The point of the picture between the fingers stays. The number is a little beside it since the
            // start, and this way grows with the picture.
            let grown = f64::from(factor / start);
            for (place, from, to) in [(x, from.0, to.0), (y, from.1, to.1)] {
                let expected = place + (from - place) * grown;
                assert!((to - expected).abs() <= 1.0, "the number is at {to} instead of {expected}");
            }
            assert!((to.0 - x).abs() < 80.0, "the number is still between the fingers");

            right.release(&mut self.host).expect("release");
            self.frames(1);
            let end = (x - 80.0, y);
            self.slide(&mut left, end, (end.0 + 30.0, end.1 + 30.0));
            let moved = center(place(&number));
            assert!(
                (moved.0 - to.0 - 30.0).abs() <= 1.5 && (moved.1 - to.1 - 30.0).abs() <= 1.5,
                "one finger goes on: the number went from {to:?} to {moved:?}"
            );
            assert_eq!(ScrollViewer::zoom_factor(&zoom), factor, "one finger does not zoom");
            self.stop_and_lift(left);

            // Pulls the corner with the button into view.
            for _ in 0..3 {
                let (button, view) = (self.place("TouchButtonA"), self.place("TouchZoom"));
                if button.x >= view.x && button.y >= view.y {
                    break;
                }
                let middle = center(view);
                let mut finger = self.press(middle);
                self.slide(&mut finger, middle, (middle.0 + 90.0, middle.1 + 90.0));
                self.stop_and_lift(finger);
            }
            assert!(ScrollViewer::zoom_factor(&zoom) > 1.0, "still zoomed");
            self.tap(center(self.place("TouchButtonA")));
            assert!(self.text("TouchStatus").ends_with(": Button A"), "{}", self.text("TouchStatus"));
        }
    }

    fn all(root: &Element) -> Vec<Element> {
        let mut found = vec![root.clone()];
        for index in 0..VisualTreeHelper::get_children_count(root) as i32 {
            if let Some(child) = VisualTreeHelper::get_child(root, index) {
                found.extend(all(&child));
            }
        }
        found
    }

    fn descendants(root: &Element, ty: u32) -> Vec<Element> {
        all(root).into_iter().filter(|element| element.type_index().0 == ty).collect()
    }

    fn string(value: Value) -> String {
        if let Value::Str(text) = value { text.to_string() } else { String::new() }
    }

    fn name_of(element: &Element) -> String {
        string(element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)))
    }

    fn text_of(element: &Element) -> String {
        if element.type_index().0 == TYPE_TEXTBLOCK {
            string(element.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)))
        } else {
            string(ContentControl::content(element))
        }
    }

    fn center(place: RectF) -> Point {
        (f64::from(place.x + place.width / 2.0), f64::from(place.y + place.height / 2.0))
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
