//! A change of the scale of a headless host (HOST-03, D-04, D-09): the display service answers the
//! new values before the app hears of it, and images keep the file that they have.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs (`OnWmDpiChanged`)

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::Path;

use uno_base::Strong;
use uno_element::{Image, StackPanel, UIElementCollection, XamlRoot, XamlRootChangedEventArgs};
use uno_host_headless::HeadlessHost;
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_IMAGE_SOURCE;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const SIZE: SizeF = SizeF { width: 200.0, height: 100.0 };

thread_local! {
    static HEARD: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
    static OPENED: Cell<u32> = const { Cell::new(0) };
}

/// The first event of a change of the scale alone.
extern "C" fn on_root_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
    let info = uno_host::services::display_information(0).expect("the host has a display");
    HEARD.with_borrow_mut(|heard| heard.push((info.raw_pixels_per_view_pixel, info.logical_dpi)));
}

#[test]
fn the_display_service_answers_the_new_scale_before_the_app_hears_of_it() {
    let mut host = HeadlessHost::new(SIZE.width, SIZE.height, 1.0).expect("headless host");
    host.set_content(StackPanel::create()).expect("content");
    host.content_root().xaml_root().add_changed_handler(on_root_changed, std::ptr::null_mut(), None);
    host.set_metrics(SIZE, 1.5);
    host.set_metrics(SIZE, 1.5);
    assert_eq!(HEARD.take(), [(1.5, 144.0)]);
}

extern "C" fn on_opened(_: *mut c_void, _: &DependencyObject) {
    OPENED.set(OPENED.get() + 1);
}

/// An `Image` in `page`, and its source: a file that the package has for 100 and for 200 percent.
fn add_image(page: &DependencyObject) -> Strong<DependencyObject> {
    let source = BitmapImage::create();
    BitmapImage::add_image_opened_handler(&source, on_opened, std::ptr::null_mut(), None);
    BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///picture.png"));
    let image = Image::create();
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source.clone())).expect("Source");
    let children = uno_element::Panel::children(page).expect("children");
    UIElementCollection::append(&children, Value::Object(image)).expect("append");
    source
}

/// D-09, `tracking/deviations/15-05-images-keep-their-file.md`.
#[test]
fn images_keep_their_file() {
    // 100 x 100 pixels for 100 percent and 16 x 16 for 200: the sizes only tell the files apart.
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/package/Assets");
    let package = std::env::temp_dir().join(format!("uno-headless-scales-{}", std::process::id()));
    std::fs::create_dir_all(&package).expect("package");
    std::fs::copy(assets.join("square100.png"), package.join("picture.scale-100.png")).expect("100");
    std::fs::copy(assets.join("scale-200/logo.png"), package.join("picture.scale-200.png")).expect("200");

    let mut host = HeadlessHost::new(SIZE.width, SIZE.height, 1.0)
        .expect("headless host")
        .with_package_root(&package)
        .expect("package root");
    let page = StackPanel::create();
    let first = add_image(&page);
    host.set_content(page.clone()).expect("content");
    // The loader looks for the file under the name of each scale, one name for each pump.
    host.pump_frames(60).expect("frames");
    assert_eq!((OPENED.get(), BitmapImage::pixel_width(&first)), (1, 100));

    host.set_metrics(SIZE, 2.0);
    host.pump_frames(60).expect("frames");
    assert_eq!((OPENED.get(), BitmapImage::pixel_width(&first)), (1, 100), "nothing is loaded again");

    // A later load takes the new scale.
    let second = add_image(&page);
    host.pump_frames(60).expect("frames");
    assert_eq!((OPENED.get(), BitmapImage::pixel_width(&second)), (2, 16));
    let _ = std::fs::remove_dir_all(package);
}
