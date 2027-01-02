//! Read the Windows theme, contrast, palette and text scale.

use std::sync::Arc;

/// The OS text scale (Settings > Accessibility > Text size): the `TextScaleFactor` DWORD under
/// `HKCU\Software\Microsoft\Accessibility`, a percentage from 100 to 225. Windows writes the
/// value only once the size has been changed from 100% (checked 2026-12-19: the key exists with
/// no value on a default machine), so a missing value means 100%.
pub(crate) fn read_platform_text_percent() -> Option<u32> {
    read_reg_dword("Software\\Microsoft\\Accessibility", "TextScaleFactor")
}

#[cfg(windows)]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn read_reg_dword(subkey: &str, value: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let subkey = wide(subkey);
    let value = wide(value);
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: valid NUL-terminated wide strings and a u32 out buffer whose size is passed.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(windows)]
fn read_reg_string(subkey: &str, value: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let subkey = wide(subkey);
    let value = wide(value);
    let mut size: u32 = 0;
    // SAFETY: null data pointer queries the required byte size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut actual = size;
    // SAFETY: buffer holds `size` bytes rounded up to a u16 count.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut actual,
        )
    };
    if status != 0 {
        return None;
    }
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

#[cfg(windows)]
fn parse_color(text: &str) -> Option<uno_types::Color> {
    let mut parts = text.split_whitespace();
    let r = parts.next()?.parse::<u8>().ok()?;
    let g = parts.next()?.parse::<u8>().ok()?;
    let b = parts.next()?.parse::<u8>().ok()?;
    Some(uno_types::Color { a: 0xFF, r, g, b })
}

#[cfg(windows)]
#[repr(C)]
struct HighContrastInfo {
    cb_size: u32,
    flags: u32,
    default_scheme: *mut u16,
}

#[cfg(windows)]
fn system_high_contrast() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};
    let mut info = HighContrastInfo {
        cb_size: std::mem::size_of::<HighContrastInfo>() as u32,
        flags: 0,
        default_scheme: std::ptr::null_mut(),
    };
    // SAFETY: `info` is a correctly sized HIGHCONTRASTW-shaped buffer for SPI_GETHIGHCONTRAST.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cb_size,
            (&mut info as *mut HighContrastInfo).cast(),
            0,
        )
    };
    ok != 0 && (info.flags & 1) != 0 // HCF_HIGHCONTRASTON
}

/// Registry color name -> WinUI system color key (`FrameworkTheming.cpp:139-152`).
#[cfg(windows)]
const HC_COLOR_KEYS: [(&str, &str); 12] = [
    ("ActiveCaption", "SystemColorActiveCaptionColor"),
    ("CaptionText", "SystemColorCaptionTextColor"),
    ("Window", "SystemColorWindowColor"),
    ("WindowText", "SystemColorWindowTextColor"),
    ("ButtonFace", "SystemColorButtonFaceColor"),
    ("ButtonText", "SystemColorButtonTextColor"),
    ("GrayText", "SystemColorGrayTextColor"),
    ("Highlight", "SystemColorHighlightColor"),
    ("HighlightText", "SystemColorHighlightTextColor"),
    ("InactiveCaption", "SystemColorInactiveCaptionColor"),
    ("InactiveCaptionText", "SystemColorInactiveCaptionTextColor"),
    ("HotTrackingColor", "SystemColorHotlightColor"),
];

#[cfg(windows)]
fn read_accent_palette() -> Option<[uno_types::Color; 8]> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    let value = wide("AccentPalette");
    let mut data = [[0u8; 4]; 8];
    let bytes = std::mem::size_of_val(&data) as u32;
    let mut size = bytes;
    // SAFETY: the strings are NUL-terminated and size bounds the writable binary buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    // Explorer stores RGB and a reserved byte, from Light3 to Dark3 plus a final extra color.
    (status == 0 && size == bytes)
        .then(|| data.map(|[r, g, b, _]| uno_types::Color { a: 255, r, g, b }))
}

#[cfg(windows)]
pub(crate) fn read_platform_system_settings() -> Arc<dyn uno_styling::framework_theming::SystemSettingsProvider> {
    use uno_styling::framework_theming::FixedSystemSettings;
    use uno_props::Theme;

    // AppsUseLightTheme: 1 = light, 0 = dark; a missing value defaults to light.
    let base_theme = match read_reg_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    ) {
        Some(0) => Theme::Dark,
        _ => Theme::Light,
    };
    let high_contrast = system_high_contrast();
    let mut settings = FixedSystemSettings {
        base_theme,
        high_contrast,
        ..FixedSystemSettings::light()
    };
    if let Some([light3, light2, light1, accent, dark1, dark2, dark3, _]) = read_accent_palette() {
        settings.accent_color = accent;
        settings.palette = vec![
            ("SystemAccentColorDark1", dark1),
            ("SystemAccentColorDark2", dark2),
            ("SystemAccentColorDark3", dark3),
            ("SystemAccentColorLight1", light1),
            ("SystemAccentColorLight2", light2),
            ("SystemAccentColorLight3", light3),
        ];
    }
    if high_contrast {
        for (name, key) in HC_COLOR_KEYS {
            if let Some(color) = read_reg_string("Control Panel\\Colors", name)
                .and_then(|text| parse_color(&text))
            {
                settings.palette.push((key, color));
            }
        }
    }
    Arc::new(settings)
}

#[cfg(not(windows))]
pub(crate) fn read_platform_system_settings() -> Arc<dyn uno_styling::framework_theming::SystemSettingsProvider> {
    Arc::new(uno_styling::framework_theming::FixedSystemSettings::light())
}
