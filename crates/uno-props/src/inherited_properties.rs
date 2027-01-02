//! Inherited dependency properties along the tree (OBJM-05): the lazy same-DP walk and change
//! propagation, including the cross-DP text-formatting family ([`crate::text_formatting`]).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/DependencyProperty.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/InheritedProperties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs
//!
//! WinUI does not evaluate inherited properties in the base-value chain. `GetValue`
//! (PropertySystem.cpp:810-833) sends an inherited DP to `GetValueInherited` (:858-884), which
//! walks the inheritance parent chain to the first ancestor that is of the declaring type and
//! whose value is not the default (`IsPropertyDefault`, :2831); when none is found it falls
//! back to `GetDefaultInheritedPropertyValue` (xcpcore.cpp:1468). A style-set value counts as
//! not-default, so it is inherited by descendants. The text formatting family is resolved the
//! same way, but the ancestor's property is the corresponding DP of the same family
//! (`GetCorrespondingInheritedProperty`, InheritedProperties.cpp:502) instead of the same DP.
//!
//! When an inherited property's effective value changes, `OnPropertySet` (:1956) calls
//! `MarkInheritedPropertyDirty`; `CUIElement::MarkInheritedPropertyDirty` (uielement.cpp:14408)
//! walks the children pre-order and raises a change notification on every descendant that does
//! not set the property locally, skipping a locally-set child's whole subtree. The walk here is
//! iterative (explicit stack) so a 10,000-deep tree cannot overflow a small thread stack
//! (T-02-33), and it calls out through the one change path with no borrow held (T-02-34). A
//! parent-link change runs the same comparison for the inherited properties any ancestor sets,
//! so attaching a child to a tree notifies it of the values it now inherits.
//!
//! `DataContext` has one more step (`FrameworkElement::NotifyOfDataContextChange`,
//! FrameworkElement_partial.cpp:434-515): after the callouts of an element, the class's
//! [`DataContextHook`] raises `DataContextChanged`, and an element that handled it keeps the change
//! from the bindings of its children and from its descendants. Only a set and its propagation do
//! this; a new parent does not (:836-857).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use uno_base::Strong;
use uno_meta::metadata_api::{
    PropRef, PropertyIndex, TypeIndex, declaring_type, is_assignable_from, property_info,
};
use uno_meta::tables::{PROP_FLAG_ATTACHED, PROP_FLAG_INHERITS, PROP_FRAMEWORKELEMENT_DATACONTEXT};

use crate::dependency_object::DependencyObject;
use crate::dependency_property::PropertyChange;
use crate::text_formatting;
use crate::value::Value;

thread_local! {
    /// Counts property mutations; a propagation that sees it change knows a callback mutated
    /// the tree and falls back to re-reading each descendant's effective value (T-02-34).
    static MUTATION_EPOCH: Cell<u64> = const { Cell::new(0) };
}

const DATA_CONTEXT: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);

/// Observers of this pseudo-property on an element run after the observers of its `DataContext`,
/// unless the element's `DataContextChanged` was handled. A binding on a child's `DataContext`
/// reads the value of its parent through it.
pub const CHILD_DATA_CONTEXT: PropertyIndex = PropertyIndex(u32::MAX - 1);

/// The class's step for a new `DataContext`, on the `overrides` slot of `FrameworkElement`: raises
/// `DataContextChanged` with the value and returns whether it was handled.
pub struct DataContextHook(pub fn(&DependencyObject, &Value) -> bool);

/// The running `DataContext` changes. A callout of one may start another, which then tells
/// elements that the first one has not reached.
#[derive(Default)]
struct DataContextChanges {
    running: u32,
    last_id: u64,
    /// Elements that a nested change dealt with, by address, and the id of the last such change.
    /// The snapshots of the running changes keep them alive.
    told: BTreeMap<usize, u64>,
}

thread_local! {
    static DATA_CONTEXT_CHANGES: RefCell<DataContextChanges> =
        const { RefCell::new(DataContextChanges { running: 0, last_id: 0, told: BTreeMap::new() }) };
}

/// Runs `f` on the running changes. At thread exit they may be gone already.
fn with_changes<R: Default>(f: impl FnOnce(&mut DataContextChanges) -> R) -> R {
    DATA_CONTEXT_CHANGES.try_with(|changes| f(&mut changes.borrow_mut())).unwrap_or_default()
}

/// Notes that a change starts now that deals with `nodes`, and returns its id.
fn told_by_nested_change<'a>(nodes: impl Iterator<Item = &'a DependencyObject>) -> u64 {
    with_changes(|changes| {
        changes.last_id += 1;
        let id = changes.last_id;
        if changes.running > 0 {
            changes.told.extend(nodes.map(|node| (std::ptr::from_ref(node).addr(), id)));
        }
        id
    })
}

