# Architecture Research

**Domain:** WinUI-compatible cross-platform XAML UI framework (Uno-class), ported to Rust, one core with two front ends (Rust host, .NET host)
**Researched:** 2026-12-14
**Confidence:** MEDIUM-HIGH. The shape of WinUI/Uno is HIGH (read from local source). The port-specific design calls are MEDIUM (reasoned, not built). Linking Rust into .NET's Emscripten runtime is LOW (nobody has done it).

**Evidence tags** (same as HANDOFF.md): **[M]** measured or listed from local files this session; **[D]** read from a doc or source file; **[I]** inference from M/D facts; **[K]** general knowledge, not read this session; **[U]** unverified.

Local sources used: WinUI `X:\src\microsoft-ui-xaml` (`winui3/release/1.6-stable`), Uno `X:\src\uno`, FerroUI `X:\src\FerroUI` (docs only). All line counts below are `.cpp`/`.h` or `.cs` files, comments and blanks included.

---

## 0. What the research changes (read this first)

1. **WinUI is three code bodies, not two.** [M]

   | Body | Path under `src/` | Files | Lines | What it is |
   |---|---|---|---|---|
   | xcp core | `dxaml/xcp/core` | 1,392 | 424,125 | `CDependencyObject` family (`CUIElement`, `CButton`, ...), layout manager, XAML parser/object writer, input, text, compositor interop |
   | xcp components | `dxaml/xcp/components` | 920 | 252,728 | property system, metadata, `CValue`, collections, resources, style, VSM, animation, namescope, brushes, focus |
   | DirectUI layer | `dxaml/xcp/dxaml/lib` | 2,645 | 589,652 | WinRT-facing `*_Partial.cpp` classes: **most control logic** (`ButtonBase_Partial.cpp`, `ListViewBase_Partial*.cpp`, `ComboBox`...), automation peers |
   | dev controls | `controls/dev` | 1,152 | 188,813 | C++/WinRT controls built on the **public** API plus XAML templates (`NavigationView`, `NumberBox`, `Repeater`, ...) |
   | PAL/platform | `dxaml/xcp/pal`, `plat` | 141 | 36,094 | Windows-only (`plat/win`) |

   Total about 1.49M lines. A control is therefore not one upstream file: it is `core/core/elements/X.cpp` (properties, enter/leave, hit-test) + `dxaml/lib/X_Partial.cpp` (behaviour) + `dxaml/lib/XAutomationPeer_Partial.cpp` + generated metadata + a section of `dxaml/xcp/dxaml/themes/generic.xaml` (23,820 lines [M]). The "one upstream file to one Rust file" rule needs a per-control module directory, not a single file.

2. **Collapse WinUI's two object layers into one Rust object.** WinUI keeps a core object (`CDependencyObject`) and a WinRT wrapper that holds a "managed peer" (`PegManagedPeer`/`UnpegManagedPeer` show up in `LayoutManager.cpp` [M]). Uno has one class per element [D]. The Rust port has one object per element, with no peer. This removes a whole lifetime protocol from the Rust-only path. The cost lands on the projection (section 7), where the C# object becomes a handle wrapper.

3. **The API model is the root artifact, and WinUI itself works that way.** WinUI generates `StaticMetadata.g.cpp`, `KnownPropertyIndex`, `EnumDefs.g.h`, the IDL, and the proxies from one annotated model (`tools/XCPTypesAutoGen`: `XamlOM`, `Modules/*`) [M: files exist; 192 classes/32 enums in `Modules`, 649 `runtimeclass` entries across 8 IDL files, 14,967 IDL lines]. Whether `Modules` is the complete model or one input among several was not checked [U]. The port should build one machine-readable model (types, properties with flags, events, enums, methods, overridable members, template parts, visual states) and generate from it: Rust metadata tables, the XAML schema, the C ABI IDs, the header, and the C# projection. Stable IDs and a fingerprint are in from the first commit.

4. **One host mode only: host-driven pump.** FerroUI has two (`ferro_app_run` owns the loop; `ferro_app_init_hosted`/`ferro_app_pump` lets the host drive) and documents that **iOS and the browser have no host-driven mode** [D: c-abi.md section 10]. Those are exactly the platforms where .NET or the browser owns the loop. The core must never own a thread's loop. The Rust host is then just another pump driver.

5. **Runtime XAML loader before build-time compiler.** The real WinUI theme (`generic.xaml`) and Themes' 410 templates are the validation corpus. A loader reads them with no compiler; the compiler is a second backend over the same schema and parser front end, built once the loader proves the object model.

6. **VisualStateManager depends on the animation engine.** The `vsm` directory is full of storyboard machinery (`DynamicTimelineHelper`, `DynamicTransitionStoryboardGenerator`, `VisualStateSetterHelper`, `OptimizedVisualStateManagerDataSource` [M]), and Uno ranks `Animations` above `Local` in its precedence enum [M]. VSM setters must out-rank local values [K, I: they ride the animation precedence level]. So the property store needs the animation level, and timing needs to exist, before any templated control can change state. FerroUI's critical-path order (which follows Avalonia) puts animation late; WinUI's does not allow that.

7. **Text sits under layout and is synchronous.** `TextBlock.MeasureOverride` calls shaping and line breaking in the middle of a layout pass. Text layout must be pure CPU in the core; the host supplies only fonts and IME.

8. **Paint is record-then-replay, from day one.** Uno records an `SKPicture` on the UI thread and the host's frame callback replays it, with `RequestNewFrame` coalescing under a lock [M: `CompositionTarget.RenderScheduling.cs`]. Keep that data shape even while everything runs on one thread, so a render thread is an option later and WASM-without-threads still works.

9. **`controls/dev` controls are ordinary clients of the public API.** They can be ported in parallel by many workers once the primitive and items controls are stable, and they are the best early test that the public API is complete.

10. **Projection-readiness is a set of day-one rules, not a later phase** (section 7.7). The six problems of HANDOFF 8.1 are cheap to solve in the object model now and expensive to retrofit after 200 controls exist.

---

## Standard Architecture

### System Overview

```
 FRONT ENDS (apps)
 ┌────────────────────────────┐    ┌──────────────────────────────────────────────┐
 │  Rust app                  │    │  C# app (milestone 2)                        │
 │  uno-app crate             │    │  Microsoft.UI.Xaml.* projection (generated)  │
 │  typed Rust API, XAML      │    │  .NET runtime owns the process               │
 │  compiled to Rust          │    │  XAML compiled to C# against the projection  │
 └─────────────┬──────────────┘    └───────────────────────┬──────────────────────┘
               │ direct calls (no ABI)                     │ P/Invoke + [UnmanagedCallersOnly]
               │                                           │ (static lib on iOS/WASM)
               │                         ┌─────────────────▼───────────────┐
               │                         │  uno-capi  (C ABI, cdylib/.a)   │  generated from API model
               │                         │  u64 handles, stable IDs, Value │  fingerprint checked at init
               │                         └─────────────────┬───────────────┘
 ┌─────────────▼───────────────────────────────────────────▼────────────────────────┐
 │                               uno-core  (Rust, single UI thread)                  │
 │                                                                                   │
 │  CONTROLS      T0 primitives · T1 buttons/range/text · T2 items · T3 popups · T4 dev│
 │  ───────────────────────────────────────────────────────────────────────────────  │
 │  FRAMEWORK     Resources · Style · ControlTemplate/DataTemplate · VSM · Binding   │
 │                XAML runtime loader · (build-time compiler is a separate tool)     │
 │  ───────────────────────────────────────────────────────────────────────────────  │
 │  ELEMENT       UIElement · FrameworkElement · Control · Panel · trees · namescope │
 │                Layout manager · Routed events · Input/Focus/Gestures · Automation│
 │  ───────────────────────────────────────────────────────────────────────────────  │
 │  OBJECT MODEL  Class model/metadata tables · Value · Property store · Collections │
 │                Animation/timing · Dispatcher/timers                               │
 │  ───────────────────────────────────────────────────────────────────────────────  │
 │  RENDER        Composition (Compositor, Visuals, Brushes, Anim) · gfx trait       │
 │                Text (fonts, shaping, layout, editing) · Imaging                   │
 └──────────────────────────────────┬────────────────────────────────────────────────┘
                                    │ HostServices (core→host)   Pump + Input (host→core)
 ┌──────────────────────────────────▼────────────────────────────────────────────────┐
 │  HOSTS (one per platform, written in Rust or C#, share the same contract)        │
 │  Desktop (Win32, macOS, X11/Wayland) · WASM browser · Android · iOS · Linux FB    │
 │  window/surface/GPU context · frame source · raw input · IME · clipboard · fonts  │
 └──────────────────────────────────┬────────────────────────────────────────────────┘
                                    │
                        Skia · HarfBuzz · platform APIs
```

