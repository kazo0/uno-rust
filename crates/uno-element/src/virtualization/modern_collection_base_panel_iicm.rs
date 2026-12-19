//! `ModernCollectionBasePanel`'s `IItemContainerMapping`: the item/container/index lookups an
//! `ItemsControl` forwards to its virtualizing items host (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_IICM_Partial.cpp
//!
//! Ported in 07-27: `ItemFromContainerImpl` (`:36-42`), `ContainerFromItemImpl` (`:44-50`),
//! `IndexFromContainerImpl` (`:52-58`) and `ContainerFromIndexImpl` (`:60-66`), each a call into
//! the container manager's `Interface_*` lookups
//! (`modern_collection_base_panel_container_mapper.rs`). `GetItemContainerMappingImpl` and
//! `GetGroupHeaderMappingImpl` (`:11-34`) return the panel itself, which these functions are;
//! `GroupHeaderContainerFromItemContainerImpl` and the `IGroupHeaderMapping` four (`:68-79`)
//! land with grouping in 08-04.

use uno_base::Strong;
use uno_props::{DependencyObject, Value};

use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, with_state};
use crate::virtualization::modern_collection_base_panel_container_mapper::{self as container_mapper, ElementType};

impl ModernCollectionBasePanel {
    /// `ItemFromContainerImpl` (`:36-42`): the item linked to a container the panel manages, or
    /// `Null`.
    pub fn item_from_container(panel: &DependencyObject, container: &DependencyObject) -> Value {
        container_mapper::interface_data_item_from_element(panel, container)
    }

    /// `ContainerFromItemImpl` (`:44-50`): the realized (valid, pinned or focused) container
    /// linked to `item`.
    pub fn container_from_item(panel: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
        container_mapper::interface_element_from_data_item(panel, ElementType::ItemContainer, item)
    }

    /// `IndexFromContainerImpl` (`:52-58`, `Interface_IndexFromElement` for item containers): the
    /// item index of a valid or pinned container, -1 for any other element.
    pub fn index_from_container(panel: &DependencyObject, container: &DependencyObject) -> i32 {
        with_state(panel, |state| state.container_manager.index_from_element(ElementType::ItemContainer, container))
            .unwrap_or(-1)
    }

    /// `ContainerFromIndexImpl` (`:60-66`): the realized container for `index`, valid or pinned.
    pub fn container_from_index(panel: &DependencyObject, index: i32) -> Option<Strong<DependencyObject>> {
        container_mapper::container_from_index(panel, index)
    }
}