/// A set of `DataContext` that is being passed on.
pub(crate) struct DataContextChange {
    id: u64,
}

impl DataContextChange {
    /// Starts the change of `property` on `root`; `None` for another property.
    pub(crate) fn begin(
        root: &DependencyObject,
        property: PropertyIndex,
        snapshot: &[DescendantChange],
    ) -> Option<DataContextChange> {
        if property != DATA_CONTEXT {
            return None;
        }
        let id = told_by_nested_change(std::iter::once(root).chain(snapshot.iter().map(|change| &*change.node)));
        with_changes(|changes| changes.running += 1);
        Some(DataContextChange { id })
    }

    /// Whether a change that started later dealt with `node`: it heard that value, or a handler
    /// removed it.
    fn is_superseded_for(&self, node: &DependencyObject) -> bool {
        with_changes(|changes| {
            changes.told.get(&std::ptr::from_ref(node).addr()).is_some_and(|&id| id > self.id)
        })
    }

    /// The step after the callouts of `object`. Returns whether the change goes on below it.
    pub(crate) fn notify(&self, object: &DependencyObject, change: &PropertyChange) -> bool {
        let hook = object.class().overrides_chain::<DataContextHook>().next();
        if hook.is_some_and(|hook| (hook.0)(object, &change.new_value)) {
            return false;
        }
        object.notify_observers(CHILD_DATA_CONTEXT, change);
        true
    }
}

impl Drop for DataContextChange {
    fn drop(&mut self) {
        with_changes(|changes| {
            changes.running -= 1;
            if changes.running == 0 {
                changes.told.clear();
            }
        });
    }
}

/// Records that a property store mutation is about to happen.
pub(crate) fn note_mutation() {
    MUTATION_EPOCH.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
}

fn mutation_epoch() -> u64 {
    MUTATION_EPOCH.with(Cell::get)
}

/// Whether `property` is value-inherited (`PROP_FLAG_INHERITS`, XamlOM `IsValueInherited`).
pub fn property_inherits(property: PropertyIndex) -> bool {
    property_info(property).is_some_and(|info| info.flags() & PROP_FLAG_INHERITS != 0)
}

/// The attached property's `target_type` from the model (`0` for non-attached and custom
/// properties, which WinUI does not type-check).
pub(crate) fn property_target_type(property: PropertyIndex) -> u32 {
    match property_info(property) {
        Some(PropRef::Static(info)) => info.target_type,
        _ => 0,
    }
}

/// Whether `property` can be stored on `object`: attached properties check the model's
/// `target_type` (`MetadataAPI::IsAssignableFrom(targetType, type)`); other properties check
/// their declaring type (`GetValueInherited`'s `OfTypeByIndex(targetClassIndex)`).
pub(crate) fn property_applies_to(property: PropertyIndex, object: &DependencyObject) -> bool {
    let Some(info) = property_info(property) else {
        return false;
    };
    if info.flags() & PROP_FLAG_ATTACHED != 0 {
        let target = property_target_type(property);
        target == 0 || is_assignable_from(TypeIndex(target), object.type_index())
    } else {
        declaring_type(property).is_some_and(|owner| is_assignable_from(owner, object.type_index()))
    }
}

/// The property of the same inheritance family on `object` that `property` corresponds to:
/// the same property for same-DP inheritance, the element's own owner-type DP for a text
/// formatting family property (`GetCorrespondingInheritedProperty`).
fn corresponding_property_for(
    property: PropertyIndex,
    object: &DependencyObject,
) -> Option<PropertyIndex> {
    match text_formatting::family_of(property) {
        Some(family) => text_formatting::corresponding_property(family, object),
        None => property_applies_to(property, object).then_some(property),
    }
}

/// Whether `object` sets `property` itself (any base level or an animation), which shadows any
/// ancestor value (`!IsPropertyDefault`, PropertySystem.cpp:2831).
pub(crate) fn has_own_value(object: &DependencyObject, property: PropertyIndex) -> bool {
    object
        .with_existing(property, |entry| entry.base_source().is_some() || entry.modifier.is_some())
        .unwrap_or(false)
}

/// The children the propagation walks visit, via the `ClassVTable::for_each_child` slot the
/// live-tree walks use (`CUIElement::MarkInheritedPropertyDirty`'s children collection).
pub(crate) fn children_of(object: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut children = Vec::new();
    // Resolved through the base chain (`find_for_each_child`): the theme walk and the
    // inherited-property propagation must reach a derived control's template subtree.
    if let Some(hook) = object.class().find_for_each_child() {
        hook(object, &mut |child| children.push(child.clone()));
    }
    children
}

