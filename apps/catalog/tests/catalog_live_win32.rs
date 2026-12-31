//! Exercise the real Win32 window, package loader and RasterTarget. The headless tree
//! supplies layout coordinates only, so these checks see presentation and font failures.

#![cfg(windows)]

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use std::collections::HashMap;
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use uno_base::Strong;
use uno_element::focus_properties::{are_all_ancestors_visible, is_visible};
use uno_element::{UIElement, VisualTreeHelper};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_TEXTBLOCK_TEXT, TYPE_TEXTBLOCK};
use uno_props::{DependencyObject, Value};

const PAGE: &str = "NavigationView";
type Rect = (f64, f64, f64, f64);
type Pixel = [u8; 4];

fn window_rect(element: &Strong<DependencyObject>) -> Rect {
    let m = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        m.offset_x,
        m.offset_y,
        size.width as f64 * m.m11,
        size.height as f64 * m.m22,
    )
}

struct Reference {
    shell_icons: Vec<(char, Rect)>,
    sample_icons: Vec<(char, Rect)>,
    label: Rect,
}

fn reference() -> &'static Reference {
    static REFERENCE: OnceLock<Reference> = OnceLock::new();
    REFERENCE.get_or_init(measure_shell)
}

fn measure_shell() -> Reference {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).expect("headless host");
    let root = shell::startup().expect("shell");
    host.set_content(root.clone()).expect("content");
    shell::navigate(PAGE).expect("navigate");
    settings::apply(
        &settings::CatalogSettings::DEFAULT
            .with_theme("dark")
            .unwrap(),
    );
    host.run_until_idle().expect("settled reference");
    let page = shell::current_page().expect("page");
    let page_left = window_rect(&page).0;
    let mut label = None;
    let mut shell_icons = Vec::new();
    let mut sample_icons = Vec::new();
    let mut stack = vec![(root, false)];
    while let Some((node, in_page)) = stack.pop() {
        let in_page = in_page || node.ptr_eq(&page);
        for i in 0..VisualTreeHelper::get_children_count(&node) {
            if let Some(child) = VisualTreeHelper::get_child(&node, i as i32) {
                stack.push((child, in_page));
            }
        }
        if !is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), node.type_index())
            || !is_visible(&node)
            || !are_all_ancestors_visible(&node)
        {
            continue;
        }
        let Value::Str(text) = node.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) else {
            continue;
        };
        let rect @ (x, y, w, h) = window_rect(&node);
        if w < 1.0 || h < 1.0 || x < 0.0 || y < 0.0 || x + w > width as f64 || y + h > height as f64
        {
            continue;
        }
        if !in_page && x < page_left && text.as_ref() == PAGE {
            label = Some(rect);
        }
        let mut chars = text.chars();
        if let (Some(ch @ '\u{e000}'..='\u{f8ff}'), None) = (chars.next(), chars.next()) {
            if in_page {
                sample_icons.push((ch, rect));
            } else {
                shell_icons.push((ch, rect));
            }
        }
    }
    Reference {
        shell_icons,
        sample_icons,
        label: label.expect("selected shell item label"),
    }
}

struct Capture {
    width: usize,
    pixels: Vec<u8>,
}

