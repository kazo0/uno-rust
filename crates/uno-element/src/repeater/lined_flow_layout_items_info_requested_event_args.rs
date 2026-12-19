//! `Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemsInfoRequestedEventArgs`: the payload of
//! `LinedFlowLayout.ItemsInfoRequested`, through which an app supplies item aspect ratios and
//! width limits so the layout can skip measuring items (LAYT-04, D-08, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemsInfoRequestedEventArgs.cpp
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemsInfoRequestedEventArgs.h
//! Implements: Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemsInfoRequestedEventArgs
//!
//! The three array setters hand their values to the owning layout (`SetDesiredAspectRatios`
//! etc. in LinedFlowLayout.h) while the handler runs; `LinedFlowLayout` disconnects the args when
//! the handler returns (`ResetLinedFlowLayout`), after which the setters have no effect. Every
//! `hresult_invalid_argument` WinUI throws is an [`ItemsInfoError`] here, returned before any
//! state changes. Beyond WinUI, aspect ratios must be finite and widths must not be NaN: a NaN or
//! infinite ratio would poison the layout's arithmetic (T-07-48). Ratios and widths <= 0 stay
//! legal, as in WinUI: they mean "use the average aspect ratio" and "no limit".

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_ITEMSRANGEREQUESTEDLENGTH,
    PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_ITEMSRANGESTARTINDEX,
    PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_MAXWIDTH,
    PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_MINWIDTH,
    TYPE_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::lined_flow_layout;

/// The `hresult_invalid_argument` cases of `LinedFlowLayoutItemsInfoRequestedEventArgs.cpp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemsInfoError {
    /// "'ItemsRangeStartIndex' must be positive."
    StartIndexNegative,
    /// "'ItemsRangeStartIndex' cannot be increased."
    StartIndexIncreased,
    /// "Value is too small given the array length already provided."
    StartIndexTooSmallForArrays,
    /// "The provided array length must be greater than or equal to 'ItemsRangeRequestedLength'."
    ArrayShorterThanRequested,
    /// "The provided array length is too small given the decreased 'ItemsRangeStartIndex' and
    /// the 'ItemsRangeRequestedLength' values."
    ArrayTooSmallForDecreasedStart,
    /// "All provided arrays must have the same length."
    ArrayLengthsDiffer,
    /// A NaN or infinite aspect ratio, or a NaN width (port-only, T-07-48).
    NonFiniteValue,
}

/// LinedFlowLayoutItemsInfoRequestedEventArgs.h:37-45.
struct ArgsData {
    items_range_start_index: i32,
    items_range_requested_start_index: i32,
    items_range_established_length: i32,
    items_range_length: i32,
    items_range_requested_length: i32,
    min_width: f64,
    max_width: f64,
    /// `m_linedFlowLayout`, cleared by `ResetLinedFlowLayout`.
    lined_flow_layout: Option<Weak<DependencyObject>>,
}

static LINED_FLOW_LAYOUT_ITEMS_INFO_REQUESTED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &LINED_FLOW_LAYOUT_ITEMS_INFO_REQUESTED_EVENT_ARGS_VTABLE);
    object.set_class_data(RefCell::new(ArgsData {
        items_range_start_index: 0,
        items_range_requested_start_index: 0,
        items_range_established_length: 0,
        items_range_length: 0,
        items_range_requested_length: 0,
        min_width: -1.0,
        max_width: -1.0,
        lined_flow_layout: None,
    }));
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    type Args = LinedFlowLayoutItemsInfoRequestedEventArgs;
    match property.0 {
        PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_ITEMSRANGESTARTINDEX => {
            Some(Value::I32(Args::items_range_start_index(object)))
        }
        PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_ITEMSRANGEREQUESTEDLENGTH => {
            Some(Value::I32(Args::items_range_requested_length(object)))
        }
        PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_MINWIDTH => Some(Value::F64(Args::min_width(object))),
        PROP_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS_MAXWIDTH => Some(Value::F64(Args::max_width(object))),
        _ => None,
    }
}