/// The own effective value of `property` on `object`, if `object` sets the property of the
/// same family itself.
fn own_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    let target = corresponding_property_for(property, object)?;
    if has_own_value(object, target) {
        Some(
            object
                .stored_effective(target)
                .unwrap_or_else(|| object.default_value_for(target)),
        )
    } else {
        None
    }
}

/// `GetValueInherited` (PropertySystem.cpp:858-884): walk from `object` up the parent chain to
/// the first object that supports `property`'s family and sets it; `None` when no ancestor
/// does.
pub(crate) fn inherited_walk(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    // A frozen Foreground (`TextFormatting::m_freezeForeground`) stops the walk at its level:
    // the Foreground family does not inherit past a theme root or a RequestedTheme subtree root.
    let is_foreground =
        text_formatting::family_of(property) == Some(text_formatting::TextFamily::Foreground);
    let level = |node: &DependencyObject| {
        own_value(node, property)
            .or_else(|| is_foreground.then(|| text_formatting::frozen_foreground(node)).flatten())
    };
    if let Some(value) = level(object) {
        return Some(value);
    }
    let mut current = object.parent();
    while let Some(node) = current {
        if let Some(value) = level(&node) {
            return Some(value);
        }
        current = node.parent();
    }
    None
}

/// The inherited value of `property` on `object`: the first ancestor's own value, else for a
/// text formatting property the root `TextFormatting` value (`TextFormatting::CreateDefault`,
/// [`text_formatting::root_default`]), else the inherited default
/// (`GetDefaultInheritedPropertyValue`, xcpcore.cpp:1468; for the properties this port models
/// the default equals the property's registered/generated default).
pub fn get_value_inherited(object: &DependencyObject, property: PropertyIndex) -> Value {
    inherited_walk(object, property)
        .or_else(|| text_formatting::root_default(property))
        .unwrap_or_else(|| object.default_value_for(property))
}

/// One descendant whose effective value is compared across a change on an ancestor.
pub(crate) struct DescendantChange {
    pub(crate) node: Strong<DependencyObject>,
    pub(crate) property: PropertyIndex,
    pub(crate) old_value: Value,
    /// The distance from the root of the snapshot. The entries after this one with a greater depth
    /// are below it.
    depth: usize,
}

/// Records the effective value of `property` (or the descendant's corresponding family
/// property) on every descendant of `root` that is not shadowed by a local value, in pre-order.
/// Called before the mutation at `root` so the old values are available for the callouts.
/// `root_value` is `root`'s effective value before the mutation: every recorded descendant
/// inherits it because no ancestor between `root` and it sets the property itself. Carrying
/// the value down makes the walk O(n) even on a 10,000-deep chain (T-02-33).
pub(crate) fn snapshot_descendants(
    root: &DependencyObject,
    property: PropertyIndex,
    root_value: &Value,
) -> Vec<DescendantChange> {
    let mut out = Vec::new();
    // (node, inherited value from the nearest ancestor that sets the property, shadowed, depth)
    let mut stack: Vec<(Strong<DependencyObject>, Value, bool, usize)> = children_of(root)
        .into_iter()
        .rev()
        .map(|child| (child, root_value.clone(), false, 1))
        .collect();
    while let Some((node, inherited, shadowed, depth)) = stack.pop() {
        let children = children_of(&node);
        if shadowed {
            stack.extend(
                children
                    .into_iter()
                    .rev()
                    .map(|child| (child, inherited.clone(), true, depth + 1)),
            );
            continue;
        }
        let Some(target) = corresponding_property_for(property, &node) else {
            stack.extend(
                children
                    .into_iter()
                    .rev()
                    .map(|child| (child, inherited.clone(), false, depth + 1)),
            );
            continue;
        };
        if has_own_value(&node, target) {
            // A locally-set child blocks inheritance of this property for its whole subtree.
            stack.extend(
                children
                    .into_iter()
                    .rev()
                    .map(|child| (child, inherited.clone(), true, depth + 1)),
            );
            continue;
        }
        out.push(DescendantChange {
            node: node.clone(),
            property: target,
            old_value: inherited.clone(),
            depth,
        });
        stack.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (child, inherited.clone(), false, depth + 1)),
        );
    }
    out
}

