//! Shared corpus metrics (10-04-3): stub.

/// Exports the corpus metrics (stub).
pub fn export(_provider: &std::sync::Arc<dyn uno_gfx::FontProvider>, _faces: &[(&str, &[u8])], _source: &mut uno_text::FontSource) -> String {
    String::from("{}")
}
