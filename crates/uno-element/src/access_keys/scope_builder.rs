//! Builds a scope from the tree (`AKScopeBuilder`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/ScopeBuilder.h
//!
//! `ConstructScope` gathers the scope owner's access-key elements (`FindElementsForAK`),
//! parses each `AccessKey` with `AKParser::TryParseAccessKey`, drops the ones that do not parse
//! and returns `None` when nothing remains: a scope cannot exist without at least one owner
//! (ScopeBuilder.h:14-68).

use std::rc::Rc;

use uno_base::Strong;
use uno_props::DependencyObject;

use super::access_key::AccessKey;
use super::parser::try_parse_access_key;
use super::scope::Scope;
use super::tree_analyzer;
use crate::content_root::ContentRootState;

/// `AKScopeBuilder::ConstructScope` (ScopeBuilder.h:32-68).
pub(crate) fn construct_scope(
    root_state: &Rc<ContentRootState>,
    parent_element_for_new_scope: Option<&Strong<DependencyObject>>,
) -> Option<Scope> {
    let elements_for_new_scope =
        tree_analyzer::find_elements_for_ak(root_state, parent_element_for_new_scope, false);
    if elements_for_new_scope.is_empty() {
        return None;
    }

    let mut scope_init_list = Vec::with_capacity(elements_for_new_scope.len());
    for element in elements_for_new_scope {
        let access_string = tree_analyzer::get_access_key(&element);
        let mut access_key = AccessKey::default();
        // Only elements whose AccessKey parses join the scope; an invalid key is skipped.
        if try_parse_access_key(&access_string, &mut access_key) {
            scope_init_list.push((element, access_key));
        }
    }

    if scope_init_list.is_empty() {
        return None;
    }

    Some(Scope::new(parent_element_for_new_scope, scope_init_list))
}
