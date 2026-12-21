// measure (10-06, APP-06/SC4): release transfer, instantiation and first meaningful frame.
//
//   node tools/wasm/test.mjs measure [--case NAME] --timeout-ms N [--package DIR]
//
// Cases:
//   samples      Offline (30 s, no builds/browsers/downloads): the real run validator accepts a
//                complete cold series whose streaming stages overlap (streaming compile during the
//                fetch) and rejects, each on its own copy, blank content, zero bytes, a nonfinite
//                timestamp, a reversed span, a changed asset hash, a mixed manifest, a duplicate
//                run and a mixed warm/cold series.
//   catalog      The real Release package served unmodified over loopback with gzip level 9 per
//                asset. For each backend (raster, WebGL2): five independent fresh cold profiles
//                (navigation and Resource Timing, network retries, bytes through first content,
//                raw and gzip totals, the streaming fetch/compile/instantiate trace, runtime
//                readiness, the first nonblank catalog submission and the following rAF as the
//                presentation proxy), one separately labelled warm repeat, and five isolated
//                instantiation samples (the same bytes precompiled, then only instantiate timed
//                with the real imports through a harness hook installed before page code). After
//                the interaction, a quiet window measures idle CPU (frames presented, rAF
//                callbacks and script/task time) — the F2 finding from 10-05.
//   provenance   Offline: the publish-record validator against both pinned upstream identities
//                (10-06-2).
//   upstream     Publishes both pinned upstream apps (Chefs, Uno.Gallery) for net10.0-browserwasm
//                in disposable isolated checkouts and measures five cold runs each with per-app
//                content markers verified against visible captures (10-06-2).
//   completeness Offline: the report generator against a known five-sample fixture per required
//                series, with exact totals, medians and ranges, and one defect per copy (10-06-3).
//   report       Validates every raw result from the catalog and upstream runs, recomputes totals,
//                medians and min/max, and writes JSON and Markdown beside byte-identical copies of
//                baseline/results.json and BASELINE.md (10-06-3).
//
// No performance claim is published: the report records measurements against the Phase 1 baseline
// and states no ranking, budget or comparison (SC4).
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cpus } from 'node:os';

const CASES = ['samples', 'catalog', 'provenance', 'upstream', 'completeness', 'report'];
const DEFAULT_CASES = ['samples'];
const BACKENDS = ['raster', 'webgl'];
const SAMPLES = 5;          // cold and isolated series length
const WAIT_MS = 15_000;
const NAV_MS = 60_000;
const COLORS_MIN = 16;      // the live shell's blank rule (10-05 `live`)
const IDLE_S = 4;          // quiet window after the interaction (F2)
// The report's required series: catalog cold/isolated per backend (five samples), one warm repeat
// per backend, and one cold series per pinned upstream app.
export const REQUIRED_SERIES = [
  { series: 'catalog', app: 'catalog', backend: 'raster', mode: 'cold', count: SAMPLES },
  { series: 'catalog', app: 'catalog', backend: 'webgl', mode: 'cold', count: SAMPLES },
  { series: 'catalog', app: 'catalog', backend: 'raster', mode: 'isolated', count: SAMPLES },
  { series: 'catalog', app: 'catalog', backend: 'webgl', mode: 'isolated', count: SAMPLES },
  { series: 'catalog', app: 'catalog', backend: 'raster', mode: 'warm', count: 1 },
  { series: 'catalog', app: 'catalog', backend: 'webgl', mode: 'warm', count: 1 },
  { series: 'upstream', app: 'chefs', backend: null, mode: 'cold', count: SAMPLES },
  { series: 'upstream', app: 'gallery', backend: null, mode: 'cold', count: SAMPLES },
];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (b) => createHash('sha256').update(b).digest('hex');
const readJson = (p) => JSON.parse(readFileSync(p, 'utf8').replace(/^\uFEFF/, ''));
const runnerName = () => `${process.platform} ${cpus()[0]?.model ?? 'unknown'}`;
const seriesKey = (r) => `${r.series}:${r.app}:${r.backend ?? '-'}:${r.mode}`;
const rejectReason = (fn) => { try { fn(); } catch (e) { return e.message; } return 'ACCEPTED'; };

// ---------------------------------------------------------------------------------------------
// The run validator (T-10-17): every raw record is checked by this one function, offline in
// `samples` and on the real collected data before any report.
// ---------------------------------------------------------------------------------------------

