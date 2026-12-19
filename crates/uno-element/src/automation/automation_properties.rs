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
    PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE,
    PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE, PROP_AUTOMATIONPROPERTIES_NAME,
    PROP_AUTOMATIONPROPERTIES_POSITIONINSET, PROP_AUTOMATIONPROPERTIES_SIZEOFSET,
    TYPE_UIELEMENTCOLLECTION,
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
pub(crate) fn collection_items(
    element: &DependencyObject,
    property: u32,
) -> Vec<Strong<DependencyObject>> {
    let Value::Object(collection) = element.get_value(PropertyIndex(property)) else {
        return Vec::new();
    };
    (0..DependencyObjectCollection::size(&collection))
        .filter_map(
            |index| match DependencyObjectCollection::get_at(&collection, index) {
                Ok(Value::Object(item)) => Some(item),
                _ => None,
            },
        )
        .collect()
}

/// Whether `property` still has its default value on `element` (`IsPropertyDefault`).
pub(crate) fn is_default(element: &DependencyObject, property: u32) -> bool {
    element.base_value_source(PropertyIndex(property)) == uno_props::BaseSource::Default
}

/// `AutomationProperties.GetAcceleratorKey` (default empty).
pub fn get_accelerator_key(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY)
}

/// `AutomationProperties.SetAcceleratorKey`.
pub fn set_accelerator_key(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY, value)
}

/// `AutomationProperties.GetAccessKey` (default empty).
pub fn get_access_key(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_ACCESSKEY)
}

/// `AutomationProperties.SetAccessKey`.
pub fn set_access_key(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_ACCESSKEY, value)
}

/// `AutomationProperties.GetAutomationId` (default empty).
pub fn get_automation_id(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_AUTOMATIONID)
}

/// `AutomationProperties.SetAutomationId`.
pub fn set_automation_id(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_AUTOMATIONID, value)
}

/// `AutomationProperties.GetFullDescription` (default empty).
pub fn get_full_description(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION)
}

/// `AutomationProperties.SetFullDescription`.
pub fn set_full_description(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION, value)
}

/// `AutomationProperties.GetHelpText` (default empty).
pub fn get_help_text(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_HELPTEXT)
}

/// `AutomationProperties.SetHelpText`.
pub fn set_help_text(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_HELPTEXT, value)
}

/// `AutomationProperties.GetItemStatus` (default empty).
pub fn get_item_status(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_ITEMSTATUS)
}

/// `AutomationProperties.SetItemStatus`.
pub fn set_item_status(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_ITEMSTATUS, value)
}

/// `AutomationProperties.GetItemType` (default empty).
pub fn get_item_type(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_ITEMTYPE)
}

/// `AutomationProperties.SetItemType`.
pub fn set_item_type(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_ITEMTYPE, value)
}

/// `AutomationProperties.GetLocalizedControlType` (default empty).
pub fn get_localized_control_type(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE)
}

/// `AutomationProperties.SetLocalizedControlType`.
pub fn set_localized_control_type(
    element: &DependencyObject,
    value: &str,
) -> Result<(), PropertyError> {
    set_string(
        element,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE,
        value,
    )
}

/// `AutomationProperties.GetLocalizedLandmarkType` (default empty).
pub fn get_localized_landmark_type(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE)
}

/// `AutomationProperties.SetLocalizedLandmarkType`.
pub fn set_localized_landmark_type(
    element: &DependencyObject,
    value: &str,
) -> Result<(), PropertyError> {
    set_string(
        element,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE,
        value,
    )
}

/// `AutomationProperties.GetName` (default empty).
pub fn get_name(element: &DependencyObject) -> String {
    string(element, PROP_AUTOMATIONPROPERTIES_NAME)
}

/// `AutomationProperties.SetName`.
pub fn set_name(element: &DependencyObject, value: &str) -> Result<(), PropertyError> {
    set_string(element, PROP_AUTOMATIONPROPERTIES_NAME, value)
}

