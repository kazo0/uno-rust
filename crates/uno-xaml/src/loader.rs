//! The runtime XAML loader (XAML-04): `XamlReader.Load` and the URI entry points.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/XamlReader.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/XamlReader.cs
//! Implements: Microsoft.UI.Xaml.Markup.XamlReader
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/ItemsControlTests/Given_ItemsControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//!
//! `XamlReader::load` parses with the untrusted limits (`ParseOptions::untrusted`, 06-01)
//! through the shared front end ([`crate::front_end`]) and hands its IR to
//! [`crate::object_writer`]. URIs (`ms-appx:///`, or relative to the document's base URI)
//! always pass through `uno_imaging::ms_appx::resolve` before the package provider sees them,
//! so a lookup can never leave the package root (T-06-06).

use std::cell::RefCell;
use std::fmt;

use uno_base::Strong;
use uno_props::{DependencyObject, EventIndex, MarkupExtensionError};
use uno_styling::ResourceDictionary;
use uno_styling::resource_dictionary::{XamlLoadError, install_xaml_loader};

use crate::context::ParseOptions;
use crate::error::{XamlParseError, XamlParseException};
use crate::node::SourcePos;
use crate::object_writer;
use crate::front_end::{FoldedDocument, parse_and_fold};
use crate::type_registry;

/// A load failure. Every variant carries the file, line and column it happened at;
/// `Display` is `file:line:column: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XamlError {
    /// Malformed markup, an unknown type or member, or a value that does not convert.
    Parse(XamlParseError),
    /// A markup extension failed to provide its value (`at` holds the extension's position).
    MarkupExtension {
        at: XamlParseError,
        error: MarkupExtensionError,
    },
}

impl XamlError {
    /// A positioned error in `file`.
    pub fn at(file: &str, pos: SourcePos, message: impl Into<String>) -> XamlError {
        XamlError::Parse(XamlParseError::new(file, pos, message))
    }

    /// The positioned error underneath.
    pub fn position(&self) -> &XamlParseError {
        match self {
            XamlError::Parse(error) | XamlError::MarkupExtension { at: error, .. } => error,
        }
    }

    /// The message, without the position.
    pub fn message(&self) -> &str {
        &self.position().message
    }

    /// The error as the `XamlParseException` WinUI raises, position preserved (a markup
    /// extension failure is reported at the extension, its message already names the cause).
    pub fn to_exception(&self) -> XamlParseException {
        self.position().clone()
    }

    /// `file:line:column: message`, the string `uno_last_error` reports for a failed load.
    pub fn last_error_string(&self) -> String {
        self.to_exception().to_string()
    }
}

impl From<XamlError> for XamlParseException {
    fn from(error: XamlError) -> Self {
        error.to_exception()
    }
}

impl From<XamlParseError> for XamlError {
    fn from(error: XamlParseError) -> Self {
        XamlError::Parse(error)
    }
}

impl fmt::Display for XamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.position().fmt(f)
    }
}

impl std::error::Error for XamlError {}

/// The file name errors report for a document with no URI.
const STRING_DOCUMENT: &str = "<string>";

/// Connects one event attribute of the document being loaded into `component`: adds the app's
/// handler named `handler` for `event` to `target`, or returns `false` when it has none. The
/// loader never resolves a handler name itself, so markup reaches only what this function
/// matches; `false` is a positioned load error (WinUI's `IComponentConnector.Connect`).
///
/// A handler context must not hold a strong reference to `target` or `component`.
pub type EventConnector = fn(
    component: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    event: EventIndex,
    handler: &str,
) -> bool;

/// Entry points for `Microsoft.UI.Xaml.Markup.XamlReader`.
pub struct XamlReader;

impl XamlReader {
    /// `XamlReader.Load(xaml)`: builds the object graph `text` describes. `base_uri` is the
    /// URI relative `Source` values resolve against. Uses the untrusted parse limits.
    pub fn load(text: &str, base_uri: Option<&str>) -> Result<Strong<DependencyObject>, XamlError> {
        Self::load_with_options(text, base_uri, &ParseOptions::untrusted())
    }

    /// [`XamlReader::load`] with explicit parse options (`ParseOptions::trusted_embedded` for
    /// repo-controlled embedded XAML only).
    pub fn load_with_options(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
    ) -> Result<Strong<DependencyObject>, XamlError> {
        Self::load_into_with_options(text, base_uri, options, None)
    }

