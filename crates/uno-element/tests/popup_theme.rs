//! Theme changes and popups without a parent (TREE-08, RES-05, A11Y-02; plan 11-04): the walk of a
//! system or application theme change, the refresh when a popup opens, and the owner's theme on
//! flyouts and tooltips. All trees are built from code, without Fluent.
//!
//! Written from:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:7701-7805
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Popup.cpp:3496-3555, 4244-4247, 5284-5318
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp:165-290
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp:1535-1593, 2966-3000
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp:2510-2585

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::{
    Border, Button, Canvas, Flyout, FlyoutBase, FrameworkElement, ItemCollection, MenuFlyout,
    MenuFlyoutItem, MenuFlyoutSubItem, Popup, RoutedEventArgs, TextBlock, ToolTip,
    VisualTreeHelper, set_tool_tip,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_BUTTON_FLYOUT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTSIZE, TYPE_FLYOUTPRESENTER,
    TYPE_MENUFLYOUTPRESENTER,
};
use uno_props::events::{EventList, add_handler_record};
use uno_props::theming::register_theme_changed_listener;
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{
    FixedSystemSettings, install_system_settings, notify_system_settings_changed,
};
use uno_styling::{Application, ResourceDictionary, Setter, SetterBaseCollection, Style};
use uno_types::{Color, SizeF};

type Element = Strong<DependencyObject>;

const DEFAULT: i64 = 0;
const LIGHT: i64 = 1;
const DARK: i64 = 2;

// ---- helpers ----

fn apply(settings: FixedSystemSettings) {
    install_system_settings(Arc::new(settings));
    notify_system_settings_changed();
}

fn high_contrast() -> FixedSystemSettings {
    FixedSystemSettings {
        high_contrast: true,
        ..FixedSystemSettings::dark()
    }
}

/// A 200x100 window in the Light theme with an empty `Canvas` as its content.
fn window() -> (TestRoot, Element) {
    apply(FixedSystemSettings::light());
    let root = TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let page = Canvas::create();
    root.set_content(&page);
    root.layout().expect("layout");
    (root, page)
}

fn border_with(child: &Element) -> Element {
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(PROP_BORDER_CHILD),
            Value::Object(child.clone()),
        )
        .expect("Border.Child");
    border
}

fn popup_with(child: &Element) -> Element {
    let popup = Popup::create();
    Popup::set_child(&popup, Some(child)).expect("Popup.Child");
    popup
}

fn set_open(popup: &Element, open: bool) {
    Popup::set_is_open(popup, open).expect("Popup.IsOpen");
}

fn theme_of(element: &Element) -> i64 {
    FrameworkElement::actual_theme(element)
}

fn set_requested(element: &Element, theme: i64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, theme);
}

/// A button on `parent` with a flyout around `content`.
fn button_with_flyout(parent: &Element, content: &Element) -> (Element, Element) {
    let button = Button::create();
    support::append_child(parent, &button);
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content.clone())).expect("Flyout.Content");
    button
        .set_value(
            PropertyIndex(PROP_BUTTON_FLYOUT),
            Value::Object(flyout.clone()),
        )
        .expect("Button.Flyout");
    (button, flyout)
}

fn presenter_style(target: u32, theme: i64) -> Value {
    let style = Style::create_for_target(TypeIndex(target));
    let property = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    let setter = Setter::create_with(property, Value::Enum(theme));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("add setter");
    Value::Object(style)
}

thread_local! {
    static RAISED: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    static NOTIFIED: Cell<u32> = const { Cell::new(0) };
    static TO_CLOSE: RefCell<Option<Element>> = const { RefCell::new(None) };
    static TO_OPEN: RefCell<Option<Element>> = const { RefCell::new(None) };
}

extern "C" fn record_raised(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    RAISED.with_borrow_mut(|raised| raised.push(FrameworkElement::actual_theme(sender)));
}

fn on_theme_changed(
    element: &Element,
    handler: extern "C" fn(*mut c_void, &DependencyObject, &mut RoutedEventArgs),
) {
    let event = FrameworkElement::ACTUAL_THEME_CHANGED;
    add_handler_record(element, event, handler, std::ptr::null_mut(), None, false);
}