fn read<R: Default>(args: &DependencyObject, f: impl FnOnce(&ArgsData) -> R) -> R {
    args.class_data::<RefCell<ArgsData>, _>(|data| f(&data.borrow())).unwrap_or_default()
}

fn write<R>(args: &DependencyObject, f: impl FnOnce(&mut ArgsData) -> R) -> Option<R> {
    args.class_data::<RefCell<ArgsData>, _>(|data| f(&mut data.borrow_mut()))
}

/// `SetItemsRangeEstablishedLength` (LinedFlowLayoutItemsInfoRequestedEventArgs.cpp:111-132).
fn set_items_range_established_length(data: &mut ArgsData, value: i32) -> Result<(), ItemsInfoError> {
    if value != data.items_range_established_length {
        if value < data.items_range_requested_length
            && data.items_range_start_index == data.items_range_requested_start_index
        {
            return Err(ItemsInfoError::ArrayShorterThanRequested);
        }
        if data.items_range_start_index.saturating_add(value)
            < data.items_range_requested_start_index + data.items_range_requested_length
            && data.items_range_start_index < data.items_range_requested_start_index
        {
            return Err(ItemsInfoError::ArrayTooSmallForDecreasedStart);
        }
        if data.items_range_established_length > 0 {
            return Err(ItemsInfoError::ArrayLengthsDiffer);
        }
        data.items_range_established_length = value;
    }
    Ok(())
}

/// Which of the layout's three fast-path arrays a setter fills.
#[derive(Clone, Copy)]
pub(crate) enum ItemsInfoArray {
    DesiredAspectRatios,
    MinWidths,
    MaxWidths,
}

/// The shared body of `SetDesiredAspectRatios` / `SetMinWidths` / `SetMaxWidths`.
fn set_array(args: &DependencyObject, values: &[f64], array: ItemsInfoArray) -> Result<(), ItemsInfoError> {
    let finite = match array {
        ItemsInfoArray::DesiredAspectRatios => values.iter().all(|value| value.is_finite()),
        ItemsInfoArray::MinWidths | ItemsInfoArray::MaxWidths => values.iter().all(|value| !value.is_nan()),
    };
    if !finite {
        return Err(ItemsInfoError::NonFiniteValue);
    }
    // A length beyond i32 cannot match any requested length and is rejected like a mismatch.
    let length = i32::try_from(values.len()).map_err(|_| ItemsInfoError::ArrayLengthsDiffer)?;
    let layout = write(args, |data| -> Result<Option<Strong<DependencyObject>>, ItemsInfoError> {
        let Some(layout) = data.lined_flow_layout.as_ref().and_then(Weak::upgrade) else {
            return Ok(None);
        };
        set_items_range_established_length(data, length)?;
        if matches!(array, ItemsInfoArray::DesiredAspectRatios) {
            data.items_range_length = data.items_range_established_length;
        }
        Ok(Some(layout))
    })
    .unwrap_or(Ok(None))?;
    // The args borrow is released before the layout stores the values.
    if let Some(layout) = layout {
        lined_flow_layout::set_items_info_array(&layout, array, values);
    }
    Ok(())
}

/// Entry points for `Microsoft.UI.Xaml.Controls.LinedFlowLayoutItemsInfoRequestedEventArgs`.
pub struct LinedFlowLayoutItemsInfoRequestedEventArgs;

