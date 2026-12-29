---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 01
subsystem: xaml
tags: [xaml, parser, roxmltree, api-model, uno-meta, content-property]

requires:
  - phase: 02
    provides: uno-meta generated tables, metadata_api (type_by_name, property_by_name, bases), tools/api-gen
provides:
  - crates/uno-xaml with a positioned, typed XAML node stream (XamlNode, XamlDocument, SourcePos, DirectiveKind, Unknown)
  - scanner seam over roxmltree with DOCTYPE refusal, byte/depth limits, undeclared-prefix retention
  - parser handling property elements, attached forms, implicit content properties, implicit collection adds, using: prefixes and all x: directives
  - ParseOptions::untrusted() (1 MiB / depth 128) and ParseOptions::trusted_embedded() (8 MiB)
  - API model TypeDef.content_property, set_content_property overrides op, uno_meta::tables::content_property(TypeIndex), PROP_FLAG_COLLECTION
affects: [06-02, 06-03, 06-04, 06-05, 06-07, 06-09, 06-10, phase-09-compiler]

actuals:
  tokens: 19476
  tasks: 3
  commits: 3
plan_head_before: bd57a4d005fb8e7712f79f5cc1b8f3d77b6414a0
plan_head_after: 1e5894ea94cda2e201e35b387191c10e858533ca

tech-stack:
  added: ["roxmltree =0.21.3 (owner-approved, D-15)"]
  patterns:
    - "roxmltree confined to scanner.rs; the parser sees only owned Token values"
    - "Unresolved names stay data: Option<TypeIndex>/Option<PropertyIndex> on nodes plus XamlDocument::unknowns"
    - "Collection-ness of a property is a computed api-gen flag taken from the value type's name"

key-files:
  created:
    - crates/uno-xaml/Cargo.toml
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xaml/src/node.rs
    - crates/uno-xaml/src/error.rs
    - crates/uno-xaml/src/context.rs
    - crates/uno-xaml/src/scanner.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/namespace.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/tests/parse.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - TOOLCHAIN.md
    - tools/api-gen/src/lib.rs
    - api/sources/overrides.json
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - crates/uno-meta/tests/meta.rs
    - bindings/c/uno.h

key-decisions:
  - "Task 1 resolved by the owner as approve-roxmltree: roxmltree = \"=0.21.3\" in [workspace.dependencies], recorded in TOOLCHAIN.md Approvals (2026-12-18, D-15)"
  - "Undeclared prefixes are bound on the root element to ParseOptions::namespaces or an unresolved marker URI and the text is re-tokenized; positions are always computed on the original text"
  - "Content properties follow WinUI XamlOM [ContentProperty] (43 types) plus TextBlock.Inlines and RichTextBlock.Blocks from Uno; Setter.Value, Grid.RowDefinitions and UIElement.Resources are not content properties in WinUI and were not added"
  - "PROP_FLAG_COLLECTION (64) is computed at emit time from the value type name (*Collection, ResourceDictionary, IVector) because VisualStateCollection, ResourceDictionaryCollection and others sit outside the model"
  - "A collection or dictionary type with no content property takes bare children under an implicit `_Items` property; a known type with no content property reports `<Type>._UnknownContent`"

patterns-established:
  - "XamlNode stream: StartObject/EndObject, StartProperty{implicit, collection}/EndProperty, Value, Text, Directive"
  - "Untrusted XAML defaults: 1 MiB, depth 128, no DTD; raised only via ParseOptions::trusted_embedded()"

requirements-completed: [XAML-01]