/// The themes `ActualThemeChanged` was raised for since the last call.
fn take_raised() -> Vec<i64> {
    RAISED.with_borrow_mut(std::mem::take)
}

fn count_notification(_: *mut c_void, _: &DependencyObject, _: Theme, _: Theme) {
    NOTIFIED.set(NOTIFIED.get() + 1);
}

/// Counts the walks that reach `element`, also those that keep its theme.
fn count_walks(element: &Element) {
    register_theme_changed_listener(element, count_notification, std::ptr::null_mut());
}

// ---- the walk ----

#[test]
fn an_open_popup_without_a_parent_hears_theme_changes() {
    let (_root, _page) = window();
    let child = Border::create();
    let popup = popup_with(&child);
    set_open(&popup, true);
    on_theme_changed(&child, record_raised);
    count_walks(&child);

    take_raised();
    NOTIFIED.set(0);
    apply(FixedSystemSettings::dark());
    assert_eq!((theme_of(&popup), theme_of(&child)), (DARK, DARK));
    assert_eq!(take_raised(), [DARK], "raised once");
    assert_eq!(NOTIFIED.take(), 1, "one walk reaches the child");

    // The base theme stays, so the walk has to be forced.
    apply(high_contrast());
    assert!(take_raised().is_empty(), "the theme did not change");
    assert_eq!(NOTIFIED.take(), 1, "high contrast refreshes the child");
}

#[test]
fn a_closed_popup_without_a_parent_takes_the_theme_when_it_opens() {
    let (_root, _page) = window();
    let child = Border::create();
    let popup = popup_with(&child);
    set_open(&popup, true);
    set_open(&popup, false);
    on_theme_changed(&child, record_raised);
    count_walks(&child);

    take_raised();
    apply(FixedSystemSettings::dark());
    set_open(&popup, true);
    assert_eq!((theme_of(&popup), theme_of(&child)), (DARK, DARK));
    assert_eq!(take_raised(), [DARK], "raised once");

    set_open(&popup, false);
    apply(high_contrast());
    NOTIFIED.set(0);
    set_open(&popup, true);
    assert_eq!(
        NOTIFIED.take(),
        1,
        "high contrast refreshes the child when the popup opens"
    );
}

#[test]
fn a_child_set_while_the_popup_was_closed_takes_the_theme() {
    let (_root, _page) = window();
    let old = Border::create();
    let popup = popup_with(&Border::create());
    set_open(&popup, true);
    apply(FixedSystemSettings::dark());
    set_open(&popup, false);
    // `old` got its theme elsewhere, before the change.
    uno_props::notify_theme_changed(&old, Theme::Light);
    Popup::set_child(&popup, Some(&old)).expect("Popup.Child");
    set_open(&popup, true);
    assert_eq!(theme_of(&old), DARK);
}

#[test]
fn a_popup_with_a_parent_is_notified_once() {
    let (_root, page) = window();
    let child = Border::create();
    let popup = popup_with(&child);
    support::append_child(&page, &popup);
    set_open(&popup, true);
    on_theme_changed(&child, record_raised);
    count_walks(&child);

    take_raised();
    NOTIFIED.set(0);
    apply(FixedSystemSettings::dark());
    assert_eq!(theme_of(&child), DARK);
    assert_eq!(take_raised(), [DARK], "raised once");
    assert_eq!(
        NOTIFIED.take(),
        1,
        "only the parent's walk reaches the child"
    );
}

#[test]
fn application_requested_theme_reaches_a_popup_without_a_parent() {
    let (_root, _page) = window();
    let child = Border::create();
    let popup = popup_with(&child);
    set_open(&popup, true);
    on_theme_changed(&child, record_raised);
    Application::set_requested_theme(1).expect("ApplicationTheme.Dark");
    assert_eq!(take_raised(), [DARK], "open");
    set_open(&popup, false);
    Application::set_requested_theme(0).expect("ApplicationTheme.Light");
    set_open(&popup, true);
    assert_eq!(take_raised(), [LIGHT], "closed, then opened");
}

