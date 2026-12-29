---
phase: 10-webassembly-host
plan: 08
status: complete
subsystem: graphics
tags: [skia, dispatch, emscripten, desktop, golden-inventory, wave-0]
requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: Passed Phase 8 verification at 414cbb0c and the frozen 65-case golden inventory
provides:
  - Crate-private SkiaDispatch alias with a zero-sized Emscripten forwarder for the 180 reached C-API functions
  - Desktop default constructors, desktop_missing_path and desktop_buttons_pixels with the solid-PNG control
  - Frozen stem, PNG, sidecar and exclusion hashes for the 65 catalog goldens
  - Structure decision record for 10-01 and 10-07
affects: [10-01, 10-02, 10-07]
tech-stack:
  added: []
  patterns: [target-selected dispatch alias, linked empty-path selector, nonuniform pixel probe]
key-files:
  modified:
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-gfx-skia/src/skia_font.rs
    - crates/uno-gfx-skia/src/skia_drawing_session.rs
    - crates/uno-gfx-skia/src/lib.rs
    - crates/uno-gfx-skia/src/skia_font_provider.rs
  created:
    - .planning/phases/10-webassembly-host/10-08-SUMMARY.md
key-decisions:
  - Route the explicit SkiaSharp type through one crate-private SkiaDispatch alias; Emscripten forwards only the 180 reached functions, not a symbol table.
  - Emscripten SkiaLibrary::load reserves the empty path for the linked library and rejects any filesystem path before access.
  - The Buttons pixel probe requires visible pixels and at least two distinct BGRA tuples, and rejects a valid same-size solid PNG with a dedicated UniformRejection::Uniform.
requirements-completed: [APP-06]
completed: 2026-12-20
actuals:
  tasks: 2
  commits: 2
  base_revision: 612b1c69
  plan_head_after: b6835afe
---

# Phase 10 Plan 08: Desktop dispatch and capture controls summary

**Desktop keeps dynamic Skia dispatch for text, images and recorded drawing, and the shared dispatch boundary is in place for 10-01's static link.** Both automated rows pass with their markers. The 65-case golden inventory is frozen below.

## Revision and task commits

- Base: `612b1c69` (merged main with passed Phase 8 verification `1d0a3e73` and completed Phase 9).
- Task 10-08-1: `1b83c50e` — `refactor(gfx-skia): route desktop dispatch through a shared SkiaDispatch alias`.
- Task 10-08-2: `b6835afe` — `feat(gfx-skia): keep desktop default constructors and prove Buttons pixels`.
- Verification ran on the tree at `b6835afe` (this summary and the 10-VALIDATION checkbox are docs-only).

## Task 10-08-1 — shared dispatch and missing-path rejection

- `skia_handles.rs` defines one crate-private `SkiaDispatch`: on Desktop it aliases `uno_skia_sys::SkiaSharp`; on `target_os = "emscripten"` it is a zero-sized adapter whose `forward!` macro emits inline forwards to `uno_skia_sys::sk_*`/`gr_*` for the 180 functions the crate actually calls (sessions, destructors, fonts, recordings, filters, geometry, effects, codecs, PNG, GL). No generated binding was touched and no full symbol table was materialized.
- `skia_font.rs` and `skia_drawing_session.rs` now name `SkiaDispatch` instead of `uno_skia_sys::SkiaSharp`; `SkiaLibrary.sk` is `SkiaDispatch`. `nn`, `Arc` ownership, `GfxError` and the public path-based `load(path)` APIs are unchanged.
- Desktop `SkiaLibrary::load` keeps `sys::load`; the Emscripten branch treats the empty path as the reserved linked selector and returns `GfxError::LibraryLoad` for any non-empty path before touching the filesystem. `SkiaLibrary::load_linked()` is the crate-private linked constructor.
- `desktop_missing_path` (unit test in `skia_handles.rs`, Desktop only) first loads the valid default library, then loads a unique nonexistent temp path and requires `GfxError::LibraryLoad`, printing `DESKTOP_LIBRARY_LOAD_REJECTED` only after the check.
- Emscripten adapter check: the same `forward!` block was type-checked in a scratch crate (outside the repo) against `uno-skia-sys` `static-link` on the host target with `RUSTFLAGS="-A dead_code -D warnings"`; exit 0. Static compilation, linking and the 10-01 adapter smoke remain 10-01's gate.

