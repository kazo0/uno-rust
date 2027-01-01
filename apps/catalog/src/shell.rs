//! The catalog shell (D-02, WinUI Gallery layout): a `NavigationView` with one item per control
//! family, a header naming the current family and the settings item in the pane footer, hosting
//! a `Frame` that navigates to each family's registered `Page` subclass.
//!
//! NavigationView never navigates by itself; the shell's `SelectionChanged` handler calls
//! `Frame.Navigate(pageType)` and loads the page's XAML into the new page, which is what a
//! Gallery-style app's code-behind does.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::dialogs::content_dialog::ContentDialog;
use uno_element::navigation::{Frame, NavigationView, NavigationViewItem, NavigationViewSelectionChangedEventArgs};
use uno_element::{
    ContentControl, Control, EventIndex, FrameworkElement, ItemCollection, RoutedEventArgs, UIElement,
    VisualTreeHelper,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_TAG, TYPE_BUTTON, TYPE_CONTENTDIALOG,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};

use crate::{pages, settings};

/// The catalog window size in DIPs (headless renders and the Win32 window).
pub const WINDOW: (f32, f32) = (1024.0, 720.0);

struct ShellState {
    nav: Strong<DependencyObject>,
    frame: Strong<DependencyObject>,
    current: Option<&'static str>,
    error: Option<String>,
}

thread_local! {
    static SHELL: RefCell<Option<ShellState>> = const { RefCell::new(None) };
}

/// `App.xaml`'s `<XamlControlsResources/>`: installs the embedded Fluent theme and merges it into
/// `Application.Resources` once.
pub fn install_fluent() -> Result<(), String> {
    #[cfg(feature = "compiled")]
    let dictionary = pages::generated::theme::install();
    #[cfg(not(feature = "compiled"))]
    let dictionary = uno_theme_fluent::install().map_err(|e| format!("Fluent theme: {e}"))?;
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).map_err(|e| format!("merge Fluent: {e:?}"))?;
    }
    Ok(())
}

/// Installs the Fluent theme and the page registry, then builds the shell and returns its root
/// (the window content). Call on the UI thread once its dispatcher exists.
pub fn startup() -> Result<Strong<DependencyObject>, String> {
    install_fluent()?;
    pages::install()?;
    let nav = NavigationView::create();
    let items = NavigationView::menu_items(&nav).ok_or("NavigationView has no MenuItems")?;
    for family in pages::FAMILIES {
        let item = NavigationViewItem::create();
        ContentControl::set_content(&item, Value::Str((*family).into())).map_err(|e| format!("{e:?}"))?;
        item.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::Str((*family).into()))
            .map_err(|e| format!("{e:?}"))?;
        ItemCollection::append(&items, Value::Object(item));
    }
    let frame = Frame::create();
    ContentControl::set_content(&nav, Value::Object(frame.clone())).map_err(|e| format!("{e:?}"))?;
    UIElement::add_handler(
        &nav,
        EventIndex(EVENT_NAVIGATIONVIEW_SELECTIONCHANGED),
        on_selection_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    SHELL.with(|shell| {
        *shell.borrow_mut() = Some(ShellState {
            nav: nav.clone(),
            frame,
            current: None,
            error: None,
        })
    });
    Ok(nav)
}

/// Lets go of the shell and sets the settings back, for an app that has ended. Another [`startup`] can
/// follow on the same thread.
// The browser part calls it from 15-06 on.
#[cfg(not(target_os = "emscripten"))]
pub fn shutdown() {
    // Outside the borrow: the handlers of the shell read it.
    if let Some(shell) = SHELL.take() {
        // The page holds its frame (`Page.Frame`), and the frame holds the page.
        let _ = ContentControl::set_content(&shell.frame, Value::Null);
    }
    settings::apply(&settings::CatalogSettings::DEFAULT);
}

/// The page name an item stands for: its `Tag`, or `Settings` for the settings item.
fn page_of(item: &Value, is_settings: bool) -> Option<&'static str> {
    if is_settings {
        return Some("Settings");
    }
    let Value::Object(item) = item else { return None };
    let Value::Str(tag) = item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)) else {
        return None;
    };
    pages::all_pages().find(|page| **page == *tag)
}

extern "C" fn on_selection_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(payload) = args.payload::<NavigationViewSelectionChangedEventArgs>() else { return };
    let Some(name) = page_of(&payload.selected_item, payload.is_settings_selected) else { return };
    let result = show(name);
    SHELL.with(|shell| {
        if let Some(state) = shell.borrow_mut().as_mut() {
            match result {
                Ok(()) => state.current = Some(name),
                Err(error) => state.error = Some(error),
            }
        }
    });
}

