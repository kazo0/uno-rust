// Browser reference set (10-05, SC3 option 1): measured browser references per backend, compared
// under the existing strict policies, and a bounded browser-vs-Windows residual check whose margin
// lives in image-diff-policy-browser.toml. Imported by catalog.mjs; Node built-ins only.
//
// Each runner platform has its own measured set (10-12), because WebGL output depends on the
// machine that renders it: tests/golden-browser for win32, tests/golden-browser-linux for linux.
//
// Layout of a set (committed; PNGs are git-lfs like every golden):
//   manifest.json                     binding, generation record and every entry
//   <backend>/<stem>.png|.json        reference and its sidecar (frozen exclusions)
//   <backend>-residual/<stem>.png     the pixels that differed from the Windows capture when the
//                                     set was measured (white = residual)
// <backend> is `raster`, and `webgl` when its repeats were byte-identical.
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const REF_DIRS = Object.freeze({ win32: 'tests/golden-browser', linux: 'tests/golden-browser-linux' });

// The set for one runner platform. Resolved on use, not at import, so cases that need no
// references still run on a platform without a set.
export function refDir(platform = process.platform) {
  if (!Object.hasOwn(REF_DIRS, platform)) throw new Error(`BROWSER_REFS_UNSUPPORTED_PLATFORM ${platform}`);
  return REF_DIRS[platform];
}

export const BROWSER_POLICY = 'image-diff-policy-browser.toml';
export const STRICT_POLICIES = { raster: 'image-diff-policy.toml', webgl: 'image-diff-policy-gl.toml' };
const STEM = /^catalog-[a-z0-9]+(-[a-z0-9]+)+$/;

const sha = (b) => createHash('sha256').update(b).digest('hex');
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const readJson = (p) => JSON.parse(readFileSync(p, 'utf8').replace(/^\uFEFF/, ''));

// `key = number` from a policy file (the same flat TOML the image-diff tool reads).
export function policyNumber(path, key) {
  const m = readFileSync(path, 'utf8').match(new RegExp(`^\\s*${key}\\s*=\\s*([0-9.]+)\\s*$`, 'm'));
  if (!m) throw new Error(`POLICY_KEY_MISSING ${key} in ${path}`);
  return Number(m[1]);
}

export function browserPolicy(repo) {
  const path = join(repo, BROWSER_POLICY);
  if (!existsSync(path)) throw new Error(`BROWSER_POLICY_MISSING ${BROWSER_POLICY}`);
  return { growth: policyNumber(path, 'residual_growth_fraction'), dilation: policyNumber(path, 'residual_dilation_px') };
}

// What a reference set is valid for: the Skia archive, the committed faces, the two strict
// policies (file hashes; they are frozen) and the browser policy's values (its comments carry the
// measurement and may be edited without invalidating the set).
export function referenceBinding(repo, skiaSha256, browser) {
  const assets = readFileSync(join(repo, 'crates/uno-host-wasm/src/assets.rs'), 'utf8');
  const fonts = [...assets.matchAll(/source: "([^"]+)",\s*sha256: "([0-9a-f]{64})"/g)].map((m) => ({ file: m[1], sha256: m[2] }));
  return {
    skia_archive_sha256: skiaSha256,
    fonts,
    policies: { ...Object.fromEntries(Object.entries(STRICT_POLICIES).map(([k, f]) => [k === 'raster' ? 'software' : 'gl', sha(readFileSync(join(repo, f)))])), browser },
  };
}

const inRects = (exclude, x, y) => (exclude ?? []).some((e) => x >= e.rect[0] && y >= e.rect[1] && x < e.rect[2] && y < e.rect[3]);

