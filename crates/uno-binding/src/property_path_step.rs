//! Per-step path evaluation and subscription (BIND-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyAccessPathStep.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/IntIndexerPathStep.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/StringIndexerPathStep.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SourceAccessPathStep.cpp
//!
//! Each step evaluates against its current source, subscribes to that source's change
//! notification for its own property or indexer, and hands the next step the child object the
//! step produced. A property step subscribes through the `BindableObject` seam; an attached
//! property step resolves its `PropertyIndex` through metadata and observes the dependency
//! object directly; an indexer step subscribes to the source's `VectorChanged`. When an
//! intermediate source changes, the listener drops every subscription and walks the chain
//! again, which re-subscribes the child steps against the new intermediate.
//!
//! A missing property, an out-of-range index or a null/non-object intermediate resolves to no
//! value (unset), never an error or panic.

use std::ffi::c_void;
use std::rc::Rc;

use uno_meta::metadata_api::{PropertyIndex, property_by_name};
use uno_props::{Value, VectorChangedFn};

use crate::bindable_object::{
    BindingSource, HeldSource, IndexKey, PropertyChangeFn, SourceError, subscribe_property_observer,
    unsubscribe_property_observer,
};
use crate::property_path_parser::PathStep;

/// One live subscription held by a listener, so it can unsubscribe before re-evaluating.
pub(crate) enum Subscription {
    Property {
        source: HeldSource,
        name: Rc<str>,
        token: u64,
    },
    Attached {
        token: u64,
    },
    Collection {
        source: HeldSource,
        token: u64,
    },
}

impl Subscription {
    pub(crate) fn unsubscribe(&self) {
        match self {
            Subscription::Property { source, name, token } => match source.get() {
                Some(source) => source.unsubscribe(name, *token),
                // Only a dependency object is held weakly: its token is an observer's, whose table
                // entry outlives the object.
                None => unsubscribe_property_observer(*token),
            },
            Subscription::Attached { token, .. } => unsubscribe_property_observer(*token),
            Subscription::Collection { source, token } => {
                if let Some(source) = source.get() {
                    source.unsubscribe_collection(*token);
                }
            }
        }
    }
}

/// Evaluates `steps` starting at `root`, recording one subscription per reached step into
/// `subscriptions`. Returns the leaf value, or `None` when the path is unset. `broken` is set
/// when a step names a property its (non-null) source does not have: WinUI's path error
/// (`PropertyAccessPathStep` trace), as opposed to a null intermediate, which is not an error.
/// The path has no value once a weakly held `root` is gone. Subscriptions hold the root as `root`
/// does and every later dependency object weakly.
pub(crate) fn evaluate_path(
    root: &HeldSource,
    steps: &[PathStep],
    listener_ctx: *mut c_void,
    property_callback: PropertyChangeFn,
    collection_callback: VectorChangedFn,
    subscriptions: &mut Vec<Subscription>,
    broken: &mut Option<String>,
) -> Option<Value> {
    let mut held = root.clone();
    let mut source = root.get()?;
    let mut value: Option<Value> = None;

    for (index, step) in steps.iter().enumerate() {
        let step_value = match step {
            PathStep::Property { name } => {
                let result = match source.get(name) {
                    Ok(Some(value)) => Some(value),
                    Ok(None) => {
                        *broken = Some(format!("'{name}' property not found"));
                        None
                    }
                    Err(error) => {
                        *broken = Some(format!("'{name}' property could not be read: {error}"));
                        None
                    }
                };
                let token = source.subscribe(name, property_callback, listener_ctx);
                if token != 0 {
                    subscriptions.push(Subscription::Property {
                        source: held.clone(),
                        name: name.clone(),
                        token,
                    });
                }
                result
            }
            PathStep::AttachedProperty { owner, name } => match &source {
                BindingSource::Object(object) => match property_by_name(*owner, name) {
                    Some(property) => {
                        let result = Some(object.get_value(property));
                        let token = subscribe_property_observer(
                            object,
                            property,
                            property_callback,
                            listener_ctx,
                        );
                        subscriptions.push(Subscription::Attached { token });
                        result
                    }
                    None => {
                        *broken = Some(format!("attached property '{name}' not found"));
                        None
                    }
                },
                // A view-model has no dependency properties to attach to.
                BindingSource::Bindable(_) => {
                    *broken = Some(format!("attached property '{name}' not found"));
                    None
                }
            },
            PathStep::IntIndexer(position) => {
                let result = source.get_index(&IndexKey::Int(*position)).ok().flatten();
                subscribe_collection_once(
                    &held,
                    &source,
                    collection_callback,
                    listener_ctx,
                    subscriptions,
                );
                result
            }
            PathStep::StringIndexer(key) => {
                let result = source
                    .get_index(&IndexKey::String(key.clone()))
                    .ok()
                    .flatten();
                subscribe_collection_once(
                    &held,
                    &source,
                    collection_callback,
                    listener_ctx,
                    subscriptions,
                );
                result
            }
        };

        value = step_value;
        if index + 1 == steps.len() {
            break;
        }
        match &value {
            // Held weakly: the step before reads it again at each change, and nobody can change
            // an object that only this binding still knows. A strong pointer would keep the frame
            // of a page whose binding reads `Frame.CanGoBack`. Uno holds every step so
            // (`BindingItem._dataContextWeakStorage`, BindingPath.BindingItem.cs:16).
            Some(Value::Object(next)) => {
                held = HeldSource::weak(next);
                source = BindingSource::from_object(next);
            }
            _ => {
                // Null or scalar intermediate: the path resolves to no value.
                value = None;
                break;
            }
        }
    }

    value
}

