//! `Microsoft.UI.Xaml.Documents.TextFormatting.FontDetailsCache`: family/style/size resolution
//! to `FontDetails` with per-request caching, the default-family chain, `ms-appx:///` custom
//! font loading through the shared host loader, and per-codepoint fallback.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextFormatting/FontDetailsCache.cs
//!
//! Like Uno's static class the cache is per UI thread (a `thread_local!`). Resolution is
//! delegated to the installed `FontProvider` (bytes -> face/font) and the caller's
//! [`FontSource`] (family matching and fallback, D-09). A family naming an `ms-appx:///` URI
//! (`ms-appx:///Fonts/X.ttf#Name`, D-10) is resolved through `uno_imaging::ms_appx::resolve`
//! and requested from the installed host `AssetLoader`; the request completes later on the UI
//! thread through `uno_imaging::complete_load`, and the face is cached when the bytes arrive.
//! A traversal or otherwise invalid URI is refused by the shared resolver before any load
//! (T-03-31).
//!
//! The `.manifest` sidecar probe Uno's `ResolveManifestUriAsync` performs is not ported: it is
//! a package-file-existence probe, and the `AssetLoader` contract has no existence check.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use uno_gfx::{FontFace, FontProvider, FontStretch, FontStyle, FontWeight};

use crate::font_details::FontDetails;
use crate::font_source::{DEFAULT_FONT_FAMILY, FontSource, ResolvedFont};

/// `FontDetailsCache.MaxFontsPerGeneration`: two generations keep the size cache bounded while
/// an animation requests an unbounded number of sizes.
const MAX_FONTS_PER_GENERATION: usize = 512;

