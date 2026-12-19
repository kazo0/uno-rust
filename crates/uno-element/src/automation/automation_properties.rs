//! `Microsoft.UI.Xaml.Automation.AutomationProperties`: the automation attached properties
//! (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutomationProperties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/AutomationProperties.cs
//! Implements: Microsoft.UI.Xaml.Automation.AutomationProperties
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPropertiesDefaults.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_AutomaticProperties.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_AutomationProperties.cs
//!
//! `get_<name>`/`set_<name>` pairs over the generated `PROP_AUTOMATIONPROPERTIES_*` indices with
//! the WinUI defaults from the API model (`AccessibilityView` Content, `IsDataValidForForm`
//! true, `Level`/`PositionInSet`/`SizeOfSet` -1, strings empty). The five collection-valued
//! properties are read-only: their getter creates the collection on first use and stores it on
//! the element, as `GetDescribedByStatic` and its siblings do (AutomationProperties.cpp:358-383,
//! 666-690). WinUI stores a non-owning `TrackerCollection` there. `DescribedBy`/`FlowsTo`/
//! `FlowsFrom` get a [`DependencyObjectCollection`] (which never reparents its items);
//! `ControlledPeers`, typed `UIElementCollection` in the model, gets the same non-owning vector
//! under the `UIElementCollection` type index (an owning `UIElementCollection` would reparent
//! the controlled elements), read with the `DependencyObjectCollection` accessors.
//! `Annotations` is typed `AutomationAnnotationCollection`, which is not an API-model type yet,
//! so the property cannot hold a value (`tracking/deviations/07-01-automation-annotations.md`).

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY, PROP_AUTOMATIONPROPERTIES_ACCESSIBILITYVIEW,
    PROP_AUTOMATIONPROPERTIES_ACCESSKEY, PROP_AUTOMATIONPROPERTIES_ANNOTATIONS,
    PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE, PROP_AUTOMATIONPROPERTIES_AUTOMATIONID,
    PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS, PROP_AUTOMATIONPROPERTIES_CULTURE,
    PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY, PROP_AUTOMATIONPROPERTIES_FLOWSFROM,
    PROP_AUTOMATIONPROPERTIES_FLOWSTO, PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION,
    PROP_AUTOMATIONPROPERTIES_HEADINGLEVEL, PROP_AUTOMATIONPROPERTIES_HELPTEXT,
    PROP_AUTOMATIONPROPERTIES_ISDATAVALIDFORFORM, PROP_AUTOMATIONPROPERTIES_ISDIALOG,
    PROP_AUTOMATIONPROPERTIES_ISPERIPHERAL, PROP_AUTOMATIONPROPERTIES_ISREQUIREDFORFORM,
    PROP_AUTOMATIONPROPERTIES_ITEMSTATUS, PROP_AUTOMATIONPROPERTIES_ITEMTYPE,
    PROP_AUTOMATIONPROPERTIES_LABELEDBY, PROP_AUTOMATIONPROPERTIES_LANDMARKTYPE,
    PROP_AUTOMATIONPROPERTIES_LEVEL, PROP_AUTOMATIONPROPERTIES_LIVESETTING,
    PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE, PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE,
    PROP_AUTOMATIONPROPERTIES_NAME, PROP_AUTOMATIONPROPERTIES_POSITIONINSET,
    PROP_AUTOMATIONPROPERTIES_SIZEOFSET, TYPE_UIELEMENTCOLLECTION,
};
use uno_props::{DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DependencyObjectCollection;
use crate::observable_vector::ObservableVector;

/// `AccessibilityView.Raw`.
pub const ACCESSIBILITY_VIEW_RAW: i64 = 0;
/// `AccessibilityView.Control`.
pub const ACCESSIBILITY_VIEW_CONTROL: i64 = 1;
/// `AccessibilityView.Content` (the default).
pub const ACCESSIBILITY_VIEW_CONTENT: i64 = 2;

fn string(element: &DependencyObject, property: u32) -> String {
    match element.get_value(PropertyIndex(property)) {
        Value::Str(value) => value.to_string(),
        _ => String::new(),
    }
}

fn set_string(element: &DependencyObject, property: u32, value: &str) -> Result<(), PropertyError> {
    element.set_value(PropertyIndex(property), Value::Str(value.into()))
}

fn enum_value(element: &DependencyObject, property: u32, default: i64) -> i64 {
    match element.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) -> Result<(), PropertyError> {
    element.set_value(PropertyIndex(property), Value::Enum(value))
}

fn bool_value(element: &DependencyObject, property: u32, default: bool) -> bool {
    match element.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) -> Result<(), PropertyError> {
    element.set_value(PropertyIndex(property), Value::Bool(value))
}

fn int_value(element: &DependencyObject, property: u32, default: i32) -> i32 {
    match element.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => default,
    }
}

