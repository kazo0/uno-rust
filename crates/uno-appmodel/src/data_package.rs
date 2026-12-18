//! `Windows.ApplicationModel.DataTransfer.DataPackage`, `DataPackageView` and
//! `StandardDataFormats` (APP-05, D-07): clipboard and share data, held entirely in the core.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/DataPackage.cs
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/DataPackageView.cs
//!   uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/StandardDataFormats.cs
//! Implements: Windows.ApplicationModel.DataTransfer.DataPackage
//! Implements: Windows.ApplicationModel.DataTransfer.DataPackageView
//! Implements: Windows.ApplicationModel.DataTransfer.StandardDataFormats
//!
//! Each format holds a string: text formats their text, `Uri`/`WebLink` the absolute URI, and
//! `Bitmap` the URI of its `RandomAccessStreamReference`. `GetView` takes a snapshot, as Uno's
//! `DataPackageView` copies the package's data. The `Get*Async` members are synchronous.

use std::collections::BTreeMap;

use crate::ApiError;

/// `Windows.ApplicationModel.DataTransfer.StandardDataFormats` (Uno's format ids).
pub mod standard_data_formats {
    /// `StandardDataFormats.Text`.
    pub const TEXT: &str = "Text";
    /// `StandardDataFormats.Uri` (the same id as `WebLink`).
    pub const URI: &str = "UniformResourceLocatorW";
    /// `StandardDataFormats.WebLink`.
    pub const WEB_LINK: &str = "UniformResourceLocatorW";
    /// `StandardDataFormats.ApplicationLink`.
    pub const APPLICATION_LINK: &str = "ApplicationLink";
    /// `StandardDataFormats.Html`.
    pub const HTML: &str = "HTML Format";
    /// `StandardDataFormats.Rtf`.
    pub const RTF: &str = "Rich Text Format";
    /// `StandardDataFormats.Bitmap`.
    pub const BITMAP: &str = "Bitmap";
    /// `StandardDataFormats.StorageItems`.
    pub const STORAGE_ITEMS: &str = "Shell IDList Array";
}

use standard_data_formats as formats;

/// `Windows.ApplicationModel.DataTransfer.DataPackage`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataPackage {
    data: BTreeMap<String, String>,
    requested_operation: u32,
    properties: BTreeMap<String, String>,
}

impl DataPackage {
    /// `DataPackageOperation.None`.
    pub const OPERATION_NONE: u32 = 0;
    /// `DataPackageOperation.Copy`.
    pub const OPERATION_COPY: u32 = 1;
    /// `DataPackageOperation.Move`.
    pub const OPERATION_MOVE: u32 = 2;
    /// `DataPackageOperation.Link`.
    pub const OPERATION_LINK: u32 = 4;

    /// `new DataPackage()`: empty, `RequestedOperation` = `None`.
    pub fn new() -> DataPackage {
        DataPackage::default()
    }

    /// `DataPackage.SetData(formatId, value)`.
    pub fn set_data(&mut self, format_id: &str, value: &str) {
        self.data.insert(format_id.to_string(), value.to_string());
    }

    /// `DataPackage.SetText`.
    pub fn set_text(&mut self, value: &str) {
        self.set_data(formats::TEXT, value);
    }

    /// `DataPackage.SetUri` (stored under the `WebLink` format id, as in Uno).
    pub fn set_uri(&mut self, value: &str) {
        self.set_data(formats::URI, value);
    }

    /// `DataPackage.SetWebLink`.
    pub fn set_web_link(&mut self, value: &str) {
        self.set_data(formats::WEB_LINK, value);
    }

    /// `DataPackage.SetHtmlFormat`.
    pub fn set_html_format(&mut self, value: &str) {
        self.set_data(formats::HTML, value);
    }

    /// `DataPackage.SetRtf`.
    pub fn set_rtf(&mut self, value: &str) {
        self.set_data(formats::RTF, value);
    }

    /// `DataPackage.SetBitmap`: `uri` names the bitmap's stream reference.
    pub fn set_bitmap(&mut self, uri: &str) {
        self.set_data(formats::BITMAP, uri);
    }

    /// `DataPackage.RequestedOperation` (`DataPackageOperation` flags).
    pub fn requested_operation(&self) -> u32 {
        self.requested_operation
    }

    /// Sets `DataPackage.RequestedOperation`.
    pub fn set_requested_operation(&mut self, operation: u32) {
        self.requested_operation = operation;
    }

    /// `DataPackage.Properties` (`DataPackagePropertySet`: `Title`, `Description`, ...).
    pub fn properties(&self) -> &BTreeMap<String, String> {
        &self.properties
    }

    /// Mutable `DataPackage.Properties`.
    pub fn properties_mut(&mut self) -> &mut BTreeMap<String, String> {
        &mut self.properties
    }

    /// `DataPackage.GetView`: a read-only snapshot.
    pub fn get_view(&self) -> DataPackageView {
        DataPackageView { package: self.clone() }
    }
}

/// `Windows.ApplicationModel.DataTransfer.DataPackageView`: a read-only snapshot of a package.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataPackageView {
    package: DataPackage,
}

impl DataPackageView {
    /// `DataPackageView.AvailableFormats`.
    pub fn available_formats(&self) -> Vec<String> {
        self.package.data.keys().cloned().collect()
    }

    /// `DataPackageView.Contains(formatId)`.
    pub fn contains(&self, format_id: &str) -> bool {
        self.package.data.contains_key(format_id)
    }

    /// `DataPackageView.GetDataAsync(formatId)`; a missing format is `NotFound`.
    pub fn get_data(&self, format_id: &str) -> Result<String, ApiError> {
        self.package
            .data
            .get(format_id)
            .cloned()
            .ok_or_else(|| ApiError::NotFound(format!("format {format_id}")))
    }

    /// `DataPackageView.GetTextAsync`.
    pub fn get_text(&self) -> Result<String, ApiError> {
        self.get_data(formats::TEXT)
    }

    /// `DataPackageView.GetUriAsync`.
    pub fn get_uri(&self) -> Result<String, ApiError> {
        self.get_data(formats::URI)
    }

    /// `DataPackageView.GetWebLinkAsync`.
    pub fn get_web_link(&self) -> Result<String, ApiError> {
        self.get_data(formats::WEB_LINK)
    }

    /// `DataPackageView.GetHtmlFormatAsync`.
    pub fn get_html_format(&self) -> Result<String, ApiError> {
        self.get_data(formats::HTML)
    }

    /// `DataPackageView.GetRtfAsync`.
    pub fn get_rtf(&self) -> Result<String, ApiError> {
        self.get_data(formats::RTF)
    }

    /// `DataPackageView.GetBitmapAsync`: the bitmap's stream-reference URI.
    pub fn get_bitmap(&self) -> Result<String, ApiError> {
        self.get_data(formats::BITMAP)
    }

    /// `DataPackageView.RequestedOperation`.
    pub fn requested_operation(&self) -> u32 {
        self.package.requested_operation
    }

    /// `DataPackageView.Properties`.
    pub fn properties(&self) -> &BTreeMap<String, String> {
        &self.package.properties
    }

    /// A view whose text is `text` and whose other formats come from `self` (the clipboard's
    /// OS text over the in-memory package).
    pub(crate) fn with_text(mut self, text: String) -> DataPackageView {
        self.package.data.insert(formats::TEXT.to_string(), text);
        self
    }
}
