---
phase: quick-261222-stg
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-meta/src/metadata_api.rs
  - crates/uno-meta/src/dynamic_metadata.rs
  - crates/uno-meta/tests/meta.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/visual_sync.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/theming.rs
  - crates/uno-props/src/text_formatting.rs
  - crates/uno-props/tests/visual_sync_flags.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/sync_check.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/popup_root.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/src/brush_paint.rs
  - crates/uno-element/src/border.rs
  - crates/uno-element/src/element_composition_preview.rs
  - crates/uno-element/src/scroll_content_presenter.rs
  - crates/uno-element/src/layout_controls/expander.rs
  - crates/uno-element/src/selectors/selector_item.rs
  - crates/uno-element/src/selectors/list_view_item_presenter.rs
  - crates/uno-element/tests/visual_sync.rs
autonomous: true
requirements: [OBJM-01, REND-01, APP-04]

must_haves:
  truths:
    - "Static type and property lookups by ID allocate nothing, do no search and never touch the dynamic registry"
    - "For every type pair and every property, the new lookups return what the old algorithm returned; dynamic types and properties keep their semantics"
    - "A second frame with no change visits zero elements in the sync walk and zero in the record walk"
    - "One changed element visits only itself, its ancestor path and, for a parent-dependent change, its subtree"
    - "Every pixel, visual property and recorded-element count is the same as with the full sync"
    - "In debug builds a stale visual or a missed render-dirty element panics and names the element type and the field; release builds contain none of that code"
  artifacts:
    - path: "crates/uno-meta/src/metadata_api.rs"
      provides: "direct type slot lookup and the const-evaluated property slot table"
    - path: "crates/uno-props/src/visual_sync.rs"
      provides: "per-object sync/record flags, ancestor path marking, the property-change marking rule"
    - path: "crates/uno-element/src/sync_check.rs"
      provides: "read-only full comparison, compiled only with debug_assertions"
    - path: "crates/uno-element/tests/visual_sync.rs"
      provides: "visit-count and invalidation-coverage tests"
  key_links:
    - from: "crates/uno-props/src/property_system.rs"
      to: "crates/uno-props/src/visual_sync.rs"
      via: "dispatch_change marks before any callback runs"
    - from: "crates/uno-props/src/dependency_object.rs"
      to: "crates/uno-props/src/visual_sync.rs"
      via: "set_parent marks the child, the old parent and the new parent"
    - from: "crates/uno-element/src/composition_target.rs"
      to: "crates/uno-element/src/sync_check.rs"
      via: "called after the incremental sync and around the record pass, under cfg(debug_assertions)"
---

<objective>
Cut the per-frame CPU cost of the shared core without changing behaviour: metadata lookups by ID become direct and allocation-free, and the element-to-visual sync and the record pass visit only what changed.

Purpose: an unchanged landscape frame on an iPhone 14 costs 9.5-17.9 ms, 7.4-15.5 ms of it in layout, sync and snapshot. The profile is led by type_info, property_info, is_assignable_from, malloc and the flow-direction ancestor walk, all driven by a sync that visits every element on every frame.
Output: direct lookups in uno-meta, dirty flags with central marking, an incremental sync and record walk, and a debug-only check that runs in the whole test suite.

Out of scope: culling in the Compositor snapshot walk, iOS or Metal code, new dependencies, any C ABI or projected-API change. New `pub` items that only exist so one crate can call another are framework-internal and get `#[doc(hidden)]`.
</objective>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@crates/uno-meta/src/metadata_api.rs
@crates/uno-meta/src/dynamic_metadata.rs
@crates/uno-props/src/dependency_object.rs
@crates/uno-props/src/property_system.rs
@crates/uno-props/src/inherited_properties.rs
@crates/uno-element/src/composition_target.rs
@crates/uno-element/src/ui_element.rs
@crates/uno-element/src/live_tree.rs

## What the code says (measured on the current tree)

