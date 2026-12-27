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
    metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, property_info},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    object_writer::{MemberNode, ObjectNode, ValueNode},
    type_registry,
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

pub static ROWS: &[Row] = &[
    Row {
        by: &[By::Type(TYPE_FLYOUT)],
        sites: &[
            ("flyout.rs", TYPE_FLYOUTPRESENTER, 1),
            ("flyout_base.rs", TYPE_FLYOUTPRESENTER, 1),
        ],
    },
    // TextCommandBarFlyout derives from CommandBarFlyout and has an entry of its own in the
    // presenter table of flyout_base.rs.
    Row {
        by: &[By::Type(TYPE_COMMANDBARFLYOUT)],
        sites: &[
            (
                "text_editing/command_bar_flyout.rs",
                TYPE_FLYOUTPRESENTER,
                1,
            ),
            ("flyout_base.rs", TYPE_FLYOUTPRESENTER, 2),
        ],
    },
    Row {
        by: &[By::Type(TYPE_TEXTCOMMANDBARFLYOUT)],
        sites: &[
            (
                "text_editing/text_command_bar_flyout.rs",
                TYPE_COMMANDBAROVERFLOWPRESENTER,
                1,
            ),
            (
                "text_editing/text_command_bar_flyout.rs",
                TYPE_APPBARBUTTON,
                1,
            ),
        ],
    },
    // The default ContextFlyout and SelectionFlyout.
    Row {
        by: &[By::Type(TYPE_TEXTBOX), By::Type(TYPE_PASSWORDBOX)],
        sites: &[
            ("text_editing/text_box.rs", TYPE_TEXTCOMMANDBARFLYOUT, 1),
            ("text_editing/password_box.rs", TYPE_TEXTCOMMANDBARFLYOUT, 1),
            (
                "text_editing/text_command_bar_flyout.rs",
                TYPE_TEXTCOMMANDBARFLYOUT,
                1,
            ),
        ],
    },
    // A TextBlock shows these flyouts only while its text can be selected.
    Row {
        by: &[By::Property(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED)],
        sites: &[("text_block.rs", TYPE_TEXTCOMMANDBARFLYOUT, 1)],
    },
    Row {
        by: &[By::Type(TYPE_MENUFLYOUT)],
        sites: &[
            ("menu_flyout.rs", TYPE_MENUFLYOUTPRESENTER, 1),
            ("flyout_base.rs", TYPE_MENUFLYOUTPRESENTER, 1),
        ],
    },
    Row {
        by: &[By::Type(TYPE_MENUFLYOUTSUBITEM)],
        sites: &[("menu_flyout_sub_item.rs", TYPE_MENUFLYOUTPRESENTER, 1)],
    },
    Row {
        by: &[By::Property(PROP_TOOLTIPSERVICE_TOOLTIP)],
        sites: &[("tool_tip_service.rs", TYPE_TOOLTIP, 4)],
    },
    // `update_tool_tip`: "<label> (<accelerator>)", but nothing for a label alone. The text of a
    // KeyboardAccelerator is not ported; once it is, KeyboardAccelerators belongs here too.
    Row {
        by: &[
            By::Property(PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE),
            By::Property(PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE),
        ],
        sites: &[("commands/app_bar_button_helpers.rs", TYPE_TOOLTIP, 1)],
    },
    Row {
        by: &[By::Type(TYPE_SLIDER)],
        sites: &[("range/slider.rs", TYPE_TOOLTIP, 2)],
    },
    Row {
        by: &[By::Type(TYPE_INFOBAR)],
        sites: &[("layout_controls/info_bar.rs", TYPE_TOOLTIP, 2)],
    },
    // The settings item and the items made from data, the overflow menu of the top pane, and the
    // tooltips of the buttons and of the settings item.
    Row {
        by: &[By::Type(TYPE_NAVIGATIONVIEW)],
        sites: &[
            ("navigation/navigation_view.rs", TYPE_TOOLTIP, 3),
            ("navigation/navigation_view.rs", TYPE_NAVIGATIONVIEWITEM, 2),
            ("navigation/navigation_view.rs", TYPE_MENUFLYOUT, 1),
            ("navigation/navigation_view.rs", TYPE_MENUFLYOUTITEM, 1),
        ],
    },
    Row {
        by: &[By::Type(TYPE_NAVIGATIONVIEWITEM)],
        sites: &[("navigation/navigation_view_item.rs", TYPE_TOOLTIP, 2)],
    },
    Row {
        by: &[By::Type(TYPE_COMMANDBAR)],
        sites: &[("commands/command_bar.rs", TYPE_APPBARSEPARATOR, 1)],
    },
    // Item containers.
    Row {
        by: &[By::Type(TYPE_COMBOBOX)],
        sites: &[("dropdowns/combo_box.rs", TYPE_COMBOBOXITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_AUTOSUGGESTBOX)],
        sites: &[("dropdowns/auto_suggest_box.rs", TYPE_LISTVIEWITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_FLIPVIEW)],
        sites: &[("selectors/flip_view.rs", TYPE_FLIPVIEWITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_LISTBOX)],
        sites: &[("selectors/list_box.rs", TYPE_LISTBOXITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_TABVIEWLISTVIEW)],
        sites: &[("tabs/tab_view_list_view.rs", TYPE_TABVIEWITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_LISTVIEW)],
        sites: &[("selectors/list_view_base.rs", TYPE_LISTVIEWITEM, 1)],
    },
    Row {
        by: &[By::Type(TYPE_GRIDVIEW)],
        sites: &[("selectors/list_view_base.rs", TYPE_GRIDVIEWITEM, 1)],
    },
    // Their built-in template. The header items need no unit: they have a template in Rust.
    Row {
        by: &[By::Type(TYPE_LISTVIEW), By::Type(TYPE_GRIDVIEW)],
        sites: &[
            ("selectors/list_view_base.rs", TYPE_SCROLLVIEWER, 1),
            ("selectors/list_view_base.rs", TYPE_LISTVIEWHEADERITEM, 1),
            ("selectors/list_view_base.rs", TYPE_GRIDVIEWHEADERITEM, 1),
            (
                "virtualization/modern_collection_base_panel.rs",
                TYPE_LISTVIEWHEADERITEM,
                1,
            ),
            (
                "virtualization/modern_collection_base_panel.rs",
                TYPE_GRIDVIEWHEADERITEM,
                1,
            ),
        ],
    },
    // The IME sample. A ContentControl needs no unit, and no XAML type creates this one.
    Row {
        by: &[],
        sites: &[("sample_edit.rs", TYPE_CONTENTCONTROL, 1)],
    },
];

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