/// Fires the change callouts of every recorded descendant whose effective value changed, in
/// pre-order, after the ancestor's own callouts have run. No borrow is held across a callback,
/// so a callback may change an ancestor or a descendant (T-02-34); when that happens the
/// remaining descendants re-read their effective value instead of using `new_value`.
/// `data_context` is the change when the property is `DataContext`.
pub(crate) fn propagate_change(
    snapshot: Vec<DescendantChange>,
    new_value: &Value,
    data_context: Option<&DataContextChange>,
) {
    let epoch = mutation_epoch();
    // The depth of an element that handled the change, while the walk is below it.
    let mut handled_at = usize::MAX;
    for change in snapshot {
        if change.depth > handled_at {
            continue;
        }
        handled_at = usize::MAX;
        if data_context.is_some_and(|data_context| data_context.is_superseded_for(&change.node)) {
            continue;
        }
        // A callback earlier in the walk may have set a local value on this node.
        if has_own_value(&change.node, change.property) {
            continue;
        }
        let current = if mutation_epoch() == epoch {
            new_value.clone()
        } else {
            change.node.get_value(change.property)
        };
        if current != change.old_value {
            let depth = change.depth;
            let node = change.node;
            let change = PropertyChange { property: change.property, old_value: change.old_value, new_value: current };
            node.dispatch_change(&change);
            if data_context.is_some_and(|data_context| !data_context.notify(&node, &change)) {
                handled_at = depth;
            }
        }
    }
}

/// The inherited properties that any object on `start`'s ancestor chain sets itself. Only
/// these can change value on a parent change, so the parent-change snapshot is limited to them
/// and a tree with no inherited values pays nothing.
pub(crate) fn inherited_properties_set_on_chain(
    start: Option<&Strong<DependencyObject>>,
) -> Vec<PropertyIndex> {
    let mut out = Vec::new();
    let mut current = start.cloned();
    while let Some(node) = current {
        {
            let store = node.store.borrow();
            for (property, entry) in store.iter() {
                if (entry.base_source().is_some() || entry.modifier.is_some())
                    && property_inherits(*property)
                {
                    out.push(*property);
                }
            }
        }
        current = node.parent();
    }
    out
}

/// Old effective values of a subtree across a parent-link change, limited to `candidates`.
pub(crate) struct ParentChangeSnapshot {
    self_entries: Vec<(PropertyIndex, Value)>,
    descendants: Vec<DescendantChange>,
}

/// The distinct family properties on `object` that `candidates` map to.
fn targets_for(node: &DependencyObject, candidates: &[PropertyIndex]) -> Vec<PropertyIndex> {
    let mut targets: Vec<PropertyIndex> = candidates
        .iter()
        .filter_map(|&property| corresponding_property_for(property, node))
        .collect();
    targets.sort_unstable();
    targets.dedup();
    targets
}

/// Records `root`'s and its descendants' effective values for every candidate inherited
/// property, before the parent link is changed.
pub(crate) fn snapshot_parent_change(
    root: &DependencyObject,
    candidates: &[PropertyIndex],
) -> ParentChangeSnapshot {
    let self_entries = targets_for(root, candidates)
        .into_iter()
        .map(|property| (property, root.get_value(property)))
        .collect();
    let mut descendants = Vec::new();
    let mut stack: Vec<Strong<DependencyObject>> = children_of(root).into_iter().rev().collect();
    while let Some(node) = stack.pop() {
        for property in targets_for(&node, candidates) {
            let old_value = node.get_value(property);
            descendants.push(DescendantChange {
                node: node.clone(),
                property,
                old_value,
                depth: 0,
            });
        }
        let children = children_of(&node);
        stack.extend(children.into_iter().rev());
    }
    ParentChangeSnapshot {
        self_entries,
        descendants,
    }
}

/// Fires the change callouts of `root` and its descendants whose effective inherited value
/// changed because `root`'s parent link moved.
pub(crate) fn apply_parent_change(root: &DependencyObject, snapshot: ParentChangeSnapshot) {
    let descendants = snapshot.descendants.iter().filter(|change| change.property == DATA_CONTEXT);
    let _ = told_by_nested_change(std::iter::once(root).chain(descendants.map(|change| &*change.node)));
    for (property, old_value) in snapshot.self_entries {
        dispatch_parent_change(root, property, old_value);
    }
    for change in snapshot.descendants {
        dispatch_parent_change(&change.node, change.property, change.old_value);
    }
}

fn dispatch_parent_change(node: &DependencyObject, property: PropertyIndex, old_value: Value) {
    let new_value = node.get_value(property);
    if new_value == old_value {
        return;
    }
    let change = PropertyChange { property, old_value, new_value };
    node.dispatch_change(&change);
    if property == DATA_CONTEXT {
        node.notify_observers(CHILD_DATA_CONTEXT, &change);
    }
}
