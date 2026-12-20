//! Font details, fontique font source with Uno's fallback maps, and `ms-appx:///` custom fonts
//! (REND-03, D-08, D-09, D-10, T-03-31).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextFormatting/FontDetails.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextFormatting/FontDetailsCache.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/FontFallback.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/FontFallback.CoverageTable.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/FontFallback.Maps.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/FontFallback.Noto.cs

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use uno_gfx::{FontProvider, FontStretch, FontStyle, FontWeight};
use uno_gfx_skia::SkiaFontProvider;
use uno_imaging::{AssetLoader, LoadError, complete_load, install_asset_loader};
use uno_text::font_details_cache::{
    get_face, get_font, get_font_for_codepoint, install_font_provider, reset_font_cache,
};
use uno_text::{DEFAULT_FONT_FAMILY, FontSource};

const OPEN_SANS: &[u8] = include_bytes!("../../../tests/assets/package/Fonts/OpenSans-Regular.ttf");
const NOTO_SANS: &[u8] = include_bytes!("../../../spikes/s05-text/fonts/NotoSans-Regular.ttf");
const NOTO_ARABIC: &[u8] =
    include_bytes!("../../../spikes/s05-text/fonts/NotoSansArabic-Regular.ttf");
const NOTO_DEVANAGARI: &[u8] =
    include_bytes!("../../../spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf");
const NOTO_SC: &[u8] = include_bytes!("../../../spikes/s05-text/fonts/NotoSansSC-VF.ttf");
const NOTO_THAI: &[u8] = include_bytes!("../../../spikes/s05-text/fonts/NotoSansThai-Regular.ttf");
const NOTO_EMOJI: &[u8] =
    include_bytes!("../../../spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf");

const NORMAL: FontWeight = FontWeight::NORMAL;

fn provider() -> Arc<dyn FontProvider> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    Arc::new(SkiaFontProvider::load(&path).expect("libSkiaSharp loads"))
}

/// The committed test collection in a fixed order: Open Sans first (the default-chain fallback
/// the missing-family test expects), then the SPIKE-05 Noto set (D-08).
fn committed_source() -> FontSource {
    FontSource::committed(vec![
        OPEN_SANS.to_vec(),
        NOTO_SANS.to_vec(),
        NOTO_ARABIC.to_vec(),
        NOTO_DEVANAGARI.to_vec(),
        NOTO_SC.to_vec(),
        NOTO_THAI.to_vec(),
        NOTO_EMOJI.to_vec(),
    ])
}

fn package_root() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/assets/package"
    ))
}

thread_local! {
    static REQUESTS: RefCell<Vec<(u64, String)>> = const { RefCell::new(Vec::new()) };
    static AUTO_SERVE: RefCell<bool> = const { RefCell::new(false) };
}

extern "C" fn test_loader(_ctx: *mut c_void, request_id: u64, path_ptr: *const u8, path_len: usize) {
    // SAFETY: the core passes a live UTF-8 path slice valid for the duration of the call.
    let path =
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(path_ptr, path_len)) }
            .to_string();
    REQUESTS.with(|requests| requests.borrow_mut().push((request_id, path.clone())));
    if !AUTO_SERVE.with(|auto| *auto.borrow()) {
        return;
    }
    let result: Result<Arc<[u8]>, LoadError> = match std::fs::read(package_root().join(&path)) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    complete_load(request_id, result);
}

fn reset_loader(auto_serve: bool) {
    REQUESTS.with(|requests| requests.borrow_mut().clear());
    AUTO_SERVE.with(|auto| *auto.borrow_mut() = auto_serve);
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), test_loader));
}

fn requests() -> Vec<(u64, String)> {
    REQUESTS.with(|requests| requests.borrow().clone())
}

fn fresh(auto_serve: bool) -> FontSource {
    reset_font_cache();
    install_font_provider(provider());
    reset_loader(auto_serve);
    committed_source()
}

// ---- committed collection and default chain ----

