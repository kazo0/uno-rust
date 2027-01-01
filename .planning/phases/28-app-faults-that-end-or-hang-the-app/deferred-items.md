# Deferred items of phase 28

| Found in | Item | Where |
| --- | --- | --- |
| 28-02 | A line with flat dash caps and more than 1,000,000 dashes draws nothing; with other caps the same line is solid. Skia refuses so many dashes, and for flat caps it leaves the line without a stroke. It was so before the plan. A pattern below a thousandth of the thickness is solid now; the rest stays, for example [8, 8] on 17,000,000 px. | crates/uno-gfx-skia/src/skia_geometry_factory.rs, `get_stroke_fill_geometry` |
| 28-02 | The four effects of D-09 (Contrast, LinearTransfer, GammaTransfer, CrossFade) need more than a new program text. The port compiles them with `sk_runtimeeffect_make_for_shader`, and this Skia makes no colour filter of such an effect, also when its numbers have the right size. They need `sk_runtimeeffect_make_for_color_filter`. | crates/uno-gfx-skia/src/skia_effect_filter.rs, `compile_runtime_effect` |