coverage:
  - id: D1
    description: "Tracer: <Border xmlns=.../> and <TextBlock Text=\"hi\"/> parse to typed, positioned nodes; unclosed tag is a positioned error"
    requirement: XAML-01
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/parse.rs#tracer_*"
        status: pass
    human_judgment: false
  - id: D2
    description: "Property elements (Grid.RowDefinitions, Setter.Target), attached attributes, content property, implicit collection adds"
    requirement: XAML-01
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/parse.rs#property_element_*, content_property_receives_element_text, implicit_collection_adds_children_to_panel_children, attached_property_attribute_resolves_owner_type, setter_value_attribute_stays_a_raw_value"
        status: pass
    human_judgment: false
  - id: D3
    description: "using: prefixes resolve through the CLR namespace; every x: directive becomes a Directive node; unknowns retained"
    requirement: XAML-01
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/parse.rs#using_prefix_*, directive_nodes_for_every_x_directive, unknown_*"
        status: pass
    human_judgment: false
  - id: D4
    description: "Hostile input: 200-deep nesting, DOCTYPE/entity and >1 MiB documents fail with positioned errors"
    requirement: XAML-01
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/parse.rs#depth_limit_*, doctype_*, oversized_*"
        status: pass
    human_judgment: false
  - id: D5
    description: "Content-property metadata in the API model regenerates cleanly"
    requirement: XAML-01
    verification:
      - kind: other
        ref: "cargo run -p api-gen -- check (no drift)"
        status: pass
      - kind: unit
        ref: "crates/uno-meta/tests/meta.rs#content_property_is_declared_per_type_and_collections_are_flagged"
        status: pass
    human_judgment: false

duration: 75min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 01: XAML Front End Summary

**`crates/uno-xaml`: a roxmltree-backed scanner and a XAML parser that emit a typed, positioned node stream (property elements, implicit content and collection adds, `using:` prefixes, all 11 `x:` directives). Unknown names are kept, and hostile input fails with a positioned error. Content-property metadata now lives in the API model.**

## Performance

- **Duration:** about 75 min
- **Completed:** 2026-12-18T21:20Z
- **Tasks:** 3 (Task 1 resolved by the owner before dispatch)
- **Files:** 10 created, 9 modified

## Accomplishments

- New `uno-xaml` crate (`#![forbid(unsafe_code)]`). `parse` and `parse_with_options` return `XamlDocument { nodes, namespaces, unknowns }`. Every node carries a 1-based `SourcePos`, with the column counted in chars.
- `scanner.rs` is the only file that touches roxmltree. It refuses DOCTYPE and entity declarations and enforces `max_document_bytes` and `max_depth`. Undeclared prefixes are retained (D-04) by binding them on the root element and re-tokenizing, and positions are mapped back to the original text.
- `parser.rs` handles:
  - property elements, including attached forms on another element;
  - attached and qualified attributes (`Grid.Row`);
  - implicit content properties, with text going to `ContentControl.Content`;
  - implicit collection adds (`Panel.Children`, `Grid.RowDefinitions`);
  - `_Items` for collection types;
  - `x:` directives as `Directive` nodes;
  - whitespace normalization for text.
- API model:
  - `TypeDef.content_property` with a validated `set_content_property` overrides op;
  - 45 patches: 43 from WinUI XamlOM `[ContentProperty]`, plus TextBlock and RichTextBlock from Uno;
  - a generated `content_property(TypeIndex)` accessor;
  - a computed `PROP_FLAG_COLLECTION` bit.

## Task Commits

1. **Task 1: Owner approves the XML tokenizer (D-15).** Resolved as **approve-roxmltree** and recorded in `TOOLCHAIN.md` under "Approvals" (part of the Task 2 commit).
2. **Task 2: Tracer.** `4df79d6` `feat(xaml): crate scaffold, positioned IR and parser tracer (XAML-01)`
3. **Task 3 (TDD):**
   - RED `f254ab9` `test(06-01): add failing tests for property elements, content properties and x: directives`
   - GREEN `1e5894e` `feat(xaml): property elements, content properties, namespaces and x: directives (XAML-01)`

## TDD Gate Compliance

- **RED:** `content_property_receives_element_text` was the target test. It ran with `cargo +nightly-2026-11-07 test -p uno-xaml --test parse -- -Z unstable-options --format junit` and exited 101: 17 tests, 6 failed, all on assertions. `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`).
  - **Semantic assessment:** the target ran and failed because Text came out directly under StartObject(Button) instead of inside an implicit `Content` property. That is the planned behaviour, not a build, load or fixture fault.
  - Five sibling tests failed for the same kind of reason: property element, Setter.Target, attached attribute, directives, implicit collection.
  - The depth, DOCTYPE, oversize, unknown-retention and `using:` tests already passed at RED, because Task 2's scanner (T-06-01) and namespace resolution delivered them.
- **GREEN:** all 17 parse tests pass after `1e5894e`.
- **REFACTOR:** none needed.

## Decisions Made