const RUN_FIELDS = [
  'schema', 'series', 'app', 'backend', 'mode', 'run', 'revision', 'build_id', 'module_sha256',
  'manifest_sha256', 'runner', 'browser', 'viewport', 'cache', 'compression', 'commands', 'unit',
  'bytes', 'content', 'timing', 'isolated',
];
const BYTE_FIELDS = ['raw_total', 'gzip_total', 'encoded_total'];
// Ordered milestones; adjacent pairs may overlap only where streaming allows it (compile runs
// during the fetch), so the chain is checked, not every pairwise order.
const TIMING_CHAIN = ['fetch_start', 'instantiate_start', 'instantiate_end', 'runtime_ready', 'first_content', 'presented'];

const finite = (v) => typeof v === 'number' && Number.isFinite(v);

// Validates one run record against the series identity. Throws one precise reason.
export function validateRun(run, expect) {
  if (!run || run.schema !== 1) throw new Error('RUN_SCHEMA');
  for (const f of RUN_FIELDS) if (!(f in run)) throw new Error(`RUN_FIELD_MISSING ${f}`);
  if (run.revision !== expect.revision) throw new Error(`RUN_REVISION ${run.revision} != ${expect.revision}`);
  if (run.module_sha256 !== expect.module_sha256) throw new Error(`RUN_ASSET_HASH ${run.module_sha256}`);
  if (run.manifest_sha256 !== expect.manifest_sha256) throw new Error(`RUN_MANIFEST ${run.manifest_sha256}`);
  if (run.unit?.time !== 'ms' || run.unit?.bytes !== 'bytes') throw new Error('RUN_UNIT');
  if (run.cache !== 'no-store') throw new Error(`RUN_CACHE ${run.cache}`);
  if (run.compression !== 'gzip-9') throw new Error(`RUN_COMPRESSION ${run.compression}`);
  // Blank content (a splash or an empty shell counts as blank): the live shell's own rule.
  if (!run.content?.nonblank || !(run.content.colors >= COLORS_MIN)) throw new Error(`CONTENT_BLANK colors=${run.content?.colors}`);
  // Zero or nonfinite bytes anywhere fails; cold/warm runs also need bytes through first content.
  for (const f of BYTE_FIELDS) if (!finite(run.bytes?.[f]) || run.bytes[f] <= 0) throw new Error(`BYTES_ZERO ${f}`);
  if (run.mode !== 'isolated' && (!finite(run.bytes.through_first_content) || run.bytes.through_first_content <= 0)) {
    throw new Error('BYTES_ZERO through_first_content');
  }
  if (!Array.isArray(run.resources) || run.resources.length === 0) throw new Error('RUN_RESOURCES_MISSING');
  for (const r of run.resources) if (!finite(r.encoded) || r.encoded < 0) throw new Error(`BYTES_ZERO ${r.name}`);
  if (run.mode === 'isolated') {
    for (const f of ['fetch_ms', 'precompile_ms', 'instantiate_ms']) {
      if (!finite(run.isolated?.[f]) || run.isolated[f] <= 0) throw new Error(`ISOLATED_MISSING ${f}`);
    }
    if (run.isolated.module_sha256 !== expect.module_sha256) throw new Error('RUN_ASSET_HASH isolated');
  } else {
    const t = run.timing ?? {};
    for (const f of TIMING_CHAIN) if (!finite(t[f])) throw new Error(`TIMING_NONFINITE ${f}`);
    for (let i = 1; i < TIMING_CHAIN.length; i++) if (t[TIMING_CHAIN[i - 1]] > t[TIMING_CHAIN[i]]) {
      throw new Error(`TIMING_REVERSED ${TIMING_CHAIN[i - 1]} > ${TIMING_CHAIN[i]}`);
    }
    // Overlapping streaming stages are expected: the compile runs inside instantiateStreaming
    // while the fetch is still streaming, so fetch_end may sit after instantiate_start.
    if (t.instantiate_end < t.instantiate_start) throw new Error('TIMING_REVERSED instantiate');
  }
  if (run.backend !== null && !BACKENDS.includes(run.backend)) throw new Error(`RUN_BACKEND ${run.backend}`);
  if (!['cold', 'warm', 'isolated'].includes(run.mode)) throw new Error(`RUN_MODE ${run.mode}`);
  return true;
}

// Validates a whole series: the exact sample count, one mode, no duplicate run numbers and one
// build identity (a mixed manifest never validates), then every record.
export function validateSeries(runs, expect, { mode, count = SAMPLES }) {
  if (!Array.isArray(runs) || runs.length === 0) throw new Error('SERIES_EMPTY');
  if (runs.length !== count) throw new Error(`SERIES_COUNT ${runs.length} != ${count}`);
  const seen = new Set();
  for (const r of runs) {
    if (r.mode !== mode) throw new Error(`SERIES_MODE_MIXED ${r.mode} in a ${mode} series`);
    if (seen.has(r.run)) throw new Error(`SERIES_DUPLICATE ${r.run}`);
    seen.add(r.run);
  }
  const build = new Set(runs.map((r) => `${r.build_id}/${r.module_sha256}`));
  if (build.size !== 1) throw new Error(`SERIES_MIXED_MANIFEST ${[...build].join(' | ')}`);
  for (const r of runs) validateRun(r, expect);
  return runs.length;
}

