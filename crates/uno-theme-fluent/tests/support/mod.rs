//! The XAML-page harness (G8): loads XAML markup through the Phase 6 loader under the Fluent
//! theme and mounts it in a headless window, as the catalog's `App.xaml` + `InitializeComponent`
//! path does. Upstream tests that need XAML-loaded pages or the Fluent theme live in this crate's
//! `tests/` (uno-xaml depends on uno-element, so uno-element's own suite cannot load XAML).

use uno_base::Strong;
use uno_host_headless::HeadlessHost;
use uno_props::DependencyObject;
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::XamlReader;

/// `App.xaml`'s `<XamlControlsResources/>`: installs the embedded Fluent theme and merges it into
/// `Application.Resources` once (the catalog's `shell::install_fluent`).
pub fn install_fluent() -> Strong<DependencyObject> {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    dictionary
}

/// `XamlReader.Load(xaml)` under the Fluent theme, without mounting it.
pub fn load(xaml: &str) -> Strong<DependencyObject> {
    install_fluent();
    XamlReader::load(xaml, None).unwrap_or_else(|e| panic!("XamlReader.Load: {e}"))
}

/// Loads `xaml`, mounts `wrap(root)` as the content of a `size` (DIPs) headless window and runs
/// it until idle (`UITestHelper.Load`). Returns the host and the loaded root.
pub fn load_page_wrapped(
    xaml: &str,
    size: (f32, f32),
    wrap: impl FnOnce(&Strong<DependencyObject>) -> Strong<DependencyObject>,
) -> (HeadlessHost, Strong<DependencyObject>) {
    let mut host = HeadlessHost::new(size.0, size.1, 1.0).expect("headless host");
    let root = load(xaml);
    host.set_content(wrap(&root)).expect("content");
    host.run_until_idle().expect("the page settles");
    (host, root)
}

/// Loads `xaml` and mounts its root as the window content.
#[allow(dead_code)]
pub fn load_page(xaml: &str, size: (f32, f32)) -> (HeadlessHost, Strong<DependencyObject>) {
    load_page_wrapped(xaml, size, Strong::clone)
}
