//! Committed package assets for the browser (10-04-3, T-10-12): the Desktop font set, the Fluent
//! symbols font and package images, verified before first layout and served from a manifest.
//!
//! Port of (the host side of `ms-appx:///` and font setup):
//!   uno@2644c82a6f src/Uno.UI.Runtime.Skia.WebAssembly.Browser/Storage/BrowserStorageFile.cs
//!     (package files served from the app's bundled content)
//!   uno@2644c82a6f src/Uno.UI/FeatureConfiguration.cs (`Font.SymbolsFont`)
//!
//! The package (`tools/wasm/build.ps1`) preloads every [`PACKAGE`] file under
//! [`PACKAGE_ROOT`] in the Emscripten file system. [`install_from_fs`] reads them once into
//! module-lifetime bytes, checks every committed face's SHA-256 ([`verify`]; a missing, empty or
//! corrupt face stops startup before any layout), installs the Skia font provider and
//! `FontSource::committed` over the seven text faces in the Desktop registration order
//! (`uno-host-headless` `COMMITTED_FONTS`), and serves `ms-appx:///` lookups from the manifest:
//! a path that is not exactly a manifest entry is `NotFound`, so traversal, encoded separators,
//! external URLs and unlisted scale variants never reach any bytes ([`resolve_uri`] adds the raw
//! URI checks). Image requests complete on the next dispatcher pump, never inside the request.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::Arc;

use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_gfx_skia::SkiaFontProvider;
use uno_imaging::ms_appx::{PackagePath, resolve};
use uno_imaging::{AssetLoader, LoadError, complete_load, install_asset_loader, request_path};
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};

use crate::HostError;

/// Where the package files are preloaded in the Emscripten file system.
pub const PACKAGE_ROOT: &str = "/package";
/// The Fluent symbols font's package path (`FeatureConfiguration.Font.SymbolsFont`).
pub const SYMBOLS_PATH: &str = "Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf";

/// One committed face: its package path, repository source and SHA-256.
#[derive(Clone, Copy, Debug)]
pub struct CommittedFace {
    /// Package path (also its `ms-appx:///` path).
    pub path: &'static str,
    /// Repository source, relative to the repository root.
    pub source: &'static str,
    /// SHA-256 of the committed bytes, lowercase hex.
    pub sha256: &'static str,
}

/// The committed faces: Open Sans, then the six SPIKE-05 faces in the Desktop registration
/// order, then the Fluent symbols font (tests/assets/package/README.md, spikes/s05-text/fonts/FONTS.md).
pub const COMMITTED: [CommittedFace; 8] = [
    CommittedFace {
        path: "Fonts/OpenSans-Regular.ttf",
        source: "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
        sha256: "6530480277da62efde047eb26e78a7e532d1cfaeec91603e68d63876b9669f0d",
    },
    CommittedFace {
        path: "Fonts/NotoSans-Regular.ttf",
        source: "spikes/s05-text/fonts/NotoSans-Regular.ttf",
        sha256: "478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823",
    },
    CommittedFace {
        path: "Fonts/NotoSansArabic-Regular.ttf",
        source: "spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
        sha256: "bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48",
    },
    CommittedFace {
        path: "Fonts/NotoSansDevanagari-Regular.ttf",
        source: "spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
        sha256: "4e3c66638958c3e2ab5d37f47a8deb89fffeb7be9985c665a519bbc7ba762313",
    },
    CommittedFace {
        path: "Fonts/NotoSansSC-VF.ttf",
        source: "spikes/s05-text/fonts/NotoSansSC-VF.ttf",
        sha256: "a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da",
    },
    CommittedFace {
        path: "Fonts/NotoSansThai-Regular.ttf",
        source: "spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
        sha256: "61cf814eec46b294d6ea4401ac295d0cecd5207bd2331dcc5a15e7301d30ee44",
    },
    CommittedFace {
        path: "Fonts/NotoColorEmoji-Regular.ttf",
        source: "spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
        sha256: "4d82a18d8d95f60ba883ce242bbadbf84a576e987745dd7ba38d71c67cff2d73",
    },
    CommittedFace {
        path: SYMBOLS_PATH,
        source: "tests/assets/package/Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf",
        sha256: "2573f53b71ebee599dfc94c60e1ea848d6d20e7e777d2c65d063822850e738b6",
    },
];

/// Package images (path, repository source): one JPEG and an image with a scale-150 variant.
/// Only these exact paths resolve; any other scale variant is `NotFound`.
pub const IMAGES: [(&str, &str); 3] = [
    ("Assets/Formats/uno-overalls.jpg", "tests/assets/package/Assets/Formats/uno-overalls.jpg"),
    ("Assets/uno-overalls.png", "tests/assets/package/Assets/uno-overalls.png"),
    ("Assets/uno-overalls.scale-150.png", "tests/assets/package/Assets/uno-overalls.scale-150.png"),
];