// ---------------------------------------------------------------------------------------------
// Fixtures (offline cases only; excluded from every real report)
// ---------------------------------------------------------------------------------------------

export function fixtureRun(over = {}) {
  const base = {
    schema: 1, series: 'catalog', app: 'catalog', backend: 'raster', mode: 'cold', run: 1,
    revision: 'a'.repeat(40), build_id: 'b'.repeat(32), module_sha256: 'c'.repeat(64), manifest_sha256: 'd'.repeat(64),
    pins: { sdk: '11.0.101', workload_set: '11.0.100', pack: 'Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.test-rid/11.0.0', revision: '6ea9c28c38cdd40c1032fa04400c9d16230ee180' },
    runner: 'test-runner', browser: 'Test 1.0', viewport: { width: 1100, height: 800, dpr: 1 },
    cache: 'no-store', compression: 'gzip-9',
    commands: ['node tools/wasm/test.mjs measure --case samples --timeout-ms 30000'],
    unit: { time: 'ms', bytes: 'bytes' },
    bytes: { raw_total: 65_000_000, gzip_total: 22_000_000, encoded_total: 22_000_000, through_first_content: 21_000_000 },
    resources: [{ name: 'catalog.wasm', encoded: 8_000_000, decoded: 19_901_333, transfer: 8_000_000 },
      { name: 'catalog.data', encoded: 13_000_000, decoded: 45_187_959, transfer: 13_000_000 }],
    retries: {},
    content: { nonblank: true, colors: 480, marker: 'catalog shell' },
    // Overlapping streaming stages on purpose: the fetch is still streaming while the module
    // compiles and instantiates (streaming compile), so fetch_end > instantiate_start.
    timing: { fetch_start: 10, fetch_end: 1900, instantiate_start: 40, instantiate_end: 1850, runtime_ready: 1950, first_content: 2000, presented: 2100 },
    isolated: null,
    idle: null,
  };
  return { ...base, ...over, timing: over.timing ? { ...base.timing, ...over.timing } : base.timing,
    bytes: over.bytes ? { ...base.bytes, ...over.bytes } : base.bytes, content: over.content ? { ...base.content, ...over.content } : base.content };
}

export function fixtureSeries(count, over = {}) {
  const runs = [];
  for (let n = 1; n <= count; n++) {
    runs.push(fixtureRun({ run: n, timing: { first_content: 2000 + n * 100, presented: 2100 + n * 100 }, ...over }));
  }
  return runs;
}

const seriesExpect = (runs) => ({
  revision: runs[0].revision, module_sha256: runs[0].module_sha256, manifest_sha256: runs[0].manifest_sha256,
});
// The fixed identity every fixture series is validated against (the pristine fixture's own).
const FIXTURE_EXPECT = { revision: 'a'.repeat(40), module_sha256: 'c'.repeat(64), manifest_sha256: 'd'.repeat(64) };

// ---------------------------------------------------------------------------------------------
// samples (offline controls, 10-06-1)
// ---------------------------------------------------------------------------------------------

