//! D-09 font source: a fontique collection with committed-font injection, optional system
//! enumeration behind the `system-fonts` feature, and per-script fallback lists taken from
//! Uno's `FontFallback` maps.
//!
//! This is the D-09 adapter, not a port of a single upstream file. Uno's backend provider
//! (`SkiaFontProvider.MatchFamily`/`MatchCharacterAsync`) matches a family through SkiaSharp
//! and resolves a codepoint through the system font manager plus `FontFallback`; on desktop
//! that role is fontique's (D-09). The committed collection is what tests and golden captures
//! use (D-08): the caller passes font bytes it already read (`uno-text` never opens a file,
//! D-18) and no system fonts are enumerated.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use fontique::{
    Attributes, Blob, Collection, CollectionOptions, FallbackKey, FamilyId, FontStyle as FqStyle,
    FontWeight as FqWeight, FontWidth, QueryStatus, Script as FqScript, SourceCache,
};
use icu_properties::CodePointMapData;
use icu_properties::props::Script as IcuScript;
use uno_gfx::{FontStretch, FontStyle, FontWeight};

use crate::font_fallback;

/// `FeatureConfiguration.Font.DefaultTextFontFamily` (Uno `FeatureConfiguration.cs:197`).
pub const DEFAULT_FONT_FAMILY: &str = "Segoe UI";

thread_local! {
    /// The UI thread's installed font collection (D-09). Hosts install it once per UI thread;
    /// the core never enumerates or opens fonts on its own (D-18).
    /// Thread end: it has fonts and nothing of an app.
    static INSTALLED_FONT_SOURCE: RefCell<Option<FontSource>> = const { RefCell::new(None) };
}

/// Installs `source` as the current UI thread's font collection. Replacing it drops the
/// previous collection.
pub fn install_font_source(source: FontSource) {
    INSTALLED_FONT_SOURCE.with(|slot| *slot.borrow_mut() = Some(source));
}

/// Runs `f` with the current UI thread's installed font collection, or returns `None` when no
/// source is installed.
pub fn with_font_source<R>(f: impl FnOnce(&mut FontSource) -> R) -> Option<R> {
    INSTALLED_FONT_SOURCE.with(|slot| slot.borrow_mut().as_mut().map(f))
}

/// Whether a font collection is installed on the current thread.
pub fn has_font_source() -> bool {
    INSTALLED_FONT_SOURCE.with(|slot| slot.borrow().is_some())
}

/// A face selected from a [`FontSource`]: the raw sfnt bytes and the family name fontique
/// matched. The caller turns it into a backend `FontFace` through its `FontProvider`.
#[derive(Clone, Debug)]
pub struct ResolvedFont {
    /// The face's raw sfnt bytes.
    pub bytes: Arc<[u8]>,
    /// The matched family name (also the hint for collection faces).
    pub family: String,
}

/// fontique-backed font collection and fallback policy (D-09).
pub struct FontSource {
    collection: Collection,
    source_cache: SourceCache,
    first_family: Option<String>,
    fallbacks_registered: bool,
}

