//! `x:Uid` expansion (RES-07): the `.resw` entries named `<Uid>.<Property>` set the matching
//! properties of the element that carries the `x:Uid`. Also `ms-resource:` attribute values and
//! the package check of `ms-appx:///` font families.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/Helpers/MarkupHelper.cs
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriter.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs
//!
//! WinUI reads every entry under the uid's resource subtree and applies each one whose member
//! resolves on the element, after the element's own attributes (so a localized value wins).
//! Uno's generator does the same at build time from the `.resw` keys. A key whose member does
//! not exist on the element is ignored, as both do. Members are written `Text`, attached
//! `AutomationProperties.Name`, or with a namespace `[using:Ns]Owner.Member`.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_props::diagnostics::{self, DiagnosticKind};

use uno_appmodel::{ResourceLoader, ResourceUri, resolve_resource_uri};
use uno_imaging::{AssetError, resolve_package_asset};
use uno_meta::metadata_api::{self, PropertyIndex};
use uno_meta::tables::TYPE_FONTFAMILY;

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

fn has_scheme(text: &str, scheme: &str) -> bool {
    text.get(..scheme.len()).is_some_and(|head| head.eq_ignore_ascii_case(scheme))
}

/// The `ms-resource:` URI an attribute value holds. `None` when `text` is something else.
pub(crate) fn ms_resource_uri(text: &str) -> Result<Option<ResourceUri>, String> {
    let text = text.trim();
    if !has_scheme(text, "ms-resource:") {
        return Ok(None);
    }
    resolve_resource_uri(text).map(Some).map_err(|e| format!("ms-resource '{text}': {e}"))
}

/// An `ms-resource:` attribute value: the string it names (empty, with a strict diagnostic,
/// when the key is missing), or `ms-appx:///<path>` for a `/Files/` URI so the property's own
/// converter loads the asset. `None` when `text` is not an `ms-resource:` URI.
pub(crate) fn resolve_ms_resource(object: &DependencyObject, text: &str) -> Result<Option<String>, String> {
    let Some(uri) = ms_resource_uri(text)? else {
        return Ok(None);
    };
    let text = text.trim();
    match uri {
        ResourceUri::File(path) => Ok(Some(format!("ms-appx:///{path}"))),
        ResourceUri::String { loader, key } => match loader.lookup(&key).map_err(|e| format!("ms-resource '{text}': {e}"))? {
            Some(value) => Ok(Some(value)),
            None => {
                diagnostics::record(DiagnosticKind::ResourceUnresolved, object, None, text, "no such string resource");
                Ok(Some(String::new()))
            }
        },
    }
}

/// A `FontFamily` naming `ms-appx:///Fonts/X.ttf#Name`: a URI the shared resolver refuses is a
/// load error; a file no package provider has records a strict diagnostic (the host asset
/// loader may still serve it). The font itself loads through the existing font cache, which
/// reads the package provider first. The compiler has no `object`, so nothing to record.
pub(crate) fn check_font_uri(object: Option<&DependencyObject>, prop: PropertyIndex, text: &str) -> Result<(), String> {
    let Some(info) = metadata_api::property_info(prop) else {
        return Ok(());
    };
    if info.value_type() != TYPE_FONTFAMILY {
        return Ok(());
    }
    for family in text.split(',').map(str::trim).filter(|f| has_scheme(f, "ms-appx:")) {
        match resolve_package_asset(family, None) {
            Ok(_) => {}
            Err(AssetError::Resolve(error)) => {
                return Err(format!("{} '{family}': {error}", info.name()));
            }
            Err(AssetError::NotFound(_)) => {
                if let Some(object) = object {
                    diagnostics::record(
                        DiagnosticKind::ResourceUnresolved,
                        object,
                        Some(prop),
                        family,
                        "the font file is not in the app package",
                    );
                }
            }
        }
    }
    Ok(())
}
