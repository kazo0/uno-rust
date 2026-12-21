//! Link generated pages and exercise both installation paths in isolated UI threads.
#[path = "generated/byuse/mod.rs"]
mod button;

use std::sync::Arc;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Control, FrameworkElement, activate_type, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_meta::metadata_api::TypeIndex;
use uno_props::DependencyObject;
use uno_styling::{
    Application, ResourceDictionary,
    framework_theming::{
        FixedSystemSettings, install_system_settings, notify_system_settings_changed,
    },
};
use uno_theme_fluent::{compiled, install_compiled};
use uno_types::SizeF;

type Install = fn() -> Strong<DependencyObject>;

fn whole() -> Strong<DependencyObject> {
    install_compiled(compiled::ALL)
}

extern "C" fn noop(_: *mut std::ffi::c_void) {}

fn frames(install: Install, register: fn() -> TypeIndex) -> Vec<Vec<u8>> {
    std::thread::spawn(move || {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        install_system_settings(Arc::new(FixedSystemSettings::light()));
        let theme = install();
        ResourceDictionary::merge(&Application::resources(), &theme).unwrap();
        let page = activate_type(register()).unwrap();
        let subject = FrameworkElement::find_name(&page, "Subject").unwrap();
        let factory = SkiaDrawingFactory::load_default().expect("Skia");
        let root = std::rc::Rc::new(ContentRoot::new());
        root.set_size(SizeF {
            width: 220.0,
            height: 80.0,
        });
        root.set_root_visual(Some(page)).unwrap();
        // Advance the headless clock through pending layout and brush fades.
        let mut now = 0;
        let mut render = || {
            for _ in 0..600 {
                queue.pump(now).unwrap();
                let snapshot = composition_target::frame(&root, &factory, now).unwrap();
                now += 16_666_667;
                if queue.next_wake().is_none()
                    && composition_target::layout_is_clean(&root)
                    && !uno_element::simple_transitions::has_active_brush_transitions()
                {
                    let mut target = factory.create_software_target(220, 80).unwrap();
                    target.session().clear(0);
                    uno_composition::frame_snapshot::replay(&snapshot, target.session());
                    return target.read_pixels();
                }
            }
            panic!("theme did not settle")
        };
        let mut images = vec![render()];
        let template = Control::template_root(&subject).expect("Fluent template");
        for settings in [
            FixedSystemSettings::dark(),
            FixedSystemSettings {
                high_contrast: true,
                palette: ["SystemColorWindowTextColor", "SystemColorButtonTextColor"]
                    .map(|key| {
                        (
                            key,
                            uno_types::Color {
                                a: 255,
                                r: 255,
                                g: 255,
                                b: 255,
                            },
                        )
                    })
                    .into(),
                ..FixedSystemSettings::dark()
            },
        ] {
            install_system_settings(Arc::new(settings));
            notify_system_settings_changed();
            images.push(render());
            assert!(Control::template_root(&subject).unwrap().ptr_eq(&template));
        }
        images
    })
    .join()
    .unwrap()
}

fn check_pixels(install: Install, register: fn() -> TypeIndex) {
    let actual = frames(install, register);
    let reference = frames(whole, register);
    for (i, theme) in ["Light", "Dark", "HighContrast"].into_iter().enumerate() {
        assert_eq!(actual[i].len(), 220 * 80 * 4);
        assert_eq!(actual[i].len(), reference[i].len());
        assert!(
            actual[i]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p != &actual[i][..4]),
            "blank {theme}"
        );
        assert_eq!(
            actual[i]
                .iter()
                .zip(&reference[i])
                .position(|(a, b)| a != b),
            None,
            "{theme} first changed byte"
        );
        if i > 0 {
            assert!(actual[i] != actual[i - 1], "no change on flip to {theme}");
        }
    }
}

#[test]
fn tracer_button_page_links_by_use() {
    let paths = button::theme::BY_USE_UNITS;
    assert!(paths.len() < compiled::ALL.len());
    for &file in compiled::UNIT_PATHS {
        if file.starts_with("Priority01/") || file.starts_with("PriorityOverlay/") {
            assert!(paths.contains(&file), "missing {file}");
        }
    }
    assert!(paths.contains(&"PriorityDefault/Button_themeresources.xaml"));
    assert!(!paths.contains(&"PriorityDefault/CalendarView_themeresources.xaml"));
    check_pixels(button::theme::install, || {
        button::register_all();
        button::button_only::register()
    });
}