/// The page reaches the content of a flyout through `Button.Flyout` and `Flyout.Content`, the
/// popup reaches it through the presenter.
#[test]
fn flyout_content_is_notified_once() {
    let (root, page) = window();
    let content = Border::create();
    let (button, flyout) = button_with_flyout(&page, &content);
    root.layout().expect("layout");
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    on_theme_changed(&content, record_raised);
    count_walks(&content);

    take_raised();
    NOTIFIED.set(0);
    apply(FixedSystemSettings::dark());
    assert_eq!(theme_of(&content), DARK);
    assert_eq!(take_raised(), [DARK], "open: raised once");
    assert_eq!(NOTIFIED.take(), 1, "open: one walk");

    FlyoutBase::hide(&flyout);
    apply(FixedSystemSettings::light());
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    assert_eq!(theme_of(&content), LIGHT);
    assert_eq!(take_raised(), [LIGHT], "closed, then opened: raised once");
}

/// WinUI's walk skips a property value that is a live UIElement (Theming.cpp:215-226, 246-252):
/// its own tree notifies it. Else the page's theme would replace the presenter's.
#[test]
fn the_page_does_not_overwrite_the_theme_of_open_flyout_content() {
    let (root, page) = window();
    let content = Border::create();
    let (button, flyout) = button_with_flyout(&page, &content);
    Flyout::set_flyout_presenter_style(&flyout, presenter_style(TYPE_FLYOUTPRESENTER, DARK))
        .expect("FlyoutPresenterStyle");
    root.layout().expect("layout");
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    assert_eq!(theme_of(&content), DARK);
    for settings in [high_contrast(), FixedSystemSettings::light()] {
        apply(settings);
        assert_eq!(theme_of(&content), DARK);
    }
    // A walk that starts at the page.
    set_requested(&page, DARK);
    set_requested(&page, LIGHT);
    assert_eq!(theme_of(&content), DARK);
}

extern "C" fn close_and_open(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some(popup) = TO_CLOSE.take() {
        set_open(&popup, false);
    }
    if let Some(popup) = TO_OPEN.take() {
        set_open(&popup, true);
    }
}

/// T-11-09: the walk works on a collected list and holds no borrow.
#[test]
fn a_handler_may_close_and_open_popups_during_the_walk() {
    let (root, _page) = window();
    let children = [Border::create(), Border::create(), Border::create()];
    let popups = children.each_ref().map(popup_with);
    on_theme_changed(&children[0], close_and_open);
    // The handler closes its own popup, then one the walk has yet to reach.
    for (close, settings, theme) in [
        (&popups[0], FixedSystemSettings::dark(), DARK),
        (&popups[1], FixedSystemSettings::light(), LIGHT),
    ] {
        set_open(&popups[0], true);
        set_open(&popups[1], true);
        set_open(&popups[2], false);
        TO_CLOSE.set(Some(close.clone()));
        TO_OPEN.set(Some(popups[2].clone()));
        apply(settings);
        assert!(!Popup::is_open(close), "the handler closed it");
        assert!(Popup::is_open(&popups[2]), "the handler opened it");
        assert_eq!(theme_of(&children[1]), theme, "the walk goes on");
        assert_eq!(
            theme_of(&children[2]),
            theme,
            "the opened popup has the new theme"
        );
        root.layout().expect("layout");
    }
}

/// The refresh at open raises `ActualThemeChanged`, whose handler may close that popup.
#[test]
fn a_handler_may_close_the_popup_that_is_opening() {
    let (root, page) = window();
    let content = Border::create();
    let (button, flyout) = button_with_flyout(&page, &content);
    root.layout().expect("layout");
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    let popup = VisualTreeHelper::get_open_popups(&root.content_root()).remove(0);
    FlyoutBase::hide(&flyout);
    apply(FixedSystemSettings::dark());
    on_theme_changed(&popup, close_and_open);
    TO_CLOSE.set(Some(popup.clone()));
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    assert!(!Popup::is_open(&popup));
    assert!(
        !FlyoutBase::is_open(&flyout),
        "the flyout does not think it is open"
    );
    root.layout().expect("layout");
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    assert!(FlyoutBase::is_open(&flyout));
}