### Component Responsibilities

| Component | Responsibility | WinUI source [M] | Uno analogue [M] | Crate |
|---|---|---|---|---|
| Base types | `Point/Size/Rect/Thickness/CornerRadius/Matrix3x2/Color/Duration/GridLength/KeyTime`, strings, error type | `xcp/components/{math,colors,xstring,...}` | `Uno.Foundation`, `Windows.Foundation.*` in `Uno.WinRT` | `uno-base` |
| API model + generator | The one description of every type, property, event, enum, method, template part, state | `tools/XCPTypesAutoGen` (`XamlOM`, `Modules`), `dxaml/idl/winrt` | `Uno.UI/Generated` stubs, `Uno.ReferenceImplComparer` | `uno-api-model` (tool) |
| Metadata and class model | Static type and property tables, type hierarchy, create-instance fns, dynamic (foreign) types | `components/metadata`, `StaticMetadata.g.cpp`, `DynamicMetadataStorage` | `DependencyProperty*.cs`, `DependencyObject.cs` | `uno-meta` |
| Value and property store | Effective-value resolution, precedence, inheritance, change callbacks, expression sources | `components/DependencyObject` (`PropertySystem.cpp`, `ModifiedValue.cpp`, `ValueBuffer.cpp`), `components/CValue` | `DependencyObject.Store.cs`, `DependencyPropertyDetails*.cs`, `DependencyPropertyValuePrecedences.cs` | `uno-props` |
| Dispatcher | UI thread identity, work queue, timers, wake, `DispatcherQueue` | `components/threading` | `Uno.UI.Dispatching` | `uno-dispatch` |
| Collections | `DependencyObjectCollection`, `UIElementCollection`, resource/setter/state collections with parent and enter/leave | `components/Collection` | `DependencyObjectCollection.cs`, `UIElementCollection.cs` | `uno-props` |
| Trees | Parent links, logical tree, visual tree, live-tree enter/leave, namescopes, inheritance parent, templated parent | `core/core/elements/{UIElement,FrameworkElement}`, `components/namescope`, `components/comptree` | `UIElement.cs`, `FrameworkElement.mux.cs`, `Internal/ContentRoot*.cs` | `uno-element` |
| Routed events | Route build, bubble, handled-events-too, event args, tunnelling of preview events | `core/input/RoutedEventArgs.cpp`, `core/dll/eventmgr.cpp` | `UIElement.RoutedEvents.cs`, `Internal/EventManager.cs` | `uno-element` |
| Layout | Measure/arrange, dirty tracking, layout queue, SizeChanged/LayoutUpdated/EffectiveViewport, rounding, panels | `core/layout/LayoutManager.cpp`, `core/core/elements/{Grid,StackPanel,Canvas,...}` | `UIElement.Layout.cs`, `FrameworkElement.Layout.cs` | `uno-layout` |
| Resources, style, templates, VSM | Dictionary lookup, theme resolution, setters, template instantiation, state groups | `components/{resources,style,vsm,namescope}` | `ResourceDictionary.cs`, `Style/`, `VisualStateManager.cs`, `ControlTemplate.cs` | `uno-styling` |
| Animation | Timelines, storyboards, easing, keyframes, dynamic (VSM) timelines, clock | `components/animation`, `core/animation` | `Media/Animation/` | `uno-anim` |
| Binding | `Binding`, `BindingExpression`, `x:Bind` runtime support, property path walker, converters | `components/DependencyObject` (+`core/core/elements/Binding.cpp`), `dxaml/lib` | `DependencyObject.Binder.cs`, `Data/` | `uno-binding` |
| Composition | `Compositor`, visual tree, brushes, geometry, composition animations, damage | `core/compositor`, `components/{brushes,transforms,graphics}` | `Uno.UI.Composition` (23,330 lines), `.Skia` (4,949) | `uno-composition` |
| gfx | Narrow drawing trait (path, rect, image, glyph run, clip, shader, layer, picture record) over Skia | n/a (D2D/DComp) | `Uno.UI.Composition.Skia` | `uno-gfx`, `uno-gfx-skia` |
| Text | Font manager, fallback, shaping, bidi, line break, paragraph/inline layout, caret/selection, text editing model | `core/text/{Fonts,shaping,TextLayout,BlockLayout,TextBox,RichTextArea}` | `Documents/BlockLayout`, `Uno.UI.Composition.Managed` (13,544 lines: HarfBuzz, fonts, decoders) | `uno-text` |
| Imaging | Decode, cache, `BitmapImage`, `SvgImageSource`, WriteableBitmap | `core/imaging` | `ManagedImageDecoder.*`, `Media/Imaging` | `uno-imaging` |
| Input | Pointer/key/char routing, hit test, capture, gestures, manipulation, focus, accelerators, access keys | `core/input`, `components/{input,focus,gestures,AccessKeys,KeyboardAccelerator}` | `UIElement.Pointers*.cs`, `Internal/FocusAdapter.cs` | `uno-input` |
| Automation | Peer tree, patterns, events; platform-neutral | `dxaml/lib/*AutomationPeer*` | `Automation/Peers`, `Uno.UI.Runtime.Win32/Win32Accessibility.cs` | `uno-automation` |
| XAML runtime | Scanner, pull parser, schema context, object writer, markup extensions, deferred content | `core/Parser` (`XamlPullParser`, `ObjectWriter`, XBF) | `Uno.Xaml` (0.20 MB) | `uno-xaml` |
| XAML compiler | Same front end, Rust code emitter, x:Bind codegen, theme-part trimming | (WinUI compiles to XBF + C++) | `SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator` | `uno-xamlc` (build tool) |
| Controls | Ported behaviour, per-control module dir | `core/core/elements/*`, `dxaml/lib/*_Partial*`, `controls/dev/*` | `Controls/*` (MUX Reference files, 923 [D]) | `uno-controls` (+ feature per family) |
| Themes | Compiled default styles and theme dictionaries, per-control units | `dxaml/themes/generic.xaml`, `controls/dev/*/*.xaml` | `Uno.UI.FluentTheme` (4.11 MB) | `uno-theme-fluent` |
| HostServices contract | The core-to-host and host-to-core interface (section 6) | `pal`, `plat` (replaced) | `IXamlRootHost`, `Uno.UI.Runtime.*` | `uno-host` |
| Hosts | Window, GPU context, frame source, input, IME, clipboard, a11y bridge | `plat/win` | `Uno.UI.Runtime.{Win32,X11,Wayland,MacOS,Android,AppleUIKit,WebAssembly.Browser,Linux.FrameBuffer,Headless}` | `uno-host-*` |
| C ABI | Handles, IDs, Value, events, foreign classes, pump | none (WinRT ABI) | none | `uno-capi` |
| Windows.* APIs | Non-UI WinRT surface | n/a | `Uno.UWP`/`Uno.WinRT` (4.6 MB assembly) | `uno-winrt-*` (feature per area) |

---

## Recommended Project Structure

