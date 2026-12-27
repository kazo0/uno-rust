# Per-control module checklist (CTRL-04)

Every Phase 7/8 control plan follows this checklist so each ported control ships its peer,
`TemplateSettings`, exact part names, `GoToState` call sites, input behaviour and upstream tests
in the same pass. Nothing here is optional unless the upstream control has no such member; when
it does not, say so in the module header and, where behaviour differs, record a deviation.

Upstream sources are read through the pins only — never the working tree (RESEARCH Pitfall 10):

- WinUI: `git -C X:/src/microsoft-ui-xaml show 14364e6c:<path>`
- Uno: `git -C X:/src/uno show 2644c82a6f:<path>`

## 1. Module header

One upstream file maps to one Rust file. The header carries machine-read lines (the port
tracker and stub gate read them):

```rust
//! `Microsoft.UI.Xaml.Controls.<Type>`: <one-line role> (<REQ-ID>).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/<Type>_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/<Type>.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/<Type>/<Type>.cs
//! Implements: Microsoft.UI.Xaml.Controls.<Type>
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/.../Given_<Type>.cs
//!
//! <which upstream methods are ported, with :line ranges; what is deferred and to which plan>
```

Every citation is read with `git show <pin>:<path>` and the line number checked against that
blob.

## 2. Registration

- **Static vtable** in the module: `pub(crate) static <TYPE>_VTABLE: ClassVTable = ClassVTable {
  type_index: TypeIndex(TYPE_<TYPE>), base: Some(&<PARENT>_VTABLE), ..ClassVTable::EMPTY };` plus
  the unit-struct entry points (`class_vtable()`, `create()`), and one sorted `VTABLES` line in
  `crates/uno-element/src/activation.rs`. No per-type startup registration.
- **Family registry:** a control family with several files (scroll, items, repeater, automation)
  exposes its vtables through `<family>/mod.rs` `vtables()`; `activation.rs` adds that slice
  rather than listing each module file.
- **`lib.rs`:** alphabetical `pub mod` line and `pub use` re-exports.
- **API model:** public types/members already exist unless the plan adds an `add_type` /
  `set_member` patch to `api/sources/overrides.json` (append-only `ids.lock` IDs, one
  regeneration, never hand-edited generated files).

## 3. Template parts and visual states

- **Exact part names** through `Control::get_template_child(control, "<Name>")`. A miss records
  `DiagnosticKind::TemplatePartMissing` in strict mode and never panics; use the WinUI literal
  spelling and casing exactly.
