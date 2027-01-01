//! Port of: uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/DirectManipulationCollection.cs
//!
//! The per-root list of active direct manipulations (Uno's `DirectManipulationCollection`): a
//! contact can be shared and handed off between registered handlers, and a new manipulation
//! force-completes inertial ones sharing a handler so old inertial deltas do not fight the new
//! manipulation's direction.

use uno_host::input_event::InputEvent;

use super::{DirectManipulation, DmHandlerId};

/// Uno's `DirectManipulationCollection`: the direct manipulations that stole a pointer.
#[derive(Default)]
pub(crate) struct DirectManipulationCollection {
    instances: Vec<DirectManipulation>,
    /// The ids of fingers that no manipulation and no element hears of, until they lift.
    pub(crate) ignored: Vec<u32>,
}

impl DirectManipulationCollection {
    /// Removes completed manipulations (`Scavenge`).
    pub(crate) fn scavenge(&mut self) {
        self.instances.retain(|manip| !manip.is_completed());
    }

    /// The manipulation tracking `pointer_id`, if any (`Get(PointerIdentifier)`).
    pub(crate) fn get(&self, pointer_id: u32) -> Option<&DirectManipulation> {
        self.instances
            .iter()
            .find(|manip| manip.is_tracking(pointer_id))
    }

    /// The manipulations by touch that run with `handler` as their innermost one.
    pub(crate) fn held_by(&self, handler: DmHandlerId) -> impl Iterator<Item = &DirectManipulation> {
        self.instances.iter().filter(move |manip| manip.is_held_by(handler))
    }

    /// The manipulation with internal key `key`, if any.
    pub(crate) fn get_by_key(&self, key: usize) -> Option<&DirectManipulation> {
        self.instances.iter().find(|manip| manip.key() == key)
    }

    /// Removes and returns the manipulation with internal key `key`.
    pub(crate) fn take(&mut self, key: usize) -> Option<DirectManipulation> {
        let index = self.instances.iter().position(|manip| manip.key() == key)?;
        Some(self.instances.remove(index))
    }

    /// Adds `manipulation` (`Add`).
    pub(crate) fn add(&mut self, manipulation: DirectManipulation) {
        self.instances.push(manipulation);
    }

    /// `CompleteInertialForHandler`: removes every inertial manipulation that shares `handler`
    /// and returns them so the caller can force-complete them outside the state borrow.
    pub(crate) fn complete_inertial_for_handler(
        &mut self,
        handler: DmHandlerId,
    ) -> Vec<DirectManipulation> {
        let mut removed = Vec::new();
        let mut index = 0;
        while index < self.instances.len() {
            if self.instances[index].is_inertial()
                && self.instances[index].has_handler(handler)
            {
                removed.push(self.instances.remove(index));
            } else {
                index += 1;
            }
        }
        removed
    }

    /// The manipulations, without the one whose handlers run right now.
    pub(crate) fn instances(&self) -> impl Iterator<Item = &DirectManipulation> {
        self.instances.iter()
    }

    /// The fingers that are down, each as its last event.
    pub(crate) fn contacts(&self) -> impl Iterator<Item = &InputEvent<'static>> {
        self.instances.iter().flat_map(|manip| &manip.contacts).map(|contact| &contact.last)
    }

    pub(crate) fn instances_mut(&mut self) -> impl Iterator<Item = &mut DirectManipulation> {
        self.instances.iter_mut()
    }

}
