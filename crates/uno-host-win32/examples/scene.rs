//! Composition scene in a live Win32 window, replayed on the host render thread (APP-03).
//!
//! Flags: `--frames N` (exit after N presented frames), `--capture PATH` (write the last
//! replayed frame as PNG), `--gl` (use the GL context instead of software).

#[cfg(windows)]
mod app {
    use std::path::PathBuf;

    use uno_composition::{Compositor, ContainerVisual, FrameSnapshot, SpriteVisual};
    use uno_gfx_skia::SkiaDrawingFactory;
    use uno_host::Dispatcher;
    use uno_host_win32::{FrameInfo, HostConfig, run};

    struct Scene {
        compositor: Compositor,
        root: ContainerVisual,
        sprite: SpriteVisual,
        factory: SkiaDrawingFactory,
    }

    impl Scene {
        fn new() -> Result<Self, String> {
            let compositor = Compositor::new();
            let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
            let root = compositor.create_container_visual();
            let sprite = compositor.create_sprite_visual();
            sprite.set_size(96.0, 96.0);
            let brush = compositor.create_color_brush_with_color(0xFF2D_7FF2);
            sprite.set_brush(Some(&brush.as_brush()));
            root.children().insert_at_top(&sprite);
            Ok(Self {
                compositor,
                root,
                sprite,
                factory,
            })
        }
    }

    fn scene_frame(scene: &mut Scene, info: FrameInfo) -> Option<FrameSnapshot> {
        // Move the sprite so successive frames differ and pacing is observable.
        let scale = info.scale.max(0.001);
        let width_dip = info.size_px.0 as f32 / scale;
        let height_dip = info.size_px.1 as f32 / scale;
        let phase = (info.now_ns % 2_000_000_000) as f32 / 2_000_000_000.0;
        scene.root.set_size(width_dip, height_dip);
        scene.sprite.set_offset(
            ((width_dip - 96.0) * phase).max(0.0),
            ((height_dip - 96.0) * 0.5).max(0.0),
            0.0,
        );
        Some(
            scene
                .compositor
                .commit(&scene.root, &scene.factory, info.size_px, info.scale),
        )
    }

    extern "C" fn on_tick(_: *mut std::ffi::c_void, ctx: &mut uno_host::TimerCtx) {
        ctx.request_frame();
    }

    fn setup(disp: &mut Dispatcher) {
        disp.add_timer(16_000_000, on_tick, std::ptr::null_mut());
    }

    pub fn main() -> Result<(), String> {
        let mut config = HostConfig {
            title: "uno-host-win32 scene".to_string(),
            log_presents: true,
            setup: Some(setup),
            ..HostConfig::default()
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--frames" => {
                    let value = args.next().ok_or("--frames needs a count")?;
                    config.max_frames = Some(
                        value
                            .parse()
                            .map_err(|_| format!("bad --frames value {value}"))?,
                    );
                }
                "--capture" => {
                    let value = args.next().ok_or("--capture needs a path")?;
                    config.capture_path = Some(PathBuf::from(value));
                }
                "--gl" => config.gl = true,
                other => return Err(format!("unknown flag {other}")),
            }
        }
        let scene = Scene::new()?;
        run(scene, scene_frame, config)
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = app::main() {
        eprintln!("scene: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("scene: uno-host-win32 is a Windows host");
    std::process::exit(1);
}