```
uno-rust/                         (separate code repo; planning stays in this directory)
├── Cargo.toml                    workspace; one profile set incl. `dist` (fat LTO, strip) from day one
├── api/
│   ├── model/                    uno-api.json + fingerprint (checked in, regenerated by tool)
│   └── sources/                  inputs: IDL, XamlOM annotations, Uno reference stubs, hand overrides
├── tools/
│   ├── api-gen/                  model -> metadata tables, header, C# projection, schema
│   ├── xamlc/                    build-time XAML compiler (shares uno-xaml front end)
│   ├── port-status/              per-member tracking vs upstream (FerroUI method)
│   └── xtask/                    CI checks: model drift, port status --check, size budget
├── crates/
│   ├── uno-base/  uno-meta/  uno-props/  uno-dispatch/
│   ├── uno-element/  uno-layout/  uno-styling/  uno-anim/  uno-binding/
│   ├── uno-composition/  uno-gfx/  uno-gfx-skia/  uno-text/  uno-imaging/
│   ├── uno-input/  uno-automation/  uno-xaml/
│   ├── uno-controls/             src/<family>/<control>/{mod.rs, automation.rs, tests.rs}
│   ├── uno-theme-fluent/         generated per-control style units
│   ├── uno-host/                 HostServices + Pump traits (no platform code)
│   ├── uno-host-{win32,macos,x11,wayland,browser,android,ios,fb,headless}/
│   ├── uno-capi/                 extern "C", handle table, generated glue
│   ├── uno-app/                  Rust front end facade (typed API, app builder)
│   └── uno-winrt-*/              Windows.* areas behind features
├── bindings/
│   ├── c/uno.h                   generated
│   └── csharp/                   generated projection (milestone 2)
├── apps/
│   ├── catalog/                  control catalog (validation app)
│   └── hello/                    size baseline app
└── tests/                        golden images (headless host), ported upstream tests
```

### Structure Rationale

- **One crate per layer, not per control.** FerroUI has 124 crates for 14k files [D]; per-layer crates keep the dependency graph visible and checkable (`cargo deny`-style layering test: `uno-props` may not depend on `uno-layout`), while features gate control families (size rule: optional subsystems behind features).
- **`api/` and `tools/api-gen` first.** Everything else is generated from or checked against the model. This is the one place a wrong decision is expensive to change later.
- **Hosts are separate crates and separate from `uno-host`.** The contract crate has no platform code, so the C# host and the WASM host implement the same trait/vtable without linking any Rust host.
- **`uno-xamlc` is a tool, not a crate the runtime links.** The runtime links `uno-xaml` only when the loader feature is on (FerroUI does the same with `markup`, off by default [D]).

---

## 1. Class model and property system

**WinUI:** every XAML object derives `CDependencyObject`; types and properties are numbered by generated `KnownTypeIndex`/`KnownPropertyIndex`; property values are `CValue` (a tagged union); non-default values live in a sparse per-object store; animated or expression values live in `ModifiedValue` [M: file names; K: semantics]. App-defined types get indices from `DynamicMetadataStorage` [M].

**Uno:** `DependencyObject` + `DependencyObjectStore` + `DependencyPropertyDetails`, with an explicit precedence enum [M]:

```
Coercion > Animations > Local > Style > BuiltInStyle > Inheritance > DefaultValue
```

### Decisions for the Rust core

| Decision | Recommendation | Why |
|---|---|---|
| Inheritance | Composition: each class embeds its base's data struct; one static `ClassVTable` per class with base chaining | Rust has no inheritance; this is also the WinUI "overrides interface" shape, so Rust controls and foreign (C#) subclasses fill the same table |
| Object identity | `Rc`-style single-thread refcount with interior mutability; parent as non-owning `Weak`; handle table maps `u64` to a strong ref **only at the ABI** | Rust-to-Rust calls stay typed and zero-cost; ABI handles are validated (no raw pointers cross); the core is `!Send` by design, like WinUI's UI thread |
| Metadata | `const` static tables generated from the API model; **no per-type registration at startup** | FerroUI measured per-type startup registration and per-type observers at about 1.4 MB each [D: PORTING-GUIDE]; WinUI also uses static tables [M] |
| Property identity | `PropertyIndex(u32)`; static range generated, dynamic range (foreign custom DPs) allocated at runtime above `DYNAMIC_BASE` | Same shape as WinUI's known/dynamic split; lets the C ABI register custom DPs without a fixed pool (FerroUI caps 64 classes [D]) |
| Value type | One non-generic `Value` enum: `Null, Bool, I32, I64, F64, Str, Struct(small inline kinds), Object(Rc<dyn DependencyObject>), Boxed(Rc<dyn Any>), Foreign(ForeignRef)` | `Foreign` carries a handle plus a release fn, which is how app-owned C# values live in native storage (HANDOFF 8.1 problem 4). Generic `Property<T>` would instantiate the store per type (size) |
| Store layout | Sparse small-vec of `(PropertyIndex, Entry)` per object; entry holds a per-precedence slot set only when more than one level is active | Most properties are default; WinUI's `ValueBuffer`/`ModifiedValue` split suggests the same [I] |
| Change notification | Per-property static callback `fn(&Obj, &PropertyChange)` from metadata, plus one virtual `on_property_changed` in the class vtable, plus one type-erased observer list for `RegisterPropertyChangedCallback` | The "one type-erased observer" size rule [D] |
| Inheritance flow | Inheritable properties (DataContext, Font*, Foreground, FlowDirection, IsEnabled, RequestedTheme, Language...) resolve through the inheritance parent, which differs from the visual parent for non-visual objects (brushes, transforms) | WinUI/Uno both keep an inheritance context [K] |
| Threading | Every access asserts UI thread in debug; release returns an error through the ABI | WinUI semantics |

### Pattern: static metadata plus class vtable

**What:** The model generates `static PROPS: [PropDef; N]` and per-class `static VT: ClassVTable`.
**When:** Always. No registration at startup, no reflection.
**Trade-offs:** The generator is a hard dependency; hand-edited tables are forbidden (CI checks drift).

```rust
// generated
pub const FRAMEWORK_ELEMENT_WIDTH: PropertyIndex = PropertyIndex(0x0123);
pub static PROPS: [PropDef; N] = [ /* name, owner TypeIndex, kind, default, flags, changed: Option<fn> */ ];

// hand-written per class
pub struct ClassVTable {
    pub base: Option<&'static ClassVTable>,
    pub measure_override: Option<fn(&FrameworkElement, Size) -> Size>,
    pub arrange_override: Option<fn(&FrameworkElement, Size) -> Size>,
    pub on_apply_template: Option<fn(&Control)>,
    pub on_pointer_pressed: Option<fn(&Control, &PointerRoutedEventArgs)>,
    pub on_property_changed: Option<fn(&DependencyObject, &PropertyChange)>,
    // ... every overridable member of the public API, and nothing else
}
```