/// `AutomationProperties.GetAccessibilityView (default Content)`.
pub fn get_accessibility_view(element: &DependencyObject) -> i64 {
    enum_value(
        element,
        PROP_AUTOMATIONPROPERTIES_ACCESSIBILITYVIEW,
        ACCESSIBILITY_VIEW_CONTENT,
    )
}

/// `AutomationProperties.SetAccessibilityView`.
pub fn set_accessibility_view(element: &DependencyObject, value: i64) -> Result<(), PropertyError> {
    set_enum(element, PROP_AUTOMATIONPROPERTIES_ACCESSIBILITYVIEW, value)
}

/// `AutomationProperties.GetAutomationControlType`.
pub fn get_automation_control_type(element: &DependencyObject) -> i64 {
    enum_value(element, PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE, 0)
}

/// `AutomationProperties.SetAutomationControlType`.
pub fn set_automation_control_type(
    element: &DependencyObject,
    value: i64,
) -> Result<(), PropertyError> {
    set_enum(
        element,
        PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE,
        value,
    )
}

/// `AutomationProperties.GetHeadingLevel (default None)`.
pub fn get_heading_level(element: &DependencyObject) -> i64 {
    enum_value(element, PROP_AUTOMATIONPROPERTIES_HEADINGLEVEL, 0)
}

/// `AutomationProperties.SetHeadingLevel`.
pub fn set_heading_level(element: &DependencyObject, value: i64) -> Result<(), PropertyError> {
    set_enum(element, PROP_AUTOMATIONPROPERTIES_HEADINGLEVEL, value)
}

/// `AutomationProperties.GetLandmarkType (default None)`.
pub fn get_landmark_type(element: &DependencyObject) -> i64 {
    enum_value(element, PROP_AUTOMATIONPROPERTIES_LANDMARKTYPE, 0)
}

/// `AutomationProperties.SetLandmarkType`.
pub fn set_landmark_type(element: &DependencyObject, value: i64) -> Result<(), PropertyError> {
    set_enum(element, PROP_AUTOMATIONPROPERTIES_LANDMARKTYPE, value)
}

/// `AutomationProperties.GetLiveSetting (default Off)`.
pub fn get_live_setting(element: &DependencyObject) -> i64 {
    enum_value(element, PROP_AUTOMATIONPROPERTIES_LIVESETTING, 0)
}

/// `AutomationProperties.SetLiveSetting`.
pub fn set_live_setting(element: &DependencyObject, value: i64) -> Result<(), PropertyError> {
    set_enum(element, PROP_AUTOMATIONPROPERTIES_LIVESETTING, value)
}

/// `AutomationProperties.GetIsDataValidForForm (default true)`.
pub fn get_is_data_valid_for_form(element: &DependencyObject) -> bool {
    bool_value(element, PROP_AUTOMATIONPROPERTIES_ISDATAVALIDFORFORM, true)
}

/// `AutomationProperties.SetIsDataValidForForm`.
pub fn set_is_data_valid_for_form(
    element: &DependencyObject,
    value: bool,
) -> Result<(), PropertyError> {
    set_bool(element, PROP_AUTOMATIONPROPERTIES_ISDATAVALIDFORFORM, value)
}

/// `AutomationProperties.GetIsDialog`.
pub fn get_is_dialog(element: &DependencyObject) -> bool {
    bool_value(element, PROP_AUTOMATIONPROPERTIES_ISDIALOG, false)
}

/// `AutomationProperties.SetIsDialog`.
pub fn set_is_dialog(element: &DependencyObject, value: bool) -> Result<(), PropertyError> {
    set_bool(element, PROP_AUTOMATIONPROPERTIES_ISDIALOG, value)
}

