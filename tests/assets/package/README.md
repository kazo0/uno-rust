# Test app package

This directory acts as an app package root for `uno-imaging` tests (plan 03-10, LAYT-09) and,
later, for the headless host's `--package-root` goldens (03-22). Paths are addressed through
`ms-appx:///` URIs, resolved by `uno_imaging::ms_appx::resolve` to paths relative to this
directory.

| File | Size | Content | Purpose |
|------|------|---------|---------|
| `Assets/uno-overalls.png` | 32x24 | solid red (`#CC3333`) | unqualified asset |
| `Assets/uno-overalls.scale-150.png` | 48x36 | solid green (`#33CC33`) | `name.scale-150.ext` qualifier at 150% |
| `Assets/scale-200/logo.png` | 16x16 | solid blue (`#3333CC`) | `scale-200/name.ext` folder qualifier at 200% |
| `Fonts/OpenSans-Regular.ttf` | 130832 bytes | Open Sans Regular (family `Open Sans`, weight 400) | `ms-appx:///Fonts/OpenSans-Regular.ttf#Open Sans` font family (D-10, 03-13) |

`Fonts/OpenSans-Regular.ttf` is byte-identical to `spikes/s01-skia-capi/assets/OpenSans-Regular.ttf`
(Uno `Uno.Fonts.OpenSans` 2.9.4, Apache-2.0; SHA-256 `6530480277da62efde047eb26e78a7e532d1cfaeec91603e68d63876b9669f0d`).

The PNGs are generated once by encoding solid software targets through `uno-gfx-skia`'s
`SkiaSoftwareTarget::encode_png` (`SkiaDrawingFactory::create_software_target` +
`DrawingSession::draw_rect_color`); no upstream bytes are copied. Distinct colours and sizes make
the chosen qualifier observable from the decoded pixels and `PixelWidth`/`PixelHeight`.
