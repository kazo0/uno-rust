//! `Microsoft.UI.Xaml.Media.ImageSource` and `Microsoft.UI.Xaml.Media.Imaging.BitmapSource`:
//! the abstract image-source base classes and the URI normalization Uno applies to every
//! source string (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.crossruntime.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlFilePathHelper.shared.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp
//! Implements: Microsoft.UI.Xaml.Media.ImageSource, Microsoft.UI.Xaml.Media.Imaging.BitmapSource
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_BITMAPSOURCE, TYPE_DEPENDENCYOBJECT, TYPE_IMAGESOURCE};
use uno_props::ClassVTable;
use uno_types::Uri;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static IMAGE_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGESOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static BITMAP_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BITMAPSOURCE),
    base: Some(&IMAGE_SOURCE_VTABLE),
    ..ClassVTable::EMPTY
};

const MS_APPX_SCHEME: &str = "ms-appx";
const MS_RESOURCE_SCHEME: &str = "ms-resource";
const MS_RESOURCE_FILES_FOLDER: &str = "files/";

/// Entry points for `Microsoft.UI.Xaml.Media.ImageSource` (abstract in the API model).
pub struct ImageSource;

impl ImageSource {
    /// The class vtable, for base chaining (`BitmapSource` -> `ImageSource` -> `DependencyObject`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_SOURCE_VTABLE
    }

    /// Uno `ImageSource.TryCreateUriFromString`: normalizes an app-relative or absolute source
    /// string to an absolute URI.
    ///
    /// A leading `/` or a relative string becomes `ms-appx:///…`; backslashes act as separators
    /// (as .NET's `Uri(..., UriKind.RelativeOrAbsolute)` accepts); an absolute URI is kept (with
    /// `ms-resource:///Files/…` rewritten to `ms-appx:///…`). Returns `None` for an empty or
    /// unparseable string.
    pub fn try_create_uri_from_string(url: &str) -> Option<Uri> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        // .NET's `Uri` constructor escapes spaces (`%20`) instead of rejecting them; the
        // `ms-appx` resolver percent-decodes the path again.
        let normalized = trimmed.replace('\\', "/").replace(' ', "%20");
        let prefixed = if normalized.starts_with('/') {
            format!("{MS_APPX_SCHEME}://{normalized}")
        } else {
            normalized
        };
        let parsed = Uri::parse(&prefixed).ok()?;
        let absolute = if parsed.scheme().is_empty() {
            let relative = parsed.to_string();
            let relative = relative.trim_start_matches('/');
            Uri::parse(&format!("{MS_APPX_SCHEME}:///{relative}")).ok()?
        } else {
            parsed
        };
        Some(normalize_ms_resource_files_uri(absolute))
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.Imaging.BitmapSource` (abstract in the API model).
pub struct BitmapSource;

impl BitmapSource {
    /// The class vtable, for base chaining (`BitmapImage` -> `BitmapSource` -> `ImageSource`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &BITMAP_SOURCE_VTABLE
    }
}

/// Uno `XamlFilePathHelper.NormalizeMsResourceFilesUri`: rewrites the MRT local-file form
/// `ms-resource:///Files/logo.png` to `ms-appx:///logo.png`. Any other URI is returned as is;
/// an authority (another package) or a path outside `Files/` is left untouched.
pub fn normalize_ms_resource_files_uri(uri: Uri) -> Uri {
    if uri.scheme() != MS_RESOURCE_SCHEME || !uri.host().is_empty() {
        return uri;
    }
    let trimmed = uri.path().trim_start_matches('/');
    if trimmed.len() < MS_RESOURCE_FILES_FOLDER.len()
        || !trimmed[..MS_RESOURCE_FILES_FOLDER.len()].eq_ignore_ascii_case(MS_RESOURCE_FILES_FOLDER)
    {
        return uri;
    }
    let remainder = &trimmed[MS_RESOURCE_FILES_FOLDER.len()..];
    let mut rebuilt = format!("{MS_APPX_SCHEME}:///{remainder}");
    if let Some(query) = uri.query() {
        rebuilt.push('?');
        rebuilt.push_str(query);
    }
    if let Some(fragment) = uri.fragment() {
        rebuilt.push('#');
        rebuilt.push_str(fragment);
    }
    Uri::parse(&rebuilt).unwrap_or(uri)
}