See `key-decisions` in the frontmatter. The content-property list follows WinUI rather than the plan's corpus list where they disagree. This follows the core value (WinUI behavioural fidelity):
- `VisualState`'s content property is `Storyboard`, not `Setters`.
- `Setter`, `Grid` and `UIElement` declare no `[ContentProperty]`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Dropped unused crate dependencies**
- **Found during:** Task 2.
- **Issue:** The plan listed `uno-base`, `uno-types`, `uno-element`, `uno-styling` and `uno-binding` as dependencies. None is used yet, and cargo's `unused_dependencies` lint warned on them.
- **Fix:** `uno-xaml` depends only on `roxmltree`, `uno-meta` and `uno-props`. Later plans (06-04 and on) add what they use.
- **Files:** `crates/uno-xaml/Cargo.toml`.
- **Commit:** `4df79d6`.

**2. [Rule 3 - Blocking] `context.rs` created in Task 2 instead of Task 3**
- **Issue:** The scanner's limits come from `ParseOptions`, and Task 2's scanner needs them.
- **Fix:** Created `ParseOptions` (`untrusted` / `trusted_embedded`, plus strict, file id and namespace map) in Task 2.
- **Commit:** `4df79d6`.

**3. [Rule 2 - Missing critical] Computed `PROP_FLAG_COLLECTION` in api-gen**
- **Issue:** The value types of `VisualStateGroup.States`, `ResourceDictionary.MergedDictionaries`, `CommandBar.PrimaryCommands` and about 20 others are outside the model, so the runtime cannot tell a collection from its type ID.
- **Fix:** api-gen sets bit 64 from the value type's name. This changes property flag values in `generated.rs` only. All existing consumers test bits with masks; the `uno-props` and `uno-capi` tests pass.
- **Commit:** `1e5894e`.

**4. [Rule 1 - Bug] Test expectation corrections during GREEN**
- I had miscounted the directive column in the RED test: 69 should be 67, which is where `x:Name` starts.
- The tracer position test was narrowed to explicit members, because implicit content properties now add `StartProperty` nodes.
- **Commit:** `1e5894e`.

---

**Total deviations:** 4 auto-fixed (2 blocking, 1 missing-critical, 1 bug). **Impact:** no scope creep. The plan's corpus list for content properties was corrected to match WinUI (see Decisions).

## Issues Encountered

- Running `cargo fmt -p api-gen` reformatted code I had not touched. I reverted it and re-applied my edits without formatting; the repo's `api-gen` sources are not rustfmt-clean.
- The workspace warns `unused workspace dependency uno-xaml` until 06-04 declares `uno-xaml.workspace = true`. The plan asked for this entry.

## Known Stubs

None.

## Deferred / Known Limits

- Conditional namespaces (`...presentation?IsApiContractPresent(...)`) are classified by the part before `?`. Evaluating the predicate is 06-03.
- `mc:`/`d:` attributes and `x:String`-style `x:` elements are retained as Unknown. Ignorable handling is 06-03; `x:` intrinsic types are 06-02/06-04.
- `FrameworkTemplate.Template` and `ScrollContentControl.Content` have no property in the model, so they got no content-property patch. Template content is the loader's job (06-04/06-07).
- Unprefixed attached-attribute owners resolve in the presentation namespace, not the element's actual default namespace.
- Updating `tools/xamlom-extract` to carry `[ContentProperty]` directly would replace 43 of the overrides patches.

## User Setup Required

None.

## Next Phase Readiness

- 06-02 (markup extensions), 06-03 (conditional XAML) and 06-04 (loader) can consume `uno_xaml::{parse_with_options, XamlNode, XamlDocument, ParseOptions}`.
- Raw `Value` text and `Directive` values are left unparsed for 06-02.

## Self-Check: PASSED

- Created files exist: `crates/uno-xaml/{Cargo.toml, src/*.rs, tests/parse.rs}`.
- Commits `4df79d6`, `f254ab9` and `1e5894e` are ancestors of HEAD.
- Plan verification:
  - `cargo test -p uno-xaml --test parse`: 17/17 pass.
  - `cargo test -p uno-meta`: pass.
  - `cargo run -p api-gen -- check`: no drift.
  - `cargo xtask stub-gate` and `cargo xtask core-purity`: clean.
  - `cargo clippy -p uno-xaml --all-targets -- -D warnings`: clean.
- All acceptance-criteria greps meet their thresholds.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*
