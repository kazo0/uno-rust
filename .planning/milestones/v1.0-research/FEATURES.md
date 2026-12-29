# Feature Research

**Domain:** WinUI-compatible cross-platform XAML UI framework (Rust port of Uno Platform's UI layer, WinUI 3 C++ as source of truth)
**Researched:** 2026-12-14
**Confidence:** MEDIUM-HIGH. Subsystem inventory is HIGH (well-known framework, cross-checked against the local WinUI and Uno clones). Per-feature complexity is MEDIUM (judgement). XAML-compiler scope is MEDIUM because the WinUI XAML *compiler* is not in the local WinUI clone, only the runtime parser and XBF reader.

Tags: [M] measured in a local clone or in HANDOFF, [D] documented, [I] inferred, [K] general framework knowledge.

## How to read this

The project's Core Value is **behavioural fidelity to WinUI/Uno**, so "table stakes" here means "a WinUI control template or app XAML written for WinUI will not load, render or behave without it". It does not mean "a user would expect it in a generic UI toolkit". Things that are only needed for Toolkit/Themes/Extensions to run unmodified are called out under **The XAML contract** because that is the hard compatibility line.

Local grounding [M]:
- WinUI `src/dxaml/xcp/dxaml/lib` has 1,108 files of `*_Partial.cpp/.h` framework peers (168 are `AutomationPeer` files). `src/controls/dev` has 66 control/feature folders. `src/dxaml/xcp/core/parser` holds the runtime XAML parser, `ObjectWriter` and XBF reader/writer. `src/dxaml/xcp/dxaml/themes` and `controls/dev/CommonStyles` hold the Fluent theme XAML (`*_themeresources.xaml`, `generic.xaml`).
- Uno `src/Uno.UI/UI/Xaml/Controls` has about 100 control folders; `Style/Generic/Generic.xaml` has 105 `Style TargetType` entries; `Automation/Peers` has 107 files; `Media/Animation` 82; `Input` 68. Its XAML generator (`SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator`) is a Roslyn generator whose `XamlFileGenerator.cs` alone is 7,580 lines.
- Themes uses `ControlTemplate` 410x, `VisualState` 1,420x, `ThemeResource` 3,589x, `x:Bind` 0x, `GoToState` 5x [M, HANDOFF 11.1]. Toolkit: `ControlTemplate` 216x, `VisualState` 532x, `ThemeResource` 1,007x, `x:Bind` 0x, `DependencyProperty.Register*` 243x [M].

## Feature Landscape

### Table Stakes (the framework does not work without these)

Grouped by subsystem and ordered roughly by dependency (earlier groups unblock later ones). Complexity is for a faithful port, not a toy.

#### A. Object model and property system

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Class model with runtime type metadata (type registry, base class, interfaces, name-to-type lookup, activation by name) | Every XAML element is created by type name; everything else keys off it | HIGH | Must be designed projection-ready (see C ABI row). Binary-size rule: no per-type startup registration; metadata as static tables. |
| `DependencyObject` / `DependencyProperty` with full value-precedence stack (animation > local > template/style setters > inherited > default) | Style, template, VSM, binding and animation all write the same property and must layer correctly | HIGH | WinUI's `CDependencyObject` + effective-value store. Uno: `DependencyObject.Store.cs`, `DependencyPropertyValuePrecedences.cs`. Fidelity-critical; port tests with it. |
| Property metadata: default value, `PropertyChangedCallback`, `CreateDefaultValueCallback`, `ReadLocalValue`, `ClearValue`, `GetAnimationBaseValue`, `RegisterPropertyChangedCallback` | Toolkit alone has 243 `DependencyProperty.Register*` calls; templates read `ReadLocalValue` semantics | MEDIUM | Needs a macro/derive for declaring DPs with minimal per-type code. |
| Attached properties (Grid.Row, Canvas.Left, ToolTipService.ToolTip, AutomationProperties.Name, ...) | Layout panels and VSM-adjacent features depend on them | MEDIUM | Same store as normal DPs. |
| Property inheritance (DataContext, FlowDirection, FontFamily/Size/Weight/Style, Foreground, RequestedTheme, IsTextScaleFactorEnabled, ...) | Text and theme propagation through the tree | MEDIUM | Inheritance flows along the visual/logical parent chain on tree enter. |
| Value types and string converters (Thickness, CornerRadius, GridLength, Duration, KeyTime, Point/Rect/Size, Color, Matrix, FontWeight, Brush-from-color-string, Geometry path mini-language, PointCollection, Uri, FontFamily) | XAML attribute text is converted to these | MEDIUM | Large count, individually simple. Part of the parser's type-converter table. |
| Collections: `DependencyObjectCollection`, `UIElementCollection`, `ItemCollection`, observable vectors with change events | Children, resources, setters, states, items are all collections that fire change notifications | MEDIUM | Do not clone `IEnumerable`/LINQ (PORTING-GUIDE scope rule); use iterators and a single type-erased observer. |
| Dispatcher / thread affinity (`DispatcherQueue`, `DispatcherTimer`, UI-thread checks, `RunAsync`) | Event handlers, timers, animations and host callbacks all marshal here | MEDIUM | Platform-specific pump per host. |
| Lifetime and ownership model (parent links, weak refs, cycle-free event handler ownership) | Trees with templates and handlers create cycles | HIGH | WinUI uses `IReferenceTracker`; Rust uses `Rc`/`Weak` and explicit ownership. Decide once; it constrains the C ABI. |

#### B. Trees, events, input, focus

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Logical tree + visual tree, `VisualTreeHelper`, `Parent`, `Loaded`/`Unloaded`/enter-leave-live-tree ordering | Toolkit uses `VisualTreeHelper.` 39x; templates, `Loaded` handlers and `FindName` depend on exact ordering | HIGH | Ordering of Loaded vs template application vs first layout is a classic fidelity bug source. |
| Name scopes (`x:Name`, `FindName`, per-template and per-`UserControl` scopes) | `GetTemplateChild`, `x:Name` fields, `ElementName` bindings | MEDIUM | Template instantiation creates a new name scope. |
| Routed events (bubbling/direct/tunnelling-style preview where WinUI has it, `AddHandler(handledEventsToo)`, `Handled`, `OriginalSource`) | All input and many control events | MEDIUM | Uno has `ImplementedRoutedEvents` generator; Rust needs a static table of which types handle which events. |
| Pointer input (mouse/touch/pen, capture, enter/exit/move/pressed/released/wheel, cursor shape) | Every interactive control | MEDIUM | Normalise per host. |
| Gestures (Tapped, DoubleTapped, RightTapped, Holding) and manipulation (translate/scale/rotate, inertia) | ScrollViewer touch panning, SwipeControl, Slider, Thumb | HIGH | Manipulation + inertia is its own state machine. |
| Keyboard input, `KeyboardAccelerator`, access keys, `FocusManager`, tab navigation, directional (XY) focus, `FocusState`, focus visuals | Accessibility and keyboard usability; ComboBox/ListView/NavigationView depend on it | HIGH | `xcp/components/focus`, `AccessKeys`. |
| Hit testing (including `IsHitTestVisible`, clip, transform-aware, shape geometry) | Pointer routing | MEDIUM | Needs the visual layer's transforms and clips. |
| Popup layer (`Popup`, `XamlRoot`, light dismiss, `PopupRoot`, `ToolTip`, `Flyout`/`MenuFlyout`/`ContextFlyout` placement and `FlyoutBase.AttachedFlyout`) | ComboBox, menus, tooltips, ContentDialog all render here | HIGH | Placement logic (`FlyoutBase.ShowAt`, placement modes, edge-collision) is a large, subtle subsystem. |
| Drag and drop (`CanDrag`, `AllowDrop`, `DragDrop` events, `DataPackage`) | Expected on WinUI-class frameworks | HIGH | Defer to P2; needs per-host bridge. |
| Text input / IME (TSF on Windows, IBus/Fcitx on Linux, UIKit/Android IMEs, browser composition events) | TextBox is useless without it | HIGH | Per-host; Skia targets must reimplement because no native text control. |

#### C. Layout and rendering

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `Measure`/`Arrange` two-pass layout with `MeasureOverride`/`ArrangeOverride`, `LayoutUpdated`, `InvalidateMeasure/Arrange`, layout-cycle guard, `UseLayoutRounding`, `Visibility.Collapsed`, margin/alignment/min/max/size | Foundation of "same layout results" | HIGH | Ported `FrameworkElement`/`UIElement` layout. Rounding rules must match to the pixel. |
| Core panels: `Grid` (star/auto/pixel, spans, shared size groups not needed), `StackPanel`, `Canvas`, `Border`, `RelativePanel`, `WrapGrid`/`VariableSizedWrapGrid`, `Viewbox`, `ContentPresenter`, `ItemsPresenter`, `ScrollContentPresenter` | Every theme and app uses these | HIGH (Grid), LOW-MEDIUM (rest) | Grid is the single most reused complex panel. |
| Virtualisation: `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator` | ListView/GridView with real data | HIGH | Container recycling, scroll anchoring, `ContainerContentChanging`. |
| `ItemsRepeater` + `Layout` abstraction (`StackLayout`, `UniformGridLayout`, `FlowLayout`), `ElementFactory`, `RecyclePool` | NavigationView, TreeView, ItemsView, TabView sit on it (WinUI `controls/dev/Repeater`) | HIGH | Self-contained library with its own tests; good early port candidate. |
| `ScrollViewer` (+ `ScrollBar`, `ScrollPresenter`, snap points, chaining, `BringIntoView`, `EffectiveViewport`) | Everything scrolls | HIGH | Two implementations coexist in WinUI (classic `ScrollViewer`, new `ScrollView`/`ScrollPresenter`); port both, classic first. |
| Transforms and clipping: `RenderTransform`, `RenderTransformOrigin`, `CompositeTransform`, `Clip`, `Opacity`, `FlowDirection` mirroring, `CornerRadius` clipping | Templates use them in VSM storyboards | MEDIUM | `Projection`/`Transform3D` is lower priority. |
| Shapes and geometry (Rectangle, Ellipse, Line, Polyline, Polygon, Path; Geometry types and `StreamGeometry` parser; stroke styles) | Icons, progress rings, checkmarks in templates are `Path` | MEDIUM | Needs Skia path ops. |
| Brushes: Solid, LinearGradient, RadialGradient, Image, `XamlCompositionBrushBase` hook; `ThemeResource` brushes that update live | Fluent theme is brush-heavy | MEDIUM | Acrylic/Mica are differentiators, see below. |
| Images (`Image`, `BitmapImage`, `ImageBrush`, `Stretch`, decoding PNG/JPEG/WebP/GIF, `ms-appx:///` loading, DPI scaling qualifiers) | Almost every app | MEDIUM | Decoder crates; `SvgImageSource` is P2. |
| Composition layer: `Visual`, `ContainerVisual`, `SpriteVisual`, `ShapeVisual`, brushes, clips, transforms, damage tracking, render thread (Uno: ~42K lines across 3 projects) | The renderer; layer 1 talks to it only through narrow `Microsoft.UI.Composition` API [HANDOFF 5.3] | HIGH | Skia backend. Damage tracking is needed for acceptable frame cost. |
| Text layout and rendering: shaping (HarfBuzz), BiDi, line breaking, font fallback, `TextBlock` inlines (`Run`, `Span`, `Bold`, `Italic`, `Hyperlink`, `LineBreak`, `InlineUIContainer`), trimming, wrapping, `MaxLines`, line height, `OpticalMarginAlignment`, text scaling | Text is on every screen; metrics decide layout | HIGH | The biggest hidden cost in the domain. Use HarfBuzz/ICU-class libraries; do not write a shaper. |
| Display/DPI: `RasterizationScale`, `XamlRoot`, window size changes, high-DPI snapping | Layout rounding is DPI-dependent | MEDIUM | Per-host input. |

#### D. Resources, styling, theming

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `ResourceDictionary`: keys, `MergedDictionaries`, `ThemeDictionaries` (Default/Light/Dark/HighContrast), `Source="ms-appx:///..."`, lazy value creation, `x:Key`, `x:Shared` | Themes is 127 XAML files of dictionaries | HIGH | Lookup order: element -> ancestor chain -> `Application.Resources` -> system theme resources. |
| `StaticResource` (parse-time, forward refs invalid) and `ThemeResource` (live; re-resolves on theme change and on `RequestedTheme` change) | `ThemeResource` appears 3,589x in Themes and 1,007x in Toolkit [M] | HIGH | WinUI's `xaml-resource-references-tracing-spec.md` is in the clone; follow it. Each `ThemeResource` reference must be tracked as a live dependency. |
| `Style` (`TargetType`, `BasedOn`, `Setter`s whose values may be `ThemeResource`/`Binding`/`TemplateBinding`), implicit (type-keyed) styles, `Style` sealing, setter precedence | All control look comes from styles | HIGH | Implicit-style lookup includes base-class walk and `DefaultStyleKey`. |
| Default styles via `DefaultStyleKey` + `Themes/Generic.xaml` (per library) | Every `Control` subclass, including Toolkit's, loads its look this way | MEDIUM | Needs the library-resource lookup so a projected C# library's `Generic.xaml` is found. |
| App theming: `Application.RequestedTheme`, `FrameworkElement.RequestedTheme`, `ActualTheme` + `ActualThemeChanged`, high-contrast, system accent / `UISettings` | Dark mode and accent colour | MEDIUM | Theme change propagation must re-evaluate every live `ThemeResource` (see above). |
| Fluent control theme as XAML data: `generic.xaml`, `*_themeresources.xaml`, `Common_themeresources*.xaml`, density styles, `XamlControlsResources` merging, corner radius / typography / brush / metric tokens | This is the "ported WinUI theme" the catalog app runs on | HIGH (size, not logic) | [M] WinUI keeps these as XAML under `controls/dev/CommonStyles` and `dxaml/xcp/dxaml/themes`; Uno has its own copy in `Uno.UI.FluentTheme`. These are *inputs* the core must consume, and the first real stress test of the XAML pipeline. |
| Resource loading: `ms-appx:///` and `ms-resource:` URIs, `x:Uid` localisation against resource maps (`.resw`), asset qualifiers (scale, theme, language), embedded fonts | Real apps use all of these | MEDIUM | `ResourceLoader` is part of `Uno.UWP`. |

#### E. Templating and visual states (the contract surface)

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `Control` + `ControlTemplate` + `TemplateBinding` (OneWay to templated parent) + `ContentPresenter` + `ItemsPresenter` + `RelativeSource TemplatedParent` | Every control is lookless and gets its visuals from a template | HIGH | Template is instantiated lazily on first Measure/`ApplyTemplate`, then `OnApplyTemplate` fires. Timing is observable and Toolkit relies on it (63 `OnApplyTemplate`/`GetTemplateChild` hits). |
| `GetTemplateChild(name)` + `TemplatePart` contract (e.g. `PART_Root`, `ContentRoot`, `ContentPresenter`) | Controls find their parts by name; a template that renames or omits one degrades or breaks the control | MEDIUM | Port each control's part-name constants exactly from the C++. |
| `TemplateSettings` read-only DPs on controls (`ComboBoxTemplateSettings`, `NavigationViewItemPresenter` etc.) that templates bind to | Fluent templates bind to these computed values | MEDIUM | Easy to forget; they are part of the public template contract. |
| `VisualStateManager`: `VisualStateGroup`/`VisualState`, `Storyboard`s, `Setter`s (including `Target="Name.Property"` in WinUI 3 and `ThemeResource` values), `StateTriggers` (`AdaptiveTrigger`, custom `StateTrigger`), `VisualTransition`s, `GoToState(control, name, useTransitions)`, `CurrentStateChanging/Changed`, `CustomVisualStateManager` | Themes: 1,420 `VisualState`s [M]; each control drives state through `GoToState` in C++ | HIGH | State-group ordering, transition generation and "latest wins" semantics are fidelity-critical. `VisualState` names like `CommonStates/Normal/PointerOver/Pressed/Disabled` are part of the contract. |
| `DataTemplate`, `DataTemplateSelector`, `ItemsPanelTemplate`, `ItemTemplate`, `ItemContainerStyle`, `ContentTemplate`, `GroupStyle`, `HeaderTemplate` | List and content controls | MEDIUM | Needs the template instantiator shared with `ControlTemplate`. |
| Deferred instantiation: `x:Load`, `x:DeferLoadStrategy`, `ElementStub`, `FindName` realisation | Used inside Fluent templates to keep trees small; Uno has `ElementStub` | MEDIUM | Affects startup time and the binary-size story. |

#### F. Data binding

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `{Binding}`: `Path` (dotted, indexers, attached `(Class.Prop)`), `Mode` (OneTime/OneWay/TwoWay), `Source`, `ElementName`, `RelativeSource` (Self, TemplatedParent), `Converter`/`ConverterParameter`, `FallbackValue`, `TargetNullValue`, `UpdateSourceTrigger`, `DataContext` inheritance | Used throughout apps and Toolkit | HIGH | Needs a *bindable-property lookup* that does not exist in Rust by default: a metadata provider (WinUI's `IXamlMetadataProvider`/`ICustomPropertyProvider` role). Decide once; the C# projection reuses it. |
| `INotifyPropertyChanged` / `INotifyCollectionChanged` equivalents, `ObservableCollection`-style notifications | MVVM expectations | MEDIUM | Rust-native equivalent plus a bridge for the C# projection. |
| `x:Bind` (compile-time bindings, `OneTime` default, function binding, event binding, `x:Phase`) | Dominant in real Uno apps | HIGH | **Zero uses in Themes and Toolkit** [M]. Needed for apps, not for consuming the theme libraries. This lets it be sequenced after the XAML pipeline works. |
| Binding errors/diagnostics (`BindingFailed`) | Debuggability | LOW | |

#### G. XAML pipeline

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| XAML parser front end: XML to typed object graph; property-element syntax, content properties, implicit collection/dictionary adds, `xmlns` and `using:` namespaces, directives (`x:Class`, `x:Name`, `x:Key`, `x:Uid`, `x:Bind`, `x:Load`, `x:Null`, `x:Type`, `x:FieldModifier`, `x:ConnectionId`) | Both compile-time and runtime paths need identical semantics | HIGH | WinUI's `src/dxaml/xcp/core/parser` (`ObjectWriter`, `MeScanner`, XBF reader) is the C++ reference for runtime behaviour [M]. Uno's `XamlFileParser`/`XamlFileGenerator` are the compile-time reference. |
| Markup extensions: `StaticResource`, `ThemeResource`, `Binding`, `TemplateBinding`, `RelativeSource`, `x:Null`, `x:Type`, `x:Static`-class helpers, custom `MarkupExtension` | Toolkit has 2 custom `MarkupExtension`s | MEDIUM | Custom ones from projected C# libraries need a hook. |
| **Conditional XAML**: `mc:Ignorable` + platform prefixes (`win:`, `skia:`, `android:`, `ios:`, `wasm:`, `not_win:`, ...) and `IsApiContractPresent`-style conditional namespaces | [M] 35 of 127 Themes files and 4 of 49 Toolkit files use platform prefixes | MEDIUM | Must be resolved *before* object-graph building, per target. Easy to miss, blocks Themes XAML on the Skia/WASM targets. [M, grep of `X:/src/uno.themes`] Observed bindings: `win` -> the standard presentation namespace (real on Windows, ignorable elsewhere), `not_win` -> `http://uno.ui/not_win`, `ios` -> `http://uno.ui/ios`, `android` -> `http://uno.ui/android`, `skia` -> `http://platform.uno/skia`, `not_skia` -> the presentation namespace. Most `android:` hits (782 of ~804) are the real Android resource namespace, so only about 100 prefix declarations are Uno conditionals. |
| Build-time XAML compiler: markup to Rust code, honouring `Style`/`ControlTemplate`/`VisualStateManager`/`ThemeResource`/part names; also emits per-page code-behind glue (`x:Name` fields, `InitializeComponent`, event wiring, `x:Bind`) | Smallest binaries, AOT-safe, no reflection, fast start | HIGH | Uno's generator emits C#. For C# apps in milestone two, Uno's *existing* C# generator can run against the projection, so the Rust emitter is only for Rust apps and for the ported theme. |
| Runtime XAML loader (`XamlReader.Load`, `Application.LoadComponent`, loading `ResourceDictionary` from URI/string) | App-supplied dictionaries/markup at runtime; also the cheapest way to prove the theme and Toolkit XAML load | HIGH | Same front end as the compiler; different back end (build object graph vs emit code). Needs the full type registry at runtime, which fights the "no per-type startup registration" size rule: resolve with lazily-indexed static tables. |
| Shared XAML intermediate form between compiler and loader | One semantic definition, two back ends, fewer divergences | MEDIUM | WinUI does this with XBF. Whether to use a binary IR is a roadmap decision; the requirement is *one front end*. |
| Diagnostics with line/column (`XamlParseException`) | Debugging 400-template files | LOW | |

#### H. Controls (ported file-for-file from WinUI C++)

Port by tier so each tier unblocks the next and the control catalog grows with it.

| Tier | Controls | Why this tier | Complexity |
|------|----------|---------------|------------|
| 1. Primitives (everything depends on them) | `Control`, `ContentControl`, `ContentPresenter`, `UserControl`, `Page`, `Frame`, `Border`, `TextBlock`, `Image`, shapes, `Panel` family, `ScrollViewer`/`ScrollBar`/`Thumb`/`RepeatButton`, `Popup`, `ToolTip`, `FontIcon`/`SymbolIcon`/`PathIcon`/`ImageIcon`/`BitmapIcon`, `Viewbox` | Templates for every other control are built from these | HIGH collectively |
| 2. Basic interactive | `Button`, `HyperlinkButton`, `ToggleButton`, `CheckBox`, `RadioButton`, `ToggleSwitch`, `Slider`, `ProgressBar`, `ProgressRing`, `TextBox`, `PasswordBox`, `ComboBox`, `ListBox`, `ListView`/`GridView`/`ListViewItem`, `FlipView`, `Flyout`/`MenuFlyout`, `ContentDialog`, `CommandBar`/`AppBarButton`, `SplitView`, `Expander`, `InfoBar`, `NumberBox`, `AutoSuggestBox` | The catalog's first meaningful slice and the minimum for Themes' AppBarButton example (`Root`, `ContentRoot`, `ContentPresenter`, `IconPresenter`; states `Normal/PointerOver/Pressed/Disabled`) [M] | HIGH collectively; `TextBox`, `ComboBox`, `ListView` are the hardest |
| 3. Navigation and composite | `NavigationView`, `TabView`, `TreeView`, `ItemsView`, `ItemsRepeater`-based controls, `BreadcrumbBar`, `SelectorBar`, `PipsPager`, `TeachingTip`, `SplitButton`, `DropDownButton`, `RadioButtons`, `RatingControl`, `PersonPicture`, `TwoPaneView`, `CalendarView`, `DatePicker`, `TimePicker`, `ColorPicker`, `MenuBar`, `CommandBarFlyout`, `TitleBar` | Needed for realistic apps (Gallery/Chefs); mostly composed of tier 1-2 | HIGH |
| 4. Heavy or platform-bound | `RichEditBox`, `RichTextBlock`, `WebView2`, `MediaPlayerElement`, `MapControl`, `InkCanvas`/`InkToolbar`, `SwapChainPanel`, `AnimatedVisualPlayer` (Lottie), `ParallaxView`, `PullToRefresh` | Native hosting, codecs or large engines; see Differentiators/Anti-Features | HIGH to VERY HIGH |

Each control port must carry: public DPs and events, template part names, `TemplateSettings`, `GoToState` call sites, keyboard/pointer/focus behaviour, **its `AutomationPeer`**, and the upstream tests.

#### I. Animation

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `Storyboard` + `Timeline` semantics (`BeginTime`, `Duration`, `AutoReverse`, `RepeatBehavior`, `FillBehavior`, `SpeedRatio`), `Begin/Stop/Pause/Seek`, `Completed` | VSM state changes and every control transition use it | MEDIUM | `xcp/components/animation` + `xcp/core/animation` are the C++ reference. |
| `DoubleAnimation`, `ColorAnimation`, `PointAnimation`, `ObjectAnimationUsingKeyFrames` (+ Discrete/Linear/Spline/Easing key frames), `EasingFunction`s (Cubic, Back, Elastic, Bounce, ...) | Fluent templates use them heavily | MEDIUM | |
| Dependent vs independent animation (UI-thread vs compositor-thread) | Smoothness; WinUI promotes opacity/transform to the compositor | HIGH | Start with UI-thread everywhere; keep the seam. Frame cost and thread model get decided with the render thread. |
| Theme animations and transitions (`FadeIn/Out`, `PopIn/Out`, `Reposition`, `EntranceThemeTransition`, `ContentThemeTransition`, `ItemContainerTransitions`, `TransitionCollection`) | Flyouts, dialogs, list item add/remove use them | MEDIUM | |
| Composition animation: `ExpressionAnimation`, `KeyFrameAnimation`, implicit show/hide animations | Used by controls internally (e.g. scrolling, `NavigationView`) | HIGH | Uno implements these; Toolkit uses none of the Composition API [M]. |

#### J. Accessibility and automation

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `AutomationPeer` tree with control-pattern interfaces (Invoke, Toggle, Selection/SelectionItem, Value, RangeValue, ExpandCollapse, Scroll/ScrollItem, Grid/GridItem, Window, Text) and `AutomationProperties` attached DPs (`Name`, `AutomationId`, `HelpText`, `LabeledBy`, `AccessibilityView`, `LiveSetting`, `PositionInSet`, `SizeOfSet`, `Level`) | WinUI controls each ship a peer (168 peer files in the WinUI clone [M]); UI tests and screen readers query it | MEDIUM per control, HIGH collectively | Port the peer with its control, always. Cheap when done in the same pass, expensive to retrofit. |
| Platform bridges (UIA on Win32, AT-SPI on Linux, NSAccessibility, Android/iOS accessibility, ARIA on WASM) | Real screen-reader support | HIGH per platform | Uno has `Win32Accessibility.cs` [M]. Build the peer tree first; bridges are a later per-host phase. |
| High-contrast themes, keyboard-only operability, focus visuals, text scaling | Part of WinUI behaviour and of the theme XAML | MEDIUM | Mostly covered by theme XAML + focus system. |

#### K. Application, windowing, and non-UI APIs

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| `Application` (`OnLaunched`, `Resources`, `RequestedTheme`, `UnhandledException`, suspend/resume), `Window`, `XamlRoot`/`ContentRoot`, `Window.Content`, title bar, window size/activation | Entry point of every app | MEDIUM | Per-host (Win32/X11/Wayland/macOS/Android/iOS/Browser/FrameBuffer/Headless in Uno [M]). Start with Skia Desktop (Win32) then WASM. |
| `Frame` / `Page` navigation (`Navigate`, back stack, `NavigationCacheMode`, `OnNavigatedTo/From`, transitions) | Every multi-page app | MEDIUM | |
| Skia surface hosting per platform (GL/Vulkan/software/Metal/WebGL, frame pacing, render thread) | Pixels on screen | HIGH | Separate from the compositor already in Uno [HANDOFF 5.4]. Skia binding choice is open and needs a spike. |
| Headless host + image comparison | Required to run upstream tests and to verify "same layout results" without a display | MEDIUM | `Uno.UI.Runtime.Headless` is the pattern [M]. This is how Core Value gets measured. |
| `Uno.UWP`/`Uno.WinRT` subset: `Clipboard`, `DataPackage`, `UISettings` (theme, accent, text scale), `DisplayInformation`, `Launcher`, `ApplicationData`/`StorageFile` basics, `ResourceLoader`, `DispatcherQueue`, `Windows.System`, `Windows.Foundation` value types (`Point`, `Rect`, `Size`, `Uri`) | Required by core UI behaviour, not optional | MEDIUM | The *long tail* (sensors, Bluetooth, geolocation, contacts, ...) is not table stakes. Gate behind Cargo features. |
| Native element hosting on Skia (`ContentControl.Content = native window/view/HTML element`) | Uno documents it [D]; needed for `WebView2` and media on Skia | HIGH | Defer; see Differentiators. |

#### L. Cross-cutting: projection-readiness (a table stake *for this project*)

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Stable language-neutral C ABI: opaque handles + stable IDs, API model JSON with fingerprint, generated bindings | Project requirement; milestone two depends on it | HIGH | FerroUI's shape is the reference for the *ABI*, not for the object model. |
| Subclassable bases: `Control`, `ContentControl`, `Panel`, `FrameworkElement`, `UserControl`, `Page`, `ItemsControl`, `Selector`, `DependencyObject`, with native-to-host callbacks for `MeasureOverride`, `ArrangeOverride`, `OnApplyTemplate`, `OnPointer*`/`OnKey*`, `OnPropertyChanged` | Toolkit bases (`ContentControl` 13, `DependencyObject` 5, `Control` 4, `FrameworkElement` 2, `ItemsControl` 2, `Panel` 2, `MarkupExtension` 2, `Grid` 1, `ToggleButton` 1) [M] plus every app Page/UserControl | HIGH | WinUI uses an "overrides interface" per overridable class [HANDOFF 8.2]. Decide this in the object model phase, not at projection time. |
| Host-defined custom dependency properties of arbitrary value type; boxed values that can hold host objects (GC handles) | Custom DPs and `DataContext` hold arbitrary managed objects | HIGH | The property store's value type must be an extensible variant from day one. |
| Metadata provider for host types (property lookup by name, `x:Type` resolution, activation) | `{Binding}` against view models; XAML loader instantiating Toolkit controls | HIGH | Same mechanism used by Rust-native apps. |

### The XAML contract (what Toolkit/Themes/Extensions XAML needs from the core)

This is the checklist for "runs unmodified". Everything here is derived from [M] counts above and the Themes `AppBarButton` example.

| Contract element | What the core must expose | Fidelity check |
|------------------|---------------------------|----------------|
| Template part names | Every built-in control looks up parts with WinUI's exact names (`PART_*`, `Root`, `ContentRoot`, `ContentPresenter`, `IconPresenter`, ...) via `GetTemplateChild`; missing parts must degrade as in WinUI, not panic | Ported unit test per control + catalog render with Themes template |
| Visual state group and state names | The same `CommonStates`, `FocusStates`, `CheckStates`, `PointerStates`, `DisabledStates`, ... groups and state names, and the same `GoToState` call sites per control | Diff of `GoToState` strings between ported control and WinUI C++ |
| `VisualStateManager` semantics | Setters, storyboards, transitions, `StateTriggers`, `Target="Name.Property"`, custom VSM | Template-driven tests |
| `ThemeResource` | Resource keys from the Fluent set resolve, re-resolve on theme switch, and work inside `Setter`/`VisualState`/brush | Switch Light/Dark/HighContrast in the catalog and compare |
| `ControlTemplate` + `TemplateBinding` + `TemplatedParent` bindings | Binds to *public* DPs and `TemplateSettings` of the templated control | Load Themes' templates through the runtime loader |
| `Style`/`BasedOn`/implicit styles/`DefaultStyleKey` | Per-library `Generic.xaml` lookup | Load Toolkit's `Generic.xaml` through the projection |
| Conditional XAML | `mc:Ignorable` with platform prefixes evaluated for the target | 35 Themes files use them [M] |
| Third-party control hooks | Custom `Control` subclasses from other libraries (e.g. Material `Ripple`) instantiated by name from XAML | Requires the metadata provider and subclassing rows above |

**Not** part of the contract (do not build for it): `x:Bind` (0 uses in all three libraries [M]), `Composition API` use from XAML (0 in Toolkit/Themes), Hot Reload.

### Differentiators (Competitive Advantage)

Aligned to the Core Value (behavioural fidelity) and the project's secondary claims (small, fast, native). Not required for the framework to work.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Fidelity test harness**: upstream WinUI/Uno tests ported with each file, plus headless image comparison against reference renders | Turns "behaves like WinUI" from a claim into a number; this is the project's real moat | HIGH | `Uno.UI.RuntimeTests`, `Uno.UI.UnitTests`, `Uno.UI.TestComparer` are the inputs [M, names only; size unknown]. |
| **Per-file port tracking** (upstream API extraction, port-status tooling, deviation register) | Makes a 900+ file port auditable and parallelisable | MEDIUM | FerroUI's `TRACKING.md`/`DEVIATIONS.md` method [HANDOFF 12]. |
| **Control catalog app** running the ported Fluent theme on Skia Desktop and WASM | Visible acceptance test; also the demo | MEDIUM | Gallery/Chefs exist locally as baseline apps. |
| **One core, two front ends** (Rust apps and, in milestone two, C# apps) over the same C ABI | Only offering of its kind: native core with WinUI semantics, no .NET for Rust apps | HIGH | The C ABI + API model rows in table stakes are the cost; the payoff is milestone two. |
| **Build-time XAML to Rust with no reflection** | Smallest binaries, AOT-friendly, fast start | HIGH | The runtime loader is the table-stakes fallback. |
| **Cargo-feature-gated optional subsystems** (shapes, rich text, calendar/pickers, media, drag/drop, a11y bridges, `Windows.*` long tail) | Real size lever for WASM | MEDIUM | Binary-size design input from day one. |
| **Skia instance sharing with SkiaSharp** (via `libSkiaSharp` C API) | App-drawn `SKCanvasElement` content in the same instance [D] | MEDIUM-HIGH | Only if the C-API Skia route survives the spike. |
| **WASM host with Rust core** (Emscripten) | Primary target; strongest size story | HIGH | Riskiest assumption (linking Rust into .NET's Emscripten runtime); early spike. |
| **Acrylic/Mica/backdrop brushes, `ThemeShadow`/`DropShadow`, lighting effects** | Fluent look parity | HIGH | Uno itself has only generated stubs for `DropShadow` and `CompositionDrawingSurface` [HANDOFF 5.3]; parity with Uno is the bar, not with Windows. |
| **`ConnectedAnimation`, `ParallaxView`, Lottie (`AnimatedVisualPlayer`)** | Polish features | HIGH | WinUI has `ConnectedAnimation.cpp` in `xcp/components/animation` [M]; schedule after core animation. |
| **Native element hosting on Skia** (web view, media, platform controls) | Needed for `WebView2` / media players | HIGH | Per-host; defer. |
| **Accessibility bridges beyond Win32** | Production-grade a11y on all hosts | HIGH per host | Peer tree first (table stakes); bridges as per-host follow-ups. |
| **Runtime theme hot-swap from app-supplied dictionaries** | Falls out of the runtime loader + live `ThemeResource` | LOW (given those) | Cheap differentiator once D and G exist. |

### Anti-Features (Commonly Requested, Often Problematic)

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| Compiling WinUI's C++ as-is | "Reuse the source" | Its own README says it cannot be built outside Microsoft; drags in COM/WinRT and Windows-only infrastructure [PROJECT.md] | Translate file-for-file; WinUI C++ is the *reference*, not the build input |
| Re-implementing the .NET runtime/BCL in Rust (`Nullable<T>`, `IEnumerable`/LINQ, `Task`, reflection, delegates) | Makes line-by-line translation easy | Huge, bloats binaries, defeats the point [PORTING-GUIDE scope rule] | `Option`, `Result`, traits, iterators, `Rc`/`Weak`, RAII; UTF-16 offset bridge only where needed |
| Full WinRT/COM ABI (`IInspectable`, `QueryInterface`, `IReferenceTracker`) inside the core on non-Windows hosts | WinUI does it, so "fidelity" | Needs a WinRT runtime on every platform; unverified off Windows [HANDOFF 8.3] | C ABI with handles and IDs, a custom overrides-callback table, a metadata provider; keep WinRT-*shaped* semantics, not the ABI |
| Avalonia/FerroUI-style styling (pseudo-classes, different part names, CSS-like selectors) | Simpler to implement; FerroUI already does it | Breaks Themes/Toolkit XAML; this is the exact mismatch §9.3 describes | Real `ControlTemplate`/`VisualStateManager`/`ThemeResource` |
| Own control look ("improved" Fluent) or renamed template parts/states | Looks cleaner in Rust | Voids "runs unmodified"; creates silent divergence | Keep names identical; deviations go in a register |
| Non-Skia native-view renderers (Android `View`, iOS `UIView` per control) | Native look and feel | Uno's legacy path; doubles every control's code; contradicts one-core design | Skia everywhere; native hosting only for specific embedded controls |
| Porting Toolkit, Themes, Extensions to Rust | "Complete ecosystem" | Out of scope in PROJECT.md; they are C#/XAML written against the WinUI API | Run through the C# projection; treat their XAML as the compatibility test input |
| Hot Reload / Hot Design | Developer expectation | Both assume managed code | Separate tooling effort; the runtime XAML loader gives theme/dictionary reload cheaply |
| Dual API namespaces (`Windows.UI.Xaml` and `Microsoft.UI.Xaml`) | Legacy UWP apps | Doubles the surface; WinUI 3 names are the target | `Microsoft.UI.Xaml` only; a thin alias layer could come later in the projection |
| Per-type startup registration of every class/property | Easiest way to build a type table | Measured binary-size and startup cost (FerroUI rules) | Static tables, lazy lookups, thin generics over one non-generic core |
| Writing a text shaper / BiDi / line breaker | Perceived control | Months of work, no fidelity gain | HarfBuzz + ICU-class libraries (Uno already uses HarfBuzzSharp) |
| Publishing size or speed claims early | Marketing | No baseline exists for any of Uno, WinUI or FerroUI [PROJECT.md] | Measure a trimmed, published Uno app first; claims later |
| Mixing Rust and C# in one process | Gradual migration | Pays for both runtimes | One front end per app |
| Windows-only features: XAML Islands, `XamlHost`, DirectComposition/`SwapChainPanel` interop, live tiles, Reveal/lights, `MapControl`, `InkCanvas`, `Hub`, `SemanticZoom` | "Parity with WinUI on Windows" | Windows-specific or deprecated; large cost, little cross-platform value | Omit; add only if a catalog or customer need appears |
| Compiling `x:Bind` and full reflection-based binding first | "Binding is table stakes" | Neither is needed to run Themes/Toolkit XAML (0 `x:Bind` uses [M]) | Sequence after the template/VSM/resource pipeline works |

## Feature Dependencies

```
Class model + metadata
    └──requires──> DependencyObject/DependencyProperty store
                       ├──requires──> Collections, Value types/converters, Dispatcher
                       └──enables──> Attached + inherited properties
                                         └──enables──> Logical/Visual tree + NameScopes
                                                           ├──requires──> Routed events ──> Input/Focus ──> Popup layer
                                                           └──requires──> Layout (Measure/Arrange) ──> Panels ──> Virtualisation, ItemsRepeater
                                                                              └──requires──> Composition/Skia rendering + Text layout

ResourceDictionary (+ ThemeDictionaries)
    └──requires──> DependencyObject store, Value converters, XAML parser (for Source=)
Style / DefaultStyleKey / Generic.xaml
    └──requires──> ResourceDictionary, Setter value precedence
ThemeResource live re-resolution
    └──requires──> ResourceDictionary + tree-aware theme change propagation + RequestedTheme/ActualTheme

ControlTemplate + TemplateBinding + ContentPresenter
    └──requires──> Style/DefaultStyleKey, Name scopes, Layout (ApplyTemplate in Measure)
VisualStateManager
    └──requires──> ControlTemplate/name scopes, Storyboard + Animation, Setter precedence (animation layer)
Controls tier 1 ──> tier 2 ──> tier 3     (each control also requires its AutomationPeer and TemplateSettings)

Runtime XAML loader ──requires──> XAML parser front end + type registry + markup extensions + conditional XAML
Build-time XAML→Rust compiler ──requires──> XAML parser front end + type metadata ──enhances──> Runtime loader (one IR, two back ends)
{Binding} ──requires──> metadata provider for property lookup ──shared by──> C# projection
x:Bind ──requires──> compiler + {Binding}-adjacent property observation

C ABI / API model ──requires──> class model + subclass override table + extensible value variant
C# projection (milestone 2) ──requires──> C ABI + metadata provider + subclassable bases

Accessibility bridge ──requires──> AutomationPeer tree ──requires──> controls
Headless host + image diff ──requires──> Composition/Skia + layout   ──enables──> fidelity verification of everything above
WASM host ──requires──> Skia backend + Emscripten linking spike (unverified)
```

### Dependency Notes

- **ThemeResource requires tree-aware theme propagation:** a `ThemeResource` is not "StaticResource with a different keyword". Each reference stays live and re-resolves when `RequestedTheme` changes on any ancestor, which touches the tree, the resource lookup and the property store at once. Retrofitting this after StaticResource-only support is costly.
- **VisualStateManager requires Animation and an "animation" precedence layer:** VSM `Setter`s and `Storyboard`s write at animation precedence, so the property store must have that layer before VSM works.
- **Templates require layout:** `OnApplyTemplate` fires on first Measure; layout, templating and `Loaded` ordering must be built together.
- **Controls require peers and TemplateSettings in the same pass:** retrofitting is the expensive path.
- **Runtime loader and compiler share one front end:** do not write two parsers. The WinUI C++ runtime parser and Uno's generator are two sources of truth to reconcile into one.
- **Metadata provider is shared by bindings, the loader and the C# projection:** one mechanism, three consumers. Define it with the object model.
- **x:Bind conflicts with "do the contract first":** it only appears in apps, not in Toolkit/Themes/Extensions [M], so it can wait.
- **Native element hosting conflicts with WASM-first size goals:** keep it feature-gated.

## MVP Definition

For this project, "MVP" is the first milestone's validation: a control catalog on Skia Desktop with the ported Fluent theme, behaving like WinUI.

### Launch With (v1)

- [ ] Class model, DP store with full precedence, attached/inherited properties, collections, dispatcher — the root of everything
- [ ] Logical/visual tree, name scopes, routed events, pointer/keyboard/focus, Popup layer
- [ ] Measure/Arrange, Grid/StackPanel/Canvas/Border/ScrollViewer/virtualised panels, ItemsRepeater
- [ ] Composition + Skia backend, text layout (HarfBuzz), images, shapes, brushes
- [ ] ResourceDictionary, Style, `DefaultStyleKey`, live `ThemeResource`, theming, ported Fluent theme XAML
- [ ] ControlTemplate/TemplateBinding/ContentPresenter, VisualStateManager, DataTemplate, TemplateSettings
- [ ] Storyboard and animation set used by the Fluent templates; theme transitions
- [ ] Controls tiers 1 and 2 (plus `NavigationView`/`TabView` from tier 3 for catalog realism), each with AutomationPeer
- [ ] XAML parser front end, runtime loader, conditional XAML, markup extensions; then the XAML→Rust compiler
- [ ] `{Binding}` with metadata provider
- [ ] C ABI + API model with subclass hooks, extensible value variant, custom DP registration (designed now, exercised by milestone two)
- [ ] Skia Desktop (Win32) host, Headless host, image-diff harness, ported upstream tests, per-file tracking
- [ ] Minimal `Uno.UWP` subset (Clipboard, UISettings, DisplayInformation, ResourceLoader, DispatcherQueue, basic storage, Launcher)

### Add After Validation (v1.x)

- [ ] WASM host (Emscripten) — after the linking spike proves out
- [ ] `x:Bind` — once the compiler runs the catalog; trigger: porting Gallery/Chefs
- [ ] Controls tier 3 remainder (TreeView, CalendarView, pickers, ColorPicker, TeachingTip, ...)
- [ ] Drag and drop; IME beyond Win32/browser
- [ ] Compositor-thread animations; implicit Composition animations
- [ ] Accessibility bridges (Win32 UIA first, then ARIA for WASM)
- [ ] Android, iOS, Linux hosts

### Future Consideration (v2+)

- [ ] C# projection (milestone two) with the Toolkit/Themes/Extensions as the acceptance suite
- [ ] Acrylic/Mica/shadows/lighting, `ConnectedAnimation`, Lottie, `ParallaxView`
- [ ] Native element hosting (`WebView2`, media), `RichEditBox` depth, `MapControl`, `InkCanvas`
- [ ] The `Windows.*` long tail (sensors, Bluetooth, geolocation, ...)
- [ ] Hot Reload (separate tooling effort, if ever)

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| DP store, class model, precedence | HIGH | HIGH | P1 |
| Layout (Measure/Arrange, Grid, StackPanel, ScrollViewer) | HIGH | HIGH | P1 |
| Resources, Style, ThemeResource | HIGH | HIGH | P1 |
| ControlTemplate + VisualStateManager + TemplateBinding | HIGH | HIGH | P1 |
| XAML parser + runtime loader (+ conditional XAML) | HIGH | HIGH | P1 |
| Skia rendering + composition + text | HIGH | HIGH | P1 |
| Input, focus, routed events, Popup | HIGH | HIGH | P1 |
| Controls tiers 1-2 + AutomationPeers | HIGH | HIGH | P1 |
| Animation (Storyboard, key frames, easing) | HIGH | MEDIUM | P1 |
| Headless host + image diff + ported tests | HIGH | MEDIUM | P1 |
| C ABI + subclassing + extensible values (designed, not fully exercised) | HIGH | HIGH | P1 |
| XAML→Rust build-time compiler | HIGH | HIGH | P1 |
| `{Binding}` + metadata provider | HIGH | HIGH | P1 |
| `x:Bind` | MEDIUM (for contract), HIGH (for apps) | HIGH | P2 |
| WASM host | HIGH | HIGH (unverified) | P2 (spike is P1) |
| Controls tier 3 | MEDIUM | HIGH | P2 |
| Drag/drop, advanced IME | MEDIUM | HIGH | P2 |
| Accessibility bridges | MEDIUM | HIGH | P2 |
| Compositor-thread animation | MEDIUM | HIGH | P2 |
| Android/iOS/Linux hosts | MEDIUM | HIGH | P2 |
| Acrylic/Mica/shadows | LOW-MEDIUM | HIGH | P3 |
| ConnectedAnimation, Lottie, Parallax | LOW | HIGH | P3 |
| Native element hosting, WebView2, media | MEDIUM | HIGH | P3 |
| `Windows.*` long tail | LOW-MEDIUM | HIGH | P3 |

**Priority key:**
- P1: Must have for launch (milestone-one validation)
- P2: Should have, add when possible
- P3: Nice to have, future consideration

## Competitor / Reference Feature Analysis

| Feature | WinUI 3 (C++) | Uno Platform (C#) | FerroUI (Rust, Avalonia-based) | Our Approach |
|---------|---------------|-------------------|-------------------------------|--------------|
| Object model | `CDependencyObject` core + WinRT peers, `IReferenceTracker` lifetime | C# DP store (`DependencyObject.Store.cs`), MUX-referenced files | Avalonia-style with WinUI added beside it | WinUI semantics, Rust ownership, C ABI handles |
| Styling/templating | `ControlTemplate`, VSM, `ThemeResource` | Same, ported from WinUI | Pseudo-classes, different part names; WinUI themes imported with diagnostics | Same as WinUI/Uno, identical part/state names |
| XAML | Closed compiler emits XBF + `.g.cs`/`.g.cpp`; runtime parser/ObjectWriter in repo | Roslyn source generator emits C# (7.6K-line file generator) | Importer + emitter | Shared front end; Rust emitter + runtime loader; C# generator reused for milestone two |
| Platforms | Windows only | Win32, X11, Wayland, macOS, Android, iOS, WASM, FrameBuffer, Headless | Desktop + browser (no host-driven mode in ABI) | Skia Desktop, then WASM, then Android/iOS/Linux |
| Rendering | DComp/D2D | Skia via composition projects | Skia | Skia (binding choice via spike) |
| Third-party XAML libs (Toolkit/Themes/Extensions) | Runs natively | Runs natively | Does not run as-is (§11.3) | Via C# projection in milestone two; XAML consumed by the core |
| Accessibility | UIA peers | UIA peers + platform bridges (Win32 etc.) | Not assessed | Peers always; bridges per host |

## Sources

- `X:/src/uno-rust-port-handoff/.planning/PROJECT.md` and `X:/src/uno-rust-port-handoff/HANDOFF.md` (sections 5, 6, 8, 11, 12) — project scope, measured counts for Toolkit/Themes/Extensions, projection problems, FerroUI method [M/D]
- Local WinUI clone `X:/src/microsoft-ui-xaml` (`src/dxaml/xcp/dxaml/lib`, `src/dxaml/xcp/core/parser`, `src/dxaml/xcp/components`, `src/controls/dev`, `src/controls/dev/CommonStyles`, `specs/xaml-resource-references-tracing-spec.md`) — folder structure and file counts [M]
- Local Uno clone `X:/src/uno/src` (`Uno.UI/UI/Xaml`, `SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator`, `Uno.UI.FluentTheme`) — control list, generator size, Generic.xaml style count [M]
- General WinUI/UWP framework knowledge for the precedence model, VSM semantics, template lifecycle, automation patterns, and conditional XAML prefixes [K]. Platform-prefix namespaces were checked by grep over `X:/src/uno.themes` [M]; the full Uno list (e.g. `wasm`, `macos`, `not_wasm`) was not seen there. The "WinUI XAML compiler is not in the clone" claim was not fully verified [I]; confirm both in the XAML-pipeline phase research.

---
*Feature research for: WinUI-compatible cross-platform XAML UI framework (Rust port of Uno)*
*Researched: 2026-12-14*