// Pixels whose largest RGBA channel delta exceeds `t` (the image-diff rule), outside `exclude`.
export function residual(cand, ref, t, exclude) {
  if (cand.width !== ref.width || cand.height !== ref.height) throw new Error(`RESIDUAL_SIZE ${cand.width}x${cand.height} != ${ref.width}x${ref.height}`);
  const { width, height } = cand;
  const mask = new Uint8Array(width * height);
  let count = 0; let compared = 0;
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    if (inRects(exclude, x, y)) continue;
    compared++;
    const o = (y * width + x) * 4;
    let d = 0;
    for (let c = 0; c < 4; c++) d = Math.max(d, Math.abs(cand.pixels[o + c] - ref.pixels[o + c]));
    if (d > t) { mask[y * width + x] = 1; count++; }
  }
  return { width, height, mask, count, compared };
}

export function dilate(mask, width, height, r) {
  if (r <= 0) return mask;
  const out = new Uint8Array(mask.length);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    if (!mask[y * width + x]) continue;
    for (let dy = -r; dy <= r; dy++) for (let dx = -r; dx <= r; dx++) {
      const nx = x + dx; const ny = y + dy;
      if (nx >= 0 && ny >= 0 && nx < width && ny < height) out[ny * width + nx] = 1;
    }
  }
  return out;
}

export function maskToRgba(mask) {
  const out = Buffer.alloc(mask.length * 4);
  for (let i = 0; i < mask.length; i++) { const v = mask[i] ? 255 : 0; out[i * 4] = v; out[i * 4 + 1] = v; out[i * 4 + 2] = v; out[i * 4 + 3] = 255; }
  return out;
}

export function rgbaToMask(img) {
  const mask = new Uint8Array(img.width * img.height);
  for (let i = 0; i < mask.length; i++) mask[i] = img.pixels[i * 4] > 127 ? 1 : 0;
  return mask;
}

// The bounded browser-vs-Windows check. Every differing pixel must lie in the measured residual
// (dilated by the policy), and the count may exceed the measured count by the policy fraction only.
export function boundedCheck(cand, windows, residualMask, measured, t, exclude, policy) {
  const now = residual(cand, windows, t, exclude);
  const allowed = dilate(residualMask, now.width, now.height, policy.dilation);
  let outside = 0; let first = null;
  for (let i = 0; i < now.mask.length; i++) {
    if (now.mask[i] && !allowed[i]) { outside++; first ??= [i % now.width, Math.floor(i / now.width)]; }
  }
  const limit = Math.floor(measured * (1 + policy.growth));
  const reason = outside > 0 ? `NON_TEXT_DIFF ${outside} px outside the measured residual (first at ${first})`
    : now.count > limit ? `RESIDUAL_GREW ${now.count} > ${limit} (measured ${measured})` : null;
  return { ok: reason === null, reason, count: now.count, compared: now.compared, outside, limit, measured };
}

// The browser sidecar: the frozen exclusions and the 12 provenance keys image-diff requires.
export function browserSidecar(stem, backend, frozenSidecar, generated, fonts) {
  return {
    scene: stem,
    candidate: `target/browser/${backend === 'raster' ? 'software' : 'webgl-1'}/${stem}.png`,
    host: 'uno-rust-browser',
    backend: backend === 'raster' ? 'skia-raster-wasm' : 'skia-ganesh-webgl2-wasm',
    scale: frozenSidecar.scale, dpi: frozenSidecar.dpi, theme: frozenSidecar.theme,
    fonts,
    uno_sha: `n/a: browser reference generated at ${generated.revision}`,
    skiasharp: 'SkiaSharp.NativeAssets.WebAssembly 4.159.0 (static libSkiaSharp.a)',
    os: generated.browser, cpu: generated.cpu,
    exclude: frozenSidecar.exclude ?? [],
    text_scale: frozenSidecar.text_scale, high_contrast: frozenSidecar.high_contrast, state: frozenSidecar.state,
    generated_from: { revision: generated.revision, windows_run_id: generated.windows_run_id },
  };
}