// ---------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4), for the committed-face check; no dependency carries one.
// ---------------------------------------------------------------------------------------------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// Adds one 64-byte block to the hash state.
///
/// Keep this a separate function with two call sites. The browser switches to optimised code only
/// on a new call, so hashing every font inside one long call stays in slow baseline code.
/// `#[inline(never)]` binds only LLVM: `wasm-opt` still inlines a function with one call site, and
/// the two loops in [`sha256`] stop that. Merging them brings back a first load of about two seconds.
#[inline(never)]
fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
        w[i] = u32::from_be_bytes(*word);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
    }
    for (state, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
        *state = state.wrapping_add(add);
    }
}

/// The SHA-256 digest of `bytes`.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut tail = bytes[bytes.len() - bytes.len() % 64..].to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend_from_slice(&bit_len.to_be_bytes());
    let whole = bytes[..bytes.len() - bytes.len() % 64].as_chunks::<64>().0;
    for block in whole {
        compress(&mut h, block);
    }
    for block in tail.as_chunks::<64>().0 {
        compress(&mut h, block);
    }
    let mut out = [0u8; 32];
    for (chunk, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *chunk = word.to_be_bytes();
    }
    out
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Checks that `faces` holds every [`COMMITTED`] face exactly once, nonempty and with its
/// committed SHA-256, and nothing else. The error names the first offending path.
pub fn verify(faces: &[(&str, &[u8])]) -> Result<(), String> {
    for (path, _) in faces {
        if !COMMITTED.iter().any(|face| face.path == *path) {
            return Err(format!("FONT_UNEXPECTED {path}"));
        }
    }
    for face in &COMMITTED {
        let mut matches = faces.iter().filter(|(path, _)| *path == face.path);
        let (Some((_, bytes)), None) = (matches.next(), matches.next()) else {
            return Err(format!("FONT_MISSING {}", face.path));
        };
        if bytes.is_empty() {
            return Err(format!("FONT_EMPTY {}", face.path));
        }
        let digest = hex(&sha256(bytes));
        if digest != face.sha256 {
            return Err(format!("FONT_HASH_MISMATCH {} {digest}", face.path));
        }
    }
    Ok(())
}

/// The seven text faces of `faces` in the Desktop registration order (the symbols font is
/// served by path, not registered as a family).
pub fn text_faces<'a>(faces: &[(&str, &'a [u8])]) -> Vec<&'a [u8]> {
    COMMITTED
        .iter()
        .filter(|face| face.path != SYMBOLS_PATH)
        .filter_map(|face| faces.iter().find(|(path, _)| *path == face.path).map(|(_, bytes)| *bytes))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The package: manifest lookups and the asset loader
// ---------------------------------------------------------------------------------------------

thread_local! {
    /// Module-lifetime package bytes by package path.
    static PACKAGE: RefCell<Vec<(&'static str, &'static [u8])>> = const { RefCell::new(Vec::new()) };
    /// Image requests waiting for the next pump.
    static REQUESTS: RefCell<VecDeque<u64>> = const { RefCell::new(VecDeque::new()) };
    /// Whether a completion work item is already posted.
    static POSTED: Cell<bool> = const { Cell::new(false) };
    /// Whether the package provider and loader are registered on this thread.
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Why a raw `ms-appx:///` URI is refused before any lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UriError {
    /// An encoded `/` or `\` (`%2F`, `%5C`): a separator must be literal.
    EncodedSeparator,
    /// Not a package URI, or one the resolver refuses (traversal, host, drive, UNC, ...).
    Resolve(String),
}

/// Resolves a raw `ms-appx:///` URI for a package lookup: encoded separators are refused, then
/// `uno_imaging::ms_appx::resolve` refuses traversal (raw or encoded), hosts, other schemes
/// (external URLs), drive letters, UNC shapes and control characters.
pub fn resolve_uri(uri: &str) -> Result<PackagePath, UriError> {
    let lower = uri.to_ascii_lowercase();
    if lower.contains("%2f") || lower.contains("%5c") {
        return Err(UriError::EncodedSeparator);
    }
    resolve(uri).map_err(|e| UriError::Resolve(e.to_string()))
}

/// The bytes of `path` when it is exactly a manifest entry.
pub fn lookup(path: &PackagePath) -> Option<&'static [u8]> {
    PACKAGE.with(|package| package.borrow().iter().find(|(entry, _)| *entry == path.as_str()).map(|(_, bytes)| *bytes))
}

fn provide_bytes(_: *mut c_void, path: &PackagePath) -> Option<&'static [u8]> {
    lookup(path)
}