/// `AutomationProperties.GetIsPeripheral`.
pub fn get_is_peripheral(element: &DependencyObject) -> bool {
    bool_value(element, PROP_AUTOMATIONPROPERTIES_ISPERIPHERAL, false)
}

/// `AutomationProperties.SetIsPeripheral`.
pub fn set_is_peripheral(element: &DependencyObject, value: bool) -> Result<(), PropertyError> {
    set_bool(element, PROP_AUTOMATIONPROPERTIES_ISPERIPHERAL, value)
}

/// `AutomationProperties.GetIsRequiredForForm`.
pub fn get_is_required_for_form(element: &DependencyObject) -> bool {
    bool_value(element, PROP_AUTOMATIONPROPERTIES_ISREQUIREDFORFORM, false)
}

/// `AutomationProperties.SetIsRequiredForForm`.
pub fn set_is_required_for_form(
    element: &DependencyObject,
    value: bool,
) -> Result<(), PropertyError> {
    set_bool(element, PROP_AUTOMATIONPROPERTIES_ISREQUIREDFORFORM, value)
}

/// `AutomationProperties.GetCulture`.
pub fn get_culture(element: &DependencyObject) -> i32 {
    int_value(element, PROP_AUTOMATIONPROPERTIES_CULTURE, 0)
}

/// `AutomationProperties.SetCulture`.
pub fn set_culture(element: &DependencyObject, value: i32) -> Result<(), PropertyError> {
    set_int(element, PROP_AUTOMATIONPROPERTIES_CULTURE, value)
}

/// `AutomationProperties.GetLevel (default -1)`.
pub fn get_level(element: &DependencyObject) -> i32 {
    int_value(element, PROP_AUTOMATIONPROPERTIES_LEVEL, -1)
}

/// `AutomationProperties.SetLevel`.
pub fn set_level(element: &DependencyObject, value: i32) -> Result<(), PropertyError> {
    set_int(element, PROP_AUTOMATIONPROPERTIES_LEVEL, value)
}

/// `AutomationProperties.GetPositionInSet (default -1)`.
pub fn get_position_in_set(element: &DependencyObject) -> i32 {
    int_value(element, PROP_AUTOMATIONPROPERTIES_POSITIONINSET, -1)
}

/// `AutomationProperties.SetPositionInSet`.
pub fn set_position_in_set(element: &DependencyObject, value: i32) -> Result<(), PropertyError> {
    set_int(element, PROP_AUTOMATIONPROPERTIES_POSITIONINSET, value)
}

/// `AutomationProperties.GetSizeOfSet (default -1)`.
pub fn get_size_of_set(element: &DependencyObject) -> i32 {
    int_value(element, PROP_AUTOMATIONPROPERTIES_SIZEOFSET, -1)
}

/// `AutomationProperties.SetSizeOfSet`.
pub fn set_size_of_set(element: &DependencyObject, value: i32) -> Result<(), PropertyError> {
    set_int(element, PROP_AUTOMATIONPROPERTIES_SIZEOFSET, value)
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

/// `AutomationProperties.GetControlledPeers`: the element's collection, created on first use.
pub fn get_controlled_peers(element: &DependencyObject) -> Strong<DependencyObject> {
    collection(element, PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS)
}

/// `AutomationProperties.GetDescribedBy`: the element's collection, created on first use.
pub fn get_described_by(element: &DependencyObject) -> Strong<DependencyObject> {
    collection(element, PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY)
}

/// `AutomationProperties.GetFlowsFrom`: the element's collection, created on first use.
pub fn get_flows_from(element: &DependencyObject) -> Strong<DependencyObject> {
    collection(element, PROP_AUTOMATIONPROPERTIES_FLOWSFROM)
}

/// `AutomationProperties.GetFlowsTo`: the element's collection, created on first use.
pub fn get_flows_to(element: &DependencyObject) -> Strong<DependencyObject> {
    collection(element, PROP_AUTOMATIONPROPERTIES_FLOWSTO)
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