fn subscribe_collection_once(
    held: &HeldSource,
    source: &BindingSource,
    callback: VectorChangedFn,
    ctx: *mut c_void,
    subscriptions: &mut Vec<Subscription>,
) {
    let already = subscriptions.iter().any(|subscription| {
        matches!(subscription, Subscription::Collection { source: existing, .. }
            if existing.get().is_some_and(|existing| existing.same(source)))
    });
    if already {
        return;
    }
    let token = source.subscribe_framework_collection(callback, ctx);
    if token != 0 {
        subscriptions.push(Subscription::Collection {
            source: held.clone(),
            token,
        });
    }
}

/// The source holding the leaf step (the path walked without subscribing), or `None` when an
/// intermediate is null or missing.
fn leaf_source<'a>(
    root: &BindingSource,
    steps: &'a [PathStep],
) -> Option<(BindingSource, &'a PathStep)> {
    let (leaf, parents) = steps.split_last()?;
    let mut source = root.clone();
    for step in parents {
        let value = match step {
            PathStep::Property { name } => source.get(name).ok().flatten(),
            PathStep::AttachedProperty { owner, name } => match &source {
                BindingSource::Object(object) => {
                    property_by_name(*owner, name).map(|property| object.get_value(property))
                }
                BindingSource::Bindable(_) => None,
            },
            PathStep::IntIndexer(position) => {
                source.get_index(&IndexKey::Int(*position)).ok().flatten()
            }
            PathStep::StringIndexer(key) => {
                source.get_index(&IndexKey::String(key.clone())).ok().flatten()
            }
        };
        source = value.as_ref().and_then(BindingSource::from_value)?;
    }
    Some((source, leaf))
}

/// Writes `value` to the path's leaf (WinUI `PropertyPathListener::SetValue`, the TwoWay
/// source update). `Unsupported` when an intermediate is missing.
pub(crate) fn set_leaf(
    root: &BindingSource,
    steps: &[PathStep],
    value: Value,
) -> Result<(), SourceError> {
    let (source, leaf) = leaf_source(root, steps).ok_or(SourceError::Unsupported)?;
    match leaf {
        PathStep::Property { name } => source.set(name, value),
        PathStep::AttachedProperty { owner, name } => match &source {
            BindingSource::Object(object) => {
                let property = property_by_name(*owner, name).ok_or(SourceError::Unsupported)?;
                object.set_value(property, value).map_err(SourceError::Property)
            }
            BindingSource::Bindable(_) => Err(SourceError::Unsupported),
        },
        PathStep::IntIndexer(position) => source.set_index(&IndexKey::Int(*position), value),
        PathStep::StringIndexer(key) => source.set_index(&IndexKey::String(key.clone()), value),
    }
}

/// The leaf's declared dependency property, when the leaf source is a dependency object
/// (WinUI `GetLeafType`); `None` for view-model and indexer leaves (type unknown).
pub(crate) fn leaf_property(root: &BindingSource, steps: &[PathStep]) -> Option<PropertyIndex> {
    let (source, leaf) = leaf_source(root, steps)?;
    let BindingSource::Object(object) = &source else {
        return None;
    };
    match leaf {
        PathStep::Property { name } => property_by_name(object.type_index(), name),
        PathStep::AttachedProperty { owner, name } => property_by_name(*owner, name),
        PathStep::IntIndexer(_) | PathStep::StringIndexer(_) => None,
    }
}