function caseSamples(ctx, report) {
  const expect = FIXTURE_EXPECT;
  const cold = fixtureSeries(SAMPLES);
  const isolated = fixtureSeries(SAMPLES, { mode: 'isolated', backend: 'webgl', timing: null,
    isolated: { fetch_ms: 500, precompile_ms: 1500, instantiate_ms: 300, bytes: 19_901_333, module_sha256: 'c'.repeat(64) } });
  const warm = fixtureSeries(1, { mode: 'warm', run: 1 });
  report.check('samples.cold_series_accepted', rejectReason(() => validateSeries(cold, expect, { mode: 'cold' })) === 'ACCEPTED');
  report.check('samples.streaming_stages_overlap', cold.every((r) => r.timing.fetch_end > r.timing.instantiate_start),
    `fetch_end ${cold[0].timing.fetch_end} > instantiate_start ${cold[0].timing.instantiate_start}`);
  report.check('samples.isolated_series_accepted', rejectReason(() => validateSeries(isolated, expect, { mode: 'isolated' })) === 'ACCEPTED');
  report.check('samples.warm_series_accepted', rejectReason(() => validateSeries(warm, expect, { mode: 'warm', count: 1 })) === 'ACCEPTED');
  const control = (name, reason, mutate, opts = {}) => {
    const runs = (opts.series ?? cold).map((r) => ({ ...r, deep: true }));
    mutate(runs);
    const mode = runs[0].mode; const count = opts.count ?? runs.length;
    const got = rejectReason(() => validateSeries(runs, expect, { mode, count }));
    report.check(`samples.${name}_rejected`, got.startsWith(reason), got);
  };
  control('blank', 'CONTENT_BLANK', (rs) => { rs[2].content = { nonblank: false, colors: 1, marker: 'splash' }; });
  control('zero_bytes', 'BYTES_ZERO', (rs) => { rs[2].bytes = { ...rs[2].bytes, gzip_total: 0 }; });
  control('nonfinite', 'TIMING_NONFINITE', (rs) => { rs[2].timing = { ...rs[2].timing, runtime_ready: NaN }; });
  control('reversed', 'TIMING_REVERSED', (rs) => { rs[2].timing = { ...rs[2].timing, first_content: rs[2].timing.runtime_ready - 500 }; });
  // The served module differs from the manifest's asset hash everywhere: a changed asset, not a
  // second manifest, so the reason must be RUN_ASSET_HASH.
  control('asset_hash', 'RUN_ASSET_HASH', (rs) => { for (const r of rs) r.module_sha256 = 'e'.repeat(64); });
  control('mixed_manifest', 'SERIES_MIXED_MANIFEST', (rs) => { rs[2].build_id = 'f'.repeat(32); rs[2].module_sha256 = 'f'.repeat(64); });
  control('duplicate', 'SERIES_DUPLICATE', (rs) => { rs[2].run = 1; });
  control('mode_mixed', 'SERIES_MODE_MIXED', (rs) => { rs[2].mode = 'warm'; }, { series: cold });
  report.check('samples.controls_nonzero', report.assertions.length > 0, `${report.assertions.length} assertions`);
}

// ---------------------------------------------------------------------------------------------
// The in-page harness hooks (installed before page code via CDP; never in shipped files)
// ---------------------------------------------------------------------------------------------