#[test]
fn committed_family_resolves_to_committed_bytes() {
    let mut source = fresh(false);
    let face = get_face(&mut source, Some("Open Sans"), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("Open Sans is in the committed collection");
    assert_eq!(face.bytes().as_ref(), OPEN_SANS, "resolved bytes are the committed OpenSans file");
    assert_eq!(face.family_name(), "Open Sans");

    let noto = get_face(&mut source, Some("Noto Sans"), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("Noto Sans is in the committed collection");
    assert_eq!(noto.bytes().as_ref(), NOTO_SANS);
}

#[test]
fn missing_family_falls_back_to_default_chain() {
    let mut source = fresh(false);
    // No such family: default family "Segoe UI" is absent from the committed collection, so the
    // chain ends at the first committed fallback (Open Sans, registered first).
    let face = get_face(
        &mut source,
        Some("No Such Family"),
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("fallback chain never returns nothing with committed fonts");
    assert_eq!(face.bytes().as_ref(), OPEN_SANS);

    let details = get_font(
        &mut source,
        Some("No Such Family"),
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("font resolves through the default chain");
    assert_eq!(details.font().face().bytes().as_ref(), OPEN_SANS);
    assert_eq!(details.font_size(), 16.0);
    assert!(details.line_height() > 0.0, "metrics come from the backend font");
}

#[test]
fn default_family_is_segoe_ui() {
    assert_eq!(DEFAULT_FONT_FAMILY, "Segoe UI");
    let mut source = fresh(false);
    let face = get_face(&mut source, None, NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("default family chain resolves");
    assert_eq!(face.bytes().as_ref(), OPEN_SANS, "default chain ends at the first committed font");
    let auto = get_face(
        &mut source,
        Some("XamlAutoFontFamily"),
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("XamlAutoFontFamily maps to the default family");
    assert!(Arc::ptr_eq(&face, &auto), "XamlAutoFontFamily and None share the default face");
}

// ---- per-script fallback (Uno FontFallback maps) ----

#[test]
fn arabic_fallback_picks_noto_sans_arabic() {
    let mut source = fresh(false);
    let requested = get_face(&mut source, Some("Open Sans"), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("requested family");
    let codepoint = 'م' as u32; // ARABIC LETTER MEEM
    assert!(
        !requested.contains_glyph(codepoint),
        "Open Sans does not cover Arabic; the run must resolve to a fallback face"
    );
    let details = get_font_for_codepoint(
        &mut source,
        codepoint,
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Arabic fallback resolves");
    let face = details.font().face();
    assert_eq!(face.family_name(), "Noto Sans Arabic");
    assert_eq!(face.bytes().as_ref(), NOTO_ARABIC);
    assert_ne!(
        face.bytes().as_ref(),
        requested.bytes().as_ref(),
        "the run is drawn with its resolved face, not the requested family"
    );
}

#[test]
fn devanagari_fallback_picks_noto_sans_devanagari() {
    let mut source = fresh(false);
    let details = get_font_for_codepoint(
        &mut source,
        'क' as u32, // DEVANAGARI LETTER KA
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Devanagari fallback resolves");
    assert_eq!(details.font().face().family_name(), "Noto Sans Devanagari");
    assert_eq!(details.font().face().bytes().as_ref(), NOTO_DEVANAGARI);
}

#[test]
fn emoji_fallback_picks_noto_color_emoji() {
    let mut source = fresh(false);
    let details = get_font_for_codepoint(
        &mut source,
        '😀' as u32,
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("emoji fallback resolves");
    assert_eq!(details.font().face().family_name(), "Noto Color Emoji");
    assert_eq!(details.font().face().bytes().as_ref(), NOTO_EMOJI);
}

#[test]
fn cjk_fallback_picks_noto_sans_sc() {
    let mut source = fresh(false);
    let details = get_font_for_codepoint(
        &mut source,
        '木' as u32, // CJK UNIFIED IDEOGRAPH-6728
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("CJK fallback resolves");
    assert_eq!(details.font().face().family_name(), "Noto Sans SC");
    assert_eq!(details.font().face().bytes().as_ref(), NOTO_SC);
}

#[test]
fn thai_fallback_picks_noto_sans_thai() {
    let mut source = fresh(false);
    let details = get_font_for_codepoint(
        &mut source,
        'ภ' as u32, // THAI CHARACTER PHO SAMPHAO
        16.0,
        NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Thai fallback resolves");
    assert_eq!(details.font().face().family_name(), "Noto Sans Thai");
    assert_eq!(details.font().face().bytes().as_ref(), NOTO_THAI);
}

// ---- ms-appx custom fonts (D-10, T-03-31) ----

#[test]
fn ms_appx_font_issues_one_loader_request_and_resolves() {
    reset_font_cache();
    install_font_provider(provider());
    reset_loader(true);
    // Only Noto Sans is committed, so Open Sans can only come from the app package file.
    let mut source = FontSource::committed(vec![NOTO_SANS.to_vec()]);

    let family = "ms-appx:///Fonts/OpenSans-Regular.ttf#Open Sans";
    let face = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("ms-appx font resolves");
    let seen = requests();
    assert_eq!(seen.len(), 1, "exactly one loader request: {seen:?}");
    assert_eq!(seen[0].1, "Fonts/OpenSans-Regular.ttf", "normalized package path, no fragment");
    assert_eq!(face.bytes().as_ref(), OPEN_SANS);
    assert_eq!(face.family_name(), "Open Sans");

    let again = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("cached ms-appx face");
    assert!(Arc::ptr_eq(&face, &again), "the face is cached");
    assert_eq!(requests().len(), 1, "no second loader request for a cached face");
}

fn packaged_fonts(_ctx: *mut c_void, path: &uno_imaging::PackagePath) -> Option<&'static [u8]> {
    (path.as_str() == "Fonts/Embedded.ttf").then_some(OPEN_SANS)
}

#[test]
fn ms_appx_font_in_the_package_provider_resolves_synchronously_without_a_loader_request() {
    reset_font_cache();
    install_font_provider(provider());
    reset_loader(false); // the host loader never answers: only the package provider can
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), packaged_fonts);
    let mut source = FontSource::committed(vec![NOTO_SANS.to_vec()]);

    let family = "ms-appx:///Fonts/Embedded.ttf#Open Sans";
    let face = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("packaged font resolves");
    assert_eq!(face.bytes().as_ref(), OPEN_SANS, "the packaged bytes, not the default chain");
    assert_eq!(face.family_name(), "Open Sans");
    assert!(requests().is_empty(), "no asynchronous loader request: {:?}", requests());
}

#[test]
fn ms_appx_font_resolves_after_completion() {
    reset_font_cache();
    install_font_provider(provider());
    reset_loader(false); // manual completion: the host answers later
    let mut source = FontSource::committed(vec![NOTO_SANS.to_vec()]);

    let family = "ms-appx:///Fonts/OpenSans-Regular.ttf#Open Sans";
    // Before completion the default chain stands in (Uno's loading fallback).
    let pending = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("fallback while loading");
    assert_eq!(pending.bytes().as_ref(), NOTO_SANS, "default chain while the font loads");
    let seen = requests();
    assert_eq!(seen.len(), 1, "one request issued: {seen:?}");
    assert_eq!(seen[0].1, "Fonts/OpenSans-Regular.ttf");

    // A second lookup while still pending does not issue another request.
    let _ = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal);
    assert_eq!(requests().len(), 1, "still one request in flight");

    assert!(
        complete_load(seen[0].0, Ok(Arc::from(OPEN_SANS))),
        "the request id belongs to the font load"
    );

    let loaded = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("resolved after completion");
    assert_eq!(loaded.bytes().as_ref(), OPEN_SANS, "after completion resolves to the loaded face");
    assert_eq!(loaded.family_name(), "Open Sans");
    assert_eq!(requests().len(), 1);
}

#[test]
fn ms_appx_font_traversal_is_rejected() {
    reset_font_cache();
    install_font_provider(provider());
    reset_loader(true);
    let mut source = FontSource::committed(vec![NOTO_SANS.to_vec()]);

    for family in [
        "ms-appx:///../Fonts/OpenSans-Regular.ttf#Open Sans",
        "ms-appx:///%2e%2e/Fonts/OpenSans-Regular.ttf#Open Sans",
        "ms-appx:///Fonts/..%2f..%2fOpenSans-Regular.ttf#Open Sans",
    ] {
        let face = get_face(&mut source, Some(family), NORMAL, FontStretch::Normal, FontStyle::Normal)
            .expect("rejected URI falls back to the default chain");
        assert_eq!(face.bytes().as_ref(), NOTO_SANS, "rejected traversal never loads: {family}");
    }
    assert!(requests().is_empty(), "the resolver refused every traversal before any load");
}

// ---- cache ----

#[test]
fn cache_returns_same_face_for_repeated_queries() {
    let mut source = fresh(false);
    let first = get_face(&mut source, Some("Open Sans"), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("face");
    let second = get_face(&mut source, Some("Open Sans"), NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("face");
    assert!(Arc::ptr_eq(&first, &second), "same face object for repeated queries");

    let weight_bold = get_face(&mut source, Some("Open Sans"), FontWeight::BOLD, FontStretch::Normal, FontStyle::Normal)
        .expect("bold query");
    assert!(
        !Arc::ptr_eq(&first, &weight_bold),
        "a different weight is a separate cache entry"
    );
}