fn set_int(element: &DependencyObject, property: u32, value: i32) -> Result<(), PropertyError> {
    element.set_value(PropertyIndex(property), Value::I32(value))
}

/// The collection stored in a read-only collection property, created on first use.
fn collection(element: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    if let Value::Object(existing) = element.get_value(PropertyIndex(property)) {
        return existing;
    }
    let created = if property == PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS {
        let tracker = DependencyObject::with_type(
            TypeIndex(TYPE_UIELEMENTCOLLECTION),
            DependencyObjectCollection::class_vtable(),
        );
        tracker.set_class_data(Rc::new(ObservableVector::new()));
        tracker
    } else {
        DependencyObjectCollection::create()
    };
    // The store accepts the internal write of a read-only property; a refusal (a validating
    // class hook) leaves the element without a collection and the fresh one is returned.
    let _ = element.set_value_internal(PropertyIndex(property), Value::Object(created.clone()));
    created
}

/// The items of a collection property that holds one, without creating it.
pub(crate) fn collection_items(element: &DependencyObject, property: u32) -> Vec<Strong<DependencyObject>> {
    let Value::Object(collection) = element.get_value(PropertyIndex(property)) else {
        return Vec::new();
    };
    (0..DependencyObjectCollection::size(&collection))
        .filter_map(|index| match DependencyObjectCollection::get_at(&collection, index) {
            Ok(Value::Object(item)) => Some(item),
            _ => None,
        })
        .collect()
}

/// Whether `property` still has its default value on `element` (`IsPropertyDefault`).
pub(crate) fn is_default(element: &DependencyObject, property: u32) -> bool {
    element.base_value_source(PropertyIndex(property)) == uno_props::BaseSource::Default
}

macro_rules! string_property {
    ($($get:ident, $set:ident, $prop:ident, $name:literal;)*) => {$(
        #[doc = concat!("`AutomationProperties.Get", $name, "` (default empty).")]
        pub fn $get(element: &DependencyObject) -> String {
            string(element, $prop)
        }

        #[doc = concat!("`AutomationProperties.Set", $name, "`.")]
        pub fn $set(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
            set_string(element, $prop, value)
        }
    )*};
}

macro_rules! typed_property {
    ($($get:ident, $set:ident, $prop:ident, $name:literal, $ty:ty, $read:ident, $write:ident, $default:expr;)*) => {$(
        #[doc = concat!("`AutomationProperties.Get", $name, "`.")]
        pub fn $get(element: &DependencyObject) -> $ty {
            $read(element, $prop, $default)
        }

        #[doc = concat!("`AutomationProperties.Set", $name, "`.")]
        pub fn $set(element: &DependencyObject, value: $ty) -> Result<(), PropertyError> {
            $write(element, $prop, value)
        }
    )*};
}

macro_rules! collection_property {
    ($($get:ident, $prop:ident, $name:literal;)*) => {$(
        #[doc = concat!("`AutomationProperties.Get", $name, "`: the element's collection, created on first use.")]
        pub fn $get(element: &DependencyObject) -> Strong<DependencyObject> {
            collection(element, $prop)
        }
    )*};
}

string_property! {
    get_accelerator_key, set_accelerator_key, PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY, "AcceleratorKey";
    get_access_key, set_access_key, PROP_AUTOMATIONPROPERTIES_ACCESSKEY, "AccessKey";
    get_automation_id, set_automation_id, PROP_AUTOMATIONPROPERTIES_AUTOMATIONID, "AutomationId";
    get_full_description, set_full_description, PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION, "FullDescription";
    get_help_text, set_help_text, PROP_AUTOMATIONPROPERTIES_HELPTEXT, "HelpText";
    get_item_status, set_item_status, PROP_AUTOMATIONPROPERTIES_ITEMSTATUS, "ItemStatus";
    get_item_type, set_item_type, PROP_AUTOMATIONPROPERTIES_ITEMTYPE, "ItemType";
    get_localized_control_type, set_localized_control_type, PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE, "LocalizedControlType";
    get_localized_landmark_type, set_localized_landmark_type, PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE, "LocalizedLandmarkType";
    get_name, set_name, PROP_AUTOMATIONPROPERTIES_NAME, "Name";
}