- **Every `GoToState` call site** mirrors WinUI's names and precedence. `VisualStateManager::
  go_to_state(control, "<Name>", use_transitions)` returns `false` until the template is applied;
  the names are the literals in the control's upstream `ChangeVisualState` (`GoToState(...,
  L"...")`), not invented names.
- **`OnApplyTemplate`** wires parts and `TemplateSettings` in the `on_apply_template` slot.
- **`TemplateSettings`:** a `DependencyObject` type in its own `*_template_settings.rs` (copy
  `tool_tip_template_settings.rs`): read-only properties written by the owning control through
  `set_value_internal`, never `set_value`, so app code gets `PropertyError::ReadOnly`.

## 4. Automation peer

- Each control overrides `on_create_automation_peer` through the `ClassVTable` slot (do **not**
  reuse `overrides`, which `ItemsControl` already owns). The slot returns the control's peer or
  `None` (WinUI's default).
- **Peer file location:** inside the control's family directory, or — for a top-level control
  file `src/<control>.rs` — as a child module `src/<control>/<x>_automation_peer.rs`. One peer
  file per WinUI `*AutomationPeer_Partial.cpp` / `*AutomationPeer.cpp`.
- Peer `*Core` overridables go in the peer class's `AutomationPeerOverrides` table, read through
  `overrides_chain`.
- Patterns with no Tier 1 implementer are declared and `GetPattern` returns null; do not invent
  a provider.
- `AutomationProperties.*` attached properties use the attached-property accessor style of
  `tool_tip_service.rs`.

## 5. Input, keyboard and focus

- Subscribe to the Phase 5 routed pointer/wheel/key/manipulation events and the gesture
  recogniser; **no second input path**. Headless tests drive the control through
  `window_input`.
- Focus behaviour goes through the Phase 5 `focus_manager` / `focus_properties` seams.
- Frame-driven behaviour (fling, wheel simulation, indicator timers) uses pump time
  (`prepare_frame(now_ns)`, `DispatcherQueue::now_ns`) — never a clock in core crates
  (`cargo xtask core-purity`).
- **Events:** raise an event with typed arguments as the payload and no borrow held: a routed one
  with `event_manager::raise_routed_event`, a direct one with `raise_direct_event` (example:
  `text_editing/password_box.rs`, `PasswordChanging`), and one that WinUI raises asynchronously
  with `event_manager::queue_event` (example: `control.rs`, `IsEnabledChanged`). Then delete its
  line in `tracking/events-not-raised.txt`, the list of the events that nothing raises. An event
  that you do not raise needs a line with the reason. `cargo test -p uno-element --test
  event_inventory` compares the list with the sources.
- **Tooltips:** set `ToolTipService.ToolTip`, directly or with `set_tool_tip`; the property change
  registers the owner (example: `navigation/navigation_view_item.rs`). A tooltip that Rust code
  creates needs a row in `crates/uno-xamlc/src/theme/created.rs`, or a compiled app shows it
  without its style; `cargo test -p uno-xamlc --test created_controls` finds a missing row.
- **Typed text:** a control that commits its text on `LostFocus` also commits it when it leaves
  the tree, because the port raises no `LostFocus` there. `live_tree.rs` calls its
  `on_element_leaving` (example: `text_editing/number_box.rs`, tests in `tests/lost_edits.rs`).

## 6. Template contract

- Add one JSON file per control: `crates/uno-theme-fluent/tests/contract/<Type>.json`. No Rust
  edit is needed — the data-driven suite discovers every `tests/contract/*.json`.
- Curate it locally with `cargo xtask template-contract --extract <Type>` (reads the pinned
  WinUI `*_Partial.cpp` and Uno `<Type>_themeresources.xaml` through `git show`; add `--core
  <path>` for the core element file). The tool prints candidate parts and states with
  `file:line` citations and flags names present in only one of the two sources.
- Each entry carries a `cite`: `winui@14364e6c <path>:<line>` or
  `uno@2644c82a6f <path>:<line>`.
- Fields: `type`, optional `style_key`, optional `framework_keys` (theme keys WinUI supplies
  from framework resources and the corpus does not define), `parts[]` (`name`, `type`, `cite`),
  `states[]` (`group`, `name`, `cite`), optional `style_setters[]` (`property`, `value`,
  `cite`), `notes`.
- A contract with no parts and no states, or with a missing/unprefixed cite, or a duplicate
  state name in one group fails the suite (`cargo test -p uno-theme-fluent --test
  template_contract`) and the CI shape gate (`cargo xtask template-contract --check`).

## 7. Upstream tests and deviations

- Capture the upstream test inventory with `cargo xtask port-status --capture` (local only; CI
  runs `port-status --check --test-log`).
- Name each ported Rust test `snake_case(UpstreamName)` (for example `When_Closed_Then_Parent_
  Cleared` → `fn when_closed_then_parent_cleared()`), make it assert something, and let it pass
  in the same run; then set the tracker row's disposition to `ported`.
- Rows that cannot be ported get a grounded disposition (`awaiting:<phase>:<reason>` or
  `n/a:<reason>`), never a silent deletion.
- Any behaviour that differs from the pinned upstream (source-of-truth exception, deferred
  subsystem, pump-time budget, excluded type) gets a deviation file
  `tracking/deviations/<plan>-<slug>.md` in the `kind:` / `files:` / `upstream:` / `reason:` /
  `evidence:` format (see `tracking/deviations/05-05-manipulation-inertia-follows-uno.md`).

## 8. Done means

- `cargo test -p uno-element --test <control>` and `cargo test -p uno-theme-fluent --test
  template_contract` pass;
- `cargo xtask stub-gate`, `cargo xtask template-contract --check`, `cargo clippy --workspace
  --all-targets -- -D warnings` pass;
- the module header cites the upstream files, the contract JSON is checked in, and the
  port-tracker rows are dispositioned.