### Task 10-08-1 verification

Environment prefix: `PATH="$HOME/.cargo/bin:$PATH"`, `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (the worktree has no `.cache`; the verifier's cached 4.159.0 DLL was used).

Command (plan row, from the repo root in Git Bash):

```bash
timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia --test draw_ops --test fonts --test images --test record_replay && mkdir -p target && dir=$(mktemp -d target/dispatch.XXXXXXXX) && timeout -k 10s 120s cargo test --locked -p uno-gfx-skia --lib desktop_missing_path -- --show-output > "$dir/probe.log" && grep -Fx DESKTOP_LIBRARY_LOAD_REJECTED "$dir/probe.log"
```

| Run | Exit | Elapsed | Result |
| --- | ---: | ---: | --- |
| First (cold compile) | 0 | 15 s | draw_ops 8, fonts 2, images 9, record_replay 5 passed (24/24); marker found |
| Final at `b6835afe` | 0 | 5 s | 24/24 passed; `desktop_missing_path` 1/1 passed; `DESKTOP_LIBRARY_LOAD_REJECTED` on its own line |

Artifact: `target/dispatch.7TUkvjn5/probe.log` (final run; earlier `target/dispatch.xcwXc3cC`, `target/dispatch.4omgIme3`).

## Task 10-08-2 — default constructors and Buttons pixel controls

- `SkiaDrawingFactory::load_default` (`lib.rs`) and `SkiaFontProvider::load_default` (`skia_font_provider.rs`) keep the Desktop `locate_library()` path under `#[cfg(not(target_os = "emscripten"))]`. On Emscripten the factory uses `Self::load("")` and the provider uses `SkiaLibrary::load_linked()`; both go through `SkiaLibrary::load` with the reserved empty selector. Decoder creation stays on the factory (`create_image_decoder`).
- `desktop_default_constructors_smoke` (`lib.rs`, Desktop only): both default constructors succeed and the default provider and factory draw a "Buttons" glyph run from committed `OpenSans-Regular.ttf` into a software target (ink present).
- `desktop_buttons_pixels` (`lib.rs`, Desktop only):
  - Ordinary runs generate a 4x4 multicolor PNG from a raster target, decode it with `factory.create_image_decoder()` and `frame.copy_pixels`, and require `check_nonuniform` to pass.
  - Control: a valid 1024 x 720 solid PNG encoded from a cleared raster target (`clear(0xFF20_4070)`) decodes successfully (1 frame, 1024 x 720) and then `check_nonuniform` returns the specific `UniformRejection::Uniform` (not `Blank`, not a decode error).
  - When `UNO_BUTTONS_PNG` is set, it reads that exact file (must be an existing file), requires the PNG signature `89504e470d0a1a0a`, decodes one 1024 x 720 frame at scale 1, requires visible pixels (alpha != 0) and at least two distinct BGRA tuples, and prints `BUTTONS_NONUNIFORM_BLANK_REJECTED` on its own line only after both the external capture and the solid control pass. Without `UNO_BUTTONS_PNG` the marker is not printed.

### Task 10-08-2 verification

Command (plan row, same environment prefix):

```bash
timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia && mkdir -p target && dir=$(mktemp -d target/buttons.XXXXXXXX) && timeout -k 30s 1200s cargo run --locked -p catalog -- --headless "$dir/buttons.png" --page Buttons --committed-fonts && capture=$(node -p 'require("node:path").resolve(process.argv[1])' "$dir/buttons.png") && UNO_BUTTONS_PNG="$capture" timeout -k 10s 120s cargo test --locked -p uno-gfx-skia --lib desktop_buttons_pixels -- --show-output > "$dir/probe.log" && grep -Fx BUTTONS_NONUNIFORM_BLANK_REJECTED "$dir/probe.log"
```

