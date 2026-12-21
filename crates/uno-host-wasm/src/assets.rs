//! Committed package assets for the browser (10-04-3): stub.

/// One committed face.
#[derive(Clone, Copy, Debug)]
pub struct CommittedFace {
    /// Package path.
    pub path: &'static str,
    /// Repository source.
    pub source: &'static str,
    /// SHA-256, hex.
    pub sha256: &'static str,
}

/// The committed faces (stub).
pub const COMMITTED: [CommittedFace; 0] = [];

/// SHA-256 (stub).
pub fn sha256(_bytes: &[u8]) -> [u8; 32] {
    [0; 32]
}

/// Verifies the committed faces (stub).
pub fn verify(_faces: &[(&str, &[u8])]) -> Result<(), String> {
    Err("not implemented".into())
}

/// The text faces in registration order (stub).
pub fn text_faces<'a>(_faces: &[(&str, &'a [u8])]) -> Vec<&'a [u8]> {
    Vec::new()
}