    /// As `load_with_options`, populating an already activated component when supplied.
    /// This keeps navigation identity and the document namescope on the same object.
    pub fn load_into_with_options(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
        into: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, XamlError> {
        Self::load_text(text, base_uri, options, into, None)
    }

    /// As `load_into_with_options` for an existing `component`, connecting the document's event
    /// attributes through `connector`.
    pub fn load_into_with_events(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
        component: &Strong<DependencyObject>,
        connector: EventConnector,
    ) -> Result<(), XamlError> {
        Self::load_text(text, base_uri, options, Some(component), Some(connector)).map(drop)
    }

    fn load_text(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
        into: Option<&Strong<DependencyObject>>,
        connector: Option<EventConnector>,
    ) -> Result<Strong<DependencyObject>, XamlError> {
        install_styling_loader();
        let folded = Self::parse_for_load(text, base_uri, options)?;
        object_writer::write_document(folded, base_uri, into, options.drop_unresolved_entries, connector)
    }

    /// The IR [`XamlReader::load_with_options`] builds from: exactly its call into the shared
    /// front end ([`parse_and_fold`]), with the same file name. `uno-xamlc`'s IR equivalence
    /// test compares this against the compiler's entry (XAML-06).
    pub fn parse_for_load(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
    ) -> Result<FoldedDocument, XamlError> {
        parse_and_fold(text, base_uri.unwrap_or(STRING_DOCUMENT), options)
    }

    /// Loads the XAML file at `uri` (`ms-appx:///...`) from the registered package provider.
    pub fn load_from_uri(uri: &str) -> Result<Strong<DependencyObject>, XamlError> {
        install_styling_loader();
        load_uri_into(uri, None, None)
    }
}

/// `Application.LoadComponent(component, uri)` for a page with event attributes: each one is
/// connected through `connector`, now and in every later template instance and lazy resource.
pub fn load_component_with_events(
    component: &Strong<DependencyObject>,
    uri: &str,
    connector: EventConnector,
) -> Result<(), XamlError> {
    install_styling_loader();
    load_uri_into(uri, Some(component), Some(connector)).map(drop)
}

/// `ResourceDictionary` from XAML text: the root element must be a `ResourceDictionary`.
pub fn load_dictionary_from_string(
    text: &str,
    base_uri: Option<&str>,
) -> Result<Strong<DependencyObject>, XamlError> {
    install_styling_loader();
    let root = XamlReader::load(text, base_uri)?;
    expect_dictionary(root, base_uri.unwrap_or(STRING_DOCUMENT))
}

/// `ResourceDictionary` from the package file at `uri`.
pub fn load_dictionary_from_uri(uri: &str) -> Result<Strong<DependencyObject>, XamlError> {
    install_styling_loader();
    let root = load_uri_into(uri, None, None)?;
    expect_dictionary(root, uri)
}

fn expect_dictionary(
    root: Strong<DependencyObject>,
    file: &str,
) -> Result<Strong<DependencyObject>, XamlError> {
    if ResourceDictionary::is_resource_dictionary(&root) {
        Ok(root)
    } else {
        Err(XamlError::at(
            file,
            SourcePos { file: 0, line: 1, column: 1 },
            "the document root is not a ResourceDictionary",
        ))
    }
}

/// Installs this crate's URI loader into `uno-styling` (`ResourceDictionary.Source`,
/// `Application.LoadComponent`). The loader entry points call it; hosts call it once at
/// startup so `Application::load_component` works before any other XAML load.
pub fn install_styling_loader() {
    install_xaml_loader(load_uri_entry);
    uno_binding::dynamic_value_converter::install_string_object_converter(type_registry::convert_string_to_object);
    uno_styling::install_string_converter(type_registry::convert_string);
}

/// The `uno-styling` seam entry point.
fn load_uri_entry(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, XamlLoadError> {
    load_uri_into(uri, into, None).map_err(|error| {
        let at = error.position();
        XamlLoadError {
            file: at.file.clone(),
            line: at.line,
            column: at.column,
            message: at.message.clone(),
        }
    })
}

/// Parses the package file at `uri` and builds it (into `into` when given).
pub(crate) fn load_uri_into(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
    connector: Option<EventConnector>,
) -> Result<Strong<DependencyObject>, XamlError> {
    let text = package_text(uri)?;
    let folded = parse_and_fold(text, uri, &ParseOptions::untrusted())?;
    // A document that (transitively) loads itself through `Source` would never finish.
    let reentered = LOADING.with(|loading| {
        let mut loading = loading.borrow_mut();
        let reentered = loading.iter().any(|open| open == uri);
        if !reentered {
            loading.push(uri.to_owned());
        }
        reentered
    });
    if reentered {
        return Err(XamlError::at(uri, SourcePos::default(), format!("'{uri}' is already being loaded (Source cycle)")));
    }
    let result = object_writer::write_document(folded, Some(uri), into, false, connector);
    LOADING.with(|loading| loading.borrow_mut().pop());
    result
}

thread_local! {
    /// URIs whose documents are being built on this thread, innermost last.
    static LOADING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Resolves `uri` against `base` (the URI of the document it appears in): an absolute
/// `scheme:` URI is returned as written, `/path` is package-rooted, anything else is relative
/// to the base document's folder. The result still goes through `ms_appx::resolve` before
/// any lookup, which refuses `..` and every other escape (T-06-06).
pub fn resolve_uri(base: Option<&str>, uri: &str) -> String {
    let uri = uri.trim();
    if uri.contains(':') {
        return uri.to_owned();
    }
    if let Some(rooted) = uri.strip_prefix('/') {
        return format!("ms-appx:///{rooted}");
    }
    match base.and_then(|base| base.rsplit_once('/')) {
        Some((folder, _)) => format!("{folder}/{uri}"),
        None => format!("ms-appx:///{uri}"),
    }
}

/// The text of the package file at `uri`, resolved and root-confined.
pub(crate) fn package_text(uri: &str) -> Result<&'static str, XamlError> {
    let error = |message: String| XamlError::at(uri, SourcePos::default(), message);
    let path = uno_imaging::ms_appx::resolve(uri)
        .map_err(|e| error(format!("invalid XAML URI '{uri}': {e}")))?;
    uno_imaging::package_provider::lookup(&path)
        .ok_or_else(|| error(format!("no package file at '{uri}'")))
}
