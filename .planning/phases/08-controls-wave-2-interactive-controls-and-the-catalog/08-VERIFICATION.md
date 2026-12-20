---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
verified: 2026-12-20T00:00:00Z
status: gaps_found
score: 2/4 success criteria verified
covered_files: [".github/workflows/ci.yml",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-01-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-01-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-02-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-02-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-03-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-03-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-04-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-04-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-05-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-05-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-06-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-06-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-07-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-07-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-08-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-08-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-09-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-09-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-10-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-10-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-11-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-11-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-12-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-12-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-13-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-13-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-14-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-14-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-15-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-15-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-16-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-16-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-17-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-17-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-18-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-18-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-19-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-19-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-20-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-20-SUMMARY.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-21-PLAN.md",".planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-21-SUMMARY.md","apps/catalog/pages/Buttons.xaml","apps/catalog/pages/CommandsLayout.xaml","apps/catalog/pages/Dropdowns.xaml","apps/catalog/pages/FlyoutsDialogs.xaml","apps/catalog/pages/Lists.xaml","apps/catalog/pages/NavigationView.xaml","apps/catalog/pages/RangeProgress.xaml","apps/catalog/pages/Settings.xaml","apps/catalog/pages/TabView.xaml","apps/catalog/pages/TextInput.xaml","apps/catalog/pages/Toggles.xaml","apps/catalog/src/main.rs","apps/catalog/src/pages.rs","apps/catalog/src/settings.rs","apps/catalog/src/shell.rs","apps/catalog/tests/catalog_a11y.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/goldens_catalog.rs","crates/uno-element/src/button.rs","crates/uno-element/src/focus_manager.rs","crates/uno-element/src/virtualization/modern_collection_base_panel_cache_manager.rs","crates/uno-element/tests/automation_tier2.rs","crates/uno-element/tests/text_input.rs","tracking/deviations/08-21-a11y-scope.md"]
covered_digest: "v4:sha256:e6886a9aac1d7aabb8f98fe9c659745f3f4ef1bfd0e5454009baa60fff3db756"
behavior_unverified: 0
overrides_applied: 0
# Gaps are grouped: each `group` is sized to become one gap-closure plan. `depends_on` gives the
# suggested order between groups. Row counts refer to the 102 tracker rows 08-21 moved to awaiting:v2
# (72 of them are reclaimed below; the other 30 are in "Accepted deferrals" / "Judged out of scope").
gaps:
  # ---------------------------------------------------------------- G1: cross-cutting text/template defaults
  - group: G1-fluent-text-and-template-defaults
    depends_on: []
    truth: "SC1/SC2: catalog pages render under the ported Fluent theme with WinUI text metrics, headers and glyphs (prerequisite for every catalog golden)"
    status: failed
    reason: "Three cross-cutting defects affect all 65 catalog goldens: default text is 11px instead of Fluent's 14px (TextBlock and Control content alike), lazily-loaded template parts (HeaderContentPresenter and storyboard-targeted x:DeferLoadStrategy=Lazy elements) are never realized, and the headless font set has no symbol font so every icon glyph draws nothing."
    artifacts:
      - path: "target/golden-candidates/catalog-buttons-light-ts100-100.png"
        issue: "Button labels at 11px vs 14px in tests/golden/catalog-buttons-light-ts100-100.png (4.3233% differing)"
      - path: "target/golden-candidates/catalog-textinput-light-ts100-100.png"
        issue: "TextBox/PasswordBox/NumberBox/AutoSuggestBox Header text ('Empty', 'Filled', 'Long text', 'Disabled', 'Password', 'Inline spin buttons', 'Search') not drawn; 17.5387% differing"
      - path: "target/golden-candidates/catalog-rangeprogress-light-ts100-100.png"
        issue: "Slider Header ('With ticks', 'Disabled') not drawn; 2.2418% differing"
      - path: "target/golden-candidates/catalog-toggles-light-ts100-checked-100.png"
        issue: "ToggleSwitch Header ('Off'/'On'/'Disabled' above the switch) not drawn; CheckBox check/indeterminate glyphs missing"
      - path: "crates/uno-theme-fluent (TextBlock_themeresources BodyTextBlockFontSize / ControlContentThemeFontSize)"
        issue: "deferred-items.md 08-20: bare TextBlock renders at metadata default FontSize 11; same 11px seen on Button/ComboBox content"
      - path: "crates/uno-xaml (template StaticResource lookup)"
        issue: "deferred-items.md 08-03: {StaticResource SliderThumbStyle} inside the Slider template cannot see the template root Grid.Resources"
      - path: "crates/uno-anim / VSM (ElementStub realization)"
        issue: "deferred-items.md 08-03: storyboards do not realize x:DeferLoadStrategy=Lazy targets (Slider Disabled state, HeaderContentPresenter)"
      - path: "headless committed font set"
        issue: "no Segoe Fluent Icons / Uno Fluent symbols font: ComboBox chevrons, Expander chevrons, NavigationView hamburger/settings gear, CheckBox glyphs, NumberBox spin buttons, AppBarButton icons draw nothing (catalog_a11y.rs ICON_FONT KnownGap)"
    missing:
      - "Apply the Fluent default TextBlock style / ControlContentThemeFontSize so default text is 14px (also closes the 6 stale awaiting:phase6:fluent-theme-resources rows in Given_ElementTheme.cs.json)"
      - "Realize x:DeferLoadStrategy=Lazy / x:Load template parts when the control asks for them (Header set) and when a VisualState storyboard or setter targets them"
      - "Resolve {StaticResource} inside a template against the template root's Resources"
      - "Add a redistributable symbol font (the one Uno's Skia head uses) to the headless and desktop font sets; remove the ICON_FONT KnownGap entries from catalog_a11y.rs"
  # ---------------------------------------------------------------- G2: per-control Fluent chrome rendering
  - group: G2-catalog-control-chrome-rendering
    depends_on: [G1-fluent-text-and-template-defaults]
    truth: "SC1: hover, press, focus, disabled and checked states visibly differ on every catalog page, and catalog golden images are within tolerance (cargo xtask image-diff --all exits 0)"
    status: failed
    reason: "cargo xtask image-diff --all (run by the verifier at 238bbb3): 82 goldens, 65 failed, all catalog-*, 0.6791%-20.3251% differing against policy T=4 F=0.0001. Beyond G1, the candidates show control chrome that is not drawn at all."
    artifacts:
      - path: "target/golden-candidates/catalog-buttons-light-ts100-100.png"
        issue: "Standard/Accent/Disabled Button and RepeatButton backgrounds and borders not drawn; Accent label invisible (white on transparent)"
      - path: "target/golden-candidates/catalog-toggles-light-ts100-checked-100.png"
        issue: "checked ToggleButton ('On') invisible; Unchecked CheckBox box drawn filled accent blue; ToggleButton chrome missing (2.7520%)"
      - path: "target/golden-candidates/catalog-rangeprogress-light-ts100-100.png"
        issue: "enabled Slider thumbs and value fill not drawn; both ProgressBars invisible; ProgressRing invisible"
      - path: "target/golden-candidates/catalog-textinput-light-ts100-100.png"
        issue: "TextWrapping=Wrap TextBox renders one clipped line; IsEnabled=False TextBox text not dimmed"
      - path: "target/golden-candidates/catalog-commandslayout-light-ts100-100.png"
        issue: "CommandBar AppBarButtons draw nothing; SplitView pane background missing; InfoBar title/message missing (12.3402%, 20.3251% at ts150)"
      - path: "target/golden-candidates/catalog-lists-light-ts100-100.png"
        issue: "ListBox background missing; ListView selection not shown; GridView items stacked vertically and clipped ('Three'/'Four', CLIPPED_GAPS)"
      - path: "target/golden-candidates/catalog-navigationview-light-ts100-100.png"
        issue: "Left-compact NavigationView menu items (Home, Mail), hamburger and selection indicator not drawn (6.2150%)"
      - path: "target/golden-candidates/catalog-tabview-light-ts100-100.png"
        issue: "selected tab content ('The first document.') and tab strip baseline missing (1.3883%)"
      - path: "crates/uno-element/tests (Given_Button.When_BorderThickness_Zero)"
        issue: "tracker row awaiting:v2 (screenshot compare of Button/ToggleButton/RepeatButton BorderThickness=0)"
      - path: "deferred-items.md 08-19"
        issue: "checked/indeterminate CheckBox renders unchecked after Light->Dark->Light (VSM values not re-applied after theme references re-resolve)"
    missing:
      - "Draw Fluent ContentPresenter/Border Background+BorderBrush+CornerRadius for Button, ToggleButton, RepeatButton, ListBox, SplitView pane"
      - "Fix Slider thumb/fill, ProgressBar indicator, AppBarButton content, InfoBar title/message, GridView ItemsWrapGrid wrapping, ListViewItem selection chrome, NavigationView left-pane menu items, TabView selected content, CheckBox unchecked state, TextBox TextWrapping and disabled dimming"
      - "Port Given_Button.When_BorderThickness_Zero against the 08-20 golden pipeline"
      - "Remove the InfoBar/AppBarButton/GridView KnownGap entries in apps/catalog/tests/catalog_a11y.rs once fixed"
      - "Thresholds in image-diff-policy.toml stay unchanged"
  # ---------------------------------------------------------------- G3: golden pipeline and pointer-state driving
  - group: G3-golden-oracle-and-pointer-states
    depends_on: []
    truth: "SC1/SC2: golden references are valid Uno renders and transient states (PointerOver) are actually driven in the Rust candidate"
    status: failed
    reason: "Some references cannot be matched by a correct Rust render, and the PointerOver sheets are byte-for-byte the default state in Rust (identical diff percentages)."
    artifacts:
      - path: "tests/golden/catalog-lists-light-ts100-100.png"
        issue: "Uno oracle (tools/oracles/uno-capture) does not realize ListViewBase containers under XamlReader.Load: ListBox/ListView/GridView/FlipView references are empty boxes (deferred-items.md 08-20, flagged A2)"
      - path: "tests/golden/catalog-tabview-*.png"
        issue: "oracle renders only TabView's first tab (deferred-items.md 08-20)"
      - path: "apps/catalog/tests/goldens_catalog.rs (state_input/drive_state)"
        issue: "Mouse::move_to does not enter PointerOver: catalog-buttons-light-ts100-pointerover-100 = 4.3233% = default sheet; flyoutsdialogs pointerover 1.1214% = default"
      - path: "tracking/upstream-tests/.../Given_InputManager.cs.json"
        issue: "When_Scroll_No_Delay_For_VisualState_Update and When_ToggleSwitchToggledInScrollViewer_Then_ScrollStillWorks deferred to v2 (pointer-over after scroll; ToggleSwitch touch inside ScrollViewer)"
      - path: "tests/golden/catalog-*-highcontrast-*.png"
        issue: "Uno HighContrast reference paints the page background SystemColorWindowColor; Rust renders transparent (deferred-items.md 08-20)"
    missing:
      - "Fix the uno-capture catalog scene so ListViewBase containers and the selected TabView tab are realized, and re-capture those references (Uno render stays the authority)"
      - "Make synthetic hover (window_input Mouse::move_to) drive PointerOver for Button/AppBarButton/ToggleButton in the headless host"
      - "Port the 2 Given_InputManager pointer rows"
      - "Owner decision recorded: ProgressRing (REND-05 Lottie, v2) and any Acrylic region (REND-04, v2) appear in RangeProgress/NavigationView references; decide how those goldens can pass without porting v2 features and without changing thresholds (e.g. re-capture the reference with the same non-Lottie/non-acrylic fallback, or drop the element from the golden scene)"
  # ---------------------------------------------------------------- G4: live theme re-resolution and HighContrast
  - group: G4-live-theme-reresolution-and-high-contrast
    depends_on: [G1-fluent-text-and-template-defaults, G8-xaml-loader-and-xaml-test-harness]
    truth: "SC2: flipping to high-contrast themes, Light and Dark leaves no invisible content"
    status: failed
    reason: "After a live switch to HighContrast every catalog TextBlock keeps the Light default text brush and draws black on black (catalog_a11y.rs INVISIBLE_GAPS: page None, mode 'highcontrast', any_text). The HighContrast Button candidate has invisible 'Standard' and long-label text and none of the HC system colours the Uno reference shows. Per-element ThemeResource and active VisualState values are not re-resolved on theme change; 24 upstream rows that assert this were moved to v2."
    artifacts:
      - path: "apps/catalog/tests/catalog_a11y.rs"
        issue: "test passes only by ratcheting KnownGap{mode: highcontrast, text: any_text}"
      - path: "target/golden-candidates/catalog-buttons-highcontrast-ts100-100.png"
        issue: "5.6561% differing; HC Button resources (cyan accent, green disabled, black fills) not applied"
      - path: "tracking/upstream-tests/.../Given_ElementTheme.cs.json"
        issue: "13 rows awaiting:v2 (Button/CheckBox/NumberBox Fluent brushes and visual states after RequestedTheme/root theme changes)"
      - path: "tracking/upstream-tests/.../Given_ThemeResource.cs.json"
        issue: "7 rows awaiting:v2 (When_Theme_Changed_ContentControl default text brush, When_Theme_Changed_From_Setter, Default_Style_Overridden, 4 ToggleButton VisualState-setter page rows)"
      - path: "tracking/upstream-tests/.../Given_FrameworkElement_ThemeResources.cs.json, Given_NumberBox.cs.json, Given_NavigationView.cs.json"
        issue: "4 rows awaiting:v2 (detached/unloaded element theme change, NumberBox InputBox Dark text, PaneToggleButton Foreground re-resolve)"
      - path: "deferred-items.md 08-19"
        issue: "NavigationViewDefaultPaneBackground HighContrast value sticks after HighContrast -> Light/Dark (lookup miss on dropped AcrylicBrush)"
    missing:
      - "Port the theme-change walk: CCoreServices default text brush refreeze (framework.cpp:3433), per-element ThemeResource re-resolution, and re-application of the current VisualState's storyboard/setter values"
      - "On a resource lookup miss during a theme walk, clear the stale theme value (fall back as WinUI does) instead of keeping the HighContrast brush"
      - "Port the 24 theme rows listed above and remove the highcontrast KnownGap from catalog_a11y.rs"
  # ---------------------------------------------------------------- G5: IsEnabled coercion and control-state core
  - group: G5-is-enabled-coercion-and-control-state
    depends_on: []
    truth: "SC1: disabled states behave and visibly differ as in WinUI, and the ported upstream tests for Button/CheckBox/ContentPresenter pass"
    status: failed
    reason: "CUIElement::CoerceIsEnabled is not ported (crates/uno-element/src/button.rs:38 says so), so a control inside a disabled parent stays enabled; 9 Tier 2 rows were moved to v2 on this and adjacent control-core gaps."
    artifacts:
      - path: "crates/uno-element/src/button.rs"
        issue: "module doc: tree-wide IsEnabled coercion (CUIElement::CoerceIsEnabled) not ported; no coerce_is_enabled anywhere in crates/"
      - path: "tracking/upstream-tests/.../Given_Button.cs.json"
        issue: "When_Enabled_Inside_Disabled_Control, When_Moved_Then_CanExecute_False_Button_Stays_Disabled awaiting:v2"
      - path: "tracking/upstream-tests/.../Given_AutomationPeer_AutomaticProperties.cs.json"
        issue: "When_Peer_Created_While_Owner_Disabled_Then_Reenabling_Raises_IsEnabled (Control::OnIsEnabledChanged automation raise)"
      - path: "tracking/upstream-tests/.../Given_CheckBox.cs.json"
        issue: "3 rows: Fluent ListViewItem disabled-opacity chrome + RenderTargetBitmap capture"
      - path: "tracking/upstream-tests/.../Given_ContentPresenter.cs.json"
        issue: "When_ContentPresenter_ContentBindingNonPath: Content='{Binding Text}' in a ControlTemplate never settles (SetDataContext on every pass)"
      - path: "tracking/upstream-tests/.../Given_FrameworkElement_LayoutSlot.cs.json"
        issue: "2 rows: Button Fluent template Border layout slot via LayoutInformation.GetLayoutSlot"
    missing:
      - "Port CUIElement::CoerceIsEnabled (parent-driven coercion, CanExecute interaction) and the IsEnabled automation property-changed raise"
      - "Port the Fluent ListViewItem disabled chrome and the RenderTargetBitmap capture the CheckBox rows need"
      - "Fix the ContentPresenter Content binding re-evaluation loop"
      - "Port the 9 rows listed above"
  # ---------------------------------------------------------------- G6: focus async harness and Frame focus
  - group: G6-focus-async-harness-and-frame-focus
    depends_on: []
    truth: "SC2: every catalog page can be operated with the keyboard alone (focus moves, restores across Frame navigation and pointer focus behave as WinUI's FocusManager tests specify)"
    status: failed
    reason: "TryFocusAsync exists (focus_manager.rs:441) but there is no TryMoveFocusAsync or FocusAsyncValidation event-order/cancellation harness, async GotFocus/LostFocus ordering, preventScroll, or focus restore around Frame navigation. The catalog shell navigates every page through a Frame (apps/catalog/src/shell.rs:61), so Frame focus restore is directly on the keyboard-only path. 16 rows moved to v2."
    artifacts:
      - path: "crates/uno-element/src/focus_manager.rs"
        issue: "no try_move_focus_async; TryFocusAsync cannot complete synchronously (VerifyAsyncTaskCompletesSynchronouslyOnSameThread)"
      - path: "tracking/upstream-tests/.../FocusTests.cs.json"
        issue: "7 rows awaiting:v2 (VerifyTryMoveFocusAsync*, VerifyAsyncTaskCompletesSynchronouslyOnSameThread)"
      - path: "tracking/upstream-tests/.../Given_FocusManager.cs.json"
        issue: "8 rows awaiting:v2 (GotLostFocus, When_FocusChanged_PreventScroll, 5 When_Page_Navigates_* Frame rows, When_Tapped_Empty_Space)"
      - path: "tracking/upstream-tests/.../Given_ScrollViewer.cs.json"
        issue: "When_ScrollViewer_Pressed (press over ScrollViewer must focus the inner ItemsControl)"
    missing:
      - "Port FocusManager::TryMoveFocusAsync with the FocusAsyncValidation event order and cancellation, synchronous completion of TryFocusAsync, and the preventScroll option"
      - "Port focus save/restore around Frame.Navigate/GoBack/GoForward"
      - "Port Uno's pointer focus on empty space / ScrollViewer press"
      - "Port the 16 rows listed above"
  # ---------------------------------------------------------------- G7: items/NavigationView keyboard focus
  - group: G7-items-and-navigationview-keyboard-focus
    depends_on: [G6-focus-async-harness-and-frame-focus]
    truth: "SC2: keyboard-only operation of NavigationView (catalog shell and page) reaches the selected item and keeps the focused item realized and in view"
    status: failed
    reason: "NavigationView::OnRepeaterGettingFocus (NavigationView.cpp:2854) is not ported, so Shift+Tab into the shell menu lands on the last item (catalog_a11y.rs compares the shell entry by count only); the NavigationView pane does not scroll a keyboard-focused item into view; ItemsRepeater ViewManager focus pinning (which NavigationView's menu relies on) is not ported, so a focused item can be recycled."
    artifacts:
      - path: "apps/catalog/tests/catalog_a11y.rs (shift_tab_walks_the_focus_order_backwards)"
        issue: "shell NavigationView compared by stop count only; recorded in tracking/deviations/08-21-a11y-scope.md"
      - path: "tracking/upstream-tests/.../Given_ScrollViewer.cs.json"
        issue: "When_Key_Press_Can_Scroll, When_Key_Press_Must_Scroll awaiting:v2"
      - path: "tracking/upstream-tests/.../ViewManagerTests.mux.cs.json, RepeaterTests.mux.cs.json"
        issue: "6 rows awaiting:v2 (UpdateFocusedElement/MoveFocusFromClearedIndex/FindFocusCandidate)"
    missing:
      - "Port NavigationView::OnRepeaterGettingFocus and compare the shell Shift+Tab stop exactly"
      - "Port ViewManager focus pinning (UpdateFocusedElement, MoveFocusFromClearedIndex, FindFocusCandidate)"
      - "Scroll the focused NavigationView item into view inside the Fluent pane ScrollViewer"
      - "Port the 8 rows listed above"
  # ---------------------------------------------------------------- G8: XAML loader gaps and XAML-capable test harness
  - group: G8-xaml-loader-and-xaml-test-harness
    depends_on: []
    truth: "SC1: catalog pages are plain WinUI XAML and the ported upstream tests that need XAML-loaded pages can run"
    status: failed
    reason: "The loader rejects common WinUI XAML, so catalog pages carry property-element workarounds and HyperlinkButton.NavigateUri is omitted; tests that need XAML pages cannot live in uno-element (uno-xaml depends on it), which blocked several Phase 8 rows."
    artifacts:
      - path: "apps/catalog/pages/CommandsLayout.xaml"
        issue: "<AppBarButton.Icon><SymbolIcon Symbol='Add'/></AppBarButton.Icon> instead of Icon='Add' (no string -> IconElement conversion)"
      - path: "apps/catalog/pages/Buttons.xaml"
        issue: "HyperlinkButton NavigateUri omitted (no string -> Uri conversion; TypeMismatch)"
      - path: "apps/catalog/pages/FlyoutsDialogs.xaml"
        issue: "<MenuFlyout.Items>/<MenuFlyoutSubItem.Items> required (no ContentProperty in the API model); SplitView needs <SplitView.Content>"
      - path: "tracking/upstream-tests/.../Given_SplitView.cs.json, Given_ResourceDictionary.cs.json"
        issue: "When_AdaptiveTrigger_Inline_Deactivates_Content_Spans_Full_Width and When_XamlControlsResources awaiting:v2 because uno-element tests cannot load XAML"
    missing:
      - "Loader conversions string -> IconElement (SymbolIcon) and string -> Uri"
      - "ContentProperty overrides for MenuFlyout(Items), MenuFlyoutSubItem(Items), SplitView(Content) and API-model regeneration"
      - "Revert the catalog pages to plain WinUI syntax and set HyperlinkButton NavigateUri"
      - "An integration-test location that can depend on both uno-element and uno-xaml (used by G4's XAML-page rows); port the 2 rows listed above"
  # ---------------------------------------------------------------- G9: keyboard accelerators on Tier 2 controls
  - group: G9-control-keyboard-accelerators
    depends_on: [G8-xaml-loader-and-xaml-test-harness]
    truth: "SC1/SC4: Button, Flyout and MenuFlyout behave as the ported upstream KeyboardAccelerator tests specify"
    status: failed
    reason: "Button::OnProcessKeyboardAcceleratorsImplLocal (accelerators defined inside Button.Flyout content/MenuFlyout items), the overridable OnProcessKeyboardAccelerators ordering, and the accelerator-invokes-automation-action path are not ported; 10 rows moved to v2. These are behaviours of Tier 2 Button/Flyout/MenuFlyout, not separate features."
    artifacts:
      - path: "crates/uno-element/src/keyboard_accelerator_utility.rs"
        issue: "process_keyboard_accelerators exists; no Button.Flyout descent and no automation Invoke path"
      - path: "tracking/upstream-tests/.../KeyboardAcceleratorTests.cs.json"
        issue: "10 rows awaiting:v2: VerifyButtonFlyout* (3), VerifyAcceleratorsDefinedOnSubMenuItemInMenuFlyoutOnButton, ValidateOnProcessKeyboardAcceleratorsEventOrdering*, ValidateOrderOfAcceleratorOperations, ValidateKeyboardAcceleratorsCanInvokeControlAutomationAction, ValidateHandlingKeyboardAcceleratorsCanPreventAutomationAction, ValidateKeyboardAcceleratorEventInvoked"
    missing:
      - "Port Button::OnProcessKeyboardAcceleratorsImplLocal (Flyout and MenuFlyout descent, no stack overflow)"
      - "Port the OnProcessKeyboardAccelerators overridable ordering and the accelerator -> owner Invoke pattern path"
      - "Port the 10 rows listed above"
  # ---------------------------------------------------------------- G10: ListView/GridView grouping
  - group: G10-listview-group-headers
    depends_on: []
    truth: "08-08 must-have: Grouping works: GroupStyle, CollectionViewSource groups, grouped header containers via StickyHeaders, and group-aware selection and keyboard (CTRL-02)"
    status: failed
    reason: "The ModernCollectionBasePanel group cache and grouped GenerateElements/ArrangeElements paths, the ListViewHeaderItem/GridViewHeaderItem container types and GroupStyleSelector are not ported; a grouped ListView/GridView realizes no header containers (deferred-items.md 08-08; modern_collection_base_panel_cache_manager.rs:15 'Not ported: the group cache')."
    artifacts:
      - path: "crates/uno-element/src/virtualization/modern_collection_base_panel_cache_manager.rs"
        issue: "line 15: group cache (GroupCache, ResetGroupCache*) not ported"
      - path: "crates/uno-element/src/virtualization/wrapping_layout_strategy_impl.rs"
        issue: "EstimateGroupedExtent/EnsureGroupCache not ported"
      - path: "crates/uno-element/src (whole crate)"
        issue: "no ListViewHeaderItem / GridViewHeaderItem type"
    missing:
      - "Port the MCBP group cache and grouped generate/arrange paths, ListViewBaseHeaderItem/ListViewHeaderItem/GridViewHeaderItem, GroupStyleSelector"
      - "Wire header realization to modern_collection_base_panel_sticky_headers.rs and add a grouped ListView to the Lists catalog page with a golden"
deferred: []
---

# Phase 8: Controls Wave 2 - Interactive Controls and the Catalog Verification Report

**Phase Goal:** Every Tier 2 control plus NavigationView and TabView behaves like WinUI under the ported Fluent theme and is shown in a control catalog on Skia Desktop that passes accessibility and theme checks.
**Verified:** 2026-12-20 (HEAD 238bbb3, main)
**Status:** gaps_found
**Re-verification:** No (initial verification)

## Goal Achievement

The behavioural core is real: every Tier 2 control, NavigationView and TabView exist, the
template-contract, peer-pattern, text-editing and popup suites pass, and so do the tracker and
stub gates. The goal's visible half is not met. The catalog renders without most Fluent chrome,
HighContrast text is invisible, and none of the 65 catalog goldens is within tolerance. In
addition, 72 of the 102 rows that 08-21 moved to v2 test Phase 8 success criteria (counted below).

### Observable Truths (ROADMAP success criteria)

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | Catalog on Skia Desktop with the ported Fluent theme, a page per Tier 2 control / NavigationView / TabView; hover, press, focus, disabled, checked visibly differ; template-contract suite, ported upstream tests and stub-detector pass for each | FAILED | Pages: all 28 controls appear on 11 family pages (grep of apps/catalog/pages/*.xaml). `catalog_pages` 15/15 template-contract checks pass; `cargo xtask stub-gate` exit 0. But PointerOver sheets match the default sheets exactly (buttons 4.3233% / 4.3233%). Button/ToggleButton/Slider/ProgressBar/AppBarButton chrome is not drawn, and checked ToggleButton is invisible (G1, G2, G3). CoerceIsEnabled is not ported (G5). 72 upstream rows on these controls are deferred (G4-G9). The 08-08 grouping must-have failed (G10). |
| 2 | Keyboard-only with visible focus visuals; HighContrast/Light/Dark and larger text leave no clipped or invisible content; goldens within tolerance | FAILED | `catalog_a11y` 8/8 pass: Tab reaches every control, Shift+Tab reverses the order, focus visuals draw. It passes only through a KnownGap ratchet that includes `mode: highcontrast, text: any_text` (all text invisible in HighContrast). `image-diff --all`: 65/65 catalog goldens fail (0.6791%-20.3251%). Frame focus restore, the NavigationView Shift+Tab entry and pane scroll-into-view are not ported (G6, G7). |
| 3 | TextBox, PasswordBox, NumberBox, AutoSuggestBox edit with caret, selection, clipboard, IME; indices correct for emoji/surrogates | VERIFIED | `crates/uno-element/tests/text_input.rs` passes in the full run: `tracer_focus_turns_ime_on_and_composition_events_reach_the_focused_client`, `surrogate_offset_inside_a_pair_is_moved_to_the_pair_start`, `when_copy_paste`, `when_cut_paste`, `when_selection_with_keyboard_*`, `hangul_commit_without_open_composition_is_delivered_once`, `password_input_scope_sends_ime_disabled`. Also passing: `password_box::tests::mask_counts_utf16_units_and_reveal_shows_cleartext` and the clipboard host-slot tests. TextBox *rendering* gaps (Header, wrap, disabled dimming) are counted under SC1/SC2. |
| 4 | ComboBox, ListView, GridView, FlipView, Flyout, MenuFlyout, ContentDialog open/place/select/dismiss per ported tests; peers report Invoke/Toggle/Selection/Value/RangeValue/ExpandCollapse | VERIFIED | `automation_tier2.rs#every_tier2_peer_reports_its_patterns` covers 26 types. ProgressRing reports RangeValue only while determinate. The dropdowns, flyout, flyouts and content-dialog suites pass, and Given_ComboBox IsEditable was ported by 08-21. The accelerator descent through Button.Flyout/MenuFlyout is tracked as G9 against SC1's ported-tests clause. |

**Score:** 2/4 success criteria verified (0 present, behavior-unverified)

### Plan must-have spot checks

| Plan truth | Status | Evidence |
|------------|--------|----------|
| 08-08: "Grouping works ... grouped header containers via StickyHeaders" | FAILED | No ListViewHeaderItem/GridViewHeaderItem; group cache "Not ported" (cache_manager.rs:15) -> G10 |
| 08-20: catalog golden diffs pass the frozen policy | FAILED (self-reported fail in 08-20/08-21 SUMMARY coverage D5) | verifier re-ran image-diff, same 65 failures |
| 08-21 D3: themes leave no invisible text | FAILED (passes by ratchet only) | catalog_a11y.rs INVISIBLE_GAPS -> G4 |
| 08-21 D6: tracker gate | VERIFIED as a mechanism, but reached by re-dispositioning 102 rows | port-status exit 0; 72 rows reclaimed as gaps |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| `apps/catalog/{src,pages,tests}` | VERIFIED (exists, wired) | shell.rs builds NavigationView + Frame; 11 pages; 3 test files run in CI |
| `apps/catalog/tests/catalog_a11y.rs` | VERIFIED as code / HOLLOW as evidence for HC | ratchet masks invisible HC text on every page |
| `crates/uno-element/tests/automation_tier2.rs` | VERIFIED | 4 tests pass |
| `tests/golden/catalog-*.png` (65) | PARTIAL | Lists and TabView references are invalid oracle renders (G3) |
| MCBP grouping (`*_sticky_headers.rs` header realization) | ORPHANED | sticky header module works on headers handed to it; nothing realizes headers |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| catalog shell NavigationView | Frame.Navigate(page) | SelectionChanged handler (shell.rs) | WIRED |
| settings apply() | theme/text-scale | catalog_pages `theme_settings_change_the_rendered_page` | WIRED, but live HighContrast re-resolution is incomplete (G4) |
| goldens_catalog.rs state_input | PointerOver visual state | Mouse::move_to | NOT_WIRED (identical pixels) |
| sticky_headers.rs | ListViewBase header containers | panel realization | NOT_WIRED (G10) |

### Behavioral Spot-Checks (run by the verifier)

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Workspace builds | `cargo build --workspace` | exit 0 | PASS |
| Full test suite (single run) | `cargo test --workspace --no-fail-fast` | 4106 passed, 0 failed, 1 ignored | PASS (matches the SUMMARY) |
| Tracker gate | `cargo xtask port-status --check --test-log target/verify-test.log --closed-phase phase7 --closed-phase phase8` | exit 0 | PASS |
| Stub detector | `cargo xtask stub-gate` | exit 0 | PASS |
| Core purity | `cargo xtask core-purity` | exit 0 | PASS |
| Golden diffs | `cargo xtask image-diff --all` | exit 1: "82 golden(s), 65 failed"; the 17 non-catalog goldens pass | FAIL |

### Per-golden image-diff (verifier run, T=4, F=0.0001)

All 65 FAIL (percentage of differing pixels):

| Page | Cases (percent) |
|------|-----------------|
| settings | light 0.6791, dark 0.6882, light-ts150 1.0061, highcontrast 1.3470 |
| flyoutsdialogs | light 1.1214, light-pointerover 1.1214, dark 1.1240, dark-pointerover 1.1240, hc-pointerover 1.5323, hc 1.5356, light-ts150 1.8187 |
| tabview | dark 1.3873, light 1.3883, light-ts150 1.5473, hc 2.1294 |
| rangeprogress | light 2.2418, dark 2.2517, hc-pointerover 2.2894, hc 2.2967, light-ts150 2.3432, light-pointerover 2.8438, dark-pointerover 2.8559 |
| toggles | light 2.7504, light-checked 2.7520, dark 2.7620, dark-checked 2.7638, light-ts150 3.8572, hc 5.3663, hc-checked 5.4009 |
| dropdowns | dark 4.1969, light 4.2399, hc 4.6777, hc-pointerover 4.6777, dark-pointerover 4.7729, light-pointerover 4.8424, light-ts150 5.4333 |
| buttons | light 4.3233, light-pointerover 4.3233, dark 4.3300, dark-pointerover 4.3300, hc-pointerover 5.6504, hc 5.6561, light-ts150 6.9523, dark-ts200 8.6688 |
| navigationview | light-ts150 5.9420, light 6.2150, dark 6.2172, hc 8.6195 |
| lists | dark-ts200 9.9806, light-ts150 11.5106, light 13.3115, dark 13.3118, hc 13.6495 |
| commandslayout | light 12.3402, dark 12.3489, hc 17.0349, light-ts150 20.3251 |
| textinput | dark 16.4734, light 17.5387, hc 17.7615, hc-focused 17.7648, dark-focused 18.6985, light-focused 18.8501, light-ts150 19.3137, dark-ts200 20.2397 |

### Probe Execution

No probes are declared by the phase; Step 7c is not applicable.

### Requirements Coverage

| Requirement | Plans | Status | Evidence |
|-------------|-------|--------|----------|
| CTRL-02 (Tier 2 controls) | 08-02..08-14, 08-21 | BLOCKED (partial) | Behaviour suites pass. Fluent chrome, IsEnabled coercion, accelerators, grouping and deferred upstream rows are open (G1, G2, G5, G9, G10). |
| CTRL-03 (NavigationView, TabView) | 08-15..08-17, 08-21 | BLOCKED (partial) | The left-compact menu is not drawn, TabView selected content is missing, and NavigationView focus entry and pinning are not ported (G2, G7). |
| A11Y-02 (high contrast, keyboard, focus visuals, text scaling) | 08-18..08-21 | BLOCKED | HighContrast text is invisible on every page; the Frame/NavigationView focus paths are open (G4, G6, G7). |

No orphaned requirements: REQUIREMENTS.md maps only CTRL-02, CTRL-03 and A11Y-02 to Phase 8.
TOOL-03 (catalog) is shared with Phase 10.

### Anti-Patterns Found

| File | Pattern | Severity | Impact |
|------|---------|----------|--------|
| apps/catalog/tests/catalog_a11y.rs | Pass-by-ratchet: `KnownGap { mode: Some("highcontrast"), text: any_text }` | Warning | The A11Y-02 HighContrast check is green while every text run is invisible |
| tracking/upstream-tests (102 rows) | Bulk re-disposition to `awaiting:v2` at the phase gate | Warning | The tracker gate goes green without porting; 72 rows are reclaimed here |
| tracking/upstream-tests/.../Given_ElementTheme.cs.json | 6 rows still `awaiting:phase6:fluent-theme-resources` after Phase 6 closed | Info | Stale phase tag; CI only checks `--closed-phase phase7 phase8` |
| apps/catalog/pages/*.xaml | Property-element workarounds for loader gaps | Info | Pages are not plain WinUI XAML (G8) |

No TBD/FIXME/XXX debt markers were found in the catalog sources reviewed.

### Plan prohibitions

All 45 `must_haves.prohibitions` in 08-01..08-21 are judgment-tier and still `unverified`/`flagged`
(for example 08-08: "MUST NOT hold a RefCell borrow across drag-reorder, ContainerContentChanging
or selection callbacks"). They are not gaps. They are flagged for human review at the end-of-phase
checkpoint and must not be read as passed.

### Accepted deferrals (owner decision 2026-12-19: not gaps)

| Item | Rows / evidence | Basis |
|------|-----------------|-------|
| ProtectedCursor / InputSystemCursor | Given_InputManager When_ProtectedCursor_Scrolled, ..._PointerCaptured (2) | Owner: v2 (row is [Ignore]d upstream, issue 15509) |
| Multi-contact direct manipulation | Given_UIElement.Manipulations When_PinchOnScaleGrid_InsideScrollViewer... (1) | Owner: v2 |
| Lottie / AnimatedVisualPlayer (REND-05) | ProgressRing LottiePlayer rows (`rend-05-lottie`, 15 rows pre-dating 08-21) | REQUIREMENTS v2. See G3: the RangeProgress goldens still need a decision. |
| Acrylic (REND-04) | Given_ToolTip When_Switch_Theme_Fluent (1); NavigationView pane background | REQUIREMENTS v2. See G3/G4 for the HighContrast-sticks-on-miss side effect. |
| OS UIA/ARIA bridges (A11Y-03) | 18 `a11y-03-platform-bridge` rows | REQUIREMENTS v2; 08-18-a11y-scope.md |
| DropDownButton, SplitButton, RadioButtons, MenuBar, Pivot, RichTextBlock, SwipeControl, ItemsView, SvgImageSource | Given_ContentControl When_ContentTemplateSelector_And_Default_Style(_And_Uwp) (2) plus the pre-existing v2 rows | CTRL-05 / APP-11 v2 |

### Judged out of Phase 8 scope (verifier decision; owner may overrule)

These rows came from the 102. None of them is needed by a Phase 8 success criterion:

| Item | Rows | Justification |
|------|------|---------------|
| Effective viewport under transforms/clips/zoom/constraints | Given_FrameworkElement_EffectiveViewport (10), EffectiveViewportScrollViewerTests zoom (2) | Phase 7 layout and virtualization machinery. No catalog page uses RenderTransform or Clip (grep of pages: none), and no SC names effective viewport. |
| Keyboard-accelerator tooltips and KeyboardAcceleratorPlacementMode | ValidateKeyboardAcceleratorToolTips, ValidateToolTipForAcceleratorDefinedInCode, ValidateKeyboardAcceleratorPlacementMode* (2), Given_ToolTip When_KeyboardAccelerator_ToolTip_Changes... (5 total) | This is ToolTip presentation, not keyboard operability. No catalog page defines accelerators. The accelerator *behaviour* on Tier 2 controls is kept as G9. |
| Binding inside VisualState setters / animations / StateTrigger templated parent | Given_VisualStateManager (3) | Phase 4 VSM/binding features, not Tier 2 behaviour |
| ItemsControl creation counts; ItemsRepeater DataContextChanged; Frame navigation cache | Given_ItemsControl (2), Given_ItemsRepeater (2) | Tier 1 / Phase 7 machinery. Note the surprise below: `FrameworkElement.DataContextChanged` is never raised. |

Row accounting for the 102 re-dispositioned rows: 72 are reclaimed in G2-G9 (G4 24, G6 16, G9 10, G5 9, G7 8,
G3 2, G2 1, G8 2), 30 are accepted or judged out of scope (DropDownButton 2, effective viewport 12,
ItemsControl/ItemsRepeater 4, ProtectedCursor 2, ToolTip 2, manipulation 1, VSM 3, accelerator
tooltips/placement 4).

### Human Verification Required

None beyond the flagged prohibitions above. Every gap has a deterministic check (image-diff, a
named upstream row, or a catalog_a11y ratchet entry to remove).

### Gaps Summary

The phase delivered the control behaviour and the test infrastructure, but not the visible,
accessible catalog its goal describes. The root causes form 10 plan-sized groups:

- **Cross-cutting rendering (G1).** Default font size is 11 instead of 14. Lazy template parts and headers are never realized. A template StaticResource cannot see the template root's Resources. The headless font set has no symbol font. G1 comes first because it moves every golden.
- **Control chrome (G2).** Chrome is missing on Buttons, Toggles, Slider, ProgressBar, CommandBar, InfoBar, SplitView, Lists, the NavigationView left pane and TabView content.
- **Golden validity (G3).** The Uno oracle draws empty Lists and only the first TabView tab, so those references are invalid. Synthetic PointerOver does nothing. ProgressRing (Lottie) and Acrylic are v2 features but appear in the references; the owner must decide how those goldens can pass without changing thresholds.
- **Theme walk and HighContrast (G4).** Neither works live: HighContrast text is invisible, and 24 rows are deferred.
- **IsEnabled coercion (G5),** plus adjacent control-core rows.
- **Focus async harness and Frame focus (G6),** which the catalog shell's keyboard path uses.
- **NavigationView/ItemsRepeater keyboard focus (G7).**
- **XAML loader conversions and ContentProperty (G8),** plus a test location that can load XAML.
- **Tier 2 keyboard accelerators through Button.Flyout/MenuFlyout and the automation Invoke path (G9).**
- **ListView/GridView group headers (G10),** a failed 08-08 must-have.

Surprises relative to the briefing: the "known facts" held (build, 4106/0/1, port-status,
stub-gate, core-purity, 65/65 image-diff failures at 0.68-20.33%). The rendering gaps are wider
than the known list:

- **Not listed before.** Slider thumbs and fill and both ProgressBars are invisible. Text-input, Slider and ToggleSwitch Headers are not drawn. TextBox ignores TextWrapping and disabled dimming. The left-compact NavigationView menu is empty. Default text is 11px everywhere.
- **Invalid references.** The Lists and TabView references are themselves wrong (oracle limitation), so those goldens cannot go green from the Rust side alone.
- **Engine bug outside Phase 8.** `FrameworkElement.DataContextChanged` is never raised (Given_ItemsRepeater row).
- **Stale rows.** 6 `awaiting:phase6:fluent-theme-resources` rows are still open even though Phase 6 is closed.

---

_Verified: 2026-12-20_
_Verifier: Claude (gsd-verifier)_