#[derive(Clone, PartialEq, Eq, Hash)]
struct FaceKey {
    name: String,
    weight: u16,
    stretch: u8,
    style: u8,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CodepointKey {
    codepoint: u32,
    weight: u16,
    stretch: u8,
    style: u8,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct UriFaceKey {
    path: String,
    hint: Option<String>,
    weight: u16,
    stretch: u8,
    style: u8,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct FontEntry {
    name: String,
    weight: u16,
    stretch: u8,
    style: u8,
    font_size: u32,
}

#[derive(Default)]
struct CacheState {
    provider: Option<Arc<dyn FontProvider>>,
    faces: HashMap<FaceKey, Option<Arc<dyn FontFace>>>,
    codepoint_faces: HashMap<CodepointKey, Option<Arc<dyn FontFace>>>,
    uri_faces: HashMap<UriFaceKey, Arc<dyn FontFace>>,
    pending_uris: HashMap<UriFaceKey, u64>,
    fonts: HashMap<FontEntry, FontDetails>,
    previous_fonts: HashMap<FontEntry, FontDetails>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static CACHE: ManuallyDrop<RefCell<CacheState>> = ManuallyDrop::new(RefCell::new(CacheState::default()));
}

/// Clears every cached face/font and uninstalls the font provider (tests, thread teardown).
pub fn reset_font_cache() {
    CACHE.with(|cache| *cache.borrow_mut() = CacheState::default());
}

/// Installs the backend `FontProvider` used to turn resolved font bytes into faces and fonts.
///
/// Installing a provider clears the caches, since cached faces belong to the old provider.
pub fn install_font_provider(provider: Arc<dyn FontProvider>) {
    CACHE.with(|cache| {
        *cache.borrow_mut() = CacheState {
            provider: Some(provider),
            ..CacheState::default()
        };
    });
}

/// Resolves `name` (a family name, or an `ms-appx:///…#Name` font URI) to a cached face.
///
/// `None` or `XamlAutoFontFamily` means the default family (`DEFAULT_FONT_FAMILY`, "Segoe UI").
/// A family the collection does not have falls through the default family chain to the first
/// committed fallback; it never panics. Repeated queries for the same family and style return
/// the same face object. An `ms-appx:///` font resolves to its loaded face once the host
/// completes the request; until then the default chain stands in.
pub fn get_face(
    source: &mut FontSource,
    name: Option<&str>,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<Arc<dyn FontFace>> {
    let name = normalize_family_name(name);
    if is_uri_family(&name) {
        return match resolve_uri_face(&name, weight, stretch, style) {
            Some(face) => Some(face),
            None => fallback_face(source, weight, stretch, style),
        };
    }
    let key = FaceKey {
        name: name.clone(),
        weight: weight.0,
        stretch: stretch_key(stretch),
        style: style_key(style),
    };
    if let Some(cached) = CACHE.with(|cache| cache.borrow().faces.get(&key).cloned()) {
        return cached;
    }
    let face = resolve_family_face(source, &name, weight, stretch, style);
    CACHE.with(|cache| cache.borrow_mut().faces.insert(key, face.clone()));
    face
}

/// Resolves `name` to a sized [`FontDetails`] (port of `FontDetailsCache.GetFont`).
///
/// The result is cached per `(name, weight, stretch, style, font_size)`; an `ms-appx:///`
/// family is not cached under its URI until its font has loaded, so a later lookup after the
/// loader completes returns the loaded font rather than the loading fallback.
pub fn get_font(
    source: &mut FontSource,
    name: Option<&str>,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<FontDetails> {
    let name = normalize_family_name(name);
    if is_uri_family(&name) {
        if let Some(face) = resolve_uri_face(&name, weight, stretch, style) {
            let entry = font_entry(&name, font_size, weight, stretch, style);
            return font_details_cached(entry, &face, font_size, weight, stretch, style);
        }
        let face = fallback_face(source, weight, stretch, style)?;
        return font_details_for_face(&face, font_size, weight, stretch, style);
    }
    let entry = font_entry(&name, font_size, weight, stretch, style);
    if let Some(details) = CACHE.with(|cache| cache.borrow().fonts.get(&entry).cloned()) {
        return Some(details);
    }
    if let Some(details) = CACHE.with(|cache| cache.borrow_mut().previous_fonts.remove(&entry)) {
        CACHE.with(|cache| cache.borrow_mut().fonts.insert(entry, details.clone()));
        return Some(details);
    }
    let face = get_face(source, Some(&name), weight, stretch, style)?;
    font_details_cached(entry, &face, font_size, weight, stretch, style)
}

/// Resolves a fallback font covering `codepoint` (port of
/// `FontDetailsCache.GetFontForCodepoint`), or `None` when no fallback face covers it.
///
/// Codepoints that resolve to the same physical face share one `Font` instance, so shaping
/// runs do not split between every glyph (Uno `SkiaFontProvider._matchedFamilyCache`).
pub fn get_font_for_codepoint(
    source: &mut FontSource,
    codepoint: u32,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<FontDetails> {
    let key = CodepointKey {
        codepoint,
        weight: weight.0,
        stretch: stretch_key(stretch),
        style: style_key(style),
    };
    let cached = CACHE.with(|cache| cache.borrow().codepoint_faces.get(&key).cloned());
    let face = match cached {
        Some(face) => face?,
        None => {
            let resolved = source.match_codepoint(codepoint, weight, stretch, style);
            let face =
                resolved.and_then(|resolved| face_from_resolved(resolved, weight, stretch, style));
            CACHE.with(|cache| {
                cache.borrow_mut().codepoint_faces.insert(key, face.clone());
            });
            face?
        }
    };
    let family = face.family_name();
    let entry = font_entry(&family, font_size, weight, stretch, style);
    font_details_cached(entry, &face, font_size, weight, stretch, style)
}

fn normalize_family_name(name: Option<&str>) -> String {
    match name {
        None => DEFAULT_FONT_FAMILY.to_owned(),
        Some(name) if name.eq_ignore_ascii_case("XamlAutoFontFamily") => {
            DEFAULT_FONT_FAMILY.to_owned()
        }
        Some(name) => name.to_owned(),
    }
}

fn is_uri_family(name: &str) -> bool {
    name.contains("://")
}

fn font_entry(
    name: &str,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> FontEntry {
    FontEntry {
        name: name.to_owned(),
        weight: weight.0,
        stretch: stretch_key(stretch),
        style: style_key(style),
        font_size: font_size.to_bits(),
    }
}

/// The family chain: requested family -> default family ("Segoe UI") -> first committed
/// fallback (`FontDetailsCache.CreateFont`).
fn resolve_family_face(
    source: &mut FontSource,
    name: &str,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<Arc<dyn FontFace>> {
    let mut resolved = source.match_family(name, weight, stretch, style);
    if resolved.is_none() && !name.eq_ignore_ascii_case(DEFAULT_FONT_FAMILY) {
        resolved = source.match_family(DEFAULT_FONT_FAMILY, weight, stretch, style);
    }
    if resolved.is_none()
        && let Some(default_family) = source.default_family()
    {
        resolved = source.match_family(&default_family, weight, stretch, style);
    }
    face_from_resolved(resolved?, weight, stretch, style)
}

fn fallback_face(
    source: &mut FontSource,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<Arc<dyn FontFace>> {
    resolve_family_face(source, DEFAULT_FONT_FAMILY, weight, stretch, style)
}

fn face_from_resolved(
    resolved: ResolvedFont,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<Arc<dyn FontFace>> {
    let provider = CACHE.with(|cache| cache.borrow().provider.clone())?;
    provider.create_face(resolved.bytes, Some(&resolved.family), weight, stretch, style)
}

/// Resolves an `ms-appx:///` family to its loaded face, or `None` while the request is in
/// flight, when no loader is installed, or when the shared resolver rejects the URI.
fn resolve_uri_face(
    name: &str,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<Arc<dyn FontFace>> {
    let (uri, hint) = match name.split_once('#') {
        Some((uri, hint)) if !uri.is_empty() => (uri, Some(hint.to_owned())),
        _ => (name, None),
    };
    let path = uno_imaging::ms_appx::resolve(uri).ok()?;
    let key = UriFaceKey {
        path: path.as_str().to_owned(),
        hint: hint.clone(),
        weight: weight.0,
        stretch: stretch_key(stretch),
        style: style_key(style),
    };
    if let Some(face) = CACHE.with(|cache| cache.borrow().uri_faces.get(&key).cloned()) {
        return Some(face);
    }
    // A font embedded in the app package (RES-07) is read synchronously through the package
    // provider; only a font no provider has goes to the asynchronous host loader.
    if let Ok((_, bytes)) = uno_imaging::ms_appx::resolve_package_asset(uri, None) {
        let face = CACHE
            .with(|cache| cache.borrow().provider.clone())
            .and_then(|provider| {
                provider.create_face(Arc::from(bytes), hint.as_deref(), weight, stretch, style)
            });
        if let Some(face) = &face {
            CACHE.with(|cache| cache.borrow_mut().uri_faces.insert(key, Arc::clone(face)));
        }
        return face;
    }
    let request_id = match CACHE.with(|cache| cache.borrow().pending_uris.get(&key).copied()) {
        Some(id) => id,
        None => {
            let id = uno_imaging::request_asset(&path)?;
            CACHE.with(|cache| cache.borrow_mut().pending_uris.insert(key.clone(), id));
            id
        }
    };
    match uno_imaging::take_asset_result(request_id) {
        Some(Ok(bytes)) => {
            let face = CACHE
                .with(|cache| cache.borrow().provider.clone())
                .and_then(|provider| {
                    provider.create_face(bytes, hint.as_deref(), weight, stretch, style)
                });
            CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                cache.pending_uris.remove(&key);
                if let Some(face) = &face {
                    cache.uri_faces.insert(key.clone(), Arc::clone(face));
                }
            });
            face
        }
        Some(Err(_)) => {
            CACHE.with(|cache| cache.borrow_mut().pending_uris.remove(&key));
            None
        }
        None => None,
    }
}

fn font_details_cached(
    entry: FontEntry,
    face: &Arc<dyn FontFace>,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<FontDetails> {
    if let Some(details) = CACHE.with(|cache| cache.borrow().fonts.get(&entry).cloned()) {
        return Some(details);
    }
    let details = font_details_for_face(face, font_size, weight, stretch, style)?;
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.fonts.len() >= MAX_FONTS_PER_GENERATION {
            cache.previous_fonts = std::mem::take(&mut cache.fonts);
        }
        cache.fonts.insert(entry, details.clone());
    });
    Some(details)
}

fn font_details_for_face(
    face: &Arc<dyn FontFace>,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<FontDetails> {
    let provider = CACHE.with(|cache| cache.borrow().provider.clone())?;
    let family = face.family_name();
    let font = provider.create_font(
        face.bytes(),
        Some(&family),
        weight,
        stretch,
        style,
        font_size,
    )?;
    Some(FontDetails::create(font, font_size))
}

fn stretch_key(stretch: FontStretch) -> u8 {
    match stretch {
        FontStretch::UltraCondensed => 1,
        FontStretch::ExtraCondensed => 2,
        FontStretch::Condensed => 3,
        FontStretch::SemiCondensed => 4,
        FontStretch::Normal => 5,
        FontStretch::SemiExpanded => 6,
        FontStretch::Expanded => 7,
        FontStretch::ExtraExpanded => 8,
        FontStretch::UltraExpanded => 9,
    }
}

fn style_key(style: FontStyle) -> u8 {
    match style {
        FontStyle::Normal => 0,
        FontStyle::Oblique => 1,
        FontStyle::Italic => 2,
    }
}