/// The loader callback: queues the request; one posted work item completes every queued request
/// on the next pump, so no completion runs inside the request.
extern "C" fn load(_: *mut c_void, request_id: u64, _: *const u8, _: usize) {
    REQUESTS.with(|requests| requests.borrow_mut().push_back(request_id));
    if !POSTED.with(|posted| posted.replace(true)) {
        let posted = DispatcherQueue::get_for_current_thread()
            .is_some_and(|queue| queue.try_enqueue(DispatcherQueuePriority::Normal, complete_requests, std::ptr::null_mut()));
        if !posted {
            POSTED.with(|p| p.set(false));
        }
    }
}

extern "C" fn complete_requests(_: *mut c_void) {
    POSTED.with(|posted| posted.set(false));
    let pending: Vec<u64> = REQUESTS.with(|requests| requests.borrow_mut().drain(..).collect());
    for request_id in pending {
        let result = request_path(request_id)
            .and_then(|path| lookup(&path))
            .map(Arc::<[u8]>::from)
            .ok_or(LoadError::NotFound);
        complete_load(request_id, result);
    }
}

/// Forgets the loads of a host that is gone: its queue went with the work that answers them, and
/// nothing would post it again.
pub(crate) fn forget_requests() {
    REQUESTS.take();
    POSTED.set(false);
}

/// Installs `entries` as the package and registers its byte provider and asset loader (once per
/// thread). The bytes live for the module's lifetime.
pub fn install_package(entries: Vec<(&'static str, &'static [u8])>) {
    PACKAGE.with(|package| *package.borrow_mut() = entries);
    if !REGISTERED.with(|r| r.replace(true)) {
        uno_imaging::package_provider::install_package_bytes_provider(std::ptr::null_mut(), provide_bytes);
    }
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), load));
}

/// Verifies the committed faces in `files`, installs the Skia font provider and the committed
/// font source (seven text faces, Desktop order) and the package. Call before the first layout;
/// an error leaves no font source installed.
pub fn install(files: Vec<(&'static str, &'static [u8])>) -> Result<(), HostError> {
    let faces: Vec<(&str, &[u8])> = files.iter().filter(|(path, _)| COMMITTED.iter().any(|f| f.path == *path)).copied().collect();
    verify(&faces).map_err(HostError::Assets)?;
    let provider = SkiaFontProvider::load_default()?;
    reset_font_cache();
    install_font_provider(Arc::new(provider));
    install_font_source(FontSource::committed(text_faces(&faces).into_iter().map(<[u8]>::to_vec).collect()));
    install_package(files);
    Ok(())
}

/// Reads every [`COMMITTED`] face and [`IMAGES`] entry from `root` (the preloaded Emscripten
/// file system in the browser) into module-lifetime bytes and [`install`]s them. A missing file
/// is a missing face, so startup fails before layout.
pub fn install_from_fs(root: &str) -> Result<(), HostError> {
    let mut files = Vec::with_capacity(COMMITTED.len() + IMAGES.len());
    for path in COMMITTED.iter().map(|f| f.path).chain(IMAGES.iter().map(|(path, _)| *path)) {
        match std::fs::read(format!("{root}/{path}")) {
            // Module lifetime: the package is read once per page and never freed.
            Ok(bytes) => files.push((path, &*Box::leak(bytes.into_boxed_slice()))),
            Err(_) if COMMITTED.iter().any(|f| f.path == path) => return Err(HostError::Assets(format!("FONT_MISSING {path}"))),
            Err(error) => return Err(HostError::Assets(format!("ASSET_MISSING {path}: {error}"))),
        }
    }
    install(files)
}

/// Diagnostic packages only: the shared corpus export ([`crate::corpus::export`]) over the
/// installed package faces, provider and font source, for the `input-fonts --case fonts`
/// comparison with the Desktop export.
#[cfg(feature = "diagnostic")]
pub mod diagnostic {
    use std::cell::RefCell;
    use std::sync::Arc;

    use uno_gfx::FontProvider;
    use uno_gfx_skia::SkiaFontProvider;
    use uno_imaging::ms_appx::resolve;

    use super::{COMMITTED, lookup};

    thread_local! {
        static METRICS: RefCell<String> = const { RefCell::new(String::new()) };
    }