// One hook, parameterised by mode. `trace` wraps instantiateStreaming passively (streaming is
// preserved), traps unoHost.presented/started for exact milestone times and samples the pixel
// buffer (the production readback; WebGL readback is switched on for the boot frames only) to
// find the first nonblank submission; `isolated` additionally routes the glue's instantiate
// through the precompiled module so only instantiate is timed, with the real imports.
export function hookScript(mode) {
  return `(() => {
  const M = ${JSON.stringify(mode)};
  const T = window.__unoMeasure = { events: [], presentedFrames: [], firstContent: null, nextRaf: null,
    runtimeReady: null, instantiateStart: null, instantiateEnd: null, captureOn: false, stop: false };
  const mark = (what) => T.events.push({ what, t: performance.now() });
  mark('harness_start');
  const orig = WebAssembly.instantiateStreaming;
  WebAssembly.instantiateStreaming = function (response, imports) {
    if (M === 'isolated' && !T.used) {
      T.used = true;
      return (async () => {
        T.fetchStart = performance.now();
        // The glue passes the fetch promise itself; native instantiateStreaming accepts either.
        const resp = await response;
        const bytes = new Uint8Array(await resp.arrayBuffer());
        T.fetchEnd = performance.now();
        T.bytes = bytes.byteLength;
        T.moduleSha = await crypto.subtle.digest('SHA-256', bytes).then((h) =>
          Array.from(new Uint8Array(h)).map((b) => b.toString(16).padStart(2, '0')).join(''));
        T.precompileStart = performance.now();
        T.module = await WebAssembly.compile(bytes);
        T.precompileEnd = performance.now();
        T.instantiateStart = performance.now();
        const inst = await WebAssembly.instantiate(T.module, imports);
        T.instantiateEnd = performance.now();
        // instantiateStreaming resolves to {module, instance}; the Module overload resolves to
        // the Instance itself, so reshape for the glue's receiveInstantiationResult.
        return { module: T.module, instance: inst };
      })();
    }
    if (T.instantiateStart == null) T.instantiateStart = performance.now();
    const p = orig.call(WebAssembly, response, imports);
    p.then(() => { if (T.instantiateEnd == null) T.instantiateEnd = performance.now(); },
      (e) => mark('instantiate_error'));
    return p;
  };
  // The production pixel buffer is the readback for both backends; WebGL frames are read back
  // only while the boot window lasts (switched off at first content), so idle frames stay
  // unperturbed. Content rule: enough distinct colors AND real dark text pixels — the shell's
  // chrome-only loading frames (white background, light-gray pane) must not count.
  function sample() {
    try {
      if (typeof Module === 'undefined' || !Module._uno_pixels_ptr) return { colors: 0, dark: 0 };
      const ptr = Module._uno_pixels_ptr(), len = Module._uno_pixels_len();
      const w = Module._uno_frame_width(), h = Module._uno_frame_height();
      if (!ptr || !len || !w || !h || ptr + len > Module.HEAPU8.length) return { colors: 0, dark: 0 };
      const heap = Module.HEAPU8, colors = new Set();
      let dark = 0;
      for (let y = 0; y < h; y += 8) {
        const row = ptr + y * w * 4;
        for (let x = 0; x < w; x += 2) {
          const o = row + x * 4;
          const r = heap[o], g = heap[o + 1], b = heap[o + 2];
          colors.add((r << 16) | (g << 8) | b);
          if (r < 100 && g < 100 && b < 100) dark++;
        }
        if (colors.size >= ${COLORS_MIN} && dark >= 25) return { colors: colors.size, dark };
      }
      return { colors: colors.size, dark };
    } catch { return { colors: 0, dark: 0 }; }
  }
  function onPresented() {
    const t = performance.now();
    if (!T.captureOn && typeof Module !== 'undefined' && Module._uno_surface_capture) {
      T.captureOn = true; Module._uno_surface_capture(1);
    }
    const s = sample();
    T.presentedFrames.push({ t, colors: s.colors, dark: s.dark });
    if (s.colors >= ${COLORS_MIN} && s.dark >= 25 && T.firstContent == null) {
      T.firstContent = { t, colors: s.colors, dark: s.dark };
      T.presentedRaf = t;
      requestAnimationFrame(() => {
        T.nextRaf = performance.now(); T.stop = true;
        try { if (T.captureOn) Module._uno_surface_capture(0); } catch {}
      });
    }
  }
  let host, presented = 0, started = false;
  Object.defineProperty(window, 'unoHost', { configurable: true, get() { return host; }, set(v) {
    host = v;
    if (v && !v.__unoMeasureTrap) {
      v.__unoMeasureTrap = true;
      Object.defineProperty(v, 'presented', { configurable: true, get() { return presented; },
        set(n) { if (typeof n === 'number' && n > presented) { presented = n; onPresented(); } else presented = n; } });
      Object.defineProperty(v, 'started', { configurable: true, get() { return started; },
        set(v) { if (v && !started) T.runtimeReady = performance.now(); started = v; } });
    }
  }});
  const idlePoll = setInterval(() => { if (T.stop) clearInterval(idlePoll); }, 1000);
})()`;
}

// Navigation and Resource Timing in one read; resource times share performance.now()'s clock.
const PAGE_TIMINGS = `(() => {
  const nav = performance.getEntriesByType('navigation')[0];
  const wasm = performance.getEntriesByType('resource').find((r) => r.name.endsWith('catalog.wasm'));
  return {
    navigation: { fetchStart: nav.fetchStart, responseStart: nav.responseStart, responseEnd: nav.responseEnd,
      domContentLoaded: nav.domContentLoadedEventEnd, load: nav.loadEventEnd },
    wasmFetch: wasm ? { start: wasm.startTime, end: wasm.responseEnd, encoded: wasm.encodedBodySize, decoded: wasm.decodedBodySize } : null,
    resources: performance.getEntriesByType('resource').map((r) => ({ name: r.name.split('/').pop(),
      start: r.startTime, end: r.responseEnd, encoded: r.encodedBodySize, decoded: r.decodedBodySize, transfer: r.transferSize })),
    viewport: { width: window.innerWidth, height: window.innerHeight, dpr: window.devicePixelRatio || 1 },
  };
})()`;

// ---------------------------------------------------------------------------------------------
// catalog (live, 10-06-1): five cold, one warm and five isolated profiles per backend
// ---------------------------------------------------------------------------------------------

