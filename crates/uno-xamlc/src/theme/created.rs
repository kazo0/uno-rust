//! Controls that uno-element creates in Rust.
//!
//! Theme trimming sees the types that XAML, the Rust type list and other theme units name. It
//! cannot see that a `Flyout` creates a `FlyoutPresenter`, so this table says it. The table
//! describes the framework, not the app: an app author never edits it, and lists only the types
//! that the app's own Rust code creates (`--rust-types`).
//!
//! `tests/created_controls.rs` compares the sites with the source of uno-element, so a control
//! that is created somewhere new fails that test until it has a row here.
use std::collections::BTreeSet;
use uno_meta::{
    metadata_api::{TypeIndex, is_assignable_from},
    tables::*,
};

/// What makes uno-element create the controls of a [`Row`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// An object of this type or of a derived type.
    Type(u32),
    /// A value of this property on any object.
    Property(u32),
}

/// A creation site: the file below `crates/uno-element/src`, the created type, and the number
/// of times the file creates it.
pub type Site = (&'static str, u32, usize);

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub by: &'static [By],
    pub sites: &'static [Site],
}

pub static ROWS: &[Row] = &[Row {
    by: &[By::Type(TYPE_FLYOUT)],
    sites: &[("flyout.rs", TYPE_FLYOUTPRESENTER, 1)],
}];

/// Every type that uno-element creates for `by`, including the types created for those.
pub(super) fn created(by: By) -> BTreeSet<TypeIndex> {
    let mut found = BTreeSet::new();
    let mut pending = vec![by];
    while let Some(by) = pending.pop() {
        let matches = |row: &&Row| {
            row.by.iter().any(|cause| match (*cause, by) {
                (By::Type(base), By::Type(ty)) => {
                    is_assignable_from(TypeIndex(base), TypeIndex(ty))
                }
                (cause, by) => cause == by,
            })
        };
        for &(_, ty, _) in ROWS.iter().filter(matches).flat_map(|row| row.sites) {
            if found.insert(TypeIndex(ty)) {
                pending.push(By::Type(ty));
            }
        }
    }
    found
}