// Validates a committed reference set against the binding and the frozen inventory. Returns the
// manifest or throws one precise reason.
export function validateBrowserRefs(dir, binding, frozen) {
  const path = join(dir, 'manifest.json');
  if (!existsSync(path)) throw new Error('BROWSER_MANIFEST_MISSING');
  const m = readJson(path);
  if (m.schema !== 1) throw new Error(`BROWSER_SCHEMA ${m.schema}`);
  if (!same(m.binding, binding)) {
    const keys = Object.keys(binding).filter((k) => !same(m.binding?.[k], binding[k]));
    throw new Error(`BROWSER_STALE ${keys.join(',')}`);
  }
  if (!m.backends?.raster) throw new Error('BROWSER_BACKEND_MISSING raster');
  const listedDirs = new Set(['manifest.json']);
  for (const [backend, set] of Object.entries(m.backends)) {
    if (!STRICT_POLICIES[backend]) throw new Error(`BROWSER_BACKEND_UNKNOWN ${backend}`);
    if (!set.deterministic) continue;
    listedDirs.add(backend); listedDirs.add(`${backend}-residual`);
    const seen = new Set();
    for (const e of set.entries) {
      if (!STEM.test(e.stem ?? '') || e.png !== `${e.stem}.png` || e.sidecar !== `${e.stem}.json` || e.residual?.png !== `${e.stem}.png`) {
        throw new Error(`BROWSER_UNSAFE_PATH ${backend} ${JSON.stringify([e.stem, e.png, e.sidecar, e.residual?.png])}`);
      }
      if (seen.has(e.stem)) throw new Error(`BROWSER_DUPLICATE ${backend} ${e.stem}`);
      seen.add(e.stem);
    }
    for (const stem of frozen.keys()) if (!seen.has(stem)) throw new Error(`BROWSER_MISSING ${backend} ${stem}`);
    for (const stem of seen) if (!frozen.has(stem)) throw new Error(`BROWSER_EXTRA ${backend} ${stem}`);
    const files = new Set(set.entries.flatMap((e) => [e.png, e.sidecar]));
    for (const n of readdirSync(join(dir, backend))) if (!files.has(n)) throw new Error(`BROWSER_UNLISTED ${backend}/${n}`);
    const residuals = new Set(set.entries.map((e) => e.residual.png));
    for (const n of readdirSync(join(dir, `${backend}-residual`))) if (!residuals.has(n)) throw new Error(`BROWSER_UNLISTED ${backend}-residual/${n}`);
    for (const e of set.entries) {
      const png = join(dir, backend, e.png);
      if (!existsSync(png) || sha(readFileSync(png)) !== e.png_sha256) throw new Error(`BROWSER_DIGEST ${backend} ${e.stem}`);
      const side = join(dir, backend, e.sidecar);
      if (!existsSync(side)) throw new Error(`BROWSER_SIDECAR_MISSING ${backend} ${e.stem}`);
      const text = readFileSync(side);
      if (sha(text) !== e.sidecar_sha256) throw new Error(`BROWSER_SIDECAR ${backend} ${e.stem}`);
      const exclude = JSON.parse(text.toString('utf8')).exclude ?? [];
      if (!same(exclude, frozen.get(e.stem).exclude ?? []) || !same(e.exclude, exclude)) throw new Error(`BROWSER_MASK ${backend} ${e.stem}`);
      const res = join(dir, `${backend}-residual`, e.residual.png);
      if (!existsSync(res) || sha(readFileSync(res)) !== e.residual.png_sha256) throw new Error(`BROWSER_RESIDUAL_DIGEST ${backend} ${e.stem}`);
      if (!(Number.isInteger(e.residual.count) && e.residual.count >= 0)) throw new Error(`BROWSER_RESIDUAL_COUNT ${backend} ${e.stem}`);
    }
  }
  for (const n of readdirSync(dir)) if (!listedDirs.has(n)) throw new Error(`BROWSER_UNLISTED ${n}`);
  return m;
}