// One quiet window after a real interaction: frames presented, rAF callbacks and CDP script and
// task time. The 10-05 live scenario kept presenting about 200 frames/s here.
async function idleWindow(ctx, browser) {
  const at = { x: 120, y: 200 }; // the navigation pane (the live shell's left column)
  const before = await browser.evaluate('({ presented: unoHost.presented, callbacks: unoHost.surface ? unoHost.surface.callbacks : 0 })');
  await browser.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: at.x, y: at.y, button: 'none' });
  await browser.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: at.x, y: at.y, button: 'left', buttons: 1, clickCount: 1 });
  await browser.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at.x, y: at.y, button: 'left', buttons: 0, clickCount: 1 });
  await browser.waitFor(`unoHost.presented > ${before.presented}`, 'frame after interaction');
  await browser.send('Performance.enable');
  const metric = (result, name) => Number((result?.metrics ?? []).find((m) => m.name === name)?.value ?? 0);
  const m0 = await browser.send('Performance.getMetrics');
  const start = await browser.evaluate('({ presented: unoHost.presented, callbacks: unoHost.surface ? unoHost.surface.callbacks : 0 })');
  await sleep(IDLE_S * 1000);
  const m1 = await browser.send('Performance.getMetrics');
  const end = await browser.evaluate('({ presented: unoHost.presented, callbacks: unoHost.surface ? unoHost.surface.callbacks : 0 })');
  return { seconds: IDLE_S, frames_presented: end.presented - start.presented, raf_callbacks: end.callbacks - start.callbacks,
    cpu_script_ms: Math.round((metric(m1, 'ScriptDuration') - metric(m0, 'ScriptDuration')) * 1000),
    cpu_task_ms: Math.round((metric(m1, 'TaskDuration') - metric(m0, 'TaskDuration')) * 1000) };
}

function assembleRecord({ pkg, backend, mode, run, browser, trace, timings, served, idle }) {
  const wasmEntry = pkg.manifest.files.find((f) => f.path === 'catalog.wasm');
  const requests = served.requests;
  const perAsset = new Map();
  for (const r of requests) if (r.name) perAsset.set(r.name, (perAsset.get(r.name) ?? 0) + 1);
  const retries = Object.fromEntries([...perAsset].filter(([, n]) => n > 1));
  // Transfer bytes come from Resource Timing — the browser's own accounting of what it received.
  // The raw totals come from the validated manifest; the server's per-request records back the
  // retry and compression facts.
  const rawTotal = pkg.manifest.files.reduce((s, f) => s + f.bytes, 0);
  // The navigation entry carries the HTML; its encodedBodySize is undefined on some paths.
  const gzipTotal = timings.resources.reduce((s, r) => s + r.encoded, 0) + (timings.navigation.encoded ?? 0);
  const encodedTotal = timings.resources.reduce((s, r) => s + r.transfer, 0) + (timings.navigation.transfer ?? 0);
  const firstContent = trace.firstContent?.t ?? Infinity;
  const through = timings.resources.filter((r) => r.end <= firstContent).reduce((s, r) => s + r.encoded, 0);
  return {
    schema: 1, series: 'catalog', app: 'catalog', backend, mode, run,
    revision: pkg.manifest.revision, build_id: pkg.manifest.build_id,
    module_sha256: wasmEntry.sha256, manifest_sha256: sha(readFileSync(join(pkg.dir, 'manifest.json'))),
    pins: pkg.manifest.pins,
    runner: runnerName(), browser: browser.version.Browser, viewport: timings.viewport,
    cache: 'no-store', compression: served.gzipUsed ? 'gzip-9' : 'identity',
    commands: [`node tools/wasm/test.mjs measure --case catalog --timeout-ms ${process.env.UNO_MEASURE_TIMEOUT_MS ?? 900000}`],
    unit: { time: 'ms', bytes: 'bytes' },
    bytes: { raw_total: rawTotal, gzip_total: gzipTotal, encoded_total: encodedTotal, through_first_content: through },
    resources: timings.resources.map((r) => ({ name: r.name, encoded: r.encoded, decoded: r.decoded, transfer: r.transfer })),
    retries,
    content: { nonblank: trace.firstContent !== null, colors: trace.firstContent?.colors ?? 0, marker: 'catalog shell first nonblank submission' },
    timing: trace.firstContent ? {
      fetch_start: timings.wasmFetch?.start ?? timings.navigation.fetchStart,
      fetch_end: timings.wasmFetch?.end ?? timings.navigation.responseEnd,
      instantiate_start: trace.instantiateStart, instantiate_end: trace.instantiateEnd,
      runtime_ready: trace.runtimeReady, first_content: trace.firstContent.t, presented: trace.nextRaf ?? trace.presentedRaf,
    } : null,
    isolated: trace.used ? {
      fetch_ms: trace.fetchEnd - trace.fetchStart, precompile_ms: trace.precompileEnd - trace.precompileStart,
      instantiate_ms: trace.instantiateEnd - trace.instantiateStart, bytes: trace.bytes, module_sha256: trace.moduleSha,
    } : null,
    idle,
    method: {
      first_content: 'first presented frame whose pixel-buffer sample reaches the live shell blank rule (16 colors)',
      presented: 'the rAF callback after that frame',
      webgl_boot_readback: 'uno_surface_capture(1) during the boot frames only, off at first content',
      warm: 'second navigation in the same browser; HTTP cache stays disabled (no-store), so warm means process and JIT',
    },
  };
}