- Type IDs are dense, 1..=1123, and `TYPES` is sorted, so type ID N is at slot N-1. Nothing enforces density. 181 types have a base with a higher ID than their own. The deepest base chain is 8.
- Property IDs are sparse: 2787 properties, highest ID 5410. 12 of the per-type property lists are not sorted by ID, and the longest has 99 entries.
- A `(type slot, index in type)` table as `[(u16, u16); 5411]` is 21,644 bytes. `PROPS_BY_ID` is 22,296 bytes and only `metadata_api.rs` reads it, so replacing its use is size-neutral once the linker drops it. rustc 1.100.1 evaluates this table at compile time straight from `TYPES`; this was tried and matches `PROPS_BY_ID` for every property. So `generated.rs` and api-gen need no change.
- `DependencyObject::dispatch_change` runs for every effective-value change from every source: local, style, theme expression, animated, coerced and inherited. Class `on_property_changed` hooks (123 of them) chain by hand, so they are not a reliable choke point.
- `notify_geometry_changed` reaches Shapes only. A change inside a `UIElement.Clip` geometry is found today only by the per-frame `clip_key` comparison.
- Some child lists change without a parent change: a removal under a delete transition, `UIElementCollection::move_internal`, and the popup root's open list.
- Some enumerated children do not have the enumerating element as `parent()`: popup children under the popup root, and `ItemsRepeaterScrollHost`'s ScrollViewer. Marks that climb `parent()` never reach the element that enumerates them.
- A FlowDirection change does not dispatch on a child with a local value, but that child's mirror depends on its parent.
- A TextBlock's mirror depends on the linear part of every ancestor's matrix up to the nearest popup.
- `prepare_frame` runs without a record pass (the C ABI calls it alone), so sync and record need separate path flags.

## Inputs of the sync, and who marks them

SELF = this element must sync. FORCE = this element and its whole subtree must sync. PIN = re-marked after every sync, so never skipped.

| Input read by the sync | Marked by | Mark |
|---|---|---|
| Opacity, Visibility, RenderTransform, RenderTransformOrigin, Clip, CornerRadius, border thickness, UseLayoutRounding, Min/Max, Margin, alignments, brush properties, Child/Content/Children/Template properties | `dispatch_change` | SELF |
| FlowDirection, inherited Foreground, any other inherited property | `dispatch_change`, when the property has the inherits flag or belongs to a text-formatting family | FORCE |
| `Canvas.ZIndex` of a child | `dispatch_change` | SELF on the child and on its parent |
| Frozen Foreground slot | `set_frozen` in text_formatting.rs | FORCE |
| Effective theme | `apply_theme_to_node` in theming.rs | SELF |
| Child added, removed or replaced; template child; parent change | `set_parent`, UIElement children only | FORCE on the child, SELF on the old and the new parent |
| Child moved; removal under a delete transition; list changes hidden in class data | entry of `invalidate_measure` and `invalidate_arrange`, before their early returns | SELF |
| Offset, render size, layout slot, needs_clip, frozen layout-transition arrangement | end of the branch of `UIElement::arrange` that stores a new arrangement, including the collapsed case | SELF |
| Layout transform (Viewbox) | `set_layout_transform` | SELF |
| Linear part of the element's matrix, seen by descendant TextBlocks | the one helper that writes `set_transform_matrix` for an element, when m11, m12, m21 or m22 changed | FORCE |
| Mutation inside a RenderTransform or TransformGroup | existing owner list, then `on_render_transform_changed`, then the helper above | SELF or FORCE |
| Mutation inside a brush | existing owner links, then `invalidate_render` | render and SELF |
| Brush owner registrations dropped on leave | `brush_paint::release_owner` | SELF |
| Live-tree enter, root registration | `live_tree::enter`, on the entered root | FORCE |
| Rasterization scale | `ContentRoot::set_rasterization_scale` | FORCE on the root visual, the popup root and each open popup child |
| Popup opened, closed, silently closed, or its child replaced while open | `add_popup`, `remove_popup`, `close_all_silently`, `popup_child_changed` | SELF on the popup root |
| GridView selection border (existence, order, size) | `SelectorItem.IsSelected` change in selector_item.rs | FORCE on the item |
| Geometry held by `UIElement.Clip`, with its rect, radii and transform | not trackable from here | PIN the element |
| Visual handed out through `ElementCompositionPreview` or the public `UIElement::visual` (app code may write it; the sync overwrites it each frame today) | the public accessors | PIN the element |
| An enumerated child whose `parent()` is another object | detected during the walk | PIN the enumerating element, for sync and for record |
| Transition targets | added to and removed from the root container, which is reconciled on every frame | walk root |
</context>

<tasks>

