//! `Microsoft.UI.Xaml.ElementStub`: the placeholder that stands in the tree for an element
//! declared with `x:Load="False"` or `x:DeferLoadStrategy="Lazy"` (TMPL-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ElementStub.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ElementStub.crossruntime.cs
//!   winui@14364e6c src/dxaml/xcp/components/deferral/DeferredElementCustomWriter.cpp
//! Implements: Microsoft.UI.Xaml.ElementStub
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs
//!
//! WinUI's parser keeps a deferred element's node stream in a `DeferredElementCustomWriter`
//! record and realizes it on `FindName`. Uno puts an `ElementStub` in the tree instead, and
//! this port follows Uno. The stub holds a content builder, which is a [`TemplateFactory`]:
//! a function pointer plus an optional `Rc` context, never a stored closure.
//!
//! `Materialize` (Uno `SwapViews`) builds the real element and puts it in the stub's place in
//! the parent: the same index of a Panel's `Children`, or the host's single-child content
//! property (`Border.Child`, `ContentControl.Content`, `ContentPresenter.Content`). The stub then
//! leaves the tree and keeps the real element in its class data. `Dematerialize` swaps the
//! stub back. Changing the `Load` dependency property runs one or the other (Uno
//! `OnLoadChanged`). `FrameworkElement::find_name` materializes a stub it finds (Uno
//! `ConvertFromStubToElement`).
//!
//! A stub is never in the tree together with its real element, so a stub has no children.
//! Its measure and arrange still forward to a first child (Uno `MeasureFirstChild` and
//! `ArrangeFirstChild`), so an unmaterialized stub takes no space. Entering the live tree does
//! not materialize a stub (Uno's `EnterImpl` override is empty).
//!
//! A stub inside a template materializes against its templated parent's template namescope.
//! Names go into that namescope, every new member gets the templated parent, and
//! `TemplateBinding`s attach once the element is in the tree, as in `Control::apply_template`.
//!
//! No borrow of the stub's class data is held while the builder runs or the tree changes. The
//! builder is copied out first, and a re-entrant materialize is a no-op (T-06-09).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ELEMENTSTUB_ISMATERIALIZED, PROP_ELEMENTSTUB_LOAD, PROP_FRAMEWORKELEMENT_NAME, TYPE_ELEMENTSTUB,
};
use uno_props::namescope::TemplateNamescope;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_styling::ResourceScope;
use uno_types::{RectF, SizeF};

use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::framework_template::{TemplateContext, TemplateFactory, mark_template_members};
use crate::panel::Panel;
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;

/// Per-stub state (Uno `ElementStub` fields).
#[derive(Default)]
struct ElementStubData {
    /// `ContentBuilder`.
    builder: Option<TemplateFactory>,
    /// `_content`: the real element while materialized.
    content: Option<Strong<DependencyObject>>,
    /// `_isMaterializing`.
    materializing: bool,
}

pub(crate) static ELEMENT_STUB_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTSTUB),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_element_stub),
    on_property_changed: Some(element_stub_property_changed),
    drain_class_data: Some(element_stub_drain_class_data),
    measure_override: Some(element_stub_measure),
    arrange_override: Some(element_stub_arrange),
    on_enter_tree: Some(element_stub_enter_tree),
    ..ClassVTable::EMPTY
};

fn create_element_stub(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ELEMENT_STUB_VTABLE);
    object.set_class_data(ElementStubData::default());
    object
}

fn element_stub_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(Some(content)) = object.class_data_mut::<ElementStubData, _>(|data| data.content.take()) {
        out.push(content);
    }
}

/// Uno `EnterImpl` override: the base enter step would load the stub, which must not happen.
fn element_stub_enter_tree(_element: &Strong<DependencyObject>) {}

/// Uno `MeasureOverride => MeasureFirstChild(availableSize)`.
fn element_stub_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    match crate::live_tree::children_of(element).first() {
        Some(child) => {
            UIElement::measure(child, available);
            UIElement::desired_size(child)
        }
        None => SizeF::default(),
    }
}