async function caseCatalog(ctx, report) {
  const pkg = ctx.pkg ?? ctx.releasePackage(ctx.opts, report);
  report.fact('build', { revision: pkg.manifest.revision, build_id: pkg.manifest.build_id,
    wasm: pkg.manifest.files.find((f) => f.path === 'catalog.wasm').bytes });
  const files = pkg.manifest.files.map((f) => f.path);
  const expect = {
    revision: pkg.manifest.revision,
    module_sha256: pkg.manifest.files.find((f) => f.path === 'catalog.wasm').sha256,
    manifest_sha256: sha(readFileSync(join(pkg.dir, 'manifest.json'))),
  };
  const rawDir = join(ctx.evidence, 'raw');
  mkdirSync(rawDir, { recursive: true });
  const summary = {};
  for (const backend of BACKENDS) {
    const { server, port, requests } = await ctx.serve(pkg.dir, files, {}, { gzip: true });
    ctx.resources.unshift(() => server.close());
    let gzipUsed = false;
    const series = { cold: [], warm: [], isolated: [] };
    let warmBrowser = null; let warmRes = null;
    for (let run = 1; run <= SAMPLES; run++) {
      const label = `catalog.${backend}.cold.${run}`;
      const res = [];
      const browser = await ctx.launchBrowser(res);
      warmBrowser = browser; warmRes = res;
      const hookId = (await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: hookScript('trace') })).identifier;
      browser.__unoScreencast = true;
      await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
      const reqFrom = requests.length;
      await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
      await browser.waitFor('window.__unoMeasure && window.__unoMeasure.firstContent !== null', `${label} first content`, NAV_MS);
      const idle = await idleWindow(ctx, browser);
      const trace = JSON.parse(await browser.evaluate('JSON.stringify(window.__unoMeasure)'));
      const timings = await browser.evaluate(PAGE_TIMINGS);
      const served = { requests: requests.slice(reqFrom), gzipUsed: requests.slice(reqFrom).some((r) => r.gzip) };
      gzipUsed = gzipUsed || served.gzipUsed;
      const record = assembleRecord({ pkg, backend, mode: 'cold', run, browser, trace, timings, served, idle });
      const got = rejectReason(() => validateRun(record, expect));
      report.check(`catalog.${backend}.cold.${run}.valid`, got === 'ACCEPTED', got);
      series.cold.push(record);
      writeFileSync(join(rawDir, `catalog-${backend}-cold-${run}.json`), JSON.stringify(record, null, 2));
      if (run === 1) {
        const shot = await browser.send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: timings.viewport.width, height: timings.viewport.height, scale: 1 } }, 30_000);
        writeFileSync(join(ctx.evidence, `catalog-${backend}-cold-1.png`), Buffer.from(shot.data, 'base64'));
      }
      await browser.evaluate('unoHost.teardown(), true');
      if (run < SAMPLES) for (const d of res) { try { d(); } catch { /* best effort */ } }
      await sleep(200);
    }
    // The separately labelled warm repeat: a second navigation in the last cold run's browser, so
    // the process and JIT are warm (the HTTP cache stays disabled by no-store).
    {
      const browser = warmBrowser;
      // The cold run's screencast is still active on this browser.
      if (!browser.__unoScreencast) { browser.__unoScreencast = true; await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 }); }
      const reqFrom = requests.length;
      await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
      await browser.waitFor('window.__unoMeasure && window.__unoMeasure.firstContent !== null', `catalog.${backend}.warm first content`, NAV_MS);
      const trace = JSON.parse(await browser.evaluate('JSON.stringify(window.__unoMeasure)'));
      const timings = await browser.evaluate(PAGE_TIMINGS);
      const served = { requests: requests.slice(reqFrom), gzipUsed: requests.slice(reqFrom).some((r) => r.gzip) };
      const record = assembleRecord({ pkg, backend, mode: 'warm', run: 1, browser, trace, timings, served, idle: null });
      const got = rejectReason(() => validateRun(record, expect));
      report.check(`catalog.${backend}.warm.valid`, got === 'ACCEPTED', got);
      series.warm.push(record);
      writeFileSync(join(rawDir, `catalog-${backend}-warm-1.json`), JSON.stringify(record, null, 2));
      await browser.evaluate('unoHost.teardown(), true');
      for (const d of warmRes) { try { d(); } catch { /* best effort */ } }
    }
    for (let run = 1; run <= SAMPLES; run++) {
      const res = [];
      const browser = await ctx.launchBrowser(res);
      const hookId = (await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: hookScript('isolated') })).identifier;
      await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
      const reqFrom = requests.length;
      await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
      await browser.waitFor('window.__unoMeasure && window.__unoMeasure.firstContent !== null', `catalog.${backend}.isolated.${run} first content`, NAV_MS);
      const trace = JSON.parse(await browser.evaluate('JSON.stringify(window.__unoMeasure)'));
      const timings = await browser.evaluate(PAGE_TIMINGS);
      const served = { requests: requests.slice(reqFrom), gzipUsed: requests.slice(reqFrom).some((r) => r.gzip) };
      const record = assembleRecord({ pkg, backend, mode: 'isolated', run, browser, trace, timings, served, idle: null });
      const got = rejectReason(() => validateRun(record, expect));
      report.check(`catalog.${backend}.isolated.${run}.valid`, got === 'ACCEPTED', got);
      series.isolated.push(record);
      writeFileSync(join(rawDir, `catalog-${backend}-isolated-${run}.json`), JSON.stringify(record, null, 2));
      await browser.evaluate('unoHost.teardown(), true');
      for (const d of res) { try { d(); } catch { /* best effort */ } }
      await sleep(200);
    }
    report.check(`catalog.${backend}.cold.series`, rejectReason(() => validateSeries(series.cold, expect, { mode: 'cold' })) === 'ACCEPTED', `${series.cold.length} runs`);
    report.check(`catalog.${backend}.warm.series`, rejectReason(() => validateSeries(series.warm, expect, { mode: 'warm', count: 1 })) === 'ACCEPTED');
    report.check(`catalog.${backend}.isolated.series`, rejectReason(() => validateSeries(series.isolated, expect, { mode: 'isolated' })) === 'ACCEPTED');
    report.check(`catalog.${backend}.gzip_served`, gzipUsed, 'every cold/warm/isolated run served gzip level 9');
    summary[backend] = summarize(series);
  }
  writeFileSync(join(ctx.evidence, 'catalog.json'), JSON.stringify({ revision: pkg.manifest.revision, build_id: pkg.manifest.build_id,
    expect, summary }, null, 2));
  report.fact('catalog_summary', summary);
}

