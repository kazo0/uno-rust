//! Upstream rows that need XAML-loaded pages under the Fluent theme (G8, CTRL-02), run through
//! `support::load_page` in a headless window.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitView_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/AdaptiveTrigger.cpp
//!   uno@2644c82a6f src/Uno.UI.FluentTheme/XamlControlsResources.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_SplitView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs

mod support;

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::layout_controls::split_view::{self, SplitView, SplitViewDisplayMode};
use uno_element::{
    AdaptiveTrigger, FocusManager, FrameworkElement, UIElement, UserControl, VisualState,
    VisualStateGroup, VisualStateManager,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_BUTTON;
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::resource_dictionary::ResourceKey;
use uno_styling::{ResourceDictionary, Style};

const SPLIT_VIEW_WIDTH: f64 = 300.0;
const SPLIT_VIEW_HEIGHT: f64 = 200.0;
const TEST_OPEN_PANE_LENGTH: f64 = 150.0;

thread_local! {
    static PANE_OPENED: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn on_pane_opened(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    PANE_OPENED.with(|opened| opened.set(true));
}

/// `content.TransformToVisual(sut).TransformPoint(default).X`.
fn x_in(content: &Strong<DependencyObject>, sut: &Strong<DependencyObject>) -> f64 {
    UIElement::transform_to_visual(content, Some(sut)).offset_x
}

fn named(root: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no {name}"))
}

/// `[DataRow(false)]` and `[DataRow(true)]`.
#[test]
fn when_adaptive_trigger_inline_deactivates_content_spans_full_width() {
    for start_open in [false, true] {
        // The SamplesApp shell: local Overlay, an AdaptiveTrigger setter switching to Inline on wide windows.
        let xaml = format!(
            r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
      Width="{SPLIT_VIEW_WIDTH}" Height="{SPLIT_VIEW_HEIGHT}">
    <SplitView x:Name="SplitView" DisplayMode="Overlay" OpenPaneLength="{TEST_OPEN_PANE_LENGTH}" IsPaneOpen="{start_open}">
        <SplitView.Pane><Border Background="Red" /></SplitView.Pane>
        <SplitView.Content><Border x:Name="ContentBorder" Background="Blue" /></SplitView.Content>
    </SplitView>
    <VisualStateManager.VisualStateGroups>
        <VisualStateGroup>
            <VisualState x:Name="TabletState">
                <VisualState.StateTriggers>
                    <AdaptiveTrigger MinWindowWidth="0" />
                </VisualState.StateTriggers>
                <VisualState.Setters>
                    <Setter Target="SplitView.DisplayMode" Value="Inline" />
                </VisualState.Setters>
            </VisualState>
        </VisualStateGroup>
    </VisualStateManager.VisualStateGroups>
</Grid>"#
        );

        // Like the shell's SampleChooserControl, host the state triggers in a UserControl: WinUI
        // doesn't evaluate them on bare window content.
        let (mut host, root) = support::load_page_wrapped(&xaml, (800.0, 600.0), |root| {
            let user_control = UserControl::create();
            UserControl::set_content(&user_control, Value::Object(root.clone())).expect("Content");
            user_control
        });

        let sut = named(&root, "SplitView");
        let content = named(&root, "ContentBorder");
        let group = VisualStateManager::visual_state_groups(&root).into_iter().next().expect("group");
        let state = VisualStateGroup::states(&group).into_iter().next().expect("state");
        let trigger = VisualState::state_triggers(&state).into_iter().next().expect("trigger");
        assert!(AdaptiveTrigger::is_adaptive_trigger(&trigger));

        assert_eq!(SplitView::display_mode(&sut), SplitViewDisplayMode::Inline);

        if !start_open {
            // The open transition slides the content in.
            PANE_OPENED.with(|opened| opened.set(false));
            split_view::add_pane_opened_handler(&sut, on_pane_opened, std::ptr::null_mut(), None);
            SplitView::set_is_pane_open(&sut, true).expect("IsPaneOpen");
            // `WaitFor(() => opened, timeoutMS: 5000)`: 300 frames on the fake clock. PaneOpened
            // follows the DisplayModeStates transition storyboard, which `run_until_idle` does not
            // wait for.
            host.pump_frames(300).expect("opens");
            assert!(PANE_OPENED.with(Cell::get), "PaneOpened was raised");
        }

        // `WaitForIdle` + `Task.Delay(500)`: ~30 frames on the fake clock.
        host.run_until_idle().expect("idle");
        host.pump_frames(30).expect("500 ms");
        host.run_until_idle().expect("idle");
        assert!((x_in(&content, &sut) - TEST_OPEN_PANE_LENGTH).abs() < 0.5, "Inline: x = {}", x_in(&content, &sut));

        AdaptiveTrigger::set_min_window_width(&trigger, 100_000.0).expect("MinWindowWidth");
        host.run_until_idle().expect("idle");
        assert_eq!(SplitView::display_mode(&sut), SplitViewDisplayMode::Overlay);
        host.pump_frames(30).expect("500 ms");
        host.run_until_idle().expect("idle");

        assert!(SplitView::is_pane_open(&sut));
        assert!(x_in(&content, &sut).abs() < 0.5, "Overlay: x = {}", x_in(&content, &sut));
        let width = UIElement::render_size(&content).width as f64;
        assert!((width - SPLIT_VIEW_WIDTH).abs() < 0.5, "content width {width}");
    }
}

/// `new XamlControlsResources()` contains the implicit Fluent `Button` style, keyed by type.
#[test]
fn when_xaml_controls_resources() {
    let xcr = uno_theme_fluent::install().expect("XamlControlsResources");
    let key = ResourceKey::type_key(TypeIndex(TYPE_BUTTON));
    assert!(ResourceDictionary::contains_key(&xcr, &key, Theme::Light, false));
    match ResourceDictionary::lookup(&xcr, &key, Theme::Light, false) {
        Some(Value::Object(style)) => assert!(Style::is_style(&style), "xcr[typeof(Button)] is a Style"),
        other => panic!("xcr[typeof(Button)] is {other:?}"),
    }
}

/// 08-39 H2: a tap on the first of two stacked Fluent TextBoxes focuses the first one. Each
/// TextBox hosts its text in a ScrollContentPresenter (`ContentElement`) whose `HitTest` is
/// true anywhere in its viewport (ScrollContentPresenter.Managed.cs:234-237), but Uno only
/// asks inside the presenter's bounds, so the second box's presenter must not claim the point.
#[test]
fn tap_first_of_two_text_boxes_focuses_first() {
    let xaml = r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Width="300" Spacing="8">
    <TextBox x:Name="First" />
    <TextBox x:Name="Second" />
</StackPanel>"#;
    let (mut host, root) = support::load_page(xaml, (400.0, 300.0));
    let first = named(&root, "First");
    let second = named(&root, "Second");

    let matrix = UIElement::transform_to_visual(&first, None);
    let size = UIElement::render_size(&first);
    let (x, y) = (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    );
    let mut mouse = host.mouse();
    mouse.tap(&mut host, x, y).expect("tap");
    // The focused TextBox's caret blinks, so the host never idles: pump a few frames instead.
    host.pump_frames(2).expect("frames");

    let focused = FocusManager::get_focused_element(&host.content_root().xaml_root()).expect("focus");
    assert!(focused.ptr_eq(&first), "the tapped TextBox is focused");
    assert!(!focused.ptr_eq(&second), "the later TextBox does not take the tap");
}