/// Uno `ArrangeOverride => ArrangeFirstChild(finalSize)`.
fn element_stub_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    if let Some(child) = crate::live_tree::children_of(element).first() {
        UIElement::arrange(child, final_rect);
    }
    SizeF {
        width: final_rect.width,
        height: final_rect.height,
    }
}

/// Uno `OnLoadChanged`: `Load = true` materializes and `Load = false` dematerializes.
fn element_stub_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ELEMENT_STUB_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
    if change.property != PropertyIndex(PROP_ELEMENTSTUB_LOAD) {
        return;
    }
    let Some(stub) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if change.new_value == Value::Bool(true) {
        ElementStub::materialize(&stub);
    } else {
        ElementStub::dematerialize(&stub);
    }
}

/// Where an element sits in its parent.
enum Slot {
    /// Index in a Panel's `Children`.
    Children(Strong<DependencyObject>, u32),
    /// The single-child content property of its host (`Border.Child`, `ContentControl.Content`,
    /// `UserControl.Content`, `ContentPresenter.Content`, `ScrollViewer.Content`, ...).
    Content(Strong<DependencyObject>, PropertyIndex),
}

/// The `[ContentProperty]` of `object`'s type or its nearest base that declares one.
fn content_property(object: &DependencyObject) -> Option<PropertyIndex> {
    let ty = object.type_index();
    std::iter::once(ty)
        .chain(metadata_api::bases(ty))
        .find_map(|t| uno_meta::tables::content_property(t).map(|name| (t, name)))
        .and_then(|(t, name)| metadata_api::property_by_name(t, name))
}

/// Uno `SwapViews`: `parentElement.GetChildren().IndexOf(oldView)`, generalized to the
/// single-child hosts (06-REVIEW WR-06).
fn slot_of(element: &Strong<DependencyObject>) -> Option<Slot> {
    let parent = element.parent()?;
    if let Some(children) = Panel::children(&parent) {
        let index = UIElementCollection::index_of(&children, &Value::Object(element.clone()));
        return u32::try_from(index).ok().map(|index| Slot::Children(children, index));
    }
    // A templated ContentControl's content is its presenter's visual child: swap it on the
    // control, so the presenter's `TemplateBinding` carries the change, before the presenter.
    let hosts = uno_props::namescope::templated_parent(&parent).into_iter().chain([parent]);
    let value = Value::Object(element.clone());
    for host in hosts {
        if let Some(prop) = content_property(&host)
            && host.get_value(prop) == value
        {
            return Some(Slot::Content(host, prop));
        }
    }
    None
}

/// Puts `element` in `slot`, replacing what was there.
fn fill(slot: Slot, element: &Strong<DependencyObject>) -> bool {
    match slot {
        Slot::Children(children, index) => {
            UIElementCollection::set_at(&children, index, Value::Object(element.clone())).is_ok()
        }
        Slot::Content(host, prop) => host.set_value(prop, Value::Object(element.clone())).is_ok(),
    }
}

/// After a failed placement, gives `name` back to the stub: the built element registered it
/// in place of the stub (in its templated parent's template namescope, or in the nearest
/// ancestor's standard namescope that holds it).
fn restore_name(stub: &Strong<DependencyObject>, templated_parent: Option<&Strong<DependencyObject>>) {
    let Value::Str(name) = stub.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) else {
        return;
    };
    if name.is_empty() {
        return;
    }
    if let Some(owner) = templated_parent {
        let scope = TemplateNamescope::new(owner);
        scope.unregister_name(&name);
        let _ = scope.register_name(&name, stub);
        return;
    }
    let mut current = stub.parent();
    while let Some(owner) = current {
        if uno_props::namescope::unregister_name(&owner, &name) {
            let _ = uno_props::namescope::register_name(&owner, &name, stub);
            return;
        }
        current = owner.parent();
    }
}

/// Entry points for `Microsoft.UI.Xaml.ElementStub`; instances are `Strong<DependencyObject>`.
pub struct ElementStub;