impl FontSource {
    /// A collection of committed font bytes with no system fonts (D-08).
    ///
    /// The caller reads the font files; `uno-text` never does (D-18). Registration order sets
    /// the final default-chain fallback: the first registered family.
    pub fn committed(fonts: Vec<Vec<u8>>) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let mut first_family = None;
        for bytes in fonts {
            if bytes.is_empty() {
                continue;
            }
            let registered = collection.register_fonts(Blob::from(bytes), None);
            for (family_id, _) in registered {
                if first_family.is_none() {
                    first_family = collection.family_name(family_id).map(str::to_owned);
                }
            }
        }
        let mut source = Self {
            collection,
            source_cache: SourceCache::default(),
            first_family,
            fallbacks_registered: false,
        };
        source.register_fallbacks();
        source
    }

    /// The desktop collection: fontique's system enumeration (D-09).
    #[cfg(feature = "system-fonts")]
    pub fn system() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        collection.load_system_fonts();
        let mut source = Self {
            collection,
            source_cache: SourceCache::default(),
            first_family: None,
            fallbacks_registered: false,
        };
        source.register_fallbacks();
        source
    }

    /// Registers Uno's per-script fallback family lists from `font_fallback` with the
    /// collection (the families that exist in the collection are kept; fontique skips the rest).
    fn register_fallbacks(&mut self) {
        if self.fallbacks_registered {
            return;
        }
        self.fallbacks_registered = true;
        let scripts = CodePointMapData::<IcuScript>::new();
        let mut seen: HashSet<FqScript> = HashSet::new();
        for (start, end, families) in font_fallback::coverage_ranges() {
            let mut script = char::from_u32(start)
                .map(|ch| scripts.get(ch))
                .unwrap_or(IcuScript::Unknown);
            if matches!(script, IcuScript::Inherited | IcuScript::Unknown) {
                // A range may start on an inherited mark; look a little ahead for its script.
                for cp in start..end.min(start.saturating_add(32)) {
                    let Some(ch) = char::from_u32(cp) else { continue };
                    let candidate = scripts.get(ch);
                    if !matches!(
                        candidate,
                        IcuScript::Inherited | IcuScript::Unknown | IcuScript::Common
                    ) {
                        script = candidate;
                        break;
                    }
                }
            }
            if matches!(script, IcuScript::Inherited | IcuScript::Unknown) {
                continue;
            }
            let iso: icu_locale::subtags::Script = script.into();
            let Ok(fq_script) = FqScript::parse(iso.as_str()) else {
                continue;
            };
            if !seen.insert(fq_script) {
                continue;
            }
            let mut ids: Vec<FamilyId> = families
                .iter()
                .map(|&family| font_fallback::local_family_name(family, None))
                .filter_map(|family| self.collection.family_id(family))
                .collect();
            if fq_script == FqScript::COMMON
                && let Some(id) = self.collection.family_id(font_fallback::EMOJI_FALLBACK_FAMILY)
            {
                ids.push(id);
            }
            ids.dedup();
            if !ids.is_empty() {
                self.collection
                    .set_fallbacks(FallbackKey::new(fq_script, None), ids.into_iter());
            }
        }
        // Emoji codepoints are Common script; make sure the emoji family is in Common's list
        // even if no map range registered Common.
        if let Some(id) = self.collection.family_id(font_fallback::EMOJI_FALLBACK_FAMILY) {
            let mut ids: Vec<FamilyId> = self
                .collection
                .fallback_families(FallbackKey::new(FqScript::COMMON, None))
                .collect();
            if !ids.contains(&id) {
                ids.push(id);
                self.collection
                    .set_fallbacks(FallbackKey::new(FqScript::COMMON, None), ids.into_iter());
            }
        }
    }

    /// Matches `family` at the requested style, or `None` when the collection has no such
    /// family.
    pub fn match_family(
        &mut self,
        family: &str,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<ResolvedFont> {
        if family.is_empty() {
            return None;
        }
        let mut picked: Option<(Blob<u8>, FamilyId)> = None;
        {
            let mut query = self.collection.query(&mut self.source_cache);
            query.set_attributes(attributes(weight, stretch, style));
            query.set_families([family]);
            query.matches_with(|font| {
                picked = Some((font.blob.clone(), font.family.0));
                QueryStatus::Stop
            });
        }
        let (blob, family_id) = picked?;
        Some(self.resolved(blob, family_id, family))
    }

    /// Resolves a fallback face that covers `codepoint` through Uno's fallback maps and
    /// fontique's selection among them (D-09).
    pub fn match_codepoint(
        &mut self,
        codepoint: u32,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<ResolvedFont> {
        let ch = char::from_u32(codepoint)?;
        let icu_script = CodePointMapData::<IcuScript>::new().get(ch);
        let iso: icu_locale::subtags::Script = icu_script.into();
        let script = FqScript::parse(iso.as_str()).ok()?;
        let mut picked: Option<(Blob<u8>, FamilyId)> = None;
        {
            let mut query = self.collection.query(&mut self.source_cache);
            query.set_attributes(attributes(weight, stretch, style));
            query.set_fallbacks(FallbackKey::new(script, None));
            query.matches_with(|font| {
                if !font.in_unicode_range(codepoint) {
                    return QueryStatus::Continue;
                }
                let Some(charmap) = font.charmap() else {
                    return QueryStatus::Continue;
                };
                match charmap.map(codepoint) {
                    Some(glyph) if glyph != 0 => {
                        picked = Some((font.blob.clone(), font.family.0));
                        QueryStatus::Stop
                    }
                    _ => QueryStatus::Continue,
                }
            });
        }
        let (blob, family_id) = picked?;
        Some(self.resolved(blob, family_id, ""))
    }

    /// The final default-chain fallback: the first committed family, or the first family in
    /// the collection (system mode).
    pub fn default_family(&mut self) -> Option<String> {
        if self.first_family.is_some() {
            return self.first_family.clone();
        }
        self.collection.family_names().next().map(str::to_owned)
    }

    fn resolved(&mut self, blob: Blob<u8>, family_id: FamilyId, fallback_name: &str) -> ResolvedFont {
        let family = self
            .collection
            .family_name(family_id)
            .unwrap_or(fallback_name)
            .to_owned();
        ResolvedFont {
            bytes: Arc::from(blob.as_ref()),
            family,
        }
    }
}

fn attributes(weight: FontWeight, stretch: FontStretch, style: FontStyle) -> Attributes {
    Attributes::new(fq_width(stretch), fq_style(style), fq_weight(weight))
}

fn fq_weight(weight: FontWeight) -> FqWeight {
    FqWeight::new(f32::from(weight.0))
}

fn fq_style(style: FontStyle) -> FqStyle {
    match style {
        FontStyle::Normal => FqStyle::Normal,
        FontStyle::Oblique => FqStyle::Oblique(None),
        FontStyle::Italic => FqStyle::Italic,
    }
}

fn fq_width(stretch: FontStretch) -> FontWidth {
    match stretch {
        FontStretch::UltraCondensed => FontWidth::ULTRA_CONDENSED,
        FontStretch::ExtraCondensed => FontWidth::EXTRA_CONDENSED,
        FontStretch::Condensed => FontWidth::CONDENSED,
        FontStretch::SemiCondensed => FontWidth::SEMI_CONDENSED,
        FontStretch::Normal => FontWidth::NORMAL,
        FontStretch::SemiExpanded => FontWidth::SEMI_EXPANDED,
        FontStretch::Expanded => FontWidth::EXPANDED,
        FontStretch::ExtraExpanded => FontWidth::EXTRA_EXPANDED,
        FontStretch::UltraExpanded => FontWidth::ULTRA_EXPANDED,
    }
}