    /// Computes the metrics JSON; returns its byte length (`0` without a package or source).
    /// `fresh` nonzero runs the Desktop test's procedure (a new provider, an empty font cache and a
    /// new committed source over the package faces); zero runs over the app's live, warm state.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_metrics(fresh: u32) -> u32 {
        let Ok(provider) = SkiaFontProvider::load_default() else { return 0 };
        let provider: Arc<dyn FontProvider> = Arc::new(provider);
        let faces: Vec<(&str, &[u8])> = COMMITTED
            .iter()
            .filter_map(|face| resolve(&format!("ms-appx:///{}", face.path)).ok().and_then(|path| lookup(&path)).map(|bytes| (face.path, bytes)))
            .collect();
        let json = if fresh != 0 {
            uno_text::install_font_provider(Arc::clone(&provider));
            let mut source = uno_text::FontSource::committed(super::text_faces(&faces).into_iter().map(<[u8]>::to_vec).collect());
            crate::corpus::export(&provider, &faces, &mut source)
        } else {
            uno_text::with_font_source(|source| crate::corpus::export(&provider, &faces, source)).unwrap_or_default()
        };
        let len = json.len() as u32;
        METRICS.with(|m| *m.borrow_mut() = json);
        len
    }

    /// Where the last `uno_diag_metrics` JSON lives (UTF-8).
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_metrics_ptr() -> *const u8 {
        METRICS.with(|m| m.borrow().as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(bytes: &[u8]) -> &'static [u8] {
        Box::leak(bytes.to_vec().into_boxed_slice())
    }

    #[test]
    fn only_exact_manifest_entries_resolve() {
        install_package(vec![("Assets/a.png", leak(b"a")), ("Assets/a.scale-150.png", leak(b"b"))]);
        let get = |uri: &str| resolve_uri(uri).ok().and_then(|path| lookup(&path));
        assert_eq!(get("ms-appx:///Assets/a.png"), Some(&b"a"[..]));
        assert_eq!(get("ms-appx:///Assets/a.scale-150.png"), Some(&b"b"[..]), "a listed scale variant");
        assert_eq!(get("ms-appx:///Assets/a.scale-200.png"), None, "an unlisted scale variant");
        assert_eq!(get("ms-appx:///Assets/../Assets/a.png"), None);
        assert_eq!(resolve_uri("ms-appx:///Assets/%2e%2e/a.png").map(|_| ()), Err(UriError::Resolve("ms-appx URI contains a '..' path segment".into())));
        assert_eq!(resolve_uri("ms-appx:///Assets%2Fa.png"), Err(UriError::EncodedSeparator));
        assert_eq!(resolve_uri("ms-appx:///Assets%5ca.png"), Err(UriError::EncodedSeparator));
        assert!(resolve_uri("https://example.com/Assets/a.png").is_err(), "an external URL");
        assert!(resolve_uri("ms-appx://host/Assets/a.png").is_err());
        assert!(resolve_uri("ms-appx:///C:/Windows/a.png").is_err());
        assert_eq!(get("ms-appx:///Assets/missing.png"), None);
    }

    #[test]
    fn sha256_matches_known_digests_around_the_padding_boundary() {
        // Input byte i is `i % 251`; the digests come from Python's `hashlib`.
        for (len, expected) in [
            (0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            (55, "463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59"),
            (56, "da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562"),
            (63, "29af2686fd53374a36b0846694cc342177e428d1647515f078784d69cdb9e488"),
            (64, "fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108"),
            (65, "4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781"),
            (119, "da18797ed7c3a777f0847f429724a2d8cd5138e6ed2895c3fa1a6d39d18f7ec6"),
            (120, "f52b23db1fbb6ded89ef42a23ce0c8922c45f25c50b568a93bf1c075420bbb7c"),
            (1000, "4e4c294b331f7a2099a379bec34b9f9fc03dc46ab465d998f4d683da53487e6d"),
        ] {
            let bytes: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            assert_eq!(hex(&sha256(&bytes)), expected, "{len} bytes");
        }
    }

    extern "C" fn no_wake(_: *mut c_void) {}

    #[test]
    fn an_image_request_completes_on_the_next_pump_not_inside_the_request() {
        let queue = DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: no_wake,
            request_frame: no_wake,
        });
        install_package(vec![("Assets/b.png", leak(b"png"))]);
        let found = uno_imaging::request_asset(&resolve_uri("ms-appx:///Assets/b.png").expect("uri")).expect("loader");
        let missing = uno_imaging::request_asset(&resolve_uri("ms-appx:///Assets/none.png").expect("uri")).expect("loader");
        assert!(uno_imaging::take_asset_result(found).is_none(), "not completed synchronously");
        queue.pump(1).expect("pump");
        assert_eq!(uno_imaging::take_asset_result(found).expect("completed").expect("bytes").as_ref(), b"png");
        assert_eq!(uno_imaging::take_asset_result(missing), Some(Err(LoadError::NotFound)));
        assert!(uno_imaging::take_asset_result(found).is_none(), "completed once");
    }

    #[test]
    fn a_missing_face_fails_before_anything_is_installed() {
        let root = std::env::temp_dir().join(format!("uno-assets-missing-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temp dir");
        let error = install_from_fs(root.to_str().expect("utf-8 path")).expect_err("no faces");
        assert!(error.to_string().contains("FONT_MISSING Fonts/OpenSans-Regular.ttf"), "{error}");
        assert!(!uno_text::has_font_source());
        let _ = std::fs::remove_dir(root);
    }
}