impl ElementStub {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ELEMENT_STUB_VTABLE
    }

    /// `new ElementStub()`: a stub with no content builder.
    pub fn create() -> Strong<DependencyObject> {
        create_element_stub(TypeIndex(TYPE_ELEMENTSTUB))
    }

    /// `new ElementStub(contentBuilder)`.
    pub fn create_with_builder(builder: TemplateFactory) -> Strong<DependencyObject> {
        let stub = Self::create();
        Self::set_content_builder(&stub, builder);
        stub
    }

    /// Whether `object` is an `ElementStub`.
    pub fn is_element_stub(object: &DependencyObject) -> bool {
        object.type_index() == TypeIndex(TYPE_ELEMENTSTUB)
    }

    /// `ContentBuilder = builder`.
    pub fn set_content_builder(stub: &DependencyObject, builder: TemplateFactory) {
        stub.class_data_mut::<ElementStubData, _>(|data| data.builder = Some(builder));
    }

    /// `Load`.
    pub fn load(stub: &DependencyObject) -> bool {
        stub.get_value(PropertyIndex(PROP_ELEMENTSTUB_LOAD)) == Value::Bool(true)
    }

    /// `Load = value`: materializes or dematerializes on change.
    pub fn set_load(stub: &DependencyObject, value: bool) {
        let _ = stub.set_value(PropertyIndex(PROP_ELEMENTSTUB_LOAD), Value::Bool(value));
    }

    /// `IsMaterialized`: the real element is in the tree in the stub's place.
    pub fn is_materialized(stub: &DependencyObject) -> bool {
        stub.get_value(PropertyIndex(PROP_ELEMENTSTUB_ISMATERIALIZED)) == Value::Bool(true)
    }

    /// The real element while materialized.
    pub fn content(stub: &DependencyObject) -> Option<Strong<DependencyObject>> {
        stub.class_data::<ElementStubData, _>(|data| data.content.clone()).flatten()
    }

    /// `Materialize()` (Uno `MaterializeInner`): builds the real element and puts it in the
    /// stub's place. Does nothing when already materialized, while materializing, without a
    /// builder, or when the stub has no parent slot. Returns the real element when
    /// materialized.
    pub fn materialize(stub: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
        if let Some(content) = Self::content(stub) {
            return Some(content);
        }
        let slot = slot_of(stub)?;
        let builder = stub
            .class_data_mut::<ElementStubData, _>(|data| {
                if data.materializing {
                    return None;
                }
                let builder = data.builder.clone()?;
                data.materializing = true;
                Some(builder)
            })
            .flatten()?;

        let templated_parent = uno_props::namescope::templated_parent(stub);
        let mut cx = TemplateContext::new(
            templated_parent.as_ref(),
            ResourceScope::default(),
            builder.ctx.clone(),
        );
        let content = (builder.instantiate)(&mut cx);
        if let Some(owner) = &templated_parent {
            mark_template_members(&content, owner);
        }
        let placed = fill(slot, &content);
        if placed && let Some(owner) = &templated_parent {
            for binding in std::mem::take(&mut cx.bindings) {
                binding.attach(owner);
            }
        }
        stub.class_data_mut::<ElementStubData, _>(|data| {
            data.materializing = false;
            if placed {
                data.content = Some(content.clone());
            }
        });
        if !placed {
            restore_name(stub, templated_parent.as_ref());
            return None;
        }
        let _ = stub.set_value_internal(PropertyIndex(PROP_ELEMENTSTUB_ISMATERIALIZED), Value::Bool(true));
        Some(content)
    }

    /// Uno `Dematerialize`: puts the stub back in the real element's place.
    pub fn dematerialize(stub: &Strong<DependencyObject>) {
        let Some(content) = Self::content(stub) else {
            return;
        };
        if !slot_of(&content).is_some_and(|slot| fill(slot, stub)) {
            return;
        }
        stub.class_data_mut::<ElementStubData, _>(|data| data.content = None);
        let _ = stub.set_value_internal(PropertyIndex(PROP_ELEMENTSTUB_ISMATERIALIZED), Value::Bool(false));
    }
}
