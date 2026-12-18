//! `x:Uid` expansion (RES-07): the `.resw` entries named `<Uid>.<Property>` set the matching
//! properties of the element that carries the `x:Uid`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/Helpers/MarkupHelper.cs
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriter.cpp
//!
//! WinUI reads every entry under the uid's resource subtree and applies each one whose member
//! resolves on the element, after the element's own attributes (so a localized value wins).
//! Uno's generator does the same at build time from the `.resw` keys. A key whose member does
//! not exist on the element is ignored, as both do. Members are written `Text`, attached
//! `AutomationProperties.Name`, or with a namespace `[using:Ns]Owner.Member`.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_props::diagnostics::{self, DiagnosticKind};

use uno_appmodel::ResourceLoader;

use crate::loader::XamlError;
use crate::node::SourcePos;
use crate::object_writer::{Env, convert_text};
use crate::type_registry;

/// `/File/Uid` names the loader `File`; a bare uid uses the default loader.
fn split_loader(uid: &str) -> (ResourceLoader, &str) {
    match uid.strip_prefix('/').and_then(|rest| rest.split_once('/')) {
        Some((file, uid)) => (ResourceLoader::get_for_current_view(Some(file)), uid),
        None => (ResourceLoader::get_for_current_view(None), uid),
    }
}

/// Applies the `.resw` entries for `uid` to `object`.
pub(crate) fn apply_xuid(
    object: &Strong<DependencyObject>,
    uid: &str,
    pos: SourcePos,
    env: &Env<'_>,
) -> Result<(), XamlError> {
    let (loader, uid) = split_loader(uid.trim());
    let fail = |message: String| env.doc.error(pos, format!("x:Uid '{uid}': {message}"));
    let suffixes = loader.suffixes_for(uid).map_err(|e| fail(e.to_string()))?;
    if suffixes.is_empty() {
        diagnostics::record(
            DiagnosticKind::ResourceUnresolved,
            object,
            None,
            uid,
            "no resource entries for this x:Uid",
        );
        return Ok(());
    }
    let ns = env.doc.namespace(None);
    for suffix in suffixes {
        let member = match suffix.strip_prefix('[').and_then(|s| s.split_once(']')) {
            Some((_using, member)) => member,
            None => suffix.as_str(),
        };
        let Some(prop) = type_registry::resolve_member(ns, Some(object.type_index()), member) else {
            continue;
        };
        let text = loader
            .lookup(&format!("{uid}.{suffix}"))
            .map_err(|e| fail(e.to_string()))?
            .unwrap_or_default();
        let value = convert_text(object, prop, &text).map_err(|m| fail(format!("{suffix}: {m}")))?;
        object
            .set_value(prop, value)
            .map_err(|e| fail(format!("{suffix}: {e:?}")))?;
    }
    Ok(())
}
