# Requirements: Uno Platform Rust Port

**Defined:** 2026-12-14
**Core Value:** WinUI behavioural fidelity — the port behaves like WinUI/Uno, verified by ported upstream tests and a control catalog.

## v1 Requirements

Milestone one: a Rust-only core with a control catalog on Skia Desktop, then WebAssembly, judged on WinUI behavioural fidelity.

### Spikes (Phase 1 gates)

- [x] **SPIKE-01**: Skia C API coverage — a coverage table of every `SK*` call Uno's paint code makes, deciding `libSkiaSharp` C API (go/no-go) vs `skia-safe` fallback.
- [x] **SPIKE-02**: Rust into .NET 11 WASM — a clean-machine link of a Rust `staticlib` into the .NET runtime module, resolving the `exnref` encoding mismatch and the `wasm-opt` relink failure ([dotnet/runtime #132858](https://github.com/dotnet/runtime/issues/132858)).
- [x] **SPIKE-03**: Rust-owned WASM — a Rust host running on `wasm32-unknown-emscripten` with the Skia backend and a requestAnimationFrame frame source.
- [x] **SPIKE-04**: Tick-driven host — the pump contract (`init`/`pump`/`next_wake`/`post`) proven with a `winit` desktop host.
- [x] **SPIKE-05**: Text fidelity — shaping and line-breaking output diffed against Uno/HarfBuzz on a corpus, plus a bidi implementation choice.
- [x] **SPIKE-06**: Re-entrancy torture test — property callbacks and layout re-entry without "already borrowed" panics.
- [x] **SPIKE-07**: Cross-collector lifetime — a refcounted object header with an external-root bit, weak slot and tracker hook, proven breakable for cross-language cycles.
- [x] **SPIKE-08**: API-model generation — one machine-readable model producing Rust tables, C header, and IDs.

### Object Model (OBJM)

- [x] **OBJM-01**: Runtime type metadata with name-to-type lookup and activation by type name.
- [x] **OBJM-02**: `DependencyObject`/`DependencyProperty` with the full value-precedence stack (animation > local > template/style setter > inherited > default).
- [x] **OBJM-03**: Property metadata — default value, `PropertyChangedCallback`, `CreateDefaultValueCallback`, `ReadLocalValue`, `ClearValue`, `GetAnimationBaseValue`, `RegisterPropertyChangedCallback`.
- [x] **OBJM-04**: Attached properties (Grid.Row, Canvas.Left, AutomationProperties.*, …).
- [x] **OBJM-05**: Inherited properties (DataContext, FlowDirection, font properties, Foreground, RequestedTheme, text scale) flowing along the tree.
- [x] **OBJM-06**: Value types and string converters (Thickness, CornerRadius, GridLength, Duration, KeyTime, Point/Rect/Size, Color, Matrix, FontWeight, brush-from-string, geometry mini-language, collections, Uri).
- [x] **OBJM-07**: Collections with change notifications (DependencyObjectCollection, UIElementCollection, ItemCollection, observable vectors).
- [x] **OBJM-08**: Dispatcher / thread affinity (`DispatcherQueue`, `DispatcherTimer`, `RunAsync`).
- [x] **OBJM-09**: Lifetime and ownership model — parent links, weak refs, cycle-free event handler ownership.

### Trees, Events, Input, Focus (TREE)

- [x] **TREE-01**: Logical and visual trees with `VisualTreeHelper`, `Parent`, and WinUI's Loaded/Unloaded/enter/leave ordering.
- [x] **TREE-02**: Name scopes (`x:Name`, `FindName`, per-template and per-UserControl scopes).
- [x] **TREE-03**: Routed events — bubbling, direct, `Handled`, `OriginalSource`, `AddHandler(handledEventsToo)`.
- [x] **TREE-04**: Pointer input — mouse/touch/pen, capture, enter/exit/move/pressed/released/wheel, cursor.
- [x] **TREE-05**: Gestures (Tapped, DoubleTapped, RightTapped, Holding) and manipulation with inertia.
- [ ] **TREE-06**: Keyboard input, `KeyboardAccelerator`, access keys, `FocusManager`, tab and XY focus, `FocusState`.
- [x] **TREE-07**: Hit testing — `IsHitTestVisible`, clip- and transform-aware, shape geometry.
- [x] **TREE-08**: Popup layer — `Popup`, `XamlRoot`, light dismiss, `ToolTip`, `Flyout`/`MenuFlyout` placement.
- [x] **TREE-09**: Text input / IME on Win32 (IMM32).

### Layout (LAYT)

- [x] **LAYT-01**: `Measure`/`Arrange` two-pass layout with overrides, `LayoutUpdated`, invalidation, layout-cycle guard, `UseLayoutRounding`, margin/alignment/min/max.
- [x] **LAYT-02**: Core panels — `Grid`, `StackPanel`, `Canvas`, `Border`, `RelativePanel`, `VariableSizedWrapGrid`, `Viewbox`, `ContentPresenter`, `ItemsPresenter`, `ScrollContentPresenter`.
- [x] **LAYT-03**: Virtualisation — `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator`.
- [x] **LAYT-04**: `ItemsRepeater` and the `Layout` abstraction (`StackLayout`, `UniformGridLayout`, `FlowLayout`), `ElementFactory`, `RecyclePool`.
- [ ] **LAYT-05**: `ScrollViewer` (+ `ScrollBar`, `ScrollPresenter`, snap points, chaining, `BringIntoView`, `EffectiveViewport`). (ScrollPresenter: deviation tracking/deviations/07-06-no-scroll-presenter.md, D-19)
- [x] **LAYT-06**: Transforms and clipping — `RenderTransform`, origin, `CompositeTransform`, `Clip`, `Opacity`, `FlowDirection` mirroring, `CornerRadius` clipping.
- [x] **LAYT-07**: Shapes and geometry — Rectangle, Ellipse, Line, Polyline, Polygon, Path, `StreamGeometry` parser, stroke styles.
- [x] **LAYT-08**: Brushes — Solid, LinearGradient, RadialGradient, Image, `XamlCompositionBrushBase`, live `ThemeResource` brushes.
- [x] **LAYT-09**: Images — `Image`, `BitmapImage`, `ImageBrush`, `Stretch`, PNG/JPEG/WebP/GIF, `ms-appx:///`, DPI qualifiers.
- [x] **LAYT-10**: Display/DPI — `RasterizationScale`, `XamlRoot`, window size changes, high-DPI snapping.

### Rendering and Text (REND)

- [x] **REND-01**: Composition layer — `Visual`, `ContainerVisual`, `SpriteVisual`, `ShapeVisual`, brushes, clips, transforms, damage tracking.
- [x] **REND-02**: Skia backend behind a narrow `uno-skia` trait, sharing one Skia instance with SkiaSharp where the C-API route survives SPIKE-01.
- [x] **REND-03**: Text layout and rendering — shaping, bidi, line breaking, font fallback, `TextBlock` inlines, trimming, wrapping, `MaxLines`, line height, text scaling.

### Resources, Styling, Theming (RES)

- [x] **RES-01**: `ResourceDictionary` with `MergedDictionaries`, `ThemeDictionaries`, `Source="ms-appx:///…"`, lazy values, `x:Key`, `x:Shared`.
- [x] **RES-02**: `StaticResource` (parse-time) and live `ThemeResource` re-resolution on theme and `RequestedTheme` change.
- [x] **RES-03**: `Style` — `TargetType`, `BasedOn`, setters with `ThemeResource`/`Binding`/`TemplateBinding` values, implicit type-keyed styles, sealing, precedence.
- [x] **RES-04**: `DefaultStyleKey` + per-library `Themes/Generic.xaml` lookup.
- [x] **RES-05**: App theming — `Application.RequestedTheme`, `FrameworkElement.RequestedTheme`, `ActualTheme`/`ActualThemeChanged`, high contrast, system accent.
- [x] **RES-06**: The Fluent control theme consumed as XAML data (`generic.xaml`, `*_themeresources.xaml`, density styles, tokens).
- [x] **RES-07**: Resource loading — `ms-appx:///`, `ms-resource:`, `x:Uid`/`.resw`, asset qualifiers, embedded fonts.

### Templating and Visual States (TMPL)

- [x] **TMPL-01**: `Control` + `ControlTemplate` + `TemplateBinding` + `ContentPresenter` + `ItemsPresenter`, lazy application with `OnApplyTemplate` timing.
- [x] **TMPL-02**: `GetTemplateChild` and WinUI's exact template part names per control, degrading as WinUI does when a part is missing.
- [x] **TMPL-03**: `TemplateSettings` read-only DPs on the controls whose templates bind to them.
- [x] **TMPL-04**: `VisualStateManager` — groups, states, storyboards, setters (incl. `Target="Name.Property"`), `StateTriggers`, `VisualTransition`s, `GoToState`, `CurrentStateChanging/Changed`, `CustomVisualStateManager`.
- [x] **TMPL-05**: `DataTemplate`, `DataTemplateSelector`, `ItemsPanelTemplate`, `ItemTemplate`, `ItemContainerStyle`, `ContentTemplate`, `GroupStyle`.
- [x] **TMPL-06**: Deferred instantiation — `x:Load`, `x:DeferLoadStrategy`, `ElementStub`, `FindName` realisation.

### Data Binding (BIND)

- [x] **BIND-01**: `{Binding}` — dotted paths, indexers, attached properties, modes, `Source`, `ElementName`, `RelativeSource` (Self, TemplatedParent), converters, `FallbackValue`, `TargetNullValue`, `UpdateSourceTrigger`, `DataContext` inheritance.
- [x] **BIND-02**: Property and collection change notification (`INotifyPropertyChanged`/`INotifyCollectionChanged` equivalents, observable collections).
- [x] **BIND-03**: `x:Bind` — compile-time bindings, `OneTime` default, function binding, event binding, `x:Phase`.
- [x] **BIND-04**: Binding failure diagnostics.

### XAML Pipeline (XAML)

- [x] **XAML-01**: Parser front end — XML to typed object graph, property-element syntax, content properties, implicit collection adds, `xmlns`/`using:`, all `x:` directives.
- [x] **XAML-02**: Markup extensions — `StaticResource`, `ThemeResource`, `Binding`, `TemplateBinding`, `RelativeSource`, `x:Null`, `x:Type`, custom `MarkupExtension`.
- [ ] **XAML-03**: Conditional XAML — `mc:Ignorable` and platform prefixes resolved before object-graph building, per target.
- [x] **XAML-04**: Runtime XAML loader (`XamlReader.Load`, `Application.LoadComponent`, dictionary-from-URI/string) with the full type registry.
- [x] **XAML-05**: Build-time XAML-to-Rust compiler honouring `Style`/`ControlTemplate`/`VisualStateManager`/`ThemeResource`/part names, emitting `x:Name` fields, `InitializeComponent`, event wiring and `x:Bind`.
- [x] **XAML-06**: One shared front end / intermediate form for the loader and the compiler.
- [x] **XAML-07**: Diagnostics with line and column (`XamlParseException`).

### Controls (CTRL)

- [ ] **CTRL-01**: Tier 1 primitives — Control, ContentControl, ContentPresenter, UserControl, Page, Frame, Border, TextBlock, Image, shapes, Panel family, ScrollViewer/ScrollBar/Thumb/RepeatButton, Popup, ToolTip, icon controls, Viewbox.
- [ ] **CTRL-02**: Tier 2 basic interactive — Button, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch, Slider, ProgressBar, ProgressRing, TextBox, PasswordBox, ComboBox, ListBox, ListView/GridView, FlipView, Flyout/MenuFlyout, ContentDialog, CommandBar/AppBarButton, SplitView, Expander, InfoBar, NumberBox, AutoSuggestBox.
- [x] **CTRL-03**: NavigationView and TabView.
- [x] **CTRL-04**: Every ported control ships its `AutomationPeer`, `TemplateSettings`, exact part names, `GoToState` call sites, keyboard/pointer/focus behaviour and upstream tests in the same pass.

### Animation (ANIM)

- [x] **ANIM-01**: `Storyboard` and `Timeline` semantics (`BeginTime`, `Duration`, `AutoReverse`, `RepeatBehavior`, `FillBehavior`, `SpeedRatio`, Begin/Stop/Pause/Seek, `Completed`).
- [x] **ANIM-02**: `DoubleAnimation`, `ColorAnimation`, `PointAnimation`, `ObjectAnimationUsingKeyFrames`, easing functions.
- [ ] **ANIM-03**: Theme animations and transitions used by the Fluent templates (FadeIn/Out, PopIn/Out, Reposition, Entrance/Content transitions, `TransitionCollection`).
- [x] **ANIM-04**: UI-thread animation everywhere, with the dependent/independent seam kept for a later compositor thread.

### Accessibility (A11Y)

- [x] **A11Y-01**: `AutomationPeer` tree with control patterns (Invoke, Toggle, Selection, Value, RangeValue, ExpandCollapse, Scroll, Grid, Window, Text) and `AutomationProperties` attached DPs.
- [x] **A11Y-02**: High-contrast themes, keyboard-only operability, focus visuals, text scaling.

### Application, Hosts, Non-UI (APP)

- [x] **APP-01**: `Application` (`OnLaunched`, `Resources`, `RequestedTheme`, `UnhandledException`) and `Window`/`XamlRoot` lifecycle.
- [x] **APP-02**: `Frame`/`Page` navigation with back stack and `NavigationCacheMode`.
- [ ] **APP-03**: Skia surface hosting on Win32 — GL/Vulkan/software contexts, frame pacing, render thread.
- [x] **APP-04**: Headless host with the real renderer, enabling image comparison without a display.
- [x] **APP-05**: Minimal `Uno.UWP`/`Uno.WinRT` subset — Clipboard, DataPackage, UISettings, DisplayInformation, Launcher, ApplicationData/StorageFile basics, ResourceLoader, DispatcherQueue, `Windows.Foundation` value types. (The browser host services: APP-13.)
- [x] **APP-06**: WASM host (Emscripten) — WebGL/software renderer, requestAnimationFrame frame source, gated on SPIKE-02/03.

### Projection Readiness (ABI)

- [x] **ABI-01**: Stable language-neutral C ABI — opaque handles, stable IDs, API model JSON with fingerprint, generated bindings.
- [x] **ABI-02**: Subclassable bases (Control, ContentControl, Panel, FrameworkElement, UserControl, Page, ItemsControl, Selector, DependencyObject) with native-to-host callbacks for measure/arrange/template/property-changed. (Input callbacks: ABI-06.)
- [x] **ABI-03**: Host-defined custom dependency properties of arbitrary value type; an extensible boxed `Value` that can hold host objects.
- [x] **ABI-04**: Metadata provider for host types — property lookup by name, `x:Type` resolution, activation.
- [x] **ABI-05**: Pump-driven host contract — `core_init`, `core_pump(now)`, `core_next_wake`, `core_post`, per-window input/frame calls, `HostServices` vtable. The core never owns a loop, blocks, or spawns threads.

### Fidelity Tooling and Method (TOOL)

- [x] **TOOL-01**: Upstream WinUI/Uno tests ported with each file; no `todo!()` stubs.
- [x] **TOOL-02**: Per-file port tracking generated from source, with a `todo!`/`#[ignore]` gate and a deviations register.
- [x] **TOOL-03**: Control catalog app running the ported Fluent theme on Skia Desktop, then WASM.
- [x] **TOOL-04**: Measured Uno baseline — a trimmed, published app with startup and frame-time traces.
- [x] **TOOL-05**: Size-budget CI from the first thousand files.
- [x] **TOOL-06**: Headless image-diff harness against reference renders.

## v2 Requirements

Deferred to a later release. Tracked but not in the current roadmap.

### Controls and Input

- **CTRL-05**: Tier 3 remainder — TreeView, CalendarView, DatePicker, TimePicker, ColorPicker, TeachingTip, BreadcrumbBar, SelectorBar, PipsPager, SplitButton, DropDownButton, RadioButtons, RatingControl, PersonPicture, TwoPaneView, MenuBar, CommandBarFlyout, TitleBar.
- **TREE-10**: Drag and drop (`CanDrag`, `AllowDrop`, `DataPackage`).
- **TREE-11**: IME beyond Win32/browser (Linux, Android, iOS).
- **TREE-12**: TSF text store on Win32 (reconversion, surrounding-text queries).

### Layout

- **LAYT-11**: `WrapGrid`, the `OrientedVirtualizingPanel` items host. Moved from LAYT-02 by the owner on 2026-12-26; `ItemsWrapGrid` and `VariableSizedWrapGrid` ship in v1.

### Rendering and Animation

- **ANIM-05**: Compositor-thread animation and implicit Composition animations (`ExpressionAnimation`, `KeyFrameAnimation`).
- **REND-04**: Acrylic/Mica/backdrop brushes, `ThemeShadow`/`DropShadow`, lighting effects.
- **REND-05**: `ConnectedAnimation`, `ParallaxView`, Lottie (`AnimatedVisualPlayer`).

### Accessibility and Hosts

- **A11Y-03**: Platform accessibility bridges — UIA on Win32, ARIA on WASM, AT-SPI, NSAccessibility, Android/iOS.
- **APP-07**: Android host.
- **APP-08**: iOS host.
- **APP-09**: Linux host (X11/Wayland).
- **APP-10**: Native element hosting on Skia (WebView2, media, platform controls).
- **APP-11**: RichEditBox/RichTextBlock depth, MapControl, InkCanvas.
- **APP-12**: The `Windows.*` long tail (sensors, Bluetooth, geolocation, contacts, …), feature-gated.
- **APP-13**: Browser host services: launcher, app data, display information, system theme, high contrast and text scale, and a copy outside a clipboard event. For the platform-host milestone, by the owner on 2026-12-26.

### Projection

- **ABI-06**: Input callbacks for host subclasses, and event callbacks that carry their arguments. Moved from ABI-02 to the C# milestone by the owner on 2026-12-26.
- **PROJ-01**: C# projection over the core, allowing C# apps on all five platforms (milestone two). Parity bar decided at milestone two.

## Out of Scope

Explicitly excluded. Documented to prevent scope creep.

| Feature | Reason |
|---------|--------|
| Compiling WinUI's C++ as-is | Its README says it cannot be built outside Microsoft; it drags in COM/WinRT and Windows-only infrastructure. The C++ is the reference, not the build input. |
| Re-implementing the .NET runtime/BCL in Rust | Huge, bloats binaries, defeats the purpose. Use `Option`, `Result`, traits, iterators, `Rc`/`Weak`, RAII. |
| Full WinRT/COM ABI inside the core on non-Windows hosts | Needs a WinRT runtime on every platform, unverified off Windows. Use a C ABI with handles/IDs and WinRT-shaped semantics. |
| Avalonia/FerroUI-style styling (pseudo-classes, renamed parts, selectors) | Breaks Themes/Toolkit XAML — the exact mismatch that voids fidelity. |
| An "improved" control look or renamed template parts/states | Voids "runs unmodified"; creates silent divergence. Deviations go in a register. |
| Non-Skia native-view renderers per platform | Doubles every control's code; contradicts one-core design. |
| Porting Toolkit/Themes/Extensions to Rust | They are C#/XAML written against the WinUI API; they run through the C# projection. Their XAML is the compatibility test input. |
| Hot Reload / Hot Design | Both assume managed code; a separate tooling effort. |
| Dual API namespaces (`Windows.UI.Xaml` and `Microsoft.UI.Xaml`) | Doubles the surface. `Microsoft.UI.Xaml` names only. |
| Per-type startup registration of every class/property | Measured binary-size and startup cost. Use static tables and lazy lookups. |
| Writing a text shaper / BiDi / line breaker | Months of work, no fidelity gain. Use HarfBuzz- and ICU-class libraries. |
| Publishing size or speed claims before the baseline | No baseline exists for Uno, WinUI or FerroUI. Measure first. |
| Mixing Rust and C# in one process | Pays for both runtimes. One front end per app. |
| Windows-only features (XAML Islands, `XamlHost`, DirectComposition interop, live tiles, Reveal/lights, `MapControl`, `InkCanvas`, `Hub`, `SemanticZoom`) | Windows-specific or deprecated; large cost, little cross-platform value. |
| `x:Bind` before the XAML compiler | Requires the compiler and property observation; sequenced after the template/VSM/resource pipeline. |

## Traceability

Which phases cover which requirements. Updated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| SPIKE-01 | Phase 1 | Complete |
| SPIKE-02 | Phase 1 | Complete |
| SPIKE-03 | Phase 1 | Complete |
| SPIKE-04 | Phase 1 | Complete |
| SPIKE-05 | Phase 1 | Complete |
| SPIKE-06 | Phase 1 | Complete |
| SPIKE-07 | Phase 1 | Complete |
| SPIKE-08 | Phase 1 | Complete |
| OBJM-01 | Phase 2 | Complete |
| OBJM-02 | Phase 2 | Complete |
| OBJM-03 | Phase 2 | Complete |
| OBJM-04 | Phase 2 | Complete |
| OBJM-05 | Phase 2 | Complete |
| OBJM-06 | Phase 2 | Complete |
| OBJM-07 | Phase 2 | Complete |
| OBJM-08 | Phase 2 | Complete |
| OBJM-09 | Phase 2 | Complete |
| TREE-01 | Phase 2 | Complete |
| TREE-02 | Phase 2 | Complete |
| TREE-03 | Phase 11 | Complete |
| TREE-04 | Phase 5 | Complete |
| TREE-05 | Phase 5 | Complete |
| TREE-06 | Phase 5 | Partial, rest in v2 (CO-05, CO-158) |
| TREE-07 | Phase 5 | Complete |
| TREE-08 | Phase 11 | Complete |
| TREE-09 | Phase 5 | Complete |
| LAYT-01 | Phase 3 | Complete |
| LAYT-02 | Phase 3 | Complete |
| LAYT-03 | Phase 7 | Complete |
| LAYT-04 | Phase 7 | Complete |
| LAYT-05 | Phase 7 | Partial, rest in v2 (CO-15) |
| LAYT-06 | Phase 3 | Complete |
| LAYT-07 | Phase 3 | Complete |
| LAYT-08 | Phase 3 | Complete |
| LAYT-09 | Phase 3 | Complete |
| LAYT-10 | Phase 3 | Complete |
| REND-01 | Phase 3 | Complete |
| REND-02 | Phase 3 | Complete |
| REND-03 | Phase 3 | Complete |
| RES-01 | Phase 4 | Complete |
| RES-02 | Phase 4 | Complete |
| RES-03 | Phase 4 | Complete |
| RES-04 | Phase 4 | Complete |
| RES-05 | Phase 11 | Complete |
| RES-06 | Phase 6 | Complete |
| RES-07 | Phase 6 | Complete |
| TMPL-01 | Phase 4 | Complete |
| TMPL-02 | Phase 4 | Complete |
| TMPL-03 | Phase 4 | Complete |
| TMPL-04 | Phase 4 | Complete |
| TMPL-05 | Phase 4 | Complete |
| TMPL-06 | Phase 6 | Complete |
| BIND-01 | Phase 4 | Complete |
| BIND-02 | Phase 4 | Complete |
| BIND-03 | Phase 9 | Complete |
| BIND-04 | Phase 4 | Complete |
| XAML-01 | Phase 6 | Complete |
| XAML-02 | Phase 6 | Complete |
| XAML-03 | Phase 6 | Partial, rest in v2 (CO-156) |
| XAML-04 | Phase 6 | Complete |
| XAML-05 | Phase 9 | Complete |
| XAML-06 | Phase 9 | Complete |
| XAML-07 | Phase 6 | Complete |
| CTRL-01 | Phase 11 | Partial, rest in v2 (CO-15) |
| CTRL-02 | Phase 11 | Partial, rest in v2 (CO-03, CO-04, CO-155) |
| CTRL-03 | Phase 8 | Complete |
| CTRL-04 | Phase 11 | Complete |
| ANIM-01 | Phase 4 | Complete |
| ANIM-02 | Phase 4 | Complete |
| ANIM-03 | Phase 4 | Partial, rest in v2 (CO-41) |
| ANIM-04 | Phase 4 | Complete |
| A11Y-01 | Phase 7 | Complete |
| A11Y-02 | Phase 11 | Complete |
| APP-01 | Phase 6 | Complete |
| APP-02 | Phase 7 | Complete |
| APP-03 | Phase 3 | Partial, rest in v2 (CO-162) |
| APP-04 | Phase 3 | Complete |
| APP-05 | Phase 6 | Complete |
| APP-06 | Phase 10 | Complete |
| ABI-01 | Phase 2 | Complete |
| ABI-02 | Phase 6 | Complete |
| ABI-03 | Phase 2 | Complete |
| ABI-04 | Phase 6 | Complete |
| ABI-05 | Phase 5 | Complete |
| TOOL-01 | Phase 2 | Complete |
| TOOL-02 | Phase 2 | Complete |
| TOOL-03 | Phase 10 | Complete |
| TOOL-04 | Phase 1 | Complete |
| TOOL-05 | Phase 1 | Complete |
| TOOL-06 | Phase 1 | Complete |

**Coverage:**
- v1 requirements: 90 total
- Mapped to phases: 90
- Unmapped: 0

| Phase | Requirements |
|-------|--------------|
| Phase 1 | 11 |
| Phase 2 | 15 |
| Phase 3 | 12 |
| Phase 4 | 16 |
| Phase 5 | 6 |
| Phase 6 | 12 |
| Phase 7 | 5 |
| Phase 8 | 1 |
| Phase 9 | 3 |
| Phase 10 | 2 |
| Phase 11 | 7 |

**Mapping notes:**
- The milestone audit of 2026-12-26 reopened seven requirements and moved them to Phase 11. Their earlier work stays in the phases that built it.
- A requirement is mapped to the phase where it becomes fully true. TOOL-03 closes in Phase 10 (its Desktop leg is built in Phase 8), and XAML-06 closes in Phase 9 (the IR is designed in Phase 6, the second backend arrives in Phase 9).
- TOOL-01, TOOL-02 and CTRL-04 are method gates. They are mapped to the phase that establishes them (Phase 2 and Phase 7; the audit moved CTRL-04 on to Phase 11) and stay as success conditions in every later phase.
- LAYT-07 and LAYT-09 (shape and image semantics) land in Phase 3; CTRL-01 in Phase 7 adds the peers, parts and tests for the same classes.

---
*Requirements defined: 2026-12-14*
*Last updated: 2026-12-14 after roadmap creation (traceability filled)*

## Outcome at the close of v1.0 (2026-12-29)

All phases were verified again before the close. 7 requirements are shipped only in part. What is
missing goes to v2, by the owner on 2026-12-29. The ids are those of `.planning/research/v1.0-CARRYOVER.md`.

| Requirement | What is missing | Id |
|---|---|---|
| ANIM-03 | Theme animations inside a Storyboard are dropped, so many Fluent parts open and close without their fade | CO-41 |
| TREE-06 | App shortcuts on Ctrl with a caret key do not run while a TextBox has the focus; the access key of a Button does not click it | CO-05, CO-158 |
| LAYT-05, CTRL-01 | Touch and scroll bar clicks move too far in panels that scroll by item (found by reading the code) | CO-15 |
| CTRL-02 | The same in a FlipView; caret after a paste of several lines; `SelectedText` selects the wrong text | CO-155, CO-03, CO-04 |
| APP-03 | No Vulkan surface; decision D-05 of phase 3 deferred it | CO-162 |
| XAML-03 | Platform prefixes always resolve as Desktop, also in the browser (found by reading the code) | CO-156 |

Checks that need a person and were not done are listed in the same file.
