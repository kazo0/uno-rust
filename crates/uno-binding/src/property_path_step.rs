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

use uno_meta::metadata_api::property_by_name;
use uno_props::{Value, VectorChangedFn};

use crate::bindable_object::{
    BindingSource, IndexKey, PropertyChangeFn, subscribe_property_observer,
    unsubscribe_property_observer,
};
use crate::property_path_parser::PathStep;

/// One live subscription held by a listener, so it can unsubscribe before re-evaluating.
pub(crate) enum Subscription {
    Property {
        source: BindingSource,
        name: Rc<str>,
        token: u64,
    },
    Attached {
        token: u64,
    },
    Collection {
        source: BindingSource,
        token: u64,
    },
}

impl Subscription {
    pub(crate) fn unsubscribe(&self) {
        match self {
            Subscription::Property { source, name, token } => source.unsubscribe(name, *token),
            Subscription::Attached { token, .. } => unsubscribe_property_observer(*token),
            Subscription::Collection { source, token } => source.unsubscribe_collection(*token),
        }
    }
}

/// Evaluates `steps` starting at `root`, recording one subscription per reached step into
/// `subscriptions`. Returns the leaf value, or `None` when the path is unset.
pub(crate) fn evaluate_path(
    root: &BindingSource,
    steps: &[PathStep],
    listener_ctx: *mut c_void,
    property_callback: PropertyChangeFn,
    collection_callback: VectorChangedFn,
    subscriptions: &mut Vec<Subscription>,
) -> Option<Value> {
    let mut source = root.clone();
    let mut value: Option<Value> = None;

    for (index, step) in steps.iter().enumerate() {
        let step_value = match step {
            PathStep::Property { name } => {
                let result = source.get(name).ok().flatten();
                let token = source.subscribe(name, property_callback, listener_ctx);
                if token != 0 {
                    subscriptions.push(Subscription::Property {
                        source: source.clone(),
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
                    None => None,
                },
                // A view-model has no dependency properties to attach to.
                BindingSource::Bindable(_) => None,
            },
            PathStep::IntIndexer(position) => {
                let result = source.get_index(&IndexKey::Int(*position)).ok().flatten();
                subscribe_collection_once(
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
        match value.as_ref().and_then(BindingSource::from_value) {
            Some(next) => source = next,
            None => {
                // Null or scalar intermediate: the path resolves to no value.
                value = None;
                break;
            }
        }
    }

    value
}

fn subscribe_collection_once(
    source: &BindingSource,
    callback: VectorChangedFn,
    ctx: *mut c_void,
    subscriptions: &mut Vec<Subscription>,
) {
    let already = subscriptions.iter().any(|subscription| {
        matches!(subscription, Subscription::Collection { source: existing, .. } if existing.same(source))
    });
    if already {
        return;
    }
    let token = source.subscribe_collection(callback, ctx);
    if token != 0 {
        subscriptions.push(Subscription::Collection {
            source: source.clone(),
            token,
        });
    }
}