impl Capture {
    fn run() -> Self {
        let dir = std::env::temp_dir().join(format!("catalog-live-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("unique capture directory");
        let path = dir.join("live.png");
        let mut child = Command::new(env!("CARGO_BIN_EXE_catalog"))
            .args([
                "--page",
                PAGE,
                "--theme",
                "dark",
                "--committed-fonts",
                "--capture",
            ])
            .arg(&path)
            .args(["--max-frames", "30"])
            .spawn()
            .expect("launch live catalog");
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(status) = child.try_wait().expect("poll live catalog") {
                assert!(status.success(), "live catalog exited with {status}");
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("live catalog failed to present 30 frames within 120 s");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let png = std::fs::read(&path).expect("Win32 capture");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        let factory = SkiaDrawingFactory::load_default().expect("Skia");
        let frames = factory
            .create_image_decoder()
            .decode(&png)
            .expect("decode capture");
        let image = frames.first_picture().expect("picture of the capture");
        Self {
            width: image.width() as usize,
            pixels: image.read_pixels(),
        }
    }

    // Map scale-1 DIP centres to the nearest physical pixel. Undo BGRA premultiplication
    // to measure the RGB the window would present even if the opaque clear regresses.
    fn crop(&self, (x, y, w, h): Rect) -> Vec<Vec<Pixel>> {
        let scale = self.width as f64 / shell::WINDOW.0 as f64;
        let physical = |v: usize| ((v as f64 + 0.5) * scale) as usize;
        (y.floor() as usize..(y + h).ceil() as usize)
            .map(|row| {
                (x.floor() as usize..(x + w).ceil() as usize)
                    .map(|col| {
                        let offset = 4 * (physical(row) * self.width + physical(col));
                        let [b, g, r, a] = self.pixels[offset..offset + 4].try_into().unwrap();
                        let straight = |v: u8| (u16::from(v) * 255 / u16::from(a.max(1))) as u8;
                        [straight(r), straight(g), straight(b), a]
                    })
                    .collect()
            })
            .collect()
    }
}

fn live() -> &'static Capture {
    static LIVE: OnceLock<Capture> = OnceLock::new();
    LIVE.get_or_init(Capture::run)
}

fn background(rows: &[Vec<Pixel>]) -> Pixel {
    let mut counts = HashMap::new();
    for &pixel in rows.iter().flatten() {
        *counts.entry(pixel).or_insert(0) += 1;
    }
    counts.into_iter().max_by_key(|&(_, n)| n).unwrap().0
}

/// A hollow missing-glyph box has four substantially solid edges and little interior ink.
fn is_tofu(mask: &[Vec<bool>]) -> bool {
    let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
    for (y, row) in mask.iter().enumerate() {
        for (x, &ink) in row.iter().enumerate() {
            if ink {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
    }
    if right.saturating_sub(left) < 2 || bottom.saturating_sub(top) < 2 {
        return false;
    }
    let width = right - left + 1;
    let height = bottom - top + 1;
    let horizontal = |y: usize| mask[y][left..=right].iter().filter(|&&p| p).count();
    let vertical = |x: usize| mask[top..=bottom].iter().filter(|row| row[x]).count();
    let interior: usize = mask[top + 1..bottom]
        .iter()
        .map(|row| row[left + 1..right].iter().filter(|&&p| p).count())
        .sum();
    horizontal(top).min(horizontal(bottom)) * 100 >= 80 * width
        && vertical(left).min(vertical(right)) * 100 >= 80 * height
        && interior * 100 <= 15 * (width - 2) * (height - 2)
}

#[test]
fn tofu_detector_flags_a_hollow_box_only() {
    let hollow: Vec<Vec<_>> = (0..14)
        .map(|y| {
            (0..10)
                .map(|x| x == 0 || x == 9 || y == 0 || y == 13)
                .collect()
        })
        .collect();
    let bars: Vec<_> = (0..12).map(|y| vec![y % 5 < 2; 12]).collect();
    assert!(is_tofu(&hollow));
    assert!(!is_tofu(&bars));
}

#[test]
fn live_win32_shell_pane_draws_symbol_glyphs() {
    let reference = reference();
    // The outer pane's family items have text only. Check its hamburger and gear
    // explicitly, plus the embedded NavigationView items (Home and Mail).
    for ch in ['\u{e700}', '\u{e713}'] {
        assert!(
            reference.shell_icons.iter().any(|&(icon, _)| icon == ch),
            "missing {ch:?} in shell"
        );
    }
    assert!(reference.shell_icons.len() + reference.sample_icons.len() >= 3);
    let luma = |[r, g, b, _]: Pixel| 0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64;
    for &(ch, rect) in reference.shell_icons.iter().chain(&reference.sample_icons) {
        let rows = live().crop(rect);
        let base = luma(background(&rows));
        let mask: Vec<Vec<_>> = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&pixel| (luma(pixel) - base).abs() > 48.0)
                    .collect()
            })
            .collect();
        assert!(
            mask.iter().flatten().any(|&ink| ink),
            "no ink for {ch:?} at {rect:?}"
        );
        assert!(!is_tofu(&mask), "tofu for {ch:?} at {rect:?}");
    }
}

fn luminance([r, g, b, _]: Pixel) -> f64 {
    let linear = |value: u8| {
        let c = value as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

#[test]
fn live_win32_dark_selected_navigation_item_is_readable() {
    let rows = live().crop(reference().label);
    let pill = background(&rows);
    let ink = rows
        .iter()
        .flatten()
        .copied()
        .map(luminance)
        .fold(0.0, f64::max);
    let contrast = (ink + 0.05) / (luminance(pill) + 0.05);
    eprintln!("selected pill RGBA {pill:?}, label contrast {contrast:.2}:1");
    assert!(
        live().pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
        "translucent Win32 frame"
    );
    assert!(luminance(pill) <= 0.05, "bright selected pill {pill:?}");
    assert!(contrast >= 4.5, "label contrast {contrast:.2}:1");
}