<task type="auto" tdd="true">
  <name>Task 1: Direct, allocation-free metadata lookups</name>
  <files>crates/uno-meta/src/metadata_api.rs, crates/uno-meta/src/dynamic_metadata.rs, crates/uno-meta/tests/meta.rs</files>
  <behavior>
    - For all 1123 x 1123 type pairs, plus IDs 0, one past the last type and u32::MAX, `is_assignable_from` equals a reference implementation in the test.
    - For every ID from 0 to the highest property ID plus 2, `declaring_type` and `property_info` equal the reference; a static result is the same `&'static PropInfo` (pointer equality). Event and method IDs give `None`.
    - For every type, `type_info` gives the same `&'static TypeInfo`, and `bases` gives the same chain.
    - Dynamic type on a static base, dynamic type on a dynamic base, dynamic root type: `is_assignable_from` is right in both directions; a static type is never assignable to a dynamic base.
    - A dynamic property owned by a static type is found by `property_by_name` on that type and on a derived type, by `property_info`, and in `TypeRef::properties()`.
    - Inside `with_compiler_registry` an outer dynamic ID resolves to `None`; afterwards it resolves again.
  </behavior>
  <action>
Write the tests first. The reference implementation in the test must scan `TYPES` linearly or through a map the test builds from `TYPES`; it must not use `PROPS_BY_ID` or the new slot table, or the table would be checked against itself.

Types: resolve a static ID by reading `TYPES` at slot id minus one and accepting it only when the entry's own `id` matches. Keep the binary search as the fallback when it does not match, so a future gap in the IDs stays correct. Put this in one private helper that returns a plain static `TypeInfo` reference, and use it in `type_info`, `bases` and `is_assignable_from`.