// Median, min and max per metric with units, for the evidence summary and the report.
export function summarize(series) {
  const out = {};
  const collect = (runs, key, pick) => runs.map((r) => pick(r)).filter(finite);
  const stats = (values, unit) => values.length ? { unit, count: values.length,
    median: values.slice().sort((a, b) => a - b)[Math.floor(values.length / 2)], min: Math.min(...values), max: Math.max(...values) } : null;
  for (const [mode, runs] of Object.entries(series)) {
    out[mode] = {
      count: runs.length, unit: { time: 'ms', bytes: 'bytes' },
      first_content_ms: stats(collect(runs, mode, (r) => r.timing?.first_content), 'ms'),
      presented_ms: stats(collect(runs, mode, (r) => r.timing?.presented), 'ms'),
      instantiate_ms: stats(collect(runs, mode, (r) => r.mode === 'isolated' ? r.isolated?.instantiate_ms : r.timing?.instantiate_end - r.timing?.instantiate_start), 'ms'),
      precompile_ms: stats(collect(runs, mode, (r) => r.isolated?.precompile_ms), 'ms'),
      runtime_ready_ms: stats(collect(runs, mode, (r) => r.timing?.runtime_ready), 'ms'),
      bytes: {
        raw_total: stats(collect(runs, mode, (r) => r.bytes?.raw_total), 'bytes'),
        gzip_total: stats(collect(runs, mode, (r) => r.bytes?.gzip_total), 'bytes'),
        through_first_content: stats(collect(runs, mode, (r) => r.bytes?.through_first_content), 'bytes'),
      },
      idle: runs.some((r) => r.idle) ? {
        frames_per_s: stats(collect(runs, mode, (r) => r.idle && r.idle.frames_presented / r.idle.seconds), 'frames/s'),
        cpu_script_ms: stats(collect(runs, mode, (r) => r.idle?.cpu_script_ms), 'ms'),
      } : null,
    };
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------------------------

export async function prepare(ctx) {
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  if (cases.includes('catalog')) ctx.pkg = ctx.releasePackage(ctx.opts, ctx.report);
}

export async function run(ctx) {
  const report = ctx.report;
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  if (!existsSync(ctx.evidence)) mkdirSync(ctx.evidence, { recursive: true });
  for (const c of cases) {
    if (c === 'samples') caseSamples(ctx, report);
    else if (c === 'catalog') await caseCatalog(ctx, report);
    else throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  }
}