| Run | Exit | Elapsed | Result |
| --- | ---: | ---: | --- |
| First (cold catalog compile) | 0 | 53 s | lib 7, draw_ops 8, effects 8, fonts 2, images 9, record_replay 5 passed (39/39); capture 1024 x 720; marker found |
| Final at `b6835afe` | 0 | 9 s | 39/39 passed; `desktop_buttons_pixels` 1/1 passed; `BUTTONS_NONUNIFORM_BLANK_REJECTED` on its own line |

Artifacts (final run):

- `target/buttons.TSlQ4fSt/buttons.png` — catalog `--headless --page Buttons --committed-fonts`; 1024 x 720, 32,418 bytes, PNG signature valid, SHA-256 `b165702c5eedda6fc1fcfb14909edb833bc2a44b7d4b9d661535df85b14f76fc` (identical hash on the first run at `target/buttons.FAOVBR3L/buttons.png`).
- `target/buttons.TSlQ4fSt/probe.log`.

The catalog headless path traced through `HeadlessHost::new` → `install_committed_fonts` → `SkiaDrawingFactory::load_default` → `install_image_decoder(factory.create_image_decoder())`, so the row exercised both default constructors and the shared dispatch for text, images and recorded drawing.

### Other gates

| Command | Exit | Elapsed | Result |
| --- | ---: | ---: | --- |
| `cargo clippy --locked -p uno-gfx-skia --all-targets -- -D warnings` | 0 | < 1 s warm | clean |
| `cargo test --locked -p uno-host -p uno-dispatch` (validation quick check) | 0 | 1 s | 36 passed (13 + 23) |

## Frozen golden inventory (Wave 0 item)

Evidence checked:

- `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md`: `status: passed`, 4/4 roadmap criteria, revision `414cbb0c0ab28c60975646986fbe725d671ffe43`, `behavior_unverified: 0`, gaps remaining none.
- 08-49, 08-57, 08-58, 08-59 and 08-60 summaries are all `status: complete`; 08-60 records 84/84 comparisons passing (65 catalog + 19 other), 65/65 catalog pairs, and the reviewed replacement captures.
- `git rev-parse HEAD:tests/golden` = `5d62c0a5e8c1ba42621e38f60902aef4bbf31b3f`, equal to the verified tree hash recorded in 08-60 (`43b520cc`); last change `4db70df8` (2026-12-20, NavigationView captures).
- Guard and policy blobs: `apps/catalog/tests/golden_sidecars.rs` = `03b17e9fc9d51b382e170bf8874c96b9bac63254` (matches the 08-59 deviation record); `tracking/deviations/08-57-catalog-oracle-alignment.md` = `7356561173f8d960e3bc0889570680cb5130d9ba`; `image-diff-policy.toml` = `663dfb1856b64574c904801eece7142a701f7989` (matches 08-60); `image-diff-policy-gl.toml` = `4d4943bf62a52f62dccbba47513403b43a2de5f8`.
- All 65 materialized `tests/golden/catalog-*.png` files start with the PNG signature and their SHA-256 equals the committed LFS pointer oid (0 mismatches). Sidecars are 65 matching `catalog-*.json`.
- Exclusions: only the 7 RangeProgress sidecars carry exclusions (2 rectangles each, `RingDeterminateBounds` and `RingIndeterminateBounds`); the other 58 have `"exclude": []`. The hash of `[]` is `4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945`.
- Combined inventory digest over the table below (stem, PNG, sidecar, exclusion, count; tab-separated lines): `642df61c80464e88e74cf4f0ce81e3f13ccfddc4455fd6ca9595f1d459e10582`.

Exclusion hashes: `exclude` arrays serialized as compact JSON with sorted keys; 58 sidecars use the empty-array hash above. The 7 non-empty values:

