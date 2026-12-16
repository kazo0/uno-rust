//! Ported upstream test `When_Set_Parent` from uno@2644c82a6f
//! `src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs`.
//!
//! Sets and clears `Parent` on a `DependencyObject`. The Rust parent link is the internal
//! `DependencyObject::set_parent` / `parent` pair (`CDependencyObject::SetParent`), stored
//! weak so a parent owns its children without a cycle.

use uno_props::SolidColorBrush;

#[test]
fn when_set_parent() {
    let child = SolidColorBrush::create();
    let parent = SolidColorBrush::create();

    assert!(child.parent().is_none());
    child.set_parent(Some(&parent));
    let stored = child.parent().expect("parent is set");
    assert!(stored.ptr_eq(&parent));
    child.set_parent(None);
    assert!(child.parent().is_none());
}