// ---- the old text colour ----

/// The colours of the text drawn in a frame.
fn drawn_colors(root: &TestRoot, factory: &SkiaDrawingFactory) -> Vec<[u8; 4]> {
    root.layout().expect("layout");
    let snapshot =
        uno_element::composition_target::frame(&root.content_root(), factory, 0).unwrap();
    let (width, height) = snapshot.size_px;
    let mut target = factory.create_software_target(width, height).unwrap();
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let mut colors = target.read_pixels().as_chunks::<4>().0.to_vec();
    colors.sort_unstable();
    colors.dedup();
    colors
}

fn install_default_text_brushes() {
    let dictionary = ResourceDictionary::create();
    for (name, color) in [
        ("Light", Color::from_argb(255, 255, 0, 0)),
        ("Dark", Color::from_argb(255, 0, 255, 0)),
    ] {
        let brush = SolidColorBrush::create();
        brush
            .set_value(
                PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
                Value::Struct(StructValue::Color(color)),
            )
            .unwrap();
        let theme = ResourceDictionary::create();
        let key = "DefaultTextForegroundThemeBrush".into();
        ResourceDictionary::insert(&theme, key, Value::Object(brush));
        ResourceDictionary::add_theme_dictionary(&dictionary, name, theme).unwrap();
    }
    ResourceDictionary::merge(&Application::resources(), &dictionary).expect("merge app resources");
}

#[test]
fn text_in_a_reopened_popup_is_drawn_in_the_new_colour() {
    support::install_committed_fonts();
    install_default_text_brushes();
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    let (root, _page) = window();
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str("HHHH".into())).unwrap();
    support::set_f64(&text, PROP_TEXTBLOCK_FONTSIZE, 32.0);
    let popup = popup_with(&border_with(&text));
    set_open(&popup, true);
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let colors = drawn_colors(&root, &factory);
    assert!(
        colors.contains(&red) && !colors.contains(&green),
        "light: {colors:?}"
    );

    set_open(&popup, false);
    drawn_colors(&root, &factory);
    apply(FixedSystemSettings::dark());
    set_open(&popup, true);
    let colors = drawn_colors(&root, &factory);
    assert!(
        colors.contains(&green) && !colors.contains(&red),
        "dark: {colors:?}"
    );
}

// ---- the owner's theme ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Flyout,
    Menu,
    ToolTip,
}

const KINDS: [Kind; 3] = [Kind::Flyout, Kind::Menu, Kind::ToolTip];

impl Kind {
    fn create(self) -> Element {
        match self {
            Kind::Flyout => {
                let flyout = Flyout::create();
                Flyout::set_content(&flyout, Value::Object(Border::create())).expect("Content");
                flyout
            }
            Kind::Menu => {
                let menu = MenuFlyout::create();
                let item = Value::Object(MenuFlyoutItem::create());
                ItemCollection::append(&MenuFlyout::items(&menu), item);
                menu
            }
            Kind::ToolTip => ToolTip::create(),
        }
    }

    /// Shows `object` for `target`; the presenter, or the tooltip itself.
    fn show(self, root: &TestRoot, object: &Element, target: &Element) -> Element {
        if self == Kind::ToolTip {
            set_tool_tip(target, Value::Object(object.clone())).expect("SetToolTip");
            ToolTip::set_is_open(object, true).expect("IsOpen");
        } else {
            FlyoutBase::show_at(object, target).expect("ShowAt");
        }
        root.layout().expect("layout");
        let popups = VisualTreeHelper::get_open_popups(&root.content_root());
        Popup::child(popups.first().expect("an open popup")).expect("a child")
    }

    fn hide(self, object: &Element) {
        if self == Kind::ToolTip {
            ToolTip::set_is_open(object, false).expect("IsOpen");
        } else {
            FlyoutBase::hide(object);
        }
    }

