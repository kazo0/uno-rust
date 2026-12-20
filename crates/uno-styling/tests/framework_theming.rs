//! Uno SystemResources.xaml:9-15, also used by the catalog oracle.

use std::sync::Arc;

use uno_props::{StructValue, Value};
use uno_styling::framework_theming::{
    FixedSystemSettings, SystemSettingsProvider, install_system_settings, system_resource,
};
use uno_types::Color;

const PALETTE: [(&str, u32); 7] = [
    ("SystemAccentColor", 0xFF00_78D7),
    ("SystemAccentColorDark1", 0xFF00_5A9E),
    ("SystemAccentColorDark2", 0xFF00_4275),
    ("SystemAccentColorDark3", 0xFF00_2642),
    ("SystemAccentColorLight1", 0xFF42_9CE3),
    ("SystemAccentColorLight2", 0xFF76_B9ED),
    ("SystemAccentColorLight3", 0xFFA6_D8FF),
];

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.a, color.r, color.g, color.b])
}

#[test]
fn fixed_system_settings_supply_the_default_accent_palette() {
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        for (key, expected) in PALETTE {
            assert_eq!(
                settings.system_color(key).map(argb),
                Some(expected),
                "{key}"
            );
        }
    }
}

#[test]
fn default_accent_palette_resolves_without_derivation() {
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        install_system_settings(Arc::new(settings));
        for (key, expected) in PALETTE {
            let Some(Value::Struct(StructValue::Color(color))) = system_resource(key) else {
                panic!("missing color {key}");
            };
            assert_eq!(argb(color), expected, "{key}");
        }
    }
}