impl LinedFlowLayoutItemsInfoRequestedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINED_FLOW_LAYOUT_ITEMS_INFO_REQUESTED_EVENT_ARGS_VTABLE
    }

    /// `LinedFlowLayoutItemsInfoRequestedEventArgs(linedFlowLayout, start, requestedLength)`
    /// (LinedFlowLayoutItemsInfoRequestedEventArgs.cpp:10-24).
    pub(crate) fn create(
        lined_flow_layout: &DependencyObject,
        items_range_start_index: i32,
        items_range_requested_length: i32,
    ) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_LINEDFLOWLAYOUTITEMSINFOREQUESTEDEVENTARGS));
        write(&args, |data| {
            data.items_range_start_index = items_range_start_index;
            data.items_range_requested_start_index = items_range_start_index;
            data.items_range_requested_length = items_range_requested_length;
            data.lined_flow_layout = Some(Weak::from_ref(lined_flow_layout));
        });
        args
    }

    /// `ResetLinedFlowLayout`: later array setters have no effect.
    pub(crate) fn reset_lined_flow_layout(args: &DependencyObject) {
        write(args, |data| data.lined_flow_layout = None);
    }

    /// `ItemsRangeLength`: the established length once `SetDesiredAspectRatios` was called.
    pub(crate) fn items_range_length(args: &DependencyObject) -> i32 {
        read(args, |data| data.items_range_length)
    }

    /// `ItemsRangeStartIndex`.
    pub fn items_range_start_index(args: &DependencyObject) -> i32 {
        read(args, |data| data.items_range_start_index)
    }

    /// Sets `ItemsRangeStartIndex` (LinedFlowLayoutItemsInfoRequestedEventArgs.cpp:33-53): the
    /// handler may only lower it, to supply more items than requested.
    pub fn set_items_range_start_index(args: &DependencyObject, value: i32) -> Result<(), ItemsInfoError> {
        write(args, |data| {
            if value < 0 {
                return Err(ItemsInfoError::StartIndexNegative);
            }
            if value > data.items_range_start_index {
                return Err(ItemsInfoError::StartIndexIncreased);
            }
            if data.items_range_established_length != 0
                && value.saturating_add(data.items_range_established_length)
                    < data.items_range_requested_start_index + data.items_range_requested_length
            {
                return Err(ItemsInfoError::StartIndexTooSmallForArrays);
            }
            data.items_range_start_index = value;
            Ok(())
        })
        .unwrap_or(Ok(()))
    }

    /// `ItemsRangeRequestedLength`.
    pub fn items_range_requested_length(args: &DependencyObject) -> i32 {
        read(args, |data| data.items_range_requested_length)
    }

    /// `MinWidth` (-1 when unset).
    pub fn min_width(args: &DependencyObject) -> f64 {
        args.class_data::<RefCell<ArgsData>, _>(|data| data.borrow().min_width).unwrap_or(-1.0)
    }

    /// Sets `MinWidth` (LinedFlowLayoutItemsInfoRequestedEventArgs.cpp:55-65): negative values
    /// (and NaN, port-only) unset it.
    pub fn set_min_width(args: &DependencyObject, value: f64) {
        write(args, |data| data.min_width = if value < 0.0 || value.is_nan() { -1.0 } else { value });
    }

    /// `MaxWidth` (-1 when unset).
    pub fn max_width(args: &DependencyObject) -> f64 {
        args.class_data::<RefCell<ArgsData>, _>(|data| data.borrow().max_width).unwrap_or(-1.0)
    }

    /// Sets `MaxWidth` (LinedFlowLayoutItemsInfoRequestedEventArgs.cpp:67-77).
    pub fn set_max_width(args: &DependencyObject, value: f64) {
        write(args, |data| data.max_width = if value < 0.0 || value.is_nan() { -1.0 } else { value });
    }

    /// `SetDesiredAspectRatios(values)`: one ratio per item from `ItemsRangeStartIndex`; a ratio
    /// <= 0 stands for "unknown, use the average".
    pub fn set_desired_aspect_ratios(args: &DependencyObject, values: &[f64]) -> Result<(), ItemsInfoError> {
        set_array(args, values, ItemsInfoArray::DesiredAspectRatios)
    }

    /// `SetMinWidths(values)`: per-item minimum widths, < 0 meaning none.
    pub fn set_min_widths(args: &DependencyObject, values: &[f64]) -> Result<(), ItemsInfoError> {
        set_array(args, values, ItemsInfoArray::MinWidths)
    }

    /// `SetMaxWidths(values)`: per-item maximum widths, < 0 meaning none.
    pub fn set_max_widths(args: &DependencyObject, values: &[f64]) -> Result<(), ItemsInfoError> {
        set_array(args, values, ItemsInfoArray::MaxWidths)
    }
}