    /// Lets the app set the theme of the presenter.
    fn set_app_theme(self, object: &Element, theme: i64) {
        match self {
            Kind::Flyout => {
                let style = presenter_style(TYPE_FLYOUTPRESENTER, theme);
                Flyout::set_flyout_presenter_style(object, style).expect("style");
            }
            Kind::Menu => {
                let style = presenter_style(TYPE_MENUFLYOUTPRESENTER, theme);
                MenuFlyout::set_menu_flyout_presenter_style(object, style).expect("style");
            }
            Kind::ToolTip => set_requested(object, theme),
        }
    }
}

/// A `Canvas` with `theme` on `parent`, and a target on it.
fn region(parent: &Element, theme: i64) -> (Element, Element) {
    let region = Canvas::create();
    set_requested(&region, theme);
    support::append_child(parent, &region);
    let target = Border::create();
    support::append_child(&region, &target);
    (region, target)
}

#[test]
fn a_popup_takes_the_nearest_requested_theme_above_its_owner() {
    for kind in KINDS {
        let (root, page) = window();
        let (dark, in_dark) = region(&page, DARK);
        let (_light, in_light) = region(&dark, LIGHT);
        let (_default, in_default) = region(&dark, DEFAULT);
        let (_none, without) = region(&page, DEFAULT);
        for (target, theme, label) in [
            (&in_dark, DARK, "a Dark region"),
            (&in_light, LIGHT, "Light inside Dark"),
            (&in_default, DARK, "Default inside Dark"),
            (&without, LIGHT, "no region"),
        ] {
            let object = kind.create();
            let shown = kind.show(&root, &object, target);
            assert_eq!(theme_of(&shown), theme, "{kind:?}: {label}");
            kind.hide(&object);
        }
    }
}

#[test]
fn an_open_popup_follows_the_requested_theme_above_its_owner() {
    for kind in KINDS {
        let (root, page) = window();
        let (region, target) = region(&page, DEFAULT);
        let object = kind.create();
        let shown = kind.show(&root, &object, &target);
        for theme in [DARK, LIGHT, DARK] {
            set_requested(&region, theme);
            assert_eq!(theme_of(&shown), theme, "{kind:?}");
        }
        set_requested(&region, DEFAULT);
        assert_eq!(theme_of(&shown), LIGHT, "{kind:?}: the app theme again");
        apply(FixedSystemSettings::dark());
        assert_eq!(
            theme_of(&shown),
            DARK,
            "{kind:?}: and it follows the app theme"
        );
    }
}

#[test]
fn a_popup_shown_on_another_owner_drops_the_theme_of_the_first() {
    for kind in KINDS {
        let (root, page) = window();
        let (_dark, in_dark) = region(&page, DARK);
        let (_none, without) = region(&page, DEFAULT);
        let object = kind.create();
        let shown = kind.show(&root, &object, &in_dark);
        assert_eq!(theme_of(&shown), DARK, "{kind:?}");
        kind.hide(&object);
        if kind == Kind::ToolTip {
            set_tool_tip(&in_dark, Value::Null).expect("SetToolTip");
        }
        let shown = kind.show(&root, &object, &without);
        assert_eq!(theme_of(&shown), LIGHT, "{kind:?}");
    }
}

#[test]
fn a_theme_that_the_app_set_stays() {
    for kind in KINDS {
        let (root, page) = window();
        let (region, target) = region(&page, DARK);
        let object = kind.create();
        kind.set_app_theme(&object, LIGHT);
        for _ in 0..2 {
            let shown = kind.show(&root, &object, &target);
            assert_eq!(theme_of(&shown), LIGHT, "{kind:?}");
            set_requested(&region, DEFAULT);
            set_requested(&region, DARK);
            assert_eq!(
                theme_of(&shown),
                LIGHT,
                "{kind:?}: after a change above the owner"
            );
            kind.hide(&object);
        }
    }
}

