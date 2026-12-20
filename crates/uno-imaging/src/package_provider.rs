//! The synchronous package-content seam: text payloads (XAML dictionaries, `LoadComponent`
//! pages) a host embeds in its app package, looked up by [`PackagePath`].
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/XamlFilePathHelper.shared.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceResolver.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/XamlReader.cpp (LoadComponent package lookup)
//!
//! Images and fonts go through the asynchronous [`crate::asset_loader`] seam (D-18). XAML
//! resource dictionaries must load synchronously while the object graph is built
//! (`ResourceDictionary.Source`, `Application.LoadComponent`), so the host registers lookup
//! functions here instead: a plain function pointer plus a context pointer, never a closure.
//! Registration is append-only; [`lookup`] asks each provider in registration order and the
//! first hit wins. Providers only ever receive a [`PackagePath`], so every request is already
//! confined to the package root (T-06-06).

use std::cell::RefCell;
use std::ffi::c_void;

use crate::ms_appx::PackagePath;

/// Returns the package file's text, or `None` when this provider does not have it.
pub type PackageLookupFn = fn(ctx: *mut c_void, path: &PackagePath) -> Option<&'static str>;

/// Returns the package file's bytes (fonts, images), or `None` when this provider does not have it.
pub type PackageBytesFn = fn(ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]>;

thread_local! {
    static PROVIDERS: RefCell<Vec<(*mut c_void, PackageLookupFn)>> = const { RefCell::new(Vec::new()) };
    static BYTE_PROVIDERS: RefCell<Vec<(*mut c_void, PackageBytesFn)>> = const { RefCell::new(Vec::new()) };
}

/// Registers a binary package provider for this thread. Providers are asked in registration
/// order by [`lookup_bytes`].
pub fn install_package_bytes_provider(ctx: *mut c_void, lookup: PackageBytesFn) {
    BYTE_PROVIDERS.with(|providers| providers.borrow_mut().push((ctx, lookup)));
}

/// The bytes of `path`: the first binary provider that has it, else the first text provider's
/// text as UTF-8.
pub fn lookup_bytes(path: &PackagePath) -> Option<&'static [u8]> {
    let providers = BYTE_PROVIDERS.with(|providers| providers.borrow().clone());
    providers
        .into_iter()
        .find_map(|(ctx, lookup)| lookup(ctx, path))
        .or_else(|| self::lookup(path).map(str::as_bytes))
}

/// Registers a package provider for this thread (the UI thread). Providers are asked in
/// registration order.
pub fn install_package_provider(ctx: *mut c_void, lookup: PackageLookupFn) {
    PROVIDERS.with(|providers| providers.borrow_mut().push((ctx, lookup)));
}

/// The text of `path` from the first provider that has it.
pub fn lookup(path: &PackagePath) -> Option<&'static str> {
    // Snapshot the list: a provider may itself call `lookup` or register another provider.
    let providers = PROVIDERS.with(|providers| providers.borrow().clone());
    providers.into_iter().find_map(|(ctx, lookup)| lookup(ctx, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ms_appx::resolve;

    fn first(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
        (path.as_str() == "App/Dict.xaml").then_some("first")
    }

    fn second(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
        match path.as_str() {
            "App/Dict.xaml" => Some("second"),
            "App/Other.xaml" => Some("other"),
            _ => None,
        }
    }

    #[test]
    fn providers_are_asked_in_registration_order() {
        let dict = resolve("ms-appx:///App/Dict.xaml").expect("valid");
        let other = resolve("ms-appx:///App/Other.xaml").expect("valid");
        let missing = resolve("ms-appx:///App/Missing.xaml").expect("valid");
        assert_eq!(lookup(&dict), None, "no provider installed yet");
        install_package_provider(std::ptr::null_mut(), first);
        install_package_provider(std::ptr::null_mut(), second);
        assert_eq!(lookup(&dict), Some("first"));
        assert_eq!(lookup(&other), Some("other"));
        assert_eq!(lookup(&missing), None);
    }
}
