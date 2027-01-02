//! Try each fault, then use the same window again.
//! cargo run --release -p catalog --example app_faults -- --press 1 --seconds 3
//! Repeat --press to try several buttons in order. Without flags the window stays open.

#[cfg(not(windows))]
fn main() {
    eprintln!("app_faults uses the Windows host");
}

#[cfg(windows)]
fn main() -> Result<(), String> {
    app::run()
}

#[cfg(windows)]
mod app {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::ptr::{null_mut, without_provenance_mut};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use uno_base::Strong;
    use uno_composition::{Compositor, FrameSnapshot};
    use uno_element::commands::CommandBar;
    use uno_element::repeater::{ItemsRepeater, StackLayout};
    use uno_element::scrolling::ScrollViewer;
    use uno_element::selectors::{list_view::ListView, selector};
    use uno_element::{
        Border, ButtonBase, DataTemplate, DoubleCollection, EventIndex, FrameworkElement, Grid, HandlerToken,
        InputResult, ItemCollection, ItemsControl, Line, Panel, RoutedEventArgs, RoutedEventHandlerFn, StackPanel,
        TemplateContext, TemplateFactory, TextBlock, ToolTip, UIElement, UIElementCollection, VariableSizedWrapGrid,
        VisualTreeHelper,
    };
    use uno_host_win32::{ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input};
    use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
    use uno_meta::tables::{
        EVENT_APPBAR_CLOSED, EVENT_APPBAR_OPENED, EVENT_BUTTONBASE_CLICK, EVENT_ITEMSREPEATER_ELEMENTPREPARED,
        EVENT_SCROLLVIEWER_VIEWCHANGED, EVENT_SCROLLVIEWER_VIEWCHANGING, EVENT_SELECTOR_SELECTIONCHANGED,
        EVENT_TOOLTIP_CLOSED, EVENT_TOOLTIP_OPENED, PROP_APPBAR_ISOPEN, PROP_BORDER_BACKGROUND,
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2,
        PROP_SHAPE_STROKE, PROP_SHAPE_STROKEDASHARRAY, PROP_SHAPE_STROKETHICKNESS, PROP_TOOLTIP_ISOPEN,
        PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH,
        PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, TYPE_PANEL,
    };
    use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, UnhandledExceptionEventArgs, Value};
    use uno_styling::{Application, ResourceDictionary};
    use uno_types::SizeF;
    use uno_xaml::XamlReader;
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    const PAGE: &str = r##"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Margin="24" Spacing="12">
        <TextBlock Text="App fault recovery" FontSize="24"/>
        <StackPanel Orientation="Horizontal" Spacing="12">
            <Button x:Name="B0" Content="Still alive"/>
            <TextBlock x:Name="Count" Text="0" VerticalAlignment="Center" Width="52"/>
            <TextBox Width="400" PlaceholderText="Type here after each fault"/>
        </StackPanel>
        <TextBlock x:Name="Errors" Text="No errors yet" Height="152" TextWrapping="Wrap"/>
        <StackPanel Orientation="Horizontal" Spacing="8">
            <Button x:Name="B1" Content="ToolTip"/>
            <Button x:Name="B2" Content="AppBar"/>
            <Button x:Name="B3" Content="Scroll again"/>
            <Button x:Name="B4" Content="Size changed"/>
            <Button x:Name="B5" Content="Loaded"/>
        </StackPanel>
        <StackPanel Orientation="Horizontal" Spacing="8">
            <Button x:Name="B6" Content="Selection"/>
            <Button x:Name="B7" Content="Template"/>
            <Button x:Name="B8" Content="Dashes"/>
            <Button x:Name="B9" Content="Numbers"/>
            <Button x:Name="B10" Content="Brush"/>
        </StackPanel>
        <TextBlock x:Name="Status" Text="Choose a fault, then check the counter and the text box." TextWrapping="Wrap"/>
        <ScrollViewer x:Name="Scroll" Height="62">
            <StackPanel>
                <Border Height="100" Background="#207FAD"/>
                <Border Height="100" Background="#30A58A"/>
                <Border Height="100" Background="#CE7734"/>
            </StackPanel>
        </ScrollViewer>
        <Border x:Name="Sample" Height="108"/>
    </StackPanel>"##;

    type Element = Strong<DependencyObject>;

    thread_local! {
        static ROOT: RefCell<Option<Element>> = const { RefCell::new(None) };
        static ALIVE: Cell<u32> = const { Cell::new(0) };
        static REPORTS: Cell<u32> = const { Cell::new(0) };
        static RECENT: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
        static RUNNING: Cell<usize> = const { Cell::new(0) };
        static PREPARED: Cell<Option<HandlerToken>> = const { Cell::new(None) };
    }

    fn named(name: &str) -> Element {
        ROOT.with_borrow(|root| FrameworkElement::find_name(root.as_ref().unwrap(), name)).expect("page name")
    }

    fn text(name: &str, message: String) {
        TextBlock::set_text(&named(name), Value::Str(message.into())).expect("Text");
    }

    extern "C" fn report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
        args.handled = true;
        REPORTS.set(REPORTS.get() + 1);
        let messages = RECENT.with_borrow_mut(|recent| {
            recent.push_front(format!("{}. {}", REPORTS.get(), args.message));
            recent.truncate(3);
            recent.make_contiguous().join("\n")
        });
        text("Errors", messages);
    }

    fn set(element: &DependencyObject, property: u32, value: Value) {
        element.set_value(PropertyIndex(property), value).expect("sample property");
    }

    fn add(panel: &Element, child: Element) {
        UIElementCollection::append(&Panel::children(panel).expect("children"), Value::Object(child)).expect("append");
    }

    fn on(element: &Element, event: EventIndex, handler: RoutedEventHandlerFn, context: usize) -> HandlerToken {
        UIElement::add_handler(element, event, handler, without_provenance_mut(context), None, false)
    }

    extern "C" fn undo(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let property = ctx.addr() as u32;
        let open = sender.get_value(PropertyIndex(property)) == Value::Bool(true);
        set(sender, property, Value::Bool(!open));
    }

    fn open_and_close(control: Element, property: u32, opened: u32, closed: u32) {
        let tokens = [opened, closed].map(|event| on(&control, EventIndex(event), undo, property as usize));
        set(&control, property, Value::Bool(true));
        for token in tokens {
            UIElement::remove_handler(&control, token);
        }
        set(&control, property, Value::Bool(false));
    }

    fn scroll(viewer: &DependencyObject, offset: f64) {
        ScrollViewer::change_view_with_animation(viewer, None, Some(offset), None, true).expect("ChangeView");
    }

    extern "C" fn jump(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        scroll(sender, ctx.addr() as f64);
    }

    fn scroll_again() {
        let viewer = named("Scroll");
        scroll(&viewer, 0.0);
        let changing = on(&viewer, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGING), jump, 100);
        let changed = on(&viewer, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED), jump, 200);
        scroll(&viewer, 50.0);
        UIElement::remove_handler(&viewer, changing);
        UIElement::remove_handler(&viewer, changed);
    }

    fn block(width: f64) -> Element {
        let item = Border::create();
        set(&item, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
        set(&item, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(24.0));
        set(&item, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#207FAD").unwrap()));
        item
    }

    extern "C" fn resize(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let width = PROP_FRAMEWORKELEMENT_WIDTH;
        let wide = sender.get_value(PropertyIndex(width)) == Value::F64(240.0);
        set(sender, width, Value::F64(if wide { 120.0 } else { 240.0 }));
    }

    fn add_loaded(panel: &Element) {
        let item = Border::create();
        on(&item, FrameworkElement::LOADED, loaded, 0);
        add(panel, item);
    }

    extern "C" fn loaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if RUNNING.get() == 5 && let Some(panel) = VisualTreeHelper::get_parent(sender) {
            add_loaded(&panel);
        }
    }

    extern "C" fn change_selection(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let next = 1 - selector::selected_index(sender);
        selector::set_selected_index(sender, next).expect("SelectedIndex");
    }

    fn selection() -> Element {
        let list = ListView::create();
        for label in ["First", "Second"] {
            ItemCollection::append(&ItemsControl::items(&list), Value::Str(label.into()));
        }
        let token = on(&list, EventIndex(EVENT_SELECTOR_SELECTIONCHANGED), change_selection, 0);
        selector::set_selected_index(&list, 0).expect("SelectedIndex");
        UIElement::remove_handler(&list, token);
        list
    }

    fn recipe(_: &mut TemplateContext) -> Element {
        block(180.0)
    }

    extern "C" fn prepared(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if let Some(token) = PREPARED.take() {
            UIElement::remove_handler(sender, token);
            let template = DataTemplate::create(TemplateFactory::new(recipe));
            ItemsRepeater::set_item_template(sender, Some(&template)).expect("ItemTemplate");
        }
    }

    fn repeater() -> Element {
        let repeater = ItemsRepeater::create();
        ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
        let items = ItemCollection::create();
        for _ in 0..3 {
            ItemCollection::append(&items, Value::Object(Border::create()));
        }
        ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
        PREPARED.set(Some(on(&repeater, EventIndex(EVENT_ITEMSREPEATER_ELEMENTPREPARED), prepared, 0)));
        repeater
    }

    fn dashes() -> Element {
        let panel = StackPanel::create();
        for dash in [0.000_001, f64::NAN] {
            let line = Line::create();
            set(&line, PROP_LINE_X2, Value::F64(360.0));
            set(&line, PROP_LINE_Y1, Value::F64(16.0));
            set(&line, PROP_LINE_Y2, Value::F64(16.0));
            set(&line, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(32.0));
            set(&line, PROP_SHAPE_STROKE, Value::Object(SolidColorBrush::from_string("#207FAD").unwrap()));
            set(&line, PROP_SHAPE_STROKETHICKNESS, Value::F64(6.0));
            set(&line, PROP_SHAPE_STROKEDASHARRAY, Value::Object(DoubleCollection::from_values(&[dash, dash])));
            add(&panel, line);
        }
        panel
    }

    fn numbers() -> Element {
        static BAD_PANEL: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_PANEL),
            base: Some(Panel::class_vtable()),
            measure_override: Some(|_, _| SizeF { width: f32::NAN, height: f32::NAN }),
            drain_class_data: Panel::class_vtable().drain_class_data,
            ..ClassVTable::EMPTY
        };
        let panel = StackPanel::create();
        let item = block(140.0);
        let result = item.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(1e300));
        assert!(result.is_err(), "oversized Width accepted");
        add(&panel, item);
        add(&panel, Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &BAD_PANEL));
        let wrap = VariableSizedWrapGrid::create();
        set(&wrap, PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, Value::Enum(1));
        set(&wrap, PROP_VARIABLESIZEDWRAPGRID_ITEMWIDTH, Value::F64(0.000_001));
        set(&wrap, PROP_VARIABLESIZEDWRAPGRID_ITEMHEIGHT, Value::F64(10.0));
        for _ in 0..10 {
            add(&wrap, Border::create());
        }
        add(&panel, wrap);
        panel
    }

    // Count live Rust allocations, as in panels_vswg. The OS may keep freed pages in the working set.
    struct Counting;
    #[global_allocator]
    static ALLOCATOR: Counting = Counting;
    static BYTES: AtomicUsize = AtomicUsize::new(0);

    // SAFETY: forward the original pointer and layout unchanged. The counter never allocates.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: see the impl.
            let pointer = unsafe { System.alloc(layout) };
            if !pointer.is_null() {
                BYTES.fetch_add(layout.size(), Ordering::Relaxed);
            }
            pointer
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
            // SAFETY: see the impl.
            unsafe { System.dealloc(pointer, layout) }
        }
    }

    fn brush() -> String {
        thread_local! {
            static COMPOSITOR: Compositor = Compositor::new();
            static BRUSH: uno_composition::CompositionBrush =
                COMPOSITOR.with(|c| c.create_color_brush_with_color(0xff20_7fad).as_brush());
        }
        BRUSH.with(|brush| {
            let before = BYTES.load(Ordering::Relaxed);
            COMPOSITOR.with(|c| {
                for _ in 0..10_000 {
                    c.create_sprite_shape().set_fill_brush(Some(brush));
                }
            });
            let after = BYTES.load(Ordering::Relaxed);
            let entries = brush.composition_object().dependents().len();
            assert!(entries <= 1, "brush retained {entries} entries");
            format!("10,000 shapes dropped. Rust heap went from {before} to {after} bytes. Brush entries {entries}.")
        })
    }

    extern "C" fn click(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        let button = ctx.addr();
        if button == 0 {
            ALIVE.set(ALIVE.get() + 1);
            text("Count", ALIVE.get().to_string());
            return;
        }

        // The layout and Loaded loops belong to the sample subtree. Removing it drops those
        // handlers, including the last pending Loaded, without retaining a reference to its parent.
        let previous = RUNNING.take();
        let sample = named("Sample");
        Border::set_child(&sample, None).expect("clear sample");
        if previous == button {
            text("Status", "Stopped.".into());
            return;
        }

        let mut status = String::from("Check the latest error above.");
        let child = match button {
            1 => {
                open_and_close(ToolTip::create(), PROP_TOOLTIP_ISOPEN, EVENT_TOOLTIP_OPENED, EVENT_TOOLTIP_CLOSED);
                None
            }
            2 => {
                let bar = CommandBar::create();
                Border::set_child(&sample, Some(&bar)).expect("live AppBar");
                open_and_close(bar, PROP_APPBAR_ISOPEN, EVENT_APPBAR_OPENED, EVENT_APPBAR_CLOSED);
                None
            }
            3 => {
                scroll_again();
                None
            }
            4 | 5 => {
                RUNNING.set(button);
                status = "Press the same button again to stop, or choose another fault.".into();
                if button == 4 {
                    let item = block(240.0);
                    on(&item, FrameworkElement::SIZE_CHANGED, resize, 0);
                    Some(item)
                } else {
                    let panel = Grid::create();
                    add_loaded(&panel);
                    Some(panel)
                }
            }
            6 => Some(selection()),
            7 => {
                status = "The first ItemTemplate arrives during measure. Three blue rows appear.".into();
                Some(repeater())
            }
            8 => {
                status = "Tiny dashes above, NaN dashes below.".into();
                Some(dashes())
            }
            9 => {
                status = "Width 1e300 refused. The blue bar keeps its width beside a NaN panel and a tiny wrap grid.".into();
                Some(numbers())
            }
            10 => {
                status = brush();
                None
            }
            _ => unreachable!(),
        };
        Border::set_child(&sample, child.as_ref()).expect("show sample");
        println!("button {button}: {status}");
        text("Status", status);
    }

    struct App {
        host: ElementHost,
        window: u64,
        close_at: Option<u64>,
        presses: VecDeque<usize>,
        pending: Option<(usize, u32)>,
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        // Click after the first layout so the ScrollViewer has a viewport. Leave a frame and
        // a dispatcher pass between clicks for SizeChanged, Loaded and ElementPrepared.
        if let Some((button, expected)) = app.pending.take() {
            assert_eq!(REPORTS.get(), expected, "button {button}");
            if button == 7 {
                let sample = Border::child(&named("Sample")).expect("repeater");
                assert!(ItemsRepeater::item_template(&sample).is_some());
                let last = ItemsRepeater::try_get_element(&sample, 2).expect("third item");
                assert_eq!(last.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(180.0));
            }
            let count = ALIVE.get();
            ButtonBase::programmatic_click(&named("B0"));
            assert_eq!(ALIVE.get(), count + 1);
            println!("recovered {button}, errors {expected}, still alive {}", ALIVE.get());
        } else if info.frame > 1 && let Some(button) = app.presses.pop_front() {
            let fault = button <= 6 && RUNNING.get() != button;
            app.pending = Some((button, REPORTS.get() + u32::from(fault)));
            ButtonBase::programmatic_click(&named(&format!("B{button}")));
        }
        let snapshot = app.host.frame(info).expect("frame");
        if app.close_at.is_some_and(|at| info.now_ns >= at) {
            assert!(app.presses.is_empty() && app.pending.is_none(), "time expired before recovery");
            assert_ne!(app.window, 0, "no host window");
            // SAFETY: only this application's window, on its UI thread. No pointers in the message.
            unsafe { PostMessageW(app.window as usize as *mut _, WM_CLOSE, 0, 0) };
        }
        Some(snapshot)
    }

    fn input(app: &mut App, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.window = window;
        app.host.set_host_window(window);
        app.host.input(event)
    }

    pub fn run() -> Result<(), String> {
        let mut presses = VecDeque::new();
        let mut close_at = None;
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let value = args.next().and_then(|s| s.parse::<u32>().ok()).ok_or_else(|| format!("bad {flag}"))?;
            match flag.as_str() {
                "--press" if (1..=10).contains(&value) => presses.push_back(value as usize),
                "--seconds" if value > 0 => close_at = Some(u64::from(value) * 1_000_000_000),
                _ => return Err(format!("invalid argument {flag} {value}")),
            }
        }
        if !presses.is_empty() && close_at.is_none() {
            close_at = Some(presses.len() as u64 * 3_000_000_000);
        }
        let config = HostConfig {
            title: "App fault recovery".into(),
            width: 760,
            height: 660,
            activate: close_at.is_none(),
            continuous: close_at.is_some(),
            ..HostConfig::default()
        };
        let result = run_with_input(
            move || {
                let host = ElementHost::new(&ElementHostOptions {
                    package_root: Some(uno_host_headless::default_package_root()),
                    ..ElementHostOptions::default()
                })?;
                let theme = uno_theme_fluent::install().map_err(|e| format!("Fluent: {e}"))?;
                let resources = Application::resources();
                if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|d| d.ptr_eq(&theme)) {
                    ResourceDictionary::merge(&resources, &theme).map_err(|e| format!("merge Fluent: {e:?}"))?;
                }
                let page = XamlReader::load(PAGE, None).map_err(|e| format!("page: {e}"))?;
                ROOT.set(Some(page.clone()));
                for button in 0..=10 {
                    on(&named(&format!("B{button}")), EventIndex(EVENT_BUTTONBASE_CLICK), click, button);
                }
                Application::add_unhandled_exception(report, null_mut());
                host.set_content(page)?;
                Ok(App { host, window: 0, close_at, presses, pending: None })
            },
            frame,
            Some(input),
            config,
        );
        drop(ROOT.take());
        result
    }
}
