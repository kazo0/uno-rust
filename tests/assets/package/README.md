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
| `Assets/Formats/uno-overalls.{jpg,webp,gif}`, `Assets/Formats/animated.gif` | (see `tests/assets/images/README.md`) | Uno SamplesApp format fixtures, byte-identical copies of `tests/assets/images/` | JPEG/WebP/GIF Images and the animated GIF timer (03-22) |
| `Assets/Formats/animated.webp` | 618 bytes | Uno SamplesApp `Assets/Formats/animated.webp` (SHA-256 `603e51a3...aad0b9`) | `When_AnimatedWebP_*` (03-22) |
| `Assets/colored-ellipse.jpg` | 61042 bytes | Uno SamplesApp `Assets/colored-ellipse.jpg` (SHA-256 `2776b67b...bd0dad`) | `Given_ImageBrush.When_Stretch` (03-22) |
| `Assets/square100.png`, `Assets/image with space in path.png` | 100x100 blue | Uno SamplesApp assets of the same names (SHA-256 `7d087015...29808`) | `When_Image_Source_Nullify`, `When_Path_Contains_Space`, ImageBrush alignment (03-22) |
| `Assets/test_image_100_150.png` | 100x150 | Uno SamplesApp `Assets/test_image_100_150.png` (SHA-256 `18aa94b1...12d7`) | `When_BitmapImage_Should_Have_Correct_Event_Sequence`, NineGrid (03-22) |
| `Assets/rect.png` | 1926 bytes | Uno SamplesApp `Assets/rect.png` (SHA-256 `d434e575...4b2d`) | `Given_Path.When_PathGeometry_Figures_Not_Filled_ImageBrush` (03-22) |
| `Assets/when_alpha_blending.png` | 100x100 `#7F007F00` premultiplied | Uno SamplesApp `Assets/when_alpha_blending.png` (SHA-256 `50af1a3b...cc5`) | `When_Alpha_Blending` (03-22) |
| `Assets/my500x200.jpg` | 12502 bytes | Uno SamplesApp `Assets/my500x200.jpg` (SHA-256 `90e8e290...bef5e`) | `When_Parent_Has_BorderThickness` (07-04) |
| `Assets/testimage_exif_rotated.jpg` | 4446 bytes | Uno SamplesApp asset of the same name (SHA-256 `eed91925...97ea06`) | `When_Exif_Rotated_*` (07-04) |
| `Assets/testimage_exif_rotated_different_dimensions.jpg` | 3075 bytes | Uno SamplesApp asset of the same name (SHA-256 `8d6a7059...2ea7`) | `When_Exif_Rotated_MsAppx_Unequal_Dimensions` (07-04) |
| `Fonts/OpenSans-Regular.ttf` | 130832 bytes | Open Sans Regular (family `Open Sans`, weight 400) | `ms-appx:///Fonts/OpenSans-Regular.ttf#Open Sans` font family (D-10, 03-13) |
| `Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf` | 779424 bytes | Uno's Fluent symbols font (Windows 11 iconography), byte-identical to `lib/netstandard1.0/Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf` in the `Uno.Fonts.Fluent` 2.9.4 nupkg (SHA-256 `2573f53b71ebee599dfc94c60e1ea848d6d20e7e777d2c65d063822850e738b6`) | `FeatureConfiguration.Font.SymbolsFont` (`ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf`), the `SymbolThemeFontFamily` both the headless host and `uno-capture` draw icons from (08-31) |

`Fonts/OpenSans-Regular.ttf` is byte-identical to `spikes/s01-skia-capi/assets/OpenSans-Regular.ttf`
(Uno `Uno.Fonts.OpenSans` 2.9.4, Apache-2.0; SHA-256 `6530480277da62efde047eb26e78a7e532d1cfaeec91603e68d63876b9669f0d`).

The PNGs are generated once by encoding solid software targets through `uno-gfx-skia`'s
`SkiaSoftwareTarget::encode_png` (`SkiaDrawingFactory::create_software_target` +
`DrawingSession::draw_rect_color`); no upstream bytes are copied. Distinct colours and sizes make
the chosen qualifier observable from the decoded pixels and `PixelWidth`/`PixelHeight`.

The 03-22 fixtures marked "Uno SamplesApp" are copied verbatim from
`src/SamplesApp/SamplesApp.Samples/Assets/` at the pinned Uno revision `2644c82a6f` (Apache-2.0).
The headless host serves this directory as its default package root, and the layout oracle and
`uno-capture` copy it next to their executables as their app package.

`Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf` comes from the `Uno.Fonts.Fluent` 2.9.4 package
(the version Uno pins in `src/Directory.Packages.props` at `2644c82a6f`), nuget.org flat container
`https://api.nuget.org/v3-flatcontainer/uno.fonts.fluent/2.9.4/uno.fonts.fluent.2.9.4.nupkg`
(nupkg SHA-512 `SAfLIEw4D26Z9ghsypwVWEUizZVvHlkVzvkWLbWuErmrhqN2SOUlCqSKwthycZAdhjfzXjCoyF8tAjY29Srs6A==`,
taken from the local NuGet cache). Its nuspec licence expression is `Apache-2.0`
(project `https://github.com/unoplatform/uno.fonts`), so it is redistributable. It sits at the exact
`ms-appx:///` path Uno uses, so the oracle's `Content Include="..\..\..\tests\assets\package\**\*"`
serves it unchanged.
