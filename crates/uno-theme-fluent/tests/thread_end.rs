//! What the theme keeps for its thread is not freed when the thread ends (T-15-09). It can have objects
//! of the app, and a release function of the app could then use a thread-local that is gone, which
//! aborts the process.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use uno_base::Strong;
use uno_element::{Border, FrameworkElement, RoutedEventArgs, UIElement};
use uno_props::{DependencyObject, Value};
use uno_styling::{ResourceDictionary, ResourceKey, register_library_generic};
use uno_theme_fluent::LIBRARY_KEY;

extern "C" fn on_unloaded(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {}

/// Puts an element of the app into the theme that `install` gives, on a thread that then ends. Says how
/// often the release function of the element ran.
fn releases_at_the_end(install: fn() -> Strong<DependencyObject>) -> u32 {
    extern "C" fn count(released: *mut c_void) {
        // SAFETY: the counter below, which is leaked.
        unsafe { &*released.cast::<AtomicU32>() }.fetch_add(1, Ordering::Relaxed);
    }
    let released: &AtomicU32 = Box::leak(Box::new(AtomicU32::new(0)));
    let run = move || {
        let element = Border::create();
        let ctx = std::ptr::from_ref(released).cast_mut().cast();
        UIElement::add_handler(&element, FrameworkElement::UNLOADED, on_unloaded, ctx, Some(count), false);
        ResourceDictionary::insert(&install(), ResourceKey::string("Kept"), Value::Object(element));
        // The table of the default styles lets go of the theme, so only the theme itself has it.
        assert!(register_library_generic(LIBRARY_KEY, &ResourceDictionary::create()));
        assert_eq!(released.load(Ordering::Relaxed), 0, "the thread keeps the element");
    };
    std::thread::spawn(run).join().expect("the thread ends");
    released.load(Ordering::Relaxed)
}

#[test]
fn a_thread_that_ends_keeps_the_theme() {
    assert_eq!(releases_at_the_end(|| uno_theme_fluent::install().expect("the theme")), 0);
}

#[cfg(feature = "compiled")]
#[test]
fn a_thread_that_ends_keeps_the_compiled_theme() {
    assert_eq!(releases_at_the_end(|| uno_theme_fluent::install_compiled(&[])), 0);
}