typed_property! {
    get_accessibility_view, set_accessibility_view, PROP_AUTOMATIONPROPERTIES_ACCESSIBILITYVIEW, "AccessibilityView (default Content)", i64, enum_value, set_enum, ACCESSIBILITY_VIEW_CONTENT;
    get_automation_control_type, set_automation_control_type, PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE, "AutomationControlType", i64, enum_value, set_enum, 0;
    get_heading_level, set_heading_level, PROP_AUTOMATIONPROPERTIES_HEADINGLEVEL, "HeadingLevel (default None)", i64, enum_value, set_enum, 0;
    get_landmark_type, set_landmark_type, PROP_AUTOMATIONPROPERTIES_LANDMARKTYPE, "LandmarkType (default None)", i64, enum_value, set_enum, 0;
    get_live_setting, set_live_setting, PROP_AUTOMATIONPROPERTIES_LIVESETTING, "LiveSetting (default Off)", i64, enum_value, set_enum, 0;
    get_is_data_valid_for_form, set_is_data_valid_for_form, PROP_AUTOMATIONPROPERTIES_ISDATAVALIDFORFORM, "IsDataValidForForm (default true)", bool, bool_value, set_bool, true;
    get_is_dialog, set_is_dialog, PROP_AUTOMATIONPROPERTIES_ISDIALOG, "IsDialog", bool, bool_value, set_bool, false;
    get_is_peripheral, set_is_peripheral, PROP_AUTOMATIONPROPERTIES_ISPERIPHERAL, "IsPeripheral", bool, bool_value, set_bool, false;
    get_is_required_for_form, set_is_required_for_form, PROP_AUTOMATIONPROPERTIES_ISREQUIREDFORFORM, "IsRequiredForForm", bool, bool_value, set_bool, false;
    get_culture, set_culture, PROP_AUTOMATIONPROPERTIES_CULTURE, "Culture", i32, int_value, set_int, 0;
    get_level, set_level, PROP_AUTOMATIONPROPERTIES_LEVEL, "Level (default -1)", i32, int_value, set_int, -1;
    get_position_in_set, set_position_in_set, PROP_AUTOMATIONPROPERTIES_POSITIONINSET, "PositionInSet (default -1)", i32, int_value, set_int, -1;
    get_size_of_set, set_size_of_set, PROP_AUTOMATIONPROPERTIES_SIZEOFSET, "SizeOfSet (default -1)", i32, int_value, set_int, -1;
}

/// `AutomationProperties.GetAnnotations`: the stored `AutomationAnnotationCollection`. Always
/// `None` until that collection type enters the API model (the property's value kind is
/// unresolved, so no object can be stored).
pub fn get_annotations(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_AUTOMATIONPROPERTIES_ANNOTATIONS)) {
        Value::Object(annotations) => Some(annotations),
        _ => None,
    }
}

collection_property! {
    get_controlled_peers, PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS, "ControlledPeers";
    get_described_by, PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY, "DescribedBy";
    get_flows_from, PROP_AUTOMATIONPROPERTIES_FLOWSFROM, "FlowsFrom";
    get_flows_to, PROP_AUTOMATIONPROPERTIES_FLOWSTO, "FlowsTo";
}

/// `AutomationProperties.GetLabeledBy`: the labelling element, or `None`.
pub fn get_labeled_by(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_AUTOMATIONPROPERTIES_LABELEDBY)) {
        Value::Object(label) => Some(label),
        _ => None,
    }
}

/// `AutomationProperties.SetLabeledBy`.
pub fn set_labeled_by(
    element: &DependencyObject,
    label: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    match label {
        Some(label) => element.set_value(
            PropertyIndex(PROP_AUTOMATIONPROPERTIES_LABELEDBY),
            Value::Object(label.clone()),
        ),
        None => element.clear_value(PropertyIndex(PROP_AUTOMATIONPROPERTIES_LABELEDBY)),
    }
}
