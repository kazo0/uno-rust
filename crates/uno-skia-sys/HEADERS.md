# Skia C API headers

`src/bindings_dynamic.rs` and `src/bindings_static.rs` are generated from
[mono/skia](https://github.com/mono/skia) at commit `b2cfee470d3dd16c94fdc84e68184795aead852e`,
the commit SkiaSharp v4.159.0 pins:

- `include/c/*.h` (44 headers): Skia's C API.
- `include/xamarin/sk_*.h` (5 headers): the C entry points SkiaSharp adds and exports from the same
  `libSkiaSharp` (`sk_managedstream_*`, `sk_manageddrawable_*`, `sk_compatpaint_*`,
  `sk_managedtracememorydump_*`). SkiaSharp's `SKManagedStream` and `SKPaint` call them, so the
  SPIKE-01 audit needs them bound (the C++ headers in that directory are not included).

Fetched 2026-12-15 with `gh api repos/mono/skia/contents/include/<dir>/<name>?ref=<commit>`
into `.cache/skia-headers/b2cfee47/include/` (gitignored, never executed).

Regenerate (bindgen 0.73.2, libclang from LLVM 23.1.7):

```bash
export LIBCLANG_PATH='C:\Program Files\LLVM\bin'
# libclang does not find its own resource headers (stdint.h) on this machine:
export BINDGEN_EXTRA_CLANG_ARGS='-isystem "C:/Program Files/LLVM/lib/clang/23/include"'
cargo run --manifest-path tools/skia-bindgen/Cargo.toml -- .cache/skia-headers/b2cfee47
```

Output: 980 functions in each file (953 from `include/c`, 27 from `include/xamarin`). Do not edit
the generated files by hand.

| Header | SHA-256 |
|--------|---------|
| `include/c/gr_context.h` | `a9c7bc7452fd418026ee6e57893f211541e68f0620ec7117c47cd30f0111870a` |
| `include/c/sk_bitmap.h` | `fd7db266fa572121896a7992f13aca349569724e70adf0d6aeaadf416289e806` |
| `include/c/sk_blender.h` | `247fd02ec91e4fc9f574e5501d8276f213930e868220b51ab6cd5251597828db` |
| `include/c/sk_canvas.h` | `4a6404d5f179bc431d76bdcc440b19c2a1c72b1bfb32f8383808f3a7b3334be0` |
| `include/c/sk_codec.h` | `033ce5e60fec566f9478f0aacd589a4cc663db8af5b168fd7588b4b26bae4569` |
| `include/c/sk_colorfilter.h` | `57e8445cc67a07cd72a9efedd000cc9c1154ef7c4030e807155a0f3dcd20b0bd` |
| `include/c/sk_colorspace.h` | `86db5d575d32f93e0677d45bdaef3a860e8e4a3962fc2fadb4c9d9ab7c80344a` |
| `include/c/sk_data.h` | `61dcb12347ffca2b625147787eeb1159aa9fdc1e6b1674a965d24319aac999c6` |
| `include/c/sk_document.h` | `0155888e326d3cf9c49c57e6c2e6f27c1b6b82819e241dfbcf5c68df246fea2d` |
| `include/c/sk_drawable.h` | `9482950901c65225099791288af6408830317d8b63b789d68583b6fc28505975` |
| `include/c/sk_font.h` | `065b9f759d699102bb5d769eed4f33ada0d3056718965b718ae189542ef00ef5` |
| `include/c/sk_general.h` | `6aae325bbcb5826969573b0cc04524494af314af912af37335fcb4161f330da5` |
| `include/c/sk_graphics.h` | `fae2ec6cc35332598be63b8dc364a33a8ec4a0397ce9d20a2a6dc74fa872744e` |
| `include/c/sk_graphite.h` | `b498934881d63c88b3de44e80595bffda06c3ceb7a993ceff9fccfdca0c04c4e` |
| `include/c/sk_graphite_dawn.h` | `1c1b8229042cebf3cc9566582c9d14ada96fa83b4c47c11b730b2ba3a9215569` |
| `include/c/sk_graphite_metal.h` | `a04c3562e0980ab3b2211e425154e8d7bc8563784966840dd5f166072609a967` |
| `include/c/sk_graphite_vulkan.h` | `63a664876156d6c08d6f82f4dad277a163139011d9fe0518a98e5aee7b65d72c` |
| `include/c/sk_image.h` | `024933408c3abe3be57066b1885177f9615d16957157508bfe8a22739323ed6b` |
| `include/c/sk_imagefilter.h` | `56d44292dbb4c2921b7ed4fd1105acf84c13b8a40243235fcf94a1cf4e8f194b` |
| `include/c/sk_linker.h` | `83605e15e5ed8b588043e0980ef6d193300a4eb1e64d79ae004f19fe28b94dbb` |
| `include/c/sk_maskfilter.h` | `6a8d8b8d1e1f28e520360a14d27b2ad3fe8cf8474030f7d6c6534b652d44a5c1` |
| `include/c/sk_matrix.h` | `d11abccecb4bc9a5c8a370a871af600eeb18cd5f392ea8e0027b5bb9802ea891` |
| `include/c/sk_mesh.h` | `590789ed7896a5c55a94da4ce0f19022ead455bb894c662f1c8767b69ec0c941` |
| `include/c/sk_paint.h` | `f32b7ff001ff8ab0774a170a460ccfa18d2c2ebebc469e910381ea5577efa563` |
| `include/c/sk_path.h` | `9a2d82d211152a146c17318feb1ed6034f9ca520ddca29ad78511d30faf3814f` |
| `include/c/sk_pathbuilder.h` | `9a5ad6954e84618047abb14dd381cf5fe00ca07a61968bef98ad9d53d2b7de8f` |
| `include/c/sk_patheffect.h` | `42d07e5724fd9ef4f93496d09b301d453769d67382c38d4f609b25dede8b2ad0` |
| `include/c/sk_picture.h` | `aac619e8848bb04113facf3421102e382bba7eea4170bb2d8a56b46676b088fa` |
| `include/c/sk_pixmap.h` | `06ce7054347580c20265ad02e1d844a8954e071521c8d8394fe03a83451fcda5` |
| `include/c/sk_region.h` | `bc8f0cf4eb4301a271cb6eb0e4f04db5823ebd92acbc3ab465745b78fe6935ce` |
| `include/c/sk_rrect.h` | `5210f4852500e1dc7edc825575be70da3b0529e579a3ca030fbeb7c81f8e753c` |
| `include/c/sk_runtimeeffect.h` | `42b1821b769e2605e9e26bbf9e6a58cdec38183646a3e516f4862a7379633ea1` |
| `include/c/sk_shader.h` | `8685abc2e8a33afe73447a2c745a61188333e81de21127ab7fb86a33456b7033` |
| `include/c/sk_stream.h` | `931a73f00afb1df8744bea4e9a0d92e74ed816ea3acead5d67e97f846588943b` |
| `include/c/sk_string.h` | `fe4be19cb05fc702cc1eef3540199598712998062220d0abe499bfb9c3377366` |
| `include/c/sk_surface.h` | `2100016fc7a294b2e0ac1db12de5c02f57a505cc3ec31dc21f04a650126830b2` |
| `include/c/sk_svg.h` | `75777e1cf9d79cf44e63b63f9227db6b778b25ccf349868096579ff412711854` |
| `include/c/sk_textblob.h` | `7720b72478ab2eb761d070756e21c931ecdb96af51c40d955acf54e657275141` |
| `include/c/sk_typeface.h` | `70f056c25faaafb4d6e8609426aa34406e81a25a001120e71be69c328c8b8260` |
| `include/c/sk_types.h` | `e36b752285bccf2fa0598cd57ad57a2d0562f5cf9a0408b1cf7f90420d801d90` |
| `include/c/sk_vertices.h` | `44e25ae46d78fc0489762cb44bf6d13d0ce1e1ceeeb3908908c85cf8d3af0c84` |
| `include/c/skottie_animation.h` | `b730391b1b71d96a20d882c61f0cc8f44fbe76d0d7d3e2366a30a167b61c0dd4` |
| `include/c/skresources_resource_provider.h` | `1dc3bb6bb21b5efaa5af076c87e00cc8c9f4eb5143c146459735bc0a839c5d00` |
| `include/c/sksg_invalidation_controller.h` | `27283101f8a033bbd3e35ee2ca343d23de2ea4ee6f5421c9ddc3fa6d4b8edf84` |
| `include/xamarin/sk_compatpaint.h` | `54ab3e8d1f878eba94970918bfa7fae516c88705a79b26ac2255957d117a97d9` |
| `include/xamarin/sk_manageddrawable.h` | `014589c99bbad926245862acca02b5849b462cb5a26b52ff5594b483e213dea3` |
| `include/xamarin/sk_managedstream.h` | `c0876c7b275e21a43ade918d39efdfb846dcd41b17860063176f383628528f19` |
| `include/xamarin/sk_managedtracememorydump.h` | `51e46493e0e2d35ebd4ed9c195a9d6af70e16f1ea74ec6d583ec99c4291a4e9a` |
| `include/xamarin/sk_xamarin.h` | `4e74e2b39255c72a804be03d150a453375f2cdda02673e4f3eb69b1382724df1` |