#[test]
fn a_popup_opened_from_a_flyout_takes_its_theme() {
    for kind in KINDS {
        let (root, page) = window();
        let (region, target) = region(&page, DARK);
        let inner_target = Border::create();
        let outer = Flyout::create();
        Flyout::set_content(&outer, Value::Object(inner_target.clone())).expect("Content");
        FlyoutBase::show_at(&outer, &target).expect("ShowAt");
        root.layout().expect("layout");
        let object = kind.create();
        let shown = kind.show(&root, &object, &inner_target);
        assert_eq!(theme_of(&shown), DARK, "{kind:?}");
        set_requested(&region, LIGHT);
        assert_eq!(theme_of(&shown), LIGHT, "{kind:?}: follows");
    }
}

#[test]
fn a_sub_menu_has_the_theme_of_its_menu() {
    let (root, page) = window();
    let (region, target) = region(&page, DARK);
    let menu = MenuFlyout::create();
    let more = MenuFlyoutSubItem::create();
    let nested = MenuFlyoutSubItem::create();
    let item = Value::Object(MenuFlyoutItem::create());
    ItemCollection::append(&MenuFlyoutSubItem::items(&nested), item);
    ItemCollection::append(
        &MenuFlyoutSubItem::items(&more),
        Value::Object(nested.clone()),
    );
    ItemCollection::append(&MenuFlyout::items(&menu), Value::Object(more.clone()));
    let mut shown = vec![Kind::Menu.show(&root, &menu, &target)];
    for item in [&more, &nested] {
        MenuFlyoutSubItem::open(item);
        root.layout().expect("layout");
        let popup = VisualTreeHelper::get_open_popups(&root.content_root()).remove(0);
        shown.push(Popup::child(&popup).expect("a child"));
    }
    let themes = || shown.iter().map(theme_of).collect::<Vec<_>>();
    assert_eq!(themes(), [DARK; 3]);
    set_requested(&region, LIGHT);
    assert_eq!(themes(), [LIGHT; 3], "open menus follow");
    set_requested(&region, DARK);
    set_requested(&region, DEFAULT);
    assert_eq!(themes(), [LIGHT; 3], "the app theme again");
}

fn handler_count(element: &DependencyObject) -> usize {
    element
        .event_list::<EventList, _>(|list| list.records.len())
        .unwrap_or(0)
}

/// T-11-10: the handler on the owner lives only while the popup is open.
#[test]
fn a_closed_popup_leaves_no_handler_and_everything_can_be_dropped() {
    extern "C" fn hide_flyout(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        let _ = ctx;
        if let Some(flyout) = TO_CLOSE.take() {
            FlyoutBase::hide(&flyout);
        }
    }
    for kind in KINDS {
        let (root, page) = window();
        let (region, target) = region(&page, DARK);
        let object = kind.create();
        if kind == Kind::ToolTip {
            set_tool_tip(&target, Value::Object(object.clone())).expect("SetToolTip");
        }
        let before = handler_count(&target);
        for _ in 0..2 {
            kind.show(&root, &object, &target);
            assert_eq!(handler_count(&target), before + 1, "{kind:?}: open");
            kind.hide(&object);
            assert_eq!(handler_count(&target), before, "{kind:?}: closed");
        }
        if kind != Kind::ToolTip {
            // A flyout that a handler hides while it opens.
            FlyoutBase::add_opening_handler(&object, hide_flyout, std::ptr::null_mut(), None);
            TO_CLOSE.set(Some(object.clone()));
            FlyoutBase::show_at(&object, &target).expect("ShowAt");
            assert!(!FlyoutBase::is_open(&object));
            assert_eq!(handler_count(&target), before, "{kind:?}: never opened");
        }
        // The owner leaves the tree while the popup is open.
        kind.show(&root, &object, &target);
        let children = uno_element::Panel::children(&page).expect("children");
        uno_element::UIElementCollection::clear(&children).expect("clear");
        root.layout().expect("layout");
        root.pump();
        assert_eq!(handler_count(&target), before, "{kind:?}: the owner left");
        let weak = [object.downgrade(), target.downgrade(), region.downgrade()];
        drop((object, target, region));
        root.pump();
        for (index, weak) in weak.iter().enumerate() {
            assert!(weak.upgrade().is_none(), "{kind:?}: {index} is alive");
        }
    }
}