A foreign (C#) subclass allocates a `ClassDef` at runtime whose vtable entries are trampolines calling registered C callbacks.

---

## 2. Logical tree, visual tree, live tree

- **One parent pointer per object**, plus a separate `templated_parent` and an `inheritance_parent` [K; WinUI `GetParent`, Uno `Parent`/`TemplatedParent`].
- **Logical tree** is the XAML content tree: `Content`, `Children`, `Items`. **Visual tree** is what `VisualTreeHelper` walks after template expansion, and what hit-testing and rendering use. In WinUI/Uno they share parent links; the "logical" view is the part of the tree before templates [K].
- **Live tree** (`IsInLiveTree`): `EnterImpl`/`LeaveImpl` run when an element becomes reachable from a root [M: `CButton::EnterImpl` seen]. Enter triggers: ThemeResource re-resolution, binding activation, `x:Load`, `Loaded`, initial VSM state, popup registration. Leave reverses. **Loaded/Unloaded ordering is a classic fidelity bug source**; port `CUIElement::Enter` ordering from the C++ line by line and write the ordering test first.
- **Roots:** a `ContentRoot` per window or island, owning the visual root, focus manager, popup root, and the `XamlRoot` identity [M: `Uno.UI/UI/Xaml/Internal/ContentRoot*.cs`, WinUI `components/ContentRoot`]. Multiple roots from day one: the browser host can host several views, and tests need isolated roots.
- **NameScope:** per page and per template instance; `FindName`, `GetTemplateChild`, `x:Name` registration happen in the namescope of the creating context [M: `components/namescope`].

---

## 3. Routed events, input, focus

**Routed events.** Build the route (element to root along visual parents, plus popup/root handling), invoke class handlers (the vtable `on_*` entries) and instance handlers, honour `Handled` and `AddHandler(handledEventsToo)`. The engine takes an abstract event kind and args pointer; it does not know about pointers, so it is built before input and tested with synthetic events (e.g. `Click` raised programmatically; FerroUI's `ferro_raise` does the same [D]).

**Input pipeline** (host to core):

```
host raw event (device px, timestamp, modifiers, pointer id, pressure, button state)
  → InputManager::process(window root)
      → coordinate normalisation (scale, root transform)
      → hit test: visual tree, reverse z-order, clip, transform, IsHitTestVisible, per-element override
      → pointer capture / enter / exit tracking → PointerEntered/Exited/Moved/Pressed/Released/Canceled
      → route PointerRoutedEventArgs along the hit path (routed event engine)
      → GestureRecognizer (Tapped, DoubleTapped, RightTapped, Holding, Manipulation*)
      → focus on press (FocusManager), keyboard routed to focused element
  ← events may change tree/properties → layout dirty + frame requested
```

- **Focus** (`FocusManager`: tab order, XY navigation, focus visuals, `GettingFocus`/`LosingFocus`, programmatic focus, access keys, keyboard accelerators) is its own component with its own state [M: `core/dll/focusmgr.cpp`, `components/focus`].
- **Manipulation and scrolling.** WinUI's `ScrollViewer` and touch/inertia use DirectManipulation (`DMContent.cpp`, `DMViewport.cpp`, `InputManagerDMViewportEventHandler.cpp` in `core/input` [M]) and the composition `InteractionTracker`. None of that exists off Windows. Uno has its own implementation in C#. **This is a hidden dependency of every scrolling control** (ListView, ComboBox popup, TextBox, NavigationView). Plan a dedicated "manipulation engine" component and treat it as a risk item, not a detail of ScrollViewer.
- **Text input / IME:** host-to-core composition events (start, update with caret range, commit, cancel); core-to-host "IME enabled, caret rect, input scope". Uno's `IImeSessionHost`/`ImeSessionCoordinator` are the reference [M: names].
- **Popups and light dismiss:** a popup root per content root; popups are visual children of the popup root, hit-tested first. Required before `ComboBox`, `Flyout`, `ToolTip`, `ContentDialog`.

---

## 4. Layout

- **Contract** [K]: `Measure(available)` computes `DesiredSize` via `MeasureOverride`; `Arrange(final_rect)` positions via `ArrangeOverride`. Margin, alignment, min/max, `Width/Height`, `UseLayoutRounding` are applied by `FrameworkElement`'s non-virtual wrappers (`MeasureCore`/`ArrangeCore`), which is where WinUI/Uno edge cases live; port those exactly.
- **Dirty tracking:** invalidating measure marks the element and every ancestor; the layout manager keeps the queue and runs `UpdateLayout` before each frame until clean, with a cycle guard [M: `CLayoutManager` has `GetRequiresMeasure`, `GetRequiresLayout`, `IsLayoutClean`, `PushCurrentLayoutElement`/`Pop`, `PropagateAncestorDirtyFromCurrentLayoutElement`, `LayoutCycleDebugSettings`].
- **After layout:** `SizeChanged` queue, `EffectiveViewportChanged` queue, `LayoutUpdated`, layout transitions (`TransitionLayout`), deferred element insertions [M: all in `LayoutManager.cpp`]. These events can mutate the tree and re-dirty layout, hence the loop.
- **Panels:** Grid, StackPanel, Canvas, RelativePanel, VariableSizedWrapGrid, WrapGrid, plus virtualizing panels (ItemsStackPanel, ItemsWrapGrid; `Repeater` and its layouts in `controls/dev`).
- **Layout calls text and, for some controls, templates.** `Control.Measure` applies the template first if not yet applied. So layout depends on styling, and styling depends on the property store, never the reverse.
- **No layout during paint.** Paint reads arranged sizes only.

---

## 5. Styling, templates, resources, VSM

### 5.1 Resource resolution (the lookup order is the contract)

For `{StaticResource K}` and `{ThemeResource K}` from an element [K, matches `components/resources/{ResourceResolver,ScopedResources,ResourceDictionary}.cpp` names]:

1. Walk from the element up the parent chain, checking each `FrameworkElement.Resources` (including `MergedDictionaries`, last-merged wins, and the dictionary's own entries before merges).
2. A reference **inside a template** resolves in the scope where the template was *defined* (captured as scoped resources), then the instantiated tree.
3. `Application.Resources` (merged dictionaries, then the active `ThemeDictionaries` entry for Light/Dark/HighContrast chosen by the element's effective `RequestedTheme`).
4. Built-in system resources (WinUI's `generic.xaml` + theme resources).

`StaticResource` resolves once at load time; `ThemeResource` re-resolves when the effective theme changes. WinUI stores that as an expression-like value so re-resolution touches only the affected properties [K]. Keys are interned or compile-time hashed (`ct_hash.h` [M]); the Rust port should intern at load and compile-time hash generated keys.

### 5.2 Style, ControlTemplate, DataTemplate

- `Style`: `TargetType`, `BasedOn`, `Setters` (property, value, and `ThemeResource`-valued setters), sealed-after-use. Applied at precedence `Style`; the default style from `generic.xaml` at `BuiltInStyle` [M: enum].
- `ControlTemplate`/`DataTemplate`/`ItemsPanelTemplate` are **deferred content**: a stored recipe that creates an element tree on demand. The recipe is the seam between the two XAML backends:

```
trait TemplateFactory { fn instantiate(&self, ctx: &mut TemplateContext) -> Element; }
  • runtime loader  : replays a stored node stream through the ObjectWriter
  • compiled XAML   : a generated Rust fn calling shared helpers
```

Both produce the same objects, namescope and `TemplatedParent`, so `Style`, `ControlTemplate` and `VisualStateManager` behave identically whichever backend produced them. Never let the two backends diverge on semantics; share the helper layer.

- **Template instantiation flow** (inside `Control.Measure`, or `ApplyTemplate()`): resolve effective style, then template → `instantiate` → set `templated_parent` on the new root and its namescope → wire `TemplateBinding`s (one-way to the parent's DP) → register the root's `VisualStateGroups` → `OnApplyTemplate` (control caches `GetTemplateChild("PART_...")`) → enter live tree → go to initial states.

### 5.3 VisualStateManager

- `VisualStateGroups` attached property on the template root; `GoToState(control, name, useTransitions)`; state = setters + storyboard + triggers (`AdaptiveTrigger`, `StateTrigger`); transitions (`VisualTransition`, generated duration) [M: all in `components/vsm` names].
- **Setters apply at animation precedence** so they override local values and are removed when the state exits [K/I]. Use the WinUI optimisation of a compact data source (`OptimizedVisualStateManagerDataSource` [M]) instead of building a storyboard per `GoToState`.
- **Fidelity contract** (HANDOFF 11.2): controls signal state only through `GoToState` with WinUI's group and state names; templates from Themes rely on `CommonStates/Normal|PointerOver|Pressed|Disabled`, `FocusStates`, etc., and on part names (`PART_ContentPresenter`, `ContentRoot`...). Generate a conformance table (control, parts, groups, states) from the upstream templates into the API model, and fail CI if a control does not go to every upstream state.

### 5.4 Animation

Two engines, both required, with different homes:

| Engine | Drives | Clock | Where it runs |
|---|---|---|---|
| XAML timelines (`Storyboard`, `DoubleAnimation`, keyframes, easing, `ObjectAnimationUsingKeyFrames`, dynamic VSM timelines) | DependencyProperty values at `Animations` precedence | frame clock | UI thread |
| Composition animations (`KeyFrameAnimation`, `ExpressionAnimation`, implicit animations, `InteractionTracker`) | `Visual` properties | frame clock | UI thread first; render thread later |

`ExpressionAnimation` is used by 31 WinUI files [D: HANDOFF 14]. How complete Uno's is was not checked [U].

---

## 6. Host boundary and the pump model

### 6.1 Principle

**The core never owns a thread's loop, never blocks, and never creates threads in the default build.** The host owns the loop, the window, the GPU context, and time. The core is driven by calls.

### 6.2 The contract (two directions)

```
HOST → CORE (calls into uno-core; all on the UI thread unless stated)
  core_init(abi_version, model_fingerprint, &HostServices)         once
  core_pump(now_ns)            run due timers, posted work, dispatcher queue; not reentrant
  core_next_wake() -> ns|NONE  time until the core next needs a pump (0 = work ready)
  core_post(fn, ud)            ANY thread; enqueue work; triggers HostServices.request_wake
  window_create(&WindowHost, size_px, scale) -> WindowId
  window_resize / set_scale / set_visible / set_theme / set_insets
  window_input(win, &InputEvent)         pointer, wheel, key, char, focus, IME comp., lifecycle
  window_frame(win, &FrameTarget, ts) -> FrameResult     layout → record → paint into host target
  window_close(win)

CORE → HOST (HostServices / WindowHost vtables supplied by host)
  request_wake()               ANY thread; "schedule a core_pump on your loop"
  request_frame(win)           "call window_frame at the next vsync" (coalesced by core)
  set_cursor / set_ime_state(caret_rect, scope) / set_title / set_input_pane
  clipboard_get / clipboard_set   (async result delivered as an input event)
  font_enumerate / font_load(family, style) -> bytes or file handle   (fallback chain)
  acquire_surface(win) -> FrameTarget description
  a11y_publish(tree delta)     later
  native_view_host_*           later (Uno's native element hosting)
```

`FrameTarget` describes how the core draws this frame: `{ GL fbo + size, Metal texture, Vulkan image, raster pixel buffer + stride }` plus pixel size and scale. The **host creates and owns the GPU context and swap chain** (as Uno's hosts do: `Win32GraphicsContext`, `WebGlBrowserRenderer`, `AppleMetalGraphicsContext`, `ChoreographerFramePacer` [M]); `uno-gfx-skia` builds the Skia context for it. The host answers every `request_frame` with a `window_frame`; Uno logs a stalled render request as a host bug because it freezes the app [M].

### 6.3 Pump loop (identical on every platform)

```c
static void wake(void *ud)  { post_to_my_loop(pump_now); }        // any thread
static void pump_now(void)  {                                      // UI thread
    core_pump(now_ns());
    int64_t next = core_next_wake();
    if (next == 0)              post_to_my_loop(pump_now);
    else if (next != WAKE_NONE) start_my_timer(next, pump_now);
}
// frame source separately: vsync/rAF/Choreographer/CADisplayLink → window_frame()
```

This is FerroUI §19.1 minus the `ferro_app_run` second mode and minus its `loop_kind` split [D]; one mode removes a test matrix.

### 6.4 Per-platform

| Platform | Process/loop owner | Rust front end | .NET front end | Frame source | Surface | Notes |
|---|---|---|---|---|---|---|
| Desktop (Win32, macOS) | Either | `uno-host-win32`/`-macos` own loop, call pump | C# host (adapted from Uno's) calls pump over the C ABI; or app calls a Rust host entry | DWM/vsync (`Win32RenderPacer`, `CVDisplayLink`) | GL/Vulkan/Metal/D3D-interop or raster | Windowing: hand-written per OS vs a Rust windowing crate is a **decision to bring to the owner** (new dependency); IME and accessibility limits of any crate must be checked first |
| Linux (X11, Wayland, FB) | Either | `uno-host-x11`, `-wayland`, `-fb` | C# host | frame callback / vblank / timer | EGL/GL/Vulkan/raster | Wayland has no foreign-surface embedding [D] (irrelevant to a full-window host) |
| Android | **Android runtime** (activity, Looper) | Rust `cdylib` loaded by an activity shim (Java/Kotlin); `ANativeActivity` or a thin shim | .NET Android app loads `libuno.so`; C# calls pump | `Choreographer` | GL/Vulkan `Surface`, or raster | Pump on the main looper; `request_wake` posts to it |
| iOS | **UIKit** (`UIApplicationMain`) | Rust `staticlib` linked into an Xcode/Swift shim host | .NET iOS app, Rust core as static lib via `__Internal` P/Invoke [K] | `CADisplayLink` | Metal layer | **This is the platform with no host-driven mode in FerroUI**; the one-mode design is what unblocks it. Static linking required [D: HANDOFF 9.5] |
| WASM browser | **Browser** (event loop; `main` returns) | Rust core + host as one module (`wasm32-unknown-emscripten`) | .NET WASM runtime owns bootstrap; Rust core linked in as an Emscripten static lib (see 6.5) | `requestAnimationFrame` | WebGL2 (JS creates the context and registers it with Emscripten's `GL`; Skia builds its GL interface on it) [D: FerroUI browser doc, spike-verified on their side], 2D canvas raster fallback | Single thread by default |

### 6.5 WASM specifics

- **Never block.** No `sleep`, no blocking `recv`, no sync file or network call, no `thread::spawn` in the default build. `request_wake` maps to `MessageChannel`/`scheduler.postTask`/`setTimeout(0)` and `core_next_wake` to one `setTimeout`; frames to `requestAnimationFrame` [D: Avalonia's `BrowserSingleThreadedDispatcherImpl` as documented by FerroUI; same recipe, so [I] it applies here].
- **Target:** `wasm32-unknown-emscripten`. Skia and HarfBuzz are available as Emscripten static libraries [D]; `wasm32-unknown-unknown` lacks a C++ toolchain path for them [D]. Panic and exception ABI must match across Rust and .NET's Emscripten build (Rust 1.93 switched the Emscripten unwind ABI to wasm exceptions [D]); the Emscripten version must match the .NET runtime's [D: HANDOFF 5.6].
- **Rust host on WASM:** one module, JS glue for canvas, input, clipboard, IME (hidden `<input>`), fonts (bundled default font because there is no system font enumeration; Uno ships `UseOpenSans` generation [M: name]).
- **.NET host on WASM** [U, riskiest assumption]: the Uno bootstrapper already links Emscripten `.a` files into `dotnet.native.wasm` and calls them by P/Invoke [D]. The core would be one such archive, with C# driving `core_pump` from the existing JS-interop timers and `window_frame` from rAF. Nobody has done this. **Spike it before any phase depends on WASM.**
- **Threads** (`WasmEnableThreads`) are a later optimisation: UI thread on a worker with an `OffscreenCanvas` render worker, as Uno and Avalonia do [D]. The data shape (recorded picture, section 8) already supports it.

### 6.6 Headless host

A first-class host from the first rendering phase: no window, raster target, deterministic clock supplied by the test. Golden-image tests, ported upstream layout tests, and CI all run here (Uno has `Uno.UI.Runtime.Headless` [M]; FerroUI uses its headless platform with the real renderer [D]).

---

## 7. The C ABI seam: one core, two front ends, five platforms

### 7.1 Shape

```
        generated from api/model/uno-api.json
 ┌──────────────────────────┬─────────────────────────────┬────────────────────────────┐
 │ uno-core Rust tables     │ uno.h (C header, IDs)       │ C# projection (milestone 2)│
 └──────────────────────────┴─────────────────────────────┴────────────────────────────┘
                             uno-capi: extern "C", no logic of its own
```

- **Rust apps never use the ABI.** `uno-app` calls `uno-core` types directly. The ABI crate is a thin layer; it must not become the only way anything works.
- **The ABI crate contains no behaviour.** If a function needs logic, that logic goes in core and is also reachable from Rust.

### 7.2 Handles, IDs, errors

| Item | Design |
|---|---|
| Handle | `u64` = generation(32) + slot(32) in a UI-thread handle table holding a strong ref. Stale handle returns `UNO_STALE_HANDLE`, never UB |
| IDs | Stable numeric IDs for types, properties, events, methods, enums, from the model; dynamic IDs above `DYNAMIC_BASE`; model fingerprint compared at `core_init` |
| Status | Every call returns `UnoStatus` (`OK=0`, negative errors) or an ID/handle; `uno_last_error()` thread-local message, like FerroUI [D] |
| Panics | Caught at the boundary and mapped to a status; release profiles abort (same as FerroUI [D]) |
| Threads | UI-thread-only except `core_post`, ID lookup, version, last-error. Wrong thread returns an error code |
| Strings | UTF-8 pointer+length across the ABI; the C# side converts from UTF-16. UTF-16 offsets for text APIs are a conversion at the boundary, not a type in the core |

### 7.3 Values

```c
typedef struct { uint8_t tag; uint8_t pad[7]; union { int64_t i; double f; uint64_t h; struct {const uint8_t* p; uint64_t n;} s; } v; } UnoValue;
```

Tags: null, bool, i32, i64, f64, string, handle (core object), **foreign (app object: `{ud, release_fn}`)**, small structs by kind (Point, Size, Rect, Thickness, CornerRadius, Color, GridLength, Duration, Matrix, ...). FerroUI's kinds are int64/float64/bool/text only and 145 of its 1,803 property declarations are `unsupported` [M]; WinUI needs objects and structs for custom DPs on day one.

### 7.4 Foreign classes (the subclassing answer)

WinUI's mechanism is an "overrides" interface that the subclass implements and the framework calls [D: HANDOFF 8.2]. The port's equivalent is the `ClassVTable` of section 1. A foreign class registration supplies:

- `base` = **any** public class ID (FerroUI: four bases [D]),
- a callback table: `on_create, on_measure, on_arrange, on_apply_template, on_pointer_*, on_key_*, on_property_changed, on_attached, on_detached, on_render?...` for every overridable member in the model,
- custom DPs: `property_register(owner, name, kind, default Value, flags, changed_cb)` for any `UnoValue` kind,
- per-instance `foreign_state` (the GC handle),
- unlimited count (dynamic `ClassDef` allocation; FerroUI caps at 64 [D]),
- text input, focus and automation callbacks forwarded (FerroUI does not forward them [D]).

**Re-entry rule:** the core holds no borrow of any object across a callout; objects may be mutated by the callback and the core re-reads state afterward. This is mandatory for Rust-only code too, since Rust controls call each other's overrides.

### 7.5 Lifetime across languages

- Core object to app object: `Foreign` values and `foreign_state` hold a release callback. When the core drops one it calls `release(ud)` on the UI thread (the C# side frees a `GCHandle`).
- App object to core object: the wrapper holds one strong handle; releasing it is the wrapper's finalizer or `Dispose`, posted to the UI thread.
- **Cycles** (app object holds core object, core object holds app object): the WinUI answer is `IReferenceTracker`/`ReferenceTrackerManager` [M: `components/lifetime`]. The cheap first answer is: a core object that has `foreign_state` or `Foreign` values is "pegged" (strong) only while it is in a live tree or has pending events, and weak otherwise, with the C# side holding the managed object strongly through the handle wrapper. Design this in the ABI's handle semantics before the projection exists, and prove it in the readiness gate (7.8). [I; needs a spike]

### 7.6 Calls, events, batching

- Scalars: generic `get_value(handle, prop_id, &UnoValue)` and `set_value`. Methods: `invoke(handle, method_id, args*, nargs, &result)`. **FerroUI's model has no `methods` key [M]; the model here must.**
- Events: `subscribe(handle, event_id, fn, ud, release)`; callbacks on the UI thread; return value means handled for routed events. Args: a pointer to a typed event-args struct valid for the call, not scalar-only reads as in FerroUI.
- Chatty-call mitigation (HANDOFF 8.1 problem 5): the projection's property setters go through `set_value`; FerroUI measured 26.9 ns per write and about 10 ns per element for layout callbacks [D]. Defer frames/signal slots; the call-per-property path is the baseline and is measured in the readiness gate. Generated code (compiled XAML to C#) should call helpers that set many properties per call.
- XAML to C# (milestone 2) targets the projection API; the runtime loader (`uno-xaml`) is exposed as `xaml_load(text)` for app-supplied dictionaries.

### 7.7 Day-one rules that keep the projection possible

These are the architectural constraints this research recommends adopting before the first control is written:

1. No Rust generics or traits in the **public object model** surface. A class, property, event, and method is addressable by ID.
2. Every overridable member is a vtable slot; no non-virtual logic is "secretly" the thing apps override.
3. `Value` includes `Foreign` and object kinds from the first commit.
4. Metadata tables are data, extendable at runtime for foreign types; the XAML loader and the binding engine look types up through them, never by Rust `TypeId`.
5. The core never holds a borrow across a callout.
6. No panics as control flow; every fallible API returns `Result` mapped to `UnoStatus`.
7. Strong refs from core to app objects only through `Foreign` + release.
8. Events carry typed args structs described by the model.
9. Nothing in core calls `std::thread`, blocks, or reads the clock directly; time comes from the pump (`now_ns`), which also makes tests deterministic.
10. Binding source access goes through a `BindableObject` trait (get/set by name, change notification) so a C# view model plugs in the same way as a Rust one.

### 7.8 Projection-readiness gate

After the first templated `Button` works end to end (Phase 3 below), build a **C test program** (no Rust, no C#) that: creates a window, subclasses `Control` with an `on_measure` and a custom `Foreign`-typed DP, loads a `ControlTemplate` from XAML text, binds to a foreign view-model, handles `Click`, and tears down with no leaks. If this passes, the six problems of HANDOFF 8.1 are solved at the boundary and the 200-control port can proceed. If it does not, change the object model now.

---

## Architectural Patterns

### Pattern 1: Model-first generation

**What:** One model drives tables, schema, header and bindings; a drift check runs in CI.
**When:** Always.
**Trade-offs:** Up-front tool work; avoids four hand-maintained copies. FerroUI's CI fails on binding drift [D].

### Pattern 2: Thin generic shim over one non-generic core

**What:** `Property<T>` wrappers are inline shims that call non-generic `set_value(Value)`.
**When:** Any API where typed Rust ergonomics matter.
**Trade-offs:** One extra conversion; avoids per-type instantiation (1.4 MB cost in FerroUI [D]).

### Pattern 3: Record, then replay

**What:** Each visual caches a recorded draw list; a frame walks visuals and replays; damage rectangles limit replay.
**When:** From the first paint code.
**Trade-offs:** Memory for recorded lists; enables render thread, animation without re-record, and tests that diff draw lists instead of pixels.

### Pattern 4: Programmatic first, markup second

**What:** Every object, style, template, and dictionary is constructible from Rust code before the loader exists; the loader and compiler are two ways to call the same constructors.
**When:** Breaks the resources/loader circularity.
**Trade-offs:** Early tests are verbose.

### Pattern 5: Port unit = control module directory

**What:** `controls/<family>/<control>/{mod.rs, automation.rs, tests.rs}` carrying references to all upstream files, with the port-status tool tracking members.
**When:** Every control.
**Trade-offs:** Matches the FerroUI method [D] adapted to WinUI's split source.

---

## Data Flow

### Frame flow

```
host vsync
  → window_frame(win, target, ts)
      → dispatcher drain (posted work, timers due) ─────────────┐
      → animation tick (XAML timelines write Animations-level values; composition anim)
      → layout manager: while !clean { measure/arrange } → SizeChanged/LayoutUpdated events
      → visual sync: dirty elements push offset/size/clip/transform/brush into Visuals
      → record: dirty visuals re-record draw lists (text → glyph runs, shapes → paths)
      → replay: walk visual tree, replay lists into Skia target, honour damage
  ← FrameResult { needs_another_frame, next_wake }
```

### Input flow

```
host event → window_input → hit test → routed event → class vtable + instance handlers
          → property sets / GoToState / tree edits → invalidations → request_frame (coalesced)
```

### Property change flow

```
set_value(obj, prop, v, source=Local)
  → store: resolve effective value across precedences
  → if effective changed:
       metadata flags: AffectsMeasure/Arrange/Render → invalidate (layout queue / visual dirty)
       Inherits → walk inheritance children
       static changed cb → vtable.on_property_changed → observers (type-erased)
       expression/binding listeners (BindingExpression::on_target_changed)
```

### Template expansion flow

```
Control.Measure → needs template? → resolve style → resolve template
  → TemplateFactory::instantiate (loader replay or compiled fn)
  → set TemplatedParent, namescope, TemplateBindings
  → VSM groups registered → OnApplyTemplate → Enter live tree → GoToState(initial)
```

### Foreign override flow (C# subclass, milestone 2)

```
Layout → vtable.measure_override → trampoline → C callback (managed UnmanagedCallersOnly)
  → C# MeasureOverride → calls child.Measure(...) through ABI → core (no borrow held) → returns size
```

### State

The UI thread owns all objects. Render-thread work (later) receives only recorded lists and immutable snapshots; never object references. Other threads reach the UI thread only through `core_post`.

---

## Build Order

### Dependency graph (edges are "needs")

```
base types
  └ API model + generator ──► metadata/class model ──► Value ──► property store ─┬► dispatcher/timers
                                                                                 ├► collections
                                                                                 └► trees (parent, enter/leave, namescope, inheritance)
trees ──► routed events engine
trees ──► layout manager ─┐
                          ├──► composition visuals ──► gfx(Skia) ──► host(headless, desktop) ──► FIRST PIXELS
text (fonts, shaping, layout) ─┘   (layout calls text; paint uses glyph runs)
property store ──► animation/timing (Animations precedence)
resources ──► style ──► templates ──► VSM (needs animation) ──► Control/ContentPresenter
binding (TemplateBinding, Binding)  ──► templates, XAML loader
XAML runtime loader (needs: metadata, collections, resources, binding, templates) ──► theme loading
input (needs: visual tree, composition transforms/hit test, routed events, focus) ──► controls with behaviour
manipulation engine ──► ScrollViewer ──► items controls, ComboBox, TextBox
popup root ──► Flyout, ComboBox, ToolTip, ContentDialog
items controls (needs: ItemContainerGenerator, virtualizing panels, Selector, ScrollViewer)
controls T0..T3 ──► dev controls (T4) (public-API clients)
XAML compiler (needs: loader's schema/front end + stable template contract)
C ABI (needs: class model, Value, events; verified by the readiness gate)
platform hosts beyond desktop (need: pump contract frozen)
```

### Build order (suggested phase structure)

| # | Phase | Contains | Proof it is done | Why here |
|---|---|---|---|---|
| 0 | **Spikes and method** | (a) Skia binding choice + WASM: Rust core as Emscripten static lib linked into a .NET WASM app, one call and one callback each way. (b) Ownership/handle model on a 10k-node tree. (c) API-model generation from IDL/XamlOM for ~20 types. (d) port-status tooling + headless golden-image harness. Size budget tooling (`dist` profile, per-crate size report) | Written decisions; a size number for an empty core | The three riskiest assumptions in PROJECT.md, plus tooling every later phase uses |
| 1 | **Object model** | API model + generator, `uno-base`, class model, `Value`, property store with all precedences and inheritance, dispatcher/timers (pump-driven), collections, trees + enter/leave + namescope, routed events engine | Ported unit tests for property system, trees, events pass; a Rust test builds a tree and observes property inheritance and routing | Everything depends on it; projection day-one rules (7.7) are enforced here |
| 2 | **First pixels** | Layout manager + `FrameworkElement` wrappers + Border/Grid/StackPanel/Canvas; composition visuals + brushes; gfx trait + Skia; text (fonts, shaping, bidi, line break, TextBlock); headless host; desktop host (Win32 first) | Layout results match upstream tests; golden images for a panel/text scene on headless and a live window | Proves layout, composition, text, the pump and the frame contract together |
| 3 | **Styling and templates** | Resources, Style, ControlTemplate/DataTemplate, TemplateBinding/Binding basics, XAML timelines + Storyboard, VSM, `Control`/`ContentControl`/`ContentPresenter`, XAML runtime loader (programmatic API first), input + hit test + focus + pointer-driven states, first `Button` with the real `generic.xaml` section | A templated `Button` from WinUI XAML changes state on hover/press; template parts and state names match upstream | Everything after is "more controls on top" |
| 3.5 | **Projection-readiness gate** | The C test program of 7.8, `uno-capi` thin slice, header generation | Gate passes | Cheap now, expensive after the control wave |
| 4 | **Control waves** | T1 buttons, toggles, range, text input (TextBox editing model, IME seam); manipulation engine + ScrollViewer; T2 items (ItemContainerGenerator, ListView/GridView, ComboBox, Selector, virtualizing panels); popups (Popup root, Flyout, ToolTip, ContentDialog); T4 dev controls in parallel lanes; automation peers behind a feature | Control catalog page per control; upstream control tests ported | Parallelisable by family once Phase 3 stands |
| 5 | **Compiler and theme trimming** | `uno-xamlc` (Rust emitter over the loader's front end), x:Bind codegen, per-control theme units, by-use linking | Compiled catalog equals loader catalog (golden images); size report | Optimisation after correctness (loader is the oracle) |
| 6 | **WASM host** | Browser host on Rust, then .NET-WASM linking if the spike passed | Catalog runs in a browser | Contract frozen by then |
| 7 | **Android, iOS, Linux hosts** | Pump per platform, IME, a11y bridges | Catalog per platform | Each reuses the contract |
| L | **Parallel lane: Windows.* (`Uno.WinRT`)** | Foundation types and input enums needed in Phase 1 to 2; the rest (Storage, ApplicationModel, Devices, Networking) any time after, behind features | Per-area tests | Independent of the UI core except for a small early slice |
| M2 | **Milestone two: C# projection** | Generated `Microsoft.UI.Xaml.*` C# over `uno-capi`; C# XAML compile target; .NET hosts per platform | An existing Toolkit/Themes sample builds against the projection | Needs everything above; the object model rules of 7.7 are what make it possible |

**Why this order differs from FerroUI's critical-path list** [D: CRITICAL-PATH.md, HANDOFF 12]: that list (class model, dispatcher, collections, logical tree, styling, visual tree, layout, events, media, drawing, text, binding, animation, Skia, HarfBuzz, platforms, controls, XAML, themes, desktop entry, catalog) follows Avalonia, where styling is selector-based and states are pseudo-classes. In WinUI, templates need binding and animation before any control changes state, the loader precedes the theme, and the host pump must exist before the first pixel, so "platforms" and "binding" and "animation" move earlier and the "styling" row splits.

**Parallelism inside phases:** generator and model (tools) in parallel with `uno-base`; text in parallel with layout once the `gfx` trait is fixed; hosts in parallel with composition once `FrameTarget` is fixed; control families after Phase 3.

---

## Anti-Patterns

### Anti-Pattern 1: Two modes of host

**What people do:** `app_run` owns the loop, plus a "hosted" mode bolted on later (FerroUI).
**Why it's wrong:** The browser and iOS cannot run the first mode; the second mode is then tested last and under-covered.
**Do this instead:** Pump only, from Phase 1; the Rust desktop host is a pump client.

### Anti-Pattern 2: A per-type generic property system

**What people do:** `DependencyProperty<T>` with typed storage and typed observer chains.
**Why it's wrong:** Instantiation per value type cost FerroUI about 1.4 MB at hello world [D], and `Foreign` values cannot be generic.
**Do this instead:** Non-generic `Value`, typed shims outside.

### Anti-Pattern 3: Registering types at startup

**What people do:** `register_all_types()` building tables at runtime.
**Why it's wrong:** Startup cost and pins every control into the binary, killing by-use linking.
**Do this instead:** `const` tables from the model, referenced from each control's vtable.

### Anti-Pattern 4: Collapsing the template contract

**What people do:** Re-express states as pseudo-classes or rename parts "to be idiomatic".
**Why it's wrong:** Themes' 410 templates (3,589 `ThemeResource`, 1,420 `VisualState` [M: HANDOFF 11.1]) stop working.
**Do this instead:** Keep WinUI part and state names; generate a conformance table from upstream XAML.

### Anti-Pattern 5: Holding a borrow across an override

**What people do:** `let n = self.state.borrow_mut(); self.measure_override(...)`.
**Why it's wrong:** Panics or deadlocks the first time an override touches the same object (apps will).
**Do this instead:** Copy what is needed, drop the borrow, call out, re-read.

### Anti-Pattern 6: Text layout through the host

**What people do:** Ask the OS to measure text (DirectWrite, CoreText).
**Why it's wrong:** Layout results differ per platform; fidelity tests become per-platform; WASM has no OS text service.
**Do this instead:** One shaper and layout engine in the core; host supplies font bytes only.

### Anti-Pattern 7: Porting the C++ line for line without collapsing layers

**What people do:** Recreate `CButton` and `DirectUI::Button` as two Rust types with a peer link.
**Why it's wrong:** Doubles objects, adds a lifetime protocol, and the one-to-one rule is about behaviour, not about WinRT's two-layer hosting.
**Do this instead:** One Rust object per element; record the merge in the deviations register.

### Anti-Pattern 8: Compiler first

**What people do:** Build the XAML compiler to generate the theme before the object model has been exercised.
**Why it's wrong:** Compiler bugs and object-model bugs are indistinguishable; the runtime loader is the oracle.
**Do this instead:** Loader first, compiler as a second backend verified against it.

---

## Scaling Considerations

The scaling axis here is visual-tree size and binary size, not users.

| Concern | 1k elements | 10k elements | 100k elements (large list, virtualised) |
|---|---|---|---|
| Layout | Full pass is trivial | Dirty-subtree tracking and layout rounding must be exact; avoid whole-tree passes per property set | Virtualisation (ItemsStackPanel, Repeater) is mandatory; layout must not touch off-screen containers |
| Property store | Sparse store adequate | Memory per element matters (target a few hundred bytes for default-state elements) | Container recycling, not allocation per item |
| Record/replay | Re-record on change | Damage tracking limits replay | Caching of recorded lists per visual, clipping by viewport |
| Binary size | Hello world budget set in Phase 0 | By-use linking and theme trimming (FerroUI: 36.7 MB to 20.4 MB; 12.4 MB to 6.4 MB theme [D]) | n/a |
| Calls across ABI | Negligible | Measure in the readiness gate (FerroUI: about 10 ns per element for layout callbacks [D]) | Batch only if measured |

**First bottleneck:** property store allocation and template expansion cost, which is what a native core is expected to improve over managed [I]; measure in Phase 3 against the Uno baseline once one exists (PROJECT.md baseline item).
**Second bottleneck:** text shaping/measure inside layout; cache shaped runs by (font, text, locale) and invalidate by property.

---

## Integration Points

### External Services

| Dependency | Integration | Notes |
|---|---|---|
| Skia | `uno-gfx-skia` behind the narrow `uno-gfx` trait | Binding undecided (`rust-skia`, vendored, or libSkiaSharp C API). The C-API route is the only one sharing a Skia with SkiaSharp, and only matters for apps using `SKCanvasElement`; in the .NET host, the core otherwise brings its own Skia. Coverage unverified [U]. The trait boundary keeps the choice swappable |
| HarfBuzz / shaper | `uno-text` | `harfbuzz-sys` (C++) vs a pure-Rust shaper; FerroUI notes `rustybuzz` is archived and flagged [D: browser-platform.md]. Decide in Phase 0 |
| Unicode data (bidi, line break, grapheme, normalisation) | `uno-text` | Uno builds ICU data [M: `IcuDataInitializerGenerator`]; trimmed data is a size item |
| Image codecs | `uno-imaging` | Skia codecs or Rust crates; Uno has managed decoders (PNG, JPEG, WebP, GIF, BMP) [M: names] |
| Platform windowing, GPU, IME, a11y | Hosts | Per platform, outside core |
| Fonts | Host `font_*` | WASM bundles a default font |

New dependencies need the owner's approval (agent rules in PROJECT.md): list them in the Phase 0 decision record.

### Internal Boundaries

| Boundary | Communication | Notes |
|---|---|---|
| props to everything | direct typed calls inside core | No dependency upward; layering test in CI |
| element to composition | Visual property pushes at visual-sync step | Narrow, like Uno's `Microsoft.UI.Composition` API [D: HANDOFF 5.3] |
| composition to gfx | `uno-gfx` trait (record, replay, layers, shaders) | Nothing above `uno-gfx` mentions Skia types |
| layout to text | Synchronous call (`measure_paragraph`) | No host hop |
| core to host | `HostServices` vtable | Everything core needs from the OS is in this list |
| host to core | Pump, input, frame calls | Same for Rust and C# hosts |
| core to app (Rust) | Direct | Zero ABI |
| core to app (C#) | `uno-capi` | Only here are IDs, handles, `UnoValue` used |
| loader/compiler to controls | Through metadata and `TemplateFactory` | Controls never know which produced them |

---

## Open Questions and Risks (feed the roadmap's research flags)

| Item | Level | Why |
|---|---|---|
| Rust core inside .NET's Emscripten runtime | **High risk, LOW confidence** | Unverified anywhere; Emscripten version, exception ABI, allocator, and static linking all must line up (Phase 0 spike) |
| Manipulation/scroll engine (no DirectManipulation off Windows) | High | Hidden dependency of most controls; Uno's C# is the only reference |
| Compositor completeness | Medium | Uno has stubs only for `CompositionDrawingSurface`, `DropShadow` and others [D]; `ExpressionAnimation` usage unmeasured |
| Cross-language lifetime (cycles) | Medium | Design in 7.5 is an inference; prove at the readiness gate |
| API model sourcing (IDL vs `XamlOM` vs Uno stubs) | Medium | `Modules` holds 192 classes while IDL declares 649 `runtimeclass` entries [M]; the complete source of truth was not established [U] |
| Skia binding and shaper choice | Medium | Decide in Phase 0 with size and WASM in view |
| Windowing approach on desktop (own vs crate) | Medium | New dependency, IME and a11y limits; owner decision |
| WinUI version drift | Low-Medium | Clone is `1.6-stable` (2024-11); FerroUI pins a newer `winui3/main` [D]; choose one pin per control and record it |
| Automation bridges per platform | Medium | Peers port with controls; bridges are per-host work, ARIA mirroring on web |
| Threading model | Low now | Single thread first; record/replay keeps the render thread open |

---

## Sources

- WinUI source, local: `X:\src\microsoft-ui-xaml\src\dxaml\xcp\{core,components,dxaml\lib,dxaml\idl,dxaml\themes,tools\XCPTypesAutoGen,pal,plat}`, `src\controls\dev` (file listings, line counts, `LayoutManager.cpp`, `Button.cpp`) [M, HIGH]
- Uno source, local: `X:\src\uno\src\{Uno.UI, Uno.UI.Composition, Uno.UI.Composition.Skia, Uno.UI.Composition.Managed, Uno.UI.Dispatching, Uno.UI.Runtime*}` (`DependencyPropertyValuePrecedences.cs`, `IXamlRootHost.cs`, `CompositionTarget.RenderScheduling.cs`, `FramePacer.cs`) [M, HIGH]
- FerroUI docs, local: `X:\src\FerroUI\docs\c-abi.md` (sections 5, 10, 19), `docs\porting\CRITICAL-PATH.md`, `docs\porting\browser-platform.md` [D, MEDIUM-HIGH: their measurements, not re-run]
- `X:\src\uno-rust-port-handoff\HANDOFF.md` sections 4, 5, 6, 8, 9.4 to 9.6, 11, 12 and `.planning\PROJECT.md`
- General WinUI/XAML semantics (precedence, resource lookup order, VSM-as-animation, layout contract) are [K] and should be verified against the ported C++ when each subsystem is planned.
- No external web sources were consulted for this file; all architecture claims come from the local clones above. Version-sensitive claims about toolchains (Rust 1.93 Emscripten ABI, Emscripten 6.0.10 floor) are quoted from FerroUI's docs and need re-checking in the Phase 0 spike.

---
*Architecture research for: Rust port of Uno Platform (WinUI-compatible XAML UI framework)*
*Researched: 2026-12-14*
