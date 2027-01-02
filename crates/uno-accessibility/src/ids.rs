use std::collections::HashMap;
use accesskit::NodeId;
use uno_base::Weak;
use uno_props::DependencyObject;

use crate::Element;

/// The weak reference reserves the address even after the element dies.
#[derive(Clone)]
pub(crate) struct Key(Weak<DependencyObject>);

impl Key {
    pub(crate) fn new(owner: &Element) -> Self {
        Self(owner.downgrade())
    }
}

pub(crate) fn still_means(key: &Key, owner: &Element) -> bool {
    key.0.upgrade().is_some_and(|expected| expected.ptr_eq(owner))
}

#[derive(Default)]
pub(crate) struct Ids {
    last: u64,
    by_owner: HashMap<usize, (Key, NodeId)>,
}

impl Ids {
    pub(crate) fn id_of(&mut self, key: Key) -> NodeId {
        let owner = key.0.upgrade().expect("owner held by walk");
        let address = std::ptr::from_ref(&*owner).addr();
        self.by_owner.entry(address).or_insert_with(|| {
            self.last = self.last.max(1) + 1;
            (key, NodeId(self.last))
        }).1
    }

    pub(crate) fn lookup(&self, owner: &Element) -> Option<NodeId> {
        self.by_owner.get(&std::ptr::from_ref(&**owner).addr()).map(|(_, id)| *id)
    }

    pub(crate) fn collect(&mut self) {
        self.by_owner.retain(|_, (key, _)| key.0.upgrade().is_some());
    }
}