/// Every type that uno-element creates for the properties that `node` sets, as an attribute, a
/// property element or a setter, or that a .resw file can set through its `x:Uid`.
pub(super) fn created_by_properties(
    node: &ObjectNode,
    schema: &SchemaContext,
) -> BTreeSet<TypeIndex> {
    let mut found = BTreeSet::new();
    // The compiler does not read the .resw files, so any `x:Uid` on an element may bring a
    // ToolTipService.ToolTip. An app that localizes no tooltip pays for one unit too many, about
    // 6.5 KB (baseline/theme-size-09.json). The other property of ROWS that every TextBlock has,
    // IsTextSelectionEnabled, needs no rule: the Common unit always links its flyout.
    if node.directive(DirectiveKind::Uid).is_some()
        && node
            .ty
            .is_some_and(|ty| is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty))
    {
        found.extend(created(By::Property(PROP_TOOLTIPSERVICE_TOOLTIP)));
    }
    for member in &node.members {
        let (prop, value) = match member.prop {
            Some(PropertyIndex(
                PROP_SETTER_PROPERTY | PROP_SETTER_TARGET | PROP_STORYBOARD_TARGETPROPERTY,
            )) => (
                literal(member).and_then(|path| named_property(path, schema)),
                node.members
                    .iter()
                    .find(|m| m.prop == Some(PropertyIndex(PROP_SETTER_VALUE))),
            ),
            prop => (prop, Some(member)),
        };
        // A flag that is off creates nothing. Any other value, a binding included, may.
        let off = prop
            .and_then(property_info)
            .is_some_and(|info| info.value_kind() == VALUE_KIND_BOOL)
            && value
                .and_then(literal)
                .is_some_and(|text| text.trim().eq_ignore_ascii_case("false"));
        if let Some(prop) = prop
            && !off
        {
            found.extend(created(By::Property(prop.0)));
        }
    }
    found
}