Properties: add a private static table of `(u16, u16)` pairs (type slot plus one, index in that type's property list; zero means "no property"), sized to the highest property ID plus one and computed at compile time from `TYPES` in `metadata_api.rs`. It must store the index, because 12 lists are unsorted. Use it for `declaring_type` and `property_info`. Do not change `generated.rs` or api-gen, and leave `PROPS_BY_ID` in the generated file. There must be no lazy initialisation and no startup registration.

`is_assignable_from`: keep the rule that both types must exist. Walk the static chain through the slot helper without building `TypeRef`. For a dynamic type, step through a new crate-private `dynamic_metadata` accessor that returns only the base index, because `type_by_index` clones the name on each step. Dynamic IDs are allocated in order, so the dynamic by-ID lookups can index the registry vector directly, with an ID check. Once the chain reaches a static type, do not touch the registry again.

`property_by_name`: search each level's static list first without building a `Vec`, then the dynamic properties of that level through a non-collecting accessor. This keeps the current order: static before dynamic on one level, nearest level first. `TypeRef::properties()` stays public and unchanged in result.

Update the module comments that describe binary searches. Record the byte size of the new table and of `PROPS_BY_ID` for the SUMMARY.
  </action>
  <verify>
    <automated>export CARGO_HOME="$HOME/.uno-rust-toolchain/cargo" RUSTUP_HOME="$HOME/.uno-rust-toolchain/rustup" PATH="$HOME/.uno-rust-toolchain/cargo/bin:$PATH"; cargo test -p uno-meta && cargo test -p uno-props && cargo run -p api-gen -- check && git diff --exit-code -- crates/uno-meta/src/generated.rs tools/api-gen</automated>
  </verify>
  <done>The exhaustive comparison passes, static by-ID lookups have no search on the hit path, no allocation and no registry access, api-gen reports no drift, and `generated.rs` is unchanged. Committed on its own.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Dirty marking and the debug check, with the full sync still running</name>
  <files>crates/uno-props/src/visual_sync.rs, crates/uno-props/src/lib.rs, crates/uno-props/src/dependency_object.rs, crates/uno-props/src/property_system.rs, crates/uno-props/src/theming.rs, crates/uno-props/src/text_formatting.rs, crates/uno-props/tests/visual_sync_flags.rs, crates/uno-element/src/ui_element.rs, crates/uno-element/src/composition_target.rs, crates/uno-element/src/sync_check.rs, crates/uno-element/src/lib.rs, crates/uno-element/src/content_root.rs, crates/uno-element/src/live_tree.rs, crates/uno-element/src/popup_root.rs, crates/uno-element/src/popup.rs, crates/uno-element/src/brush_paint.rs, crates/uno-element/src/border.rs, crates/uno-element/src/element_composition_preview.rs, crates/uno-element/src/scroll_content_presenter.rs, crates/uno-element/src/layout_controls/expander.rs, crates/uno-element/src/selectors/selector_item.rs, crates/uno-element/src/selectors/list_view_item_presenter.rs</files>
  <behavior>
    - A property change marks the object and the path to its root; a second change stops at the first already-marked object.
    - Attaching a marked detached subtree marks the new parent's path even though the child's own flags are already set.
    - Reparenting marks the child FORCE and both parents SELF; giving a transform or a brush a parent marks no element.
    - Local, style, animated, coerced and inherited changes all mark; a write that leaves the effective value unchanged does not.
  </behavior>
  <action>
This task changes no behaviour and skips nothing. The full sync stays, so the marks can be proven complete by the whole test suite before Task 3 relies on them.

Flags: put one `Cell<u8>` on `DependencyObject` with five bits: SELF, FORCE, sync-path (a descendant is marked), RENDER (this object needs a record visit) and render-path. All bits are set at construction, so a new object is dirty by definition and an object without render state is never taken for clean. The new `visual_sync.rs` in uno-props owns the bits and offers mark-self, mark-force, mark-render, take and peek operations. Marking sets the bit and climbs `parent()` setting the path bit, stopping at the first object that already has it. The invariant that makes this stop safe: a marked object's parent has the path bit. `set_parent` therefore always marks the new parent's sync path and render path, whatever the child's own flags say. Only UIElement-typed children take part in the `set_parent` marking, because the sync itself parents a RenderTransform to its element.

Marking sites: implement each row of the table in the context section, at the site it names. In `dispatch_change`, mark before the first callback, so a hook that does not chain cannot lose a mark. `invalidate_render` sets `render_dirty` as today and marks both RENDER and SELF. All three direct writers of `render_dirty` in `ui_element.rs` go through one helper that also marks RENDER; the size-changed and first-visual cases inside the sync mark RENDER only.

Split `apply_element_to_visual` into a pure computation of everything the sync writes (arrange offset, size, visibility, opacity, matrix, layout clip, element clip key, children clip spec) and an apply step. Keep the existing setters, cache keys and the order of the writes. All element writes of the transform matrix go through one helper, which compares the linear part with the visual's current matrix and marks FORCE when it differs.

Pins: rename the internal accessor to a crate-private name and use it for every call inside the crate, including Expander and ScrollContentPresenter, which only set a clip or scale the sync does not own. The public `UIElement::visual` and `ElementCompositionPreview::get_element_visual` also set a per-element "exposed" flag in `ElementRenderState`. An element is pinned when it is exposed or when its Clip holds a geometry.

Checker, in the new `sync_check.rs`, with the module itself behind `cfg(debug_assertions)`: a read-only walk over the same roots and in the same order as the sync. For each element it computes the expected values with the pure function and compares them with the visual: every field above, the children list and its order including the selection border, the border's size, the RenderTransform owner registration and the brush owner registrations. A mismatch panics with the type name from the metadata, the field name and both values. The checker must not repair, create or cache anything. Give it peek variants of the visual accessor, of `selection_border_visual` and of the cached rendered border thickness. Do not compare what the sync does not own: visual scale, and a visual clip set by ScrollContentPresenter or Expander while the element has no Clip of its own.

Run the checker in two places now. First, in shadow mode directly before the full sync: every element that is stale must be reachable by marks, meaning it is marked SELF, is under a FORCE element, or is pinned, and every ancestor on its walk path has the path bit or is a pin. A stale element that is not reachable is a missing choke point, and the panic must say so. Second, after the full sync: nothing may be stale except elements that were marked again during the walk. Check render-dirty elements the same way against the render path. The full sync clears the bits of each element it visits, and re-marks pins at the end.

Run the suite and fix every report by marking at a central site from the table. If a new input turns up, add it to the table in the SUMMARY. If it cannot be tracked at a central site, pin the element; never weaken the check.
  </action>
  <verify>
    <automated>export CARGO_HOME="$HOME/.uno-rust-toolchain/cargo" RUSTUP_HOME="$HOME/.uno-rust-toolchain/rustup" PATH="$HOME/.uno-rust-toolchain/cargo/bin:$PATH"; test -n "$UNO_SKIA_LIB" && cargo test --workspace --no-fail-fast</automated>
  </verify>
  <done>With the full sync still running, uno-props, uno-element and the workspace have no failures beyond the origin/main baseline the caller supplies, and no shadow-mode or after-sync report. Committed on its own.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Incremental sync and record walks, with focused tests</name>
  <files>crates/uno-element/src/composition_target.rs, crates/uno-element/src/sync_check.rs, crates/uno-element/src/ui_element.rs, crates/uno-element/src/content_root.rs, crates/uno-element/tests/visual_sync.rs</files>
  <behavior>
    - Frame 2 of an unchanged tree of nested panels, templated controls and text: 0 elements visited and 0 synced, in the sync and in the record walk. The same holds with a closed popup in the tree.
    - One element's offset changed in a tree with at least 200 unrelated elements: visited count is at most the path length plus the siblings that layout moved.
    - Each of these updates the visual on the next frame, asserted on the visual or on pixels: a property of a nested transform in a TransformGroup; the Rect of a Clip geometry; the Transform of a Clip geometry; a gradient stop colour; `Canvas.ZIndex` (order of the visuals); a collection move; opacity through a style, a storyboard and a clear.
    - FlowDirection flipped on an ancestor: an inheriting child, a child with a local FlowDirection, and a TextBlock three layers down all get the right matrix and layout clip.
    - An ancestor's RenderTransform changed to a negative ScaleX flips the TextBlock's own matrix; an animated TranslateX on that ancestor does not visit the TextBlock.
    - Reparent between two live panels, popup open, close and reopen with a change made while closed, a change inside an open popup's child, a nested popup, a delete transition from start to completion, GridView selection on and off, a rasterization scale change: all correct.
    - A visual obtained from `ElementCompositionPreview` whose opacity the test overwrites is reset by the next frame, as before.
    - `prepare_frame` alone, then `frame`: the content is still recorded. `snapshot_subtree` of an inner element, then `frame`: both are right, also when an ancestor was marked FORCE before the snapshot.
    - The checker panics with the type and the field when a test-only hook clears the marks of a changed element (unit test inside the crate, `cfg(debug_assertions)`).
  </behavior>
  <action>
Write the tests first; the count tests must fail against the full sync. Read visuals through the public accessor only after the frame under test, or use `render_size` and pixels, because that accessor pins the element.

Sync walk: replace the body of `sync_subtree` with one iterative, flag-driven walk. On visiting an element, take its bits first, so that a mark made while it is processed survives for later. An element is synced when it has SELF or FORCE or its walk carries force. Reconcile its children only when it is synced. After `sync_visual`, read FORCE again, because the matrix helper may have just set it, and carry force to the whole subtree. Descend into every child when force is carried, else only into children with SELF, FORCE or the path bit. An element with only the path bit is passed through: it reads no property values. Popups still stop the walk, and the pre-order of the current code is kept.

Walk roots: the root visual, each transition target and the popup root are always entered, in today's order, after the root container is reconciled as today. "Entered" means their bits are checked; an unmarked root costs nothing and is not counted. For each walk root, and for each child whose `parent()` is not the enumerating element, start with force when any object on its `parent()` chain has a pending FORCE or was forced earlier in this pass. Keep the forced objects of the pass in a local list for that test. After all roots, test the unforced foreign children and secondary roots again and force-walk those that now qualify, each at most once. Then clear FORCE on chain objects that are not in the live tree, such as the parentless Popup of a flyout, which no walk ever visits. `snapshot_subtree` makes the same chain test but clears nothing outside its own subtree.

If the root bits are set again after the pass, run it once more and no further; what remains is done on the next frame. Then run the checker, and only after it re-mark the pins and the elements with foreign children. The checker accepts a stale element only if that element was marked again during the pass.

Record walk: replace `collect_elements` in `frame` and `snapshot_subtree` with a walk driven by RENDER and the render path, over the same roots in the same order (root visual, transition targets, open popup children), still only when there is a root visual. Decide at pop time and keep every detail of `record_dirty_elements`: the flag is cleared for classes without a record hook, for an empty size and for a failed recorder, and the returned count means the same. In debug builds, collect the render-dirty set with the old full walk before the pass and assert that each member was visited, naming the element type otherwise. "Nothing is dirty afterwards" is not a property of the old code, so do not assert it. Read the record hooks for calls that invalidate another element during recording; if one exists, keep the old rule that a later element in the order is still recorded in the same frame, and add a test for it.

Counters: keep the visited and synced counts of the last pass on `ContentRootState` with a `#[doc(hidden)]` diagnostics accessor next to `recorded_element_count`.

Remove the shadow mode from Task 2; the after-sync check covers it now. All checker code and its peek helpers stay behind `cfg(debug_assertions)`, including imports, so a release build has no warnings and none of the code. Update the module comment of `composition_target.rs`, which describes the full walk.

Measure before and after in a release build on this Mac: time 1000 unchanged frames and 1000 frames with one changed offset on the same tree, with a throwaway test or example that is not committed. Compare against the commit before Task 1. Put the numbers in the SUMMARY and say that the device numbers still have to be measured.
  </action>
  <verify>
    <automated>export CARGO_HOME="$HOME/.uno-rust-toolchain/cargo" RUSTUP_HOME="$HOME/.uno-rust-toolchain/rustup" PATH="$HOME/.uno-rust-toolchain/cargo/bin:$PATH"; cargo test -p uno-element --test visual_sync && cargo build --release -p uno-element && cargo clippy --workspace --all-targets -- -D warnings</automated>
  </verify>
  <done>The focused tests pass, an unchanged frame visits nothing, the checker is silent in the whole suite, the release build contains no checker code, and the workspace has no failures beyond the origin/main baseline. Committed on its own.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| app or C ABI caller to core | IDs and tree mutations from outside reach the lookups and the marking code |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-stg-01 | D | `metadata_api.rs` slot lookups | medium | mitigate | Bounds-checked `get` on both tables; tests cover ID 0, one past the end and u32::MAX |
| T-stg-02 | T | incremental sync showing stale or wrong content | high | mitigate | Marking at `dispatch_change`, `set_parent`, arrange and invalidate; pins for untrackable inputs; the debug check in the whole suite |
| T-stg-03 | D | repeated marking during a pass | medium | mitigate | At most one extra pass per frame; each foreign root is force-walked at most once |
| T-stg-04 | D | very deep trees | medium | mitigate | All walks and the checker use an explicit stack; path marking is a loop |
| T-stg-SC | T | package installs | low | accept | No dependency is added |
</threat_model>

<verification>
Run from the repository root, with `UNO_SKIA_LIB` set by the caller. Compare test failures with the origin/main baseline the caller supplies; some tests are Windows-only.

1. Set the toolchain: `export CARGO_HOME="$HOME/.uno-rust-toolchain/cargo" RUSTUP_HOME="$HOME/.uno-rust-toolchain/rustup" PATH="$HOME/.uno-rust-toolchain/cargo/bin:$PATH"`
2. `cargo test -p uno-meta`, `cargo test -p uno-props`, `cargo test -p uno-element --no-fail-fast`
3. `cargo test --workspace --no-fail-fast`: no failure that is not in the baseline
4. `cargo clippy --workspace --all-targets -- -D warnings`
5. `cargo xtask stub-gate` and `cargo xtask core-purity`
6. `cargo run -p api-gen -- check`
7. `cargo build --release -p uno-element`: no warnings
8. `git diff --stat origin/main -- bindings crates/uno-capi Cargo.toml Cargo.lock crates/uno-meta/src/generated.rs`: empty

`cargo xtask size` has no macOS entry, so the size check is the table sizes recorded in Task 1; CI checks the Windows and Linux budgets.
</verification>

<success_criteria>
- Static lookups by ID are direct, and proven equal to the old algorithm for every type pair and every property.
- An unchanged frame visits no element in the sync and record walks; one change costs its path, plus its subtree only when the subtree depends on it.
- Every input in the table is marked or pinned, and the debug check passes in the full suite.
- No change to existing expected values in tests, to the C ABI, to `generated.rs` or to dependencies.
- The SUMMARY has the before and after timings, the table sizes, the list of pinned cases and any input found beyond the table.
</success_criteria>

<output>
Create `.planning/quick/261222-stg-cut-per-frame-cpu-cost-direct-metadata-l/261222-stg-SUMMARY.md` when done
</output>