/// `Frame.Navigate(typeof(<Name>Page))`, then the page's `InitializeComponent` and the header.
fn show(name: &'static str) -> Result<(), String> {
    let (nav, frame) = SHELL
        .with(|shell| shell.borrow().as_ref().map(|state| (state.nav.clone(), state.frame.clone())))
        .ok_or("the shell is not built")?;
    let page_type = pages::page_type(name).ok_or_else(|| format!("unknown page {name}"))?;
    Frame::navigate(&frame, page_type, None).map_err(|e| format!("navigate to {name}: {e:?}"))?;
    let Value::Object(page) = Frame::content(&frame) else {
        return Err(format!("navigating to {name} left no page"));
    };
    pages::load_into(&page, name)?;
    if name == "Settings" {
        settings::wire(&page)?;
    }
    let header = if name == "FlyoutsDialogs" {
        dialog_header(&page)?
    } else {
        Value::Str(name.into())
    };
    NavigationView::set_header(&nav, header).map_err(|e| format!("{e:?}"))
}

fn dialog_header(page: &DependencyObject) -> Result<Value, String> {
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
        return Err("FlyoutsDialogs has no resources".into());
    };
    let Some(Value::Object(header)) = ResourceDictionary::lookup_own(&resources, &ResourceKey::string("DialogHeader")) else {
        return Err("FlyoutsDialogs has no DialogHeader".into());
    };
    // A lazy resource's namescope can belong to its root or to the named child.
    // Match the actual child of this page's panel in either case.
    let button = (0..VisualTreeHelper::get_children_count(&header) as i32)
        .filter_map(|i| VisualTreeHelper::get_child(&header, i))
        .find(|child| {
            child.type_index().0 == TYPE_BUTTON
                && child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) == Value::Str("ShowDialogButton".into())
        })
        .ok_or("FlyoutsDialogs requires a Button named ShowDialogButton")?;
    FrameworkElement::find_name(page, "SampleDialog")
        .filter(|d| d.type_index().0 == TYPE_CONTENTDIALOG)
        .ok_or("FlyoutsDialogs requires a ContentDialog named SampleDialog")?;
    UIElement::add_handler(
        &button, EventIndex(EVENT_BUTTONBASE_CLICK), on_show_dialog, std::ptr::null_mut(), None, false,
    );
    Ok(Value::Object(header))
}

extern "C" fn on_show_dialog(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // The header lives outside the Frame. Ignore a Click from a previous page's launcher.
    let Some(page) = current_page() else { return };
    let Some(nav) = SHELL.with_borrow(|s| s.as_ref().map(|state| state.nav.clone())) else { return };
    let Value::Object(header) = NavigationView::header(&nav) else { return };
    if !sender.parent().is_some_and(|parent| parent.ptr_eq(&header)) {
        return;
    }
    if let Some(dialog) = FrameworkElement::find_name(&page, "SampleDialog")
        && !ContentDialog::is_showing(&dialog)
        && let Err(error) = ContentDialog::show_async(&dialog)
    {
        eprintln!("catalog: could not show SampleDialog: {error:?}");
    }
}

/// Selects the shell item for page `name` (the settings item for `Settings`), which navigates
/// the frame to it, exactly as clicking the item does.
pub fn navigate(name: &str) -> Result<(), String> {
    let nav = SHELL
        .with(|shell| shell.borrow().as_ref().map(|state| state.nav.clone()))
        .ok_or("the shell is not built")?;
    let item = if name == "Settings" {
        // The settings item is a template part: `ApplyTemplate` first when the shell has not
        // been laid out yet (navigating straight to Settings at start-up).
        if matches!(NavigationView::settings_item(&nav), Value::Null) {
            Control::apply_template(&nav).map_err(|e| format!("{e:?}"))?;
        }
        NavigationView::settings_item(&nav)
    } else {
        let items = NavigationView::menu_items(&nav).ok_or("NavigationView has no MenuItems")?;
        (0..ItemCollection::size(&items))
            .filter_map(|index| ItemCollection::get_at(&items, index).ok())
            .find(|item| page_of(item, false) == Some(name))
            .ok_or_else(|| format!("unknown page {name}"))?
    };
    NavigationView::set_selected_item(&nav, item).map_err(|e| format!("{e:?}"))?;
    SHELL.with(|shell| {
        let mut shell = shell.borrow_mut();
        let state = shell.as_mut().ok_or("the shell is not built")?;
        if let Some(error) = state.error.take() {
            return Err(error);
        }
        (state.current == Some(name)).then_some(()).ok_or_else(|| format!("{name} was not navigated to"))
    })
}

/// The page currently shown in the shell's frame.
pub fn current_page() -> Option<Strong<DependencyObject>> {
    let frame = SHELL.with(|shell| shell.borrow().as_ref().map(|state| state.frame.clone()))?;
    match Frame::content(&frame) {
        Value::Object(page) => Some(page),
        _ => None,
    }
}

/// The shell's frame.
pub fn frame() -> Option<Strong<DependencyObject>> {
    SHELL.with(|shell| shell.borrow().as_ref().map(|state| state.frame.clone()))
}