| Stem | Exclusions | Exclusion SHA-256 |
| --- | ---: | --- |
| catalog-rangeprogress-dark-ts100-100 | 2 | `4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c` |
| catalog-rangeprogress-dark-ts100-pointerover-100 | 2 | `4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c` |
| catalog-rangeprogress-highcontrast-ts100-100 | 2 | `bd34c21799e79c793ae8697670adfecd6310404cd7043ebd2a1a81ff13b95fbc` |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 2 | `bd34c21799e79c793ae8697670adfecd6310404cd7043ebd2a1a81ff13b95fbc` |
| catalog-rangeprogress-light-ts100-100 | 2 | `4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c` |
| catalog-rangeprogress-light-ts100-pointerover-100 | 2 | `4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c` |
| catalog-rangeprogress-light-ts150-100 | 2 | `c0d7709a4f47cfd7382018b24d1c8df4e06e2acf76f80e16422a5ad53d99dbfa` |

Full frozen table (65 stems; `exclude_count` 0 rows use the empty-array hash):

```tsv
stem	png_sha256	sidecar_sha256	exclude_sha256	exclude_count
catalog-buttons-dark-ts100-100	99f851f1b6a1b90f4b3af9726c53044cf4db11be8d492d9a677ea869eb4ae902	4fb5db3b0b28af529397431f60c3c3a32ac604fb20185357a8f0cfca45ebdc01	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-dark-ts100-pointerover-100	082e4fd4f919969e45c48e28f946064b68b9ddcc90a14169f28136f5c0583e2c	d14b593bd4e3f960ab73dfb3a6d87ff8ebd58214815ce16829812d97cf99537f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-dark-ts200-100	ee9e3fdc0d901a60d2a36bf36ae42c917f8282ba8562da3a67df1d2160ab69a8	7e9867dc39cb2a9887ce0e3d7db50e95f428efaa74d25dab7400dff9fa34879c	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-highcontrast-ts100-100	31fcf98015d20b9a6a42b4872b4bf2b4a6857704b59f360178919376601b624b	868f846ac42820fbb1dcbe3d8f0d0dd91b88eb251633e12570c4f4d2ae9497ca	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-highcontrast-ts100-pointerover-100	03dc98d01e45178882a55618c2c970c62520908adec7d2fc2a7550e448a7720b	77fd65874b3e009d048d5f52baceafc19050cfbfa4dcaeab12d0038a651cb80f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-light-ts100-100	fe6f2b5e2ac4b28c620429fa43922409a5501abb263a2578c15fb2a1ab0a1f69	bb6442ecabf9356087dcde6dfc27b4fd94c0c56f39600894f4759bbb7a6083c8	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-light-ts100-pointerover-100	9fe816675a0d270fb55451732ceac45890a4983db2d57457d779d5e8b78a0d46	dcc478851ff9f07289bb89b27cae67a9e295d403880795dc31bdb8b43760cfc9	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-buttons-light-ts150-100	c2caeb9f7b1e729437720aa50b57cad6cd077a5b74b997d3bfcc4a0060453339	4ddddfc91aa21f5bf3d25e4a75eed6bc66d197bbabbc3fa7a1fb51d17f8b9f9c	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-commandslayout-dark-ts100-100	856cbc9d4cfa7de894c82dc1d0ad7819b5f32e426112edb78a9b0f483630eefb	08bcd22a3841d7d353334e370c26052f89e20e60bd0a5a838cc23f56705cccac	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-commandslayout-highcontrast-ts100-100	f35d9f339e9689505dcae089707ea15dbbbb181c078975ee731e3e557c1ba952	d1255eb4e755041515dfc794f7bd1ba6620b9bcb2e91122123385e3e7fe4dad1	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-commandslayout-light-ts100-100	fa9cc2b26e82bb5f71d7f5ba496a5b6448e2961c4643bff39fa71d2fc97e02fd	5c74b52778c221e3a7d34769a67ea29e189ae27a6040fe8a3c1a6d067b65e1aa	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-commandslayout-light-ts150-100	69e56d6437d3863f06f3fb7ef532970f323638508cbe41742212097f0f913da8	16f93f5071c76fa40c5c85a8efeb9a92ba7d3eb54df77bc5ed244a9844f657d0	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-dark-ts100-100	e7d482d75615c69caebe2237d0b395d43305b578209ea75e8009673e0978edc3	3bb3d742f59be2d6253574d9fdf6c59dcb1cb3bce2945b68c47c1dd284e67642	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-dark-ts100-pointerover-100	b465b9fb80a63f536eff8053b6ba19789f978187e5ab475dbdb5b36c9d6849d8	00d956ba0ad2ea144247eb1a030ecff6a682e8cfd8a78c54c275c8b30240b118	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-highcontrast-ts100-100	d67d246e40717f4a8798790c59d6f9cdba21b59c460e01a0852006ed266f8010	83f59103a2384f7cda27b8a53b7285227dced1a5a498db76148d12a7e47376b2	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-highcontrast-ts100-pointerover-100	f05c4c80ab94dfd958da7b12771341dfa0d3e70fce8fa1004c0f57adfebf749d	b967bd0c48283166faac97dd2b2020fe44b4e3e84eecdb8d8d7fff00100b55f5	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-light-ts100-100	1c78752ecc7cc6ad76b401df1c82ca334342bda68e3c00aa1ea8b546132ec70d	2e7f9e34c691cd7344f9248c56fff953566bb6c4ca25833017a89fa6a18067ea	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-light-ts100-pointerover-100	b2ecd73e56d1360e95e211aeed29d8bc6dc8ce7b88d4d5bb11f0c7ec8e60c6d0	bc7e5b39f3eacb5040623146a04af63e6637024e9a45afa42cbf112b521eca05	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-dropdowns-light-ts150-100	788c09ab76e64dc248c444ad1e0803e55f431c9df41bd11c922e0ac039c87698	f797f13f1ab945915d293454acbd35a99bccef830e1ae6446b55f441c3c8d58f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-dark-ts100-100	7fc7baf45c2987b44c43e0d5b0a962bd5a4b1f07179ea5d6d5feca8bb1f6277c	6b0e7ff1d519c2cfcf2f61bddfc9deaf4949e807f717a11ef54a8abc46cf48e5	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-dark-ts100-pointerover-100	122bb1e14aabf44b6fa926c0c2b5e4c3b4a4c3ee65e9528897e4fb33d67803aa	8703d3525ec0be177cf37daa19e7384ae7b51d68e9034a881fe536fb54a2d268	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-highcontrast-ts100-100	6ec3a039be869e2b56c515a33bcc1ea2badee46964fcfc203b7886733c246c55	f335c33e06f993f44e9a7949a9b15db0b37b5be34a5fa5431ad2ef3567a4c6ca	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100	e4a1e37662e1c33048d5a51f6bd6130ab3e4c6194161bc950bb4e23df24b0994	e2b0a75e83344b99bce9b67ed9071c079e824285d582876539a7f55fd615fdb2	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-light-ts100-100	09e3bfa9e2f03154dcb75351579cee7580f1447bbcbebb7b536f2a8c812cd3a3	d59fbb731bb371824253a2907fc78f75b877c10b18d851b6f9433c7d251ccad1	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-light-ts100-pointerover-100	fc45b0ebf558e32e9dacc4ea11516f8513bdc14bb4da34c661f63bc2cd86dfb7	7962e58d7172001623047bffac6fe58fe7ea10a8bb419830752e1a30f2af720f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-flyoutsdialogs-light-ts150-100	198d4b068b9b031da117a381c5a5281fcf24eb4bbd6865d311ea334a2397f2bd	7f6c4a95fbde7239eb70d8a87fdfe940898c838182c08bb301e1d77671ba2c98	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-lists-dark-ts100-100	9ad3e20a91e3ae102b5e7251c7d179978ee93f950b813622748136dee675c0a3	0465bdd07aeee60ed3ed33595774fee01c3610b9f9f9f3d36841830d55d253cb	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-lists-dark-ts200-100	692d15d2e67de380d41e0837c8e60ed5e5ae75401e89da2e72d51f0e360c62e2	040e4f875e52decb4b659a73f5ffe073ecaba866b22cededf24a044920c6b402	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-lists-highcontrast-ts100-100	a4478dbb167a477e1acd227cfb256c825b8234a20c5f7a0f0e5454a3e5fe2c2d	5c3daa529afb8bf349121b878aaf434af00342cbbdef6c297b6e79be09ba0f20	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-lists-light-ts100-100	f485f9e17eb806715c15741d490e56e041ed1f5825653248e7a2f4eb8c7d6512	d0d6143bf5e56aede2dcf750745b32fe2d78d6eb0c0708e68738cc8a8722536c	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-lists-light-ts150-100	91e73976a7a6736c27ce15c7c99415a2a8f018d11dbdcb5e012421f273fe749f	77b6927ee7e67022b8d63bb94ca094d4f8b64945129ed06ce018cca309439882	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-navigationview-dark-ts100-100	60cb1fe632cbcc22dbd86590fc12f95f9f0ea0b159d419c25832562f55b6fc5a	86c570d518b2b0fe36e68314e7f0aeb887d2e2303fef98ecedee4fe64e2e2fb2	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-navigationview-highcontrast-ts100-100	7db9fb199405378bba5be4d150df3671cc9e0533a21991ffd1c8a788ea9fc005	6d44601334e193098460c97ee56a93b8b2e6534bcd766bc0e211c890e3d8b179	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-navigationview-light-ts100-100	a2fe6a192a82ad0256ad2126c7285b4f1e5eeef35d1cea62bcbf967a41eb25d3	286a6dae8adb365581029fce7aea4278054022869111f34ee8c1e4874d811022	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-navigationview-light-ts150-100	e88dc4772ad844aea98a00367f5208da6cbd50bd68f4d07ee543ff24b9c64ff1	c340e9b848e89d9204a25f1c9511762f08de7d490f29b94619c9ef19093271d5	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-rangeprogress-dark-ts100-100	80a164783a9aef7c4947c1a6a2f51c24710942c10b03e6b0ea3dd547f219c984	a25067240b13ec5caf8f72a95d41d91aa1493df67aa0b2b9cd3e8af060fada57	4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c	2
catalog-rangeprogress-dark-ts100-pointerover-100	9afef390fcf2593798374a3f3ee14cf6d6c46b4e5a742ea91206c4904e08fa13	8b80321fac7758b3c2de6b61e1cd5122e939d19eb69d2025a79034ffb5bf3278	4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c	2
catalog-rangeprogress-highcontrast-ts100-100	1aa006b9a10c3ead3da93c570d5a299ac4dcc04fb47e332fd65708494858b911	211e176026289a26655a74721ee0fc4ed82975060451dac7dbd9cf1dea1d69d6	bd34c21799e79c793ae8697670adfecd6310404cd7043ebd2a1a81ff13b95fbc	2
catalog-rangeprogress-highcontrast-ts100-pointerover-100	982b3c8144b2e7a77654b6cb0140552c83e4a8254291e10d74d7febbc0730d78	e693fe36d4842fca5c15055f1c6647916a0c4f0af5134b161de9b532bc5dd9f0	bd34c21799e79c793ae8697670adfecd6310404cd7043ebd2a1a81ff13b95fbc	2
catalog-rangeprogress-light-ts100-100	c4ee4c13631da3930bcb76a77e947b008f845943a565945e8cfe946e5dd7f28e	388873fcc99a4d0813a9794843cce99d53c92403d0418c9acd49cb3cf43de0ae	4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c	2
catalog-rangeprogress-light-ts100-pointerover-100	76c4230812a49eb15ac990dde71dac144e5eb4fa2c999903fdc3ff4949f0ac16	cf596455440fb25155c49b9f8c9072104e0a749a56d5389c2bb0486ff49d22c1	4dcf8fb3597129c4c32ee30e9617a7b317643a06502dd0dd602c4dee3cdced5c	2
catalog-rangeprogress-light-ts150-100	66809052ef3117120a01c2eb7c1a13ebb710f9ab549618c157bb3ea17bbc6549	2b0e7ea1c6662f56891b26d720b864dfb9e3beeb95ad027f55f6cbf66b22376e	c0d7709a4f47cfd7382018b24d1c8df4e06e2acf76f80e16422a5ad53d99dbfa	2
catalog-settings-dark-ts100-100	f2dceccab2e7c623fb4a1f6e2e7c77a0ac5fe29b555e1e4a2da52ddd97d4e4af	814f0a94d74031673ae205eefbd231db4001dad4d439c7f079c36a09a28c2ec1	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-settings-highcontrast-ts100-100	31d6d2638d74bc1d471998f6a583821d556ec1a553f9ff76ec4ff32c79893d0c	088ab2a99ba7d1d3226da5b4991673684e404392e7aa22cf30d0d3e20c0e12e9	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-settings-light-ts100-100	65ca3c5d52c0ba39eaffc18c7e2ec1fa14acb8bb71cff2077b886e0ebe6ec895	e1ac8e3b024806d5fe66d8294aae41feb34d0926724d728a16a77fe1eb5f58b9	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-settings-light-ts150-100	31110a405411a36afc09ac3d79dac297fb278d59e306a848b24cf2bd48cde3f6	4fe5b507b699f41c342a548d860d88dc8faf1d2fc59e4a27e2978f64ebf0c1a7	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-tabview-dark-ts100-100	0bbafed8ef4b76c945f99eef1c2164f101c550062c9628faa97fdc54ee388cee	0d1f4c03d525010912bc323b0524c2702e8847778ad924d3c1de3db3150bb85c	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-tabview-highcontrast-ts100-100	ea406fc6e8b16d5813047f23db8e95352195e3aa2a84fc21621f75cb65841ec2	21ecf3a03ed56680459a452da9b69502c87841453d02c54fc7275a170df6452b	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-tabview-light-ts100-100	b7832ad6219040d1a642cb7e6a5a9340cdc3a7a09f491a8108198fbc3a9ebd4e	9e48c484875edaf090dfb17d0a83d54c94d1e04465ea1af61c88e7a74fc8463f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-tabview-light-ts150-100	7bd65eaf9eb8ac3b32ce4df533eb7b1dc87c6f1a7c9de4c95bd7cf1b596e266c	1f6593afb3731d81157c00579fbc31741d655a8f999bd9d4ac03f03eb4ea7e64	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-dark-ts100-100	92e4027495c22b5da8a9ef7a12cf3286d2307f3eb3fa1d0ffe482bd099565367	eb76e1f2c3c5c1c1ff0a31a047f03507b989662795fb10340b76ba9a27f2d744	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-dark-ts100-focused-100	76525bdf162ed135d89cc59ce0d92063d5d1e8b641594c69be9f65e97fcecc20	da31eb097dadf1acc8cb497ee35e0f6541188e8181101d7db4b1450377762679	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-dark-ts200-100	aaf866a6529ba41afea6b7b8755598d828235808243210dbba06edeaa20619bb	b6244af17389f7519abd50880b6eb1ae2525491de63a055227fe6f19bd6c41d3	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-highcontrast-ts100-100	bb6f684bbc456dfdaeb1fa84d63236480ca4732079a654c98e7265aad3b9b5fe	e2b342dad2e2b43eef98d40ffa367090503863f3acf74ecaf87c4a7c35284f21	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-highcontrast-ts100-focused-100	d20e8337d2777c6ac0dee256c56bd30d9ebe8657d9fe4bdcb47c4987c70fbd2d	a0573603887bef6423026134fe67698d2c8f4e958944bbdfddc5fc2a0f39d85f	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-light-ts100-100	898cf02c55fc10f9e6cacff258a836b8b24da6d30aa6ba767fef881e8bb66463	f781e091558ce21d6e1b3534d53cb0176f5dae9585e0b55b132c4bf677f3ed2e	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-light-ts100-focused-100	b3df305f5d5eb6be793a9461f35010a43c4fa7cca307c780ae8478f81a05b4fb	0fae5a641da7bd0c4be1c44814bfd79203fbb03fa9bcf5c32f5c5c59ac83e6b0	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-textinput-light-ts150-100	00ccad146357f7e52a266fd3ee5edab6cb0ca477e4a5c620ec1474b9bfbb0967	c6da9747a9f0b5df3a29f9fe5f8cc001fe029d4ad814629e520035964d9148ea	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-dark-ts100-100	c8b865f0e21f4f24763403f4e43bc211901ead4f8de257c4d08b1d67238115f3	1b00025fcd46a1be0a8defd3dfab236daa6be8ad36a6749dd7b233294fc9ade1	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-dark-ts100-checked-100	546ca3e6600741bdc42711d96ae891eb69de25f9b6e36f706caae280e460bb3d	bdb0ed41827ff950c1ed790e9c35bd30be31755c26d91cd529f7779de6c4f250	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-highcontrast-ts100-100	62eaa981eecef53999453722b9787434a756ab2438e01fef145fb2e480d4f991	a7b0797dfd67ad743ba2c38878a35d8aa80efe3f9614b28865a9dfb5679f3727	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-highcontrast-ts100-checked-100	e27ed8d0daba055d3babce0918a719e834475b12e0bf34029ab734f757deec28	9d3eaa848e22135607e24fe6f8402d1fc11f94461aefd79913e451ab511d1004	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-light-ts100-100	080376033e09bd4198d30eb6f3d897b8ae00dbc80ff6adc85b3c265123de1518	a8d1c84d2fd6501c2ff0488e41b98cbf9c4f0f70a419232266244de40530d5a2	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-light-ts100-checked-100	91a509612aa1711c487a219e3c301f92b43fab399a8599d6609dab495a9d0f10	1839946a306a8eda1b45e16c8ab78993829a6790285e3194f346acc96de81711	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
catalog-toggles-light-ts150-100	33184b328f0a27eca39e6748965be3bd83246957490aa5231f517a1944d0fa76	0c66d7a2ee9fd6a68b1add841240e855a59b46212415b7540dec50436644389b	4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945	0
```

