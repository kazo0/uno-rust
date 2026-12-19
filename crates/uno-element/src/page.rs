//! `Microsoft.UI.Xaml.Controls.Page`: the minimal class vtable that makes `Page` a
//! subclassable base (ABI-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Page_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Page/Page.cs
//! Implements: Microsoft.UI.Xaml.Controls.Page
//!
//! A Page is a `UserControl` (WinUI `Page : UserControl`): it inherits Content handling and the
//! standard namescope from the UserControl vtable. Navigation (`Frame`, `OnNavigatedTo`,
//! `NavigationCacheMode`), `TopAppBar`/`BottomAppBar` and `Background` brush defaults are the
//! Phase 7 Page port; this vtable is what a host subclass chains to.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_PAGE;
use uno_props::{ClassVTable, DependencyObject};

use crate::control::create_control_with;
use crate::namescope::ensure_name_scope;
use crate::user_control::USER_CONTROL_VTABLE;

pub(crate) static PAGE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PAGE),
    base: Some(&USER_CONTROL_VTABLE),
    create: Some(create_page),
    // Read directly (not chained): name the UserControl hooks this class inherits.
    for_each_child: USER_CONTROL_VTABLE.for_each_child,
    drain_class_data: USER_CONTROL_VTABLE.drain_class_data,
    ..ClassVTable::EMPTY
};

/// Allocates a Page-shaped object (a Page or a subclass whose vtable chains here).
pub(crate) fn create_page_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, vtable);
    ensure_name_scope(&object);
    object
}

fn create_page(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_page_with(type_index, &PAGE_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Page`.
pub struct Page;

impl Page {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PAGE_VTABLE
    }

    /// Creates an empty Page.
    pub fn create() -> Strong<DependencyObject> {
        create_page(TypeIndex(TYPE_PAGE))
    }
}
