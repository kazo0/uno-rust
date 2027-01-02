//! `Microsoft.UI.Xaml.DataTemplate`: a recipe realised outside any control (TMPL-05 objects).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DataTemplate_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DataTemplate.cs
//! Implements: Microsoft.UI.Xaml.DataTemplate
//!
//! A `DataTemplate` holds the same [`TemplateFactory`] recipe as a `ControlTemplate`.
//! `LoadContent` (`DataTemplate::LoadContentImpl` -> `CDataTemplate_LoadContent`) runs it with
//! no templated parent: the names it registers go into a fresh namescope owned by the returned
//! root, and a `TemplateBinding` inside it has nothing to bind to (strict mode records
//! `TemplateBindingUnresolved`). Plan 04-13 realises item content through this entry point.
//!
//! `DataTemplate` is an `IElementFactory` (`DataTemplate::GetElementImpl` /
//! `RecycleElementImpl`, DataTemplate_Partial.cpp:41-150): recycled elements go into a pool
//! the template owns, with the parent they were recycled under held weakly. `GetElement`
//! prefers an element whose parent is the asking parent or none, else the last one (removed
//! from its old panel), else loads new content, and records the template as the element's
//! selected template (`VirtualizationInformation::SetSelectedTemplate`), which
//! `DataTemplateSelector::RecycleElement` reads. WinUI keeps the pool on the template and the
//! selected template on the element; the port keeps both in side tables here, keyed weakly
//! (dead keys are dropped on the next write). The selected template is held weakly: the pool
//! holds the element, so a strong back-reference would keep both alive (T-07-12).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DATATEMPLATE;
use uno_props::{ClassVTable, DependencyObject};

use crate::repeater::recycle_pool::remove_from_panel;
use uno_styling::ResourceScope;

use crate::framework_template::{
    FRAMEWORK_TEMPLATE_VTABLE, FrameworkTemplate, TemplateFactory, create_template, instantiate,
};

pub(crate) static DATA_TEMPLATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATE),
    base: Some(&FRAMEWORK_TEMPLATE_VTABLE),
    create: Some(create_data_template),
    ..ClassVTable::EMPTY
};

fn create_data_template(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_template(type_index, &DATA_TEMPLATE_VTABLE)
}

/// One recycled element (`m_elements` / `m_parents`).
struct Pooled {
    element: Strong<DependencyObject>,
    parent: Option<Weak<DependencyObject>>,
}

/// A weak key and its address (unique while the `Weak` keeps the allocation).
struct Key {
    addr: usize,
    weak: Weak<DependencyObject>,
}

impl Key {
    fn new(object: &DependencyObject) -> Self {
        Key {
            addr: addr(object),
            weak: Weak::from_ref(object),
        }
    }

    fn is(&self, object: &DependencyObject) -> bool {
        self.addr == addr(object)
    }

    fn is_dead(&self) -> bool {
        self.weak.upgrade().is_none()
    }
}

fn addr(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object).addr()
}

type PoolTable = Vec<(Key, Vec<Pooled>)>;
type SelectedTable = Vec<(Key, Weak<DependencyObject>)>;

