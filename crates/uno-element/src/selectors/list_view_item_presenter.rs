//! `Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter`: the template root of the
//! Fluent `ListViewItem` and `GridViewItem` styles (CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItemPresenter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewItemPresenter.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter
//!
//! The presenter is a `ContentPresenter` subclass: it hosts the item's content (its inherited
//! `Content`/`ContentTemplate`/`ContentMargin`) and stores the chrome brushes and metrics the
//! Fluent templates set. The selection backplate/checkmark/indicator chrome is not painted yet:
//! the list items report selection through `SelectorItem.IsSelected` and their template visual
//! states (`tracking/deviations/08-07-list-view-item-presenter-chrome.md`). It exists here so
//! the real Fluent `ListViewItem`/`GridViewItem` templates load and apply.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWITEMPRESENTER;
use uno_props::{ClassVTable, DependencyObject};

use crate::content_presenter::{
    CONTENT_PRESENTER_VTABLE, content_presenter_drain_class_data, content_presenter_for_each_child,
    content_presenter_validate_set, create_content_presenter_with as create_presenter_with,
};

pub(crate) static LIST_VIEW_ITEM_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWITEMPRESENTER),
    base: Some(&CONTENT_PRESENTER_VTABLE),
    create: Some(create_list_view_item_presenter),
    validate_set: Some(content_presenter_validate_set),
    drain_class_data: Some(content_presenter_drain_class_data),
    for_each_child: Some(content_presenter_for_each_child),
    ..ClassVTable::EMPTY
};

fn create_list_view_item_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_presenter_with(type_index, &LIST_VIEW_ITEM_PRESENTER_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter`; instances
/// are `Strong<DependencyObject>`.
pub struct ListViewItemPresenter;

impl ListViewItemPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_ITEM_PRESENTER_VTABLE
    }

    /// Creates an empty presenter.
    pub fn create() -> Strong<DependencyObject> {
        create_list_view_item_presenter(TypeIndex(TYPE_LISTVIEWITEMPRESENTER))
    }
}