fn literal(member: &MemberNode) -> Option<&str> {
    match member.values.as_slice() {
        [ValueNode::Attribute(text, _) | ValueNode::Text(text, _)] => Some(text),
        _ => None,
    }
}

/// The property of [`ROWS`] that a setter path names: `Property`, `Owner.Property`,
/// `(Owner.Property)`, `element.Property` or `element.(Owner.Property)`.
fn named_property(path: &str, schema: &SchemaContext) -> Option<PropertyIndex> {
    let path = path.trim();
    let path = path
        .rsplit_once('(')
        .map_or(path, |(_, tail)| tail.trim_end_matches(')'));
    let (owner, name) = path
        .rsplit_once('.')
        .map_or((None, path), |(owner, name)| (Some(owner), name));
    if let Some(prop) = owner
        .and_then(|owner| schema.resolve_type_name(owner))
        .and_then(|ty| type_registry::resolve_property(ty, name))
    {
        return Some(prop);
    }
    // The owner is an element or the target type of a style, neither of which is known here.
    // Matching the name alone can only select a unit too many.
    ROWS.iter()
        .flat_map(|row| row.by)
        .filter_map(|by| match by {
            By::Property(prop) => property_info(PropertyIndex(*prop)),
            By::Type(_) => None,
        })
        .find(|info| info.name() == name)
        .map(|info| info.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(element: &str) -> BTreeSet<TypeIndex> {
        fn walk(node: &ObjectNode, schema: &SchemaContext, found: &mut BTreeSet<TypeIndex>) {
            found.extend(created_by_properties(node, schema));
            for value in node.members.iter().flat_map(|member| &member.values) {
                if let ValueNode::Object(child) = value {
                    walk(child, schema, found);
                }
            }
        }
        let text = format!(
            r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">{element}</StackPanel>"#
        );
        let options = crate::front_end::theme_options(Default::default());
        let folded = crate::front_end::load_ir(&text, "Test.xaml", &options).unwrap();
        let schema = SchemaContext::new(&folded.doc, None, true);
        let mut found = BTreeSet::new();
        walk(&folded.roots[0], &schema, &mut found);
        found
    }

    // The always-linked Common unit contains a TextCommandBarFlyout, so the unit lists cannot
    // show whether a TextBlock selected its flyout.
    #[test]
    fn a_text_block_creates_flyouts_only_when_its_text_can_be_selected() {
        let flyout = created(By::Property(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED));
        for ty in [
            TYPE_TEXTCOMMANDBARFLYOUT,
            TYPE_FLYOUTPRESENTER,
            TYPE_COMMANDBAROVERFLOWPRESENTER,
            TYPE_APPBARBUTTON,
        ] {
            assert!(flyout.contains(&TypeIndex(ty)));
        }
        for on in [
            r#"<TextBlock IsTextSelectionEnabled="True"/>"#,
            r#"<TextBlock IsTextSelectionEnabled="{Binding CanSelect}"/>"#,
            "<TextBlock><TextBlock.IsTextSelectionEnabled>True</TextBlock.IsTextSelectionEnabled></TextBlock>",
            r#"<Setter Property="IsTextSelectionEnabled" Value="True"/>"#,
            r#"<Setter Property="TextBlock.IsTextSelectionEnabled" Value="{Binding X}"/>"#,
            r#"<Setter Property="IsTextSelectionEnabled"><Setter.Value>True</Setter.Value></Setter>"#,
            r#"<Setter Target="Block.IsTextSelectionEnabled" Value="True"/>"#,
        ] {
            assert_eq!(types(on), flyout, "{on}");
        }
        for off in [
            "<TextBlock/>",
            r#"<TextBlock IsTextSelectionEnabled="False"/>"#,
            r#"<TextBlock IsTextSelectionEnabled="false"/>"#,
            "<TextBlock><TextBlock.IsTextSelectionEnabled>False</TextBlock.IsTextSelectionEnabled></TextBlock>",
            r#"<Setter Property="IsTextSelectionEnabled" Value="False"/>"#,
            r#"<Setter Property="Text" Value="True"/>"#,
        ] {
            assert!(types(off).is_empty(), "{off}");
        }
    }
}