thread_local! {
    // ponytail: linear scans; key by address in a map if apps hold thousands of templates.
    // Never dropped at thread exit: a pooled element can carry bindings whose drop touches the
    // binding engine's thread-locals, already destroyed by the time TLS destructors run
    // (the 07-34 teardown-order bug, 07-30). Entries are pruned and dropped on every access.
    static POOLS: std::mem::ManuallyDrop<RefCell<PoolTable>> =
        const { std::mem::ManuallyDrop::new(RefCell::new(Vec::new())) };
    static SELECTED: std::mem::ManuallyDrop<RefCell<SelectedTable>> =
        const { std::mem::ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Empties the pool of every template, for an app that ends: a template can live on with its theme.
pub(crate) fn clear_pools() {
    drop(POOLS.with(|pools| pools.take()));
}

/// `VirtualizationInformation::SetSelectedTemplate`.
fn set_selected_template(element: &DependencyObject, template: &DependencyObject) {
    let dropped: Vec<_> = SELECTED.with(|table| {
        let mut table = table.borrow_mut();
        let (dropped, kept) = std::mem::take(&mut *table)
            .into_iter()
            .partition(|(key, _)| key.is(element) || key.is_dead());
        *table = kept;
        table.push((Key::new(element), Weak::from_ref(template)));
        dropped
    });
    drop::<Vec<(Key, Weak<DependencyObject>)>>(dropped);
}

/// `VirtualizationInformation::GetSelectedTemplate`.
pub(crate) fn selected_template(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    SELECTED.with(|table| {
        table
            .borrow()
            .iter()
            .find(|(key, _)| key.is(element))
            .and_then(|(_, template)| template.upgrade())
    })
}

/// Entry points for `Microsoft.UI.Xaml.DataTemplate`; instances are `Strong<DependencyObject>`.
pub struct DataTemplate;

impl DataTemplate {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DATA_TEMPLATE_VTABLE
    }

    /// A data template with `factory` as its recipe.
    pub fn create(factory: TemplateFactory) -> Strong<DependencyObject> {
        let template = create_data_template(TypeIndex(TYPE_DATATEMPLATE));
        FrameworkTemplate::set_factory(&template, factory);
        template
    }

    /// A data template whose members resolve resources in its definition `scope` first.
    pub fn create_with_scope(factory: TemplateFactory, scope: ResourceScope) -> Strong<DependencyObject> {
        let template = Self::create(factory);
        FrameworkTemplate::set_resource_scope(&template, scope);
        template
    }

    /// Whether `object` is a `DataTemplate`.
    pub fn is_data_template(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &DATA_TEMPLATE_VTABLE)
    }

    /// `DataTemplate.LoadContent()`: a new instance of the template's tree, or `None` when the
    /// template has no recipe. Each call builds a fresh tree with its own namescope.
    pub fn load_content(template: &DependencyObject) -> Option<Strong<DependencyObject>> {
        instantiate(template, None).map(|instance| instance.root)
    }

    /// `IElementFactory.GetElement(args)` (`DataTemplate::GetElementImpl`,
    /// DataTemplate_Partial.cpp:41-119): a recycled element (same parent or none preferred),
    /// else new content. `None` when the template has no recipe.
    pub fn get_element(
        template: &DependencyObject,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Option<Strong<DependencyObject>> {
        let candidate = POOLS.with(|pools| {
            let mut pools = pools.borrow_mut();
            let (_, elements) = pools.iter_mut().find(|(key, _)| key.is(template))?;
            if elements.is_empty() {
                return None;
            }
            // Prefer an element from the same owner or with no owner so that we don't incur
            // the enter/leave cost during recycling; else reparent the last one.
            let index = elements
                .iter()
                .position(|pooled| match pooled.parent.as_ref().and_then(Weak::upgrade) {
                    None => true,
                    Some(candidate_parent) => parent.is_some_and(|parent| parent.ptr_eq(&candidate_parent)),
                })
                .unwrap_or(elements.len() - 1);
            Some(elements.remove(index))
        });
        let element = match candidate {
            Some(pooled) => {
                if let Some(candidate_parent) = pooled.parent.as_ref().and_then(Weak::upgrade)
                    && !parent.is_some_and(|parent| parent.ptr_eq(&candidate_parent))
                {
                    // Remove the candidate from its old parent.
                    remove_from_panel(&candidate_parent, &pooled.element);
                }
                pooled.element
            }
            // Nothing in the pool: create one.
            None => Self::load_content(template)?,
        };
        set_selected_template(&element, template);
        Some(element)
    }

    /// `IElementFactory.RecycleElement(args)` (`DataTemplate::RecycleElementImpl`,
    /// DataTemplate_Partial.cpp:121-150): `element` joins the template's pool, remembering
    /// `parent`.
    pub fn recycle_element(
        template: &DependencyObject,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) {
        let pooled = Pooled {
            element: element.clone(),
            parent: parent.map(|parent| parent.downgrade()),
        };
        let dropped: Vec<(Key, Vec<Pooled>)> = POOLS.with(|pools| {
            let mut pools = pools.borrow_mut();
            let (dropped, mut kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *pools)
                .into_iter()
                .partition(|(key, _)| key.is_dead());
            match kept.iter_mut().find(|(key, _)| key.is(template)) {
                Some((_, elements)) => elements.push(pooled),
                None => kept.push((Key::new(template), vec![pooled])),
            }
            *pools = kept;
            dropped
        });
        // Released after the table borrow ends: dropping elements may run app code.
        drop(dropped);
    }
}