## Wave 0 structure decision record

Recorded in 10-VALIDATION.md on 2026-12-20 and carried forward for 10-01 and 10-07:

- Owner approved the planned Rust browser host crate `crates/uno-host-wasm` under the existing workspace glob, with the feature-gated `adapter_smoke` binary target and required local Cargo path links. No additional package, framework or purity exception was approved.
- The pinned SDK (11.0.101 with workload set 11.0.100 / wasm-tools 11.0.100, Emscripten pack 6.0.2 revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`) and Skia (SkiaSharp 4.159.0, archive SHA-256 `f2d3ca6c9b60e2646c159ee67ab2838d2671ab3fc0719e8455c0b0f81a56e124`) versions stay pinned.
- Playwright is approved for CI-only use on Ubuntu for Firefox and WebKit under ADR 0002; its dependency, lock, provenance and browser-download review remains a separate approval and is not yet exercised. Local verification stays on built-in Node/CDP.

## Outstanding decisions and limits

- **Emscripten compilation is not established here.** The `linked` adapter is `cfg(target_os = "emscripten")`; it compiles in the crate only once 10-01 selects `uno-skia-sys/static-link` for the target and links `libSkiaSharp.a`. It was type-checked against `bindings_static` in a scratch crate (host target, `static-link`, warnings denied except scratch-only `dead_code`). 10-01 must prove the real static build, the adapter smoke binary and the single-archive link.
- 10-01 and 10-07 still need to recheck scope against the structure decision (the shared Wave 0 checkbox remains open until they do).
- 10-01 also owns the target feature split in `crates/uno-gfx-skia/Cargo.toml`; this plan did not edit manifests or generated bindings.
- `desktop_buttons_pixels` treats "scale 1" as the observable 1024 x 720 frame dimensions from the default headless capture. It does not read a sidecar.
- Only the 10-08 rows, the crate clippy gate and the validation quick check ran; the full workspace gate, image-diff gate and browser/Mono rows belong to later plans.
- **Environment note:** the second catalog link failed with MSVC `LNK1140` (program database limit) because the C: drive was full (33 MB free). Removing this worktree's `target/debug/incremental` cache (1.7 GB) and stale catalog PDBs restored space; the re-run passed with the same PNG hash. No tracked files were affected.
