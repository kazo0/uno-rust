// measure (10-06, APP-06/SC4): release transfer, instantiation and first meaningful frame.
//
//   node tools/wasm/test.mjs measure [--case NAME] --timeout-ms N [--package DIR]
//
// Cases:
//   samples      Offline (30 s, no builds/browsers/downloads): the real run validator accepts a
//                complete cold series whose streaming stages overlap (streaming compile during the
//                fetch) and rejects, each on its own copy, blank content, zero bytes, a nonfinite
//                timestamp, a reversed span, a changed asset hash, a mixed manifest, a duplicate
//                run and a mixed warm/cold series. The measured server must answer from files it read
//                and compressed before listening.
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
//   upstream     Runs only in CI (GitHub Actions).
//                Publishes both pinned upstream apps (Chefs, Uno.Gallery) for net10.0-browserwasm
//                in disposable isolated checkouts and measures five cold runs each with per-app
//                content markers verified against visible captures (10-06-2).
//   completeness Offline: the report generator against a known five-sample fixture per required
//                series, with exact totals, medians and ranges, and one defect per copy (10-06-3).
//   report       Validates every raw result from the catalog and upstream runs, recomputes totals,
//                medians and min/max, and writes JSON and Markdown beside byte-identical copies of
//                baseline/results.json and BASELINE.md (10-06-3).
//   nesting      Handler recovery with part of the browser stack already in use (Diagnostic).
//   animated     The time of one frame of an animated image of 1920 x 1080 on the page's thread
//                (12.1-05): the Diagnostic package with the two files that
//                `cargo run --release -p uno-imaging --example frame_time` makes, the same table as
//                that program, then five seconds of playing for each file and backend. A time over the
//                limit is a result, not a failure. Run it with nothing else running.
//   animated-view  For a person: worst.gif plays in a visible window until the window is closed, or
//                until five seconds before the time limit.
//
// No performance claim is published: the report records measurements against the Phase 1 baseline
// and states no ranking, budget or comparison (SC4).
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { get } from 'node:http';
import { dirname, join } from 'node:path';
import { cpus } from 'node:os';
import { gunzipSync } from 'node:zlib';

const CASES = ['samples', 'catalog', 'provenance', 'upstream', 'completeness', 'report', 'animated', 'animated-view', 'nesting'];
const DEFAULT_CASES = ['samples', 'provenance', 'completeness'];
const BACKENDS = ['raster', 'webgl'];
// The owner-approved measurement-only deviation for the pinned upstream publications (10-06,
// option 2): disable the wasm Sdk's post-AOT IL strip, which fails on assemblies whose AOT run
// writes no trimming-eligible-methods token file. Mirrors publish-baseline.ps1.
export const MEASUREMENT_OVERRIDES = ['-p:WasmStripILAfterAOT=false'];
const SAMPLES = 5;          // cold and isolated series length
const WAIT_MS = 15_000;
const NAV_MS = 60_000;
const COLORS_MIN = 16;      // the live shell's blank rule (10-05 `live`)
const IDLE_S = 4;          // quiet window after the interaction (F2)
// The two files, sizes, steps and limit of crates/uno-imaging/examples/frame_time.rs.
const ANIMATED = {
  dir: 'target/animated-bench', files: ['worst.gif', 'photo.webp'], width: 1920, height: 1080, frames: 10,
  scaled: [[0, 0], [960, 540], [1280, 720]], warmUp: 10, steps: 100, group: 25, limitMs: 16.7, playMs: 5000,
};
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

async function caseSamples(ctx, report) {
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
  // The measured server reads and compresses before it listens: with its folder deleted it still
  // answers every listed file, nested ones too, and nothing else.
  const dir = join(ctx.evidence, 'server-control');
  mkdirSync(join(dir, 'sub'), { recursive: true });
  writeFileSync(join(dir, 'index.html'), 'root');
  writeFileSync(join(dir, 'sub/a.txt'), 'nested');
  const { server, port } = await ctx.serve(dir, ['index.html', 'sub/a.txt'], {}, { gzip: true });
  ctx.resources.unshift(() => server.close());
  rmSync(dir, { recursive: true, force: true });
  const got = [];
  for (const path of ['/', '/sub/a.txt', '/sub/b.txt', '/sub/%2e%2e%2f%2e%2e%2freport.json']) {
    // Not fetch: process.exit soon after one aborts Node 24.8.0 on Windows (libuv async.c assertion).
    got.push(await new Promise((done, failed) => {
      get({ host: '127.0.0.1', port, path, headers: { 'accept-encoding': 'gzip' } }, async (res) => {
        const body = Buffer.concat(await res.toArray());
        done(`${res.statusCode}:${res.headers['content-encoding'] === 'gzip' ? gunzipSync(body) : body}`);
      }).on('error', failed);
    }));
  }
  report.check('samples.server_compressed_before_listening', got.join(' ') === '200:root 200:nested 404: 404:', got.join(' '));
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
    if (T.instantiateStart == null) { T.instantiateStart = performance.now(); T.instantiateVia = 'instantiateStreaming'; }
    const p = orig.call(WebAssembly, response, imports);
    p.then(() => { if (T.instantiateEnd == null) T.instantiateEnd = performance.now(); },
      (e) => mark('instantiate_error'));
    return p;
  };
  // Other runtimes (the .NET browser runtime of the upstream apps) compile with compileStreaming
  // and instantiate the Module: the first such call starts the span, the first instantiate ends
  // it. Trace mode only (the isolated hook calls instantiate itself).
  if (M === 'trace') {
    const origCompile = WebAssembly.compileStreaming;
    if (origCompile) WebAssembly.compileStreaming = function (source) {
      if (T.instantiateStart == null) { T.instantiateStart = performance.now(); T.instantiateVia = 'compileStreaming+instantiate'; }
      return origCompile.call(WebAssembly, source);
    };
    const origInst = WebAssembly.instantiate;
    WebAssembly.instantiate = function (what, imports) {
      if (T.instantiateStart == null) { T.instantiateStart = performance.now(); T.instantiateVia = 'instantiate'; }
      const p = origInst.call(WebAssembly, what, imports);
      p.then(() => { if (T.instantiateEnd == null) T.instantiateEnd = performance.now(); }, () => mark('instantiate_error'));
      return p;
    };
  }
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
      domContentLoaded: nav.domContentLoadedEventEnd, load: nav.loadEventEnd,
      encoded: nav.encodedBodySize, decoded: nav.decodedBodySize, transfer: nav.transferSize },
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
  // The TextInput item of the navigation pane; the test the_idle_measurement_opens_text_input_and_leaves_the_pane_at_rest
  // in apps/catalog/tests/catalog_pages.rs reads this line and clicks the point.
  const at = { x: 120, y: 224 };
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

// Starts a raw series fresh: a file of an earlier run must never pass as a current sample.
function clearRaw(rawDir, ...prefixes) {
  mkdirSync(rawDir, { recursive: true });
  for (const n of readdirSync(rawDir)) if (prefixes.some((p) => n.startsWith(p))) rmSync(join(rawDir, n));
}

async function caseCatalog(ctx, report) {
  const { pkg } = ctx;
  report.fact('build', { revision: pkg.manifest.revision, build_id: pkg.manifest.build_id,
    wasm: pkg.manifest.files.find((f) => f.path === 'catalog.wasm').bytes });
  const files = pkg.manifest.files.map((f) => f.path);
  const expect = {
    revision: pkg.manifest.revision,
    module_sha256: pkg.manifest.files.find((f) => f.path === 'catalog.wasm').sha256,
    manifest_sha256: sha(readFileSync(join(pkg.dir, 'manifest.json'))),
  };
  const rawDir = join(ctx.evidence, 'raw');
  clearRaw(rawDir, 'catalog-');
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
// provenance (offline, 10-06-2): the publish-record validator against both pinned identities
// ---------------------------------------------------------------------------------------------

// The pinned upstream identities, read from the recorded Phase 1 baseline and checked against the
// expected literals (plan-mandated values).
export function expectedPins(repo) {
  const results = JSON.parse(readFileSync(join(repo, 'baseline/results.json'), 'utf8').replace(/^\uFEFF/, ''));
  const pins = {
    chefs: { app_sha: 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211', repo_url: 'https://github.com/unoplatform/uno.chefs', project: 'Chefs/Chefs.csproj' },
    gallery: { app_sha: 'e724bfda8d59ac72398d6bfb7865d0e298e21354', repo_url: 'https://github.com/unoplatform/uno.gallery', project: 'Uno.Gallery/Uno.Gallery.csproj' },
  };
  for (const [app, pin] of Object.entries(pins)) {
    const cell = results[`${app}-default`] ?? results[`${app}-untrimmed`];
    if (!cell || cell.app_sha !== pin.app_sha) throw new Error(`PIN_MISMATCH baseline/results.json ${app}`);
  }
  return pins;
}

// Validates one publish record. Throws one precise reason.
export function validatePublishRecord(rec, pins) {
  if (!rec || rec.schema !== 1) throw new Error('RECORD_SCHEMA');
  const pin = pins[rec.app];
  if (!pin) throw new Error(`RECORD_APP ${rec.app}`);
  if (rec.app_sha !== pin.app_sha) throw new Error(`RECORD_SHA ${rec.app_sha} != ${pin.app_sha}`);
  if (rec.repo_url !== pin.repo_url || rec.project !== pin.project) throw new Error('RECORD_IDENTITY');
  if (rec.tfm !== 'net10.0-browserwasm') throw new Error(`RECORD_TFM ${rec.tfm}`);
  // The owner-approved measurement-only deviation must be present and exactly this one (10-06).
  if (JSON.stringify(rec.measurement_overrides ?? null) !== JSON.stringify(MEASUREMENT_OVERRIDES)) {
    throw new Error(`RECORD_OVERRIDES ${JSON.stringify(rec.measurement_overrides ?? null)}`);
  }
  if (!rec.build_id || typeof rec.build_id !== 'string') throw new Error('RECORD_INCOMPLETE build_id');
  for (const f of ['sdk', 'workload_set', 'publish_command', 'log', 'started_utc', 'finished_utc']) {
    if (!rec[f]) throw new Error(`RECORD_INCOMPLETE ${f}`);
  }
  if (rec.status === 'ok') {
    for (const f of ['checkout', 'out_dir', 'entry']) if (!rec[f]) throw new Error(`RECORD_INCOMPLETE ${f}`);
    if (!Array.isArray(rec.wasm) || rec.wasm.length === 0 || rec.wasm.some((w) => !(w.bytes > 0) || !/^[0-9a-f]{64}$/.test(w.sha256 ?? ''))) {
      throw new Error('RECORD_INCOMPLETE wasm');
    }
  } else {
    if (!rec.failure?.reason) throw new Error('RECORD_INCOMPLETE failure');
  }
  return true;
}

// Collects the records of both attempts. A blocked app is reported, never sampled; the other
// app's outcome stands on its own.
export function collectPublishes(records, pins) {
  for (const rec of records) validatePublishRecord(rec, pins);
  const byApp = new Map(records.map((r) => [r.app, r]));
  for (const app of Object.keys(pins)) if (!byApp.has(app)) throw new Error(`RECORD_MISSING ${app}`);
  const dirs = records.map((r) => `${r.build_id}/${r.out_dir ?? ''}`);
  if (new Set(records.map((r) => r.build_id)).size !== records.length) throw new Error('RECORD_REUSED_OUTPUT');
  if (new Set(records.filter((r) => r.out_dir).map((r) => r.out_dir)).size !== records.filter((r) => r.out_dir).length) {
    throw new Error('RECORD_REUSED_OUTPUT');
  }
  return {
    measured: records.filter((r) => r.status === 'ok').map((r) => r.app),
    blocked: records.filter((r) => r.status !== 'ok').map((r) => ({ app: r.app, reason: r.failure.reason, log: r.log })),
  };
}

function publishFixture(app, over = {}) {
  return {
    schema: 1, app,
    repo_url: app === 'chefs' ? 'https://github.com/unoplatform/uno.chefs' : 'https://github.com/unoplatform/uno.gallery',
    project: app === 'chefs' ? 'Chefs/Chefs.csproj' : 'Uno.Gallery/Uno.Gallery.csproj',
    app_sha: app === 'chefs' ? 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211' : 'e724bfda8d59ac72398d6bfb7865d0e298e21354',
    tfm: 'net10.0-browserwasm', build_id: `build-${app}-1`, checkout: `checkouts/${app}-1`, out_dir: `publish/${app}-1`,
    sdk: '11.0.101', workload_set: '11.0.100', wasm_workload: '11.0.100/11.0.100',
    measurement_overrides: [...MEASUREMENT_OVERRIDES],
    publish_command: `dotnet publish -c Release -f net10.0-browserwasm ${MEASUREMENT_OVERRIDES.join(' ')}`, log: `logs/${app}-1.log`,
    started_utc: '2026-12-21T00:00:00Z', finished_utc: '2026-12-21T00:10:00Z', wall_s: 600,
    entry: 'index.html',
    wasm: [{ path: 'dotnet.native.wasm', bytes: 5_000_000, sha256: 'a'.repeat(64) }, { path: 'app.wasm', bytes: 2_000_000, sha256: 'b'.repeat(64) }],
    status: 'ok', ...over,
  };
}

async function caseProvenance(ctx, report) {
  const pins = expectedPins(ctx.repo);
  report.check('provenance.pins_from_baseline', pins.chefs.app_sha === 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211'
    && pins.gallery.app_sha === 'e724bfda8d59ac72398d6bfb7865d0e298e21354', JSON.stringify(pins));
  const good = [publishFixture('chefs'), publishFixture('gallery')];
  report.check('provenance.matching_builds_accepted', rejectReason(() => collectPublishes(good, pins)) === 'ACCEPTED'
    && collectPublishes(good, pins).measured.length === 2);
  const control = (name, reason, records) => {
    const got = rejectReason(() => collectPublishes(records, pins));
    report.check(`provenance.${name}_rejected`, got.startsWith(reason), got);
  };
  control('wrong_sha', 'RECORD_SHA', [publishFixture('chefs', { app_sha: '0'.repeat(40) }), publishFixture('gallery')]);
  control('reused_output', 'RECORD_REUSED_OUTPUT', [publishFixture('chefs'), publishFixture('gallery', { build_id: 'build-chefs-1', out_dir: 'publish/chefs-1' })]);
  control('incomplete', 'RECORD_INCOMPLETE', [publishFixture('chefs', { entry: null }), publishFixture('gallery')]);
  control('missing_app', 'RECORD_MISSING', [publishFixture('chefs')]);
  control('override_missing', 'RECORD_OVERRIDES', [publishFixture('chefs', { measurement_overrides: [] }), publishFixture('gallery')]);
  control('override_changed', 'RECORD_OVERRIDES', [publishFixture('chefs'), publishFixture('gallery', { measurement_overrides: ['-p:WasmStripILAfterAOT=false', '-p:RunAOTCompilation=false'] })]);
  // One failure records both outcomes; no samples are invented for the blocked app.
  const both = collectPublishes([publishFixture('chefs'), publishFixture('gallery', { status: 'failed', failure: { reason: 'timeout', stage: 'publish' }, out_dir: null, entry: null, wasm: [] })], pins);
  report.check('provenance.partial_failure_records_both', both.measured.length === 1 && both.measured[0] === 'chefs'
    && both.blocked.length === 1 && both.blocked[0].app === 'gallery', JSON.stringify(both));
  // A splash-like frame (white page, a little logo colour) satisfies neither content marker.
  const splash = { width: 64, height: 64, pixels: Buffer.alloc(64 * 64 * 4, 255) };
  for (let i = 0; i < 400; i += 4) { splash.pixels[i] = 120; splash.pixels[i + 1] = 80; splash.pixels[i + 2] = 200; }
  report.check('provenance.splash_fails_markers', !appSignature('chefs', splash).ok && !appSignature('gallery', splash).ok,
    `chefs: ${appSignature('chefs', splash).detail}; gallery: ${appSignature('gallery', splash).detail}`);
  // The real publisher, made to fail offline (git may not use https): it must never report OK for
  // an app that did not publish, whether the failure was recorded or the record write itself threw.
  const outRoot = join(ctx.evidence, 'publisher-control');
  for (const kind of ['recorded', 'unexpected']) {
    rmSync(outRoot, { recursive: true, force: true });
    const recordPath = join(outRoot, 'records/chefs.json');
    if (kind === 'unexpected') mkdirSync(recordPath, { recursive: true });
    const r = await ctx.runBounded('pwsh', ['-NoProfile', '-File', join(ctx.repo, 'tools/wasm/publish-baseline.ps1'), '-Apps', 'chefs', '-OutRoot', outRoot],
      { seconds: 60, env: { GIT_ALLOW_PROTOCOL: 'file', GITHUB_ACTIONS: 'true' } });
    const reason = kind === 'recorded' ? readJson(recordPath).failure?.reason ?? '' : 'n/a';
    report.check(`provenance.publisher_${kind}_failure_exits_1`, r.status === 1 && r.stdout.includes('PUBLISH_BASELINE_PARTIAL')
      && !r.stdout.includes('PUBLISH_BASELINE_OK') && (kind === 'unexpected' || reason.startsWith('GIT_FAILED')),
    `exit=${r.status} reason=${reason.split('\n')[0]} ${r.stdout.trim().split('\n').at(-1)}`);
  }
  rmSync(outRoot, { recursive: true, force: true });
  // Outside GitHub Actions it must refuse before it creates a folder. Without that check the script
  // still exits 1 here (GIT_FAILED), so the reason and the missing folder are what count.
  const refused = await ctx.runBounded('pwsh', ['-NoProfile', '-File', join(ctx.repo, 'tools/wasm/publish-baseline.ps1'), '-Apps', 'chefs', '-OutRoot', outRoot],
    { seconds: 60, env: { GIT_ALLOW_PROTOCOL: 'file', GITHUB_ACTIONS: '' } });
  report.check('provenance.publisher_outside_ci_refused', refused.status === 1 && refused.stdout.includes('CI_ONLY') && !existsSync(outRoot),
    `exit=${refused.status} ${refused.stdout.trim().split('\n').at(-1)}`);
}

// ---------------------------------------------------------------------------------------------
// upstream (live, 10-06-2): both pinned publications, five cold runs each
// ---------------------------------------------------------------------------------------------

// The Uno bootstrapper's splash (.uno-loader) must not count as content: the page records when the
// loader was first seen and when it was removed from the DOM (uno-bootstrap.js removes it when the
// app takes over). Installed before page code; measurement-only.
export const LOADER_PROBE = `(() => {
  const L = window.__unoLoader = { seen: null, lastSeen: null, removed: null };
  const tick = () => {
    const el = document.querySelector('.uno-loader');
    if (el && L.seen === null) L.seen = performance.now();
    if (el) L.lastSeen = performance.now();
    if (!el && L.seen !== null && L.removed === null) { L.removed = performance.now(); return; }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
})()`;

// First meaningful frame for an upstream app: the first screencast frame captured after the splash
// was removed that is nonblank. The frame's own capture time (metadata.timestamp, epoch seconds)
// is mapped onto the page's monotonic clock through performance.timeOrigin, so polling latency
// never enters the measurement.
async function firstContentScreencast(ctx, browser, navWallStart) {
  let origin = null;
  while (Date.now() - navWallStart < NAV_MS) {
    const loader = await browser.evaluate('window.__unoLoader ? { ...window.__unoLoader, origin: performance.timeOrigin } : null');
    if (loader && loader.removed !== null) {
      origin = loader.origin;
      const frames = browser.events.filter((e) => e.method === 'Page.screencastFrame');
      for (const f of frames) {
        const pageMs = f.params.metadata.timestamp * 1000 - origin;
        // Removal is noticed on the next rAF tick, so any frame after the last tick that still saw
        // the loader may already be the app's first frame.
        if (f.__checked || pageMs <= loader.lastSeen) { f.__checked = true; continue; }
        f.__checked = true;
        try {
          const img = ctx.decodePng(Buffer.from(f.params.data, 'base64'));
          const colors = new Set();
          for (let i = 0; i < img.pixels.length && colors.size < 64; i += 400) colors.add(img.pixels[i] << 16 | img.pixels[i + 1] << 8 | img.pixels[i + 2]);
          if (colors.size >= COLORS_MIN) return { page_ms: pageMs, loader_seen: loader.seen, loader_removed: loader.removed, colors: colors.size };
        } catch { /* undecodable frame */ }
      }
    }
    await sleep(250);
  }
  throw new Error('TIMEOUT first nonblank frame after the splash was removed');
}

// Per-app content markers, verified against the retained visible capture of each run (measured
// from the first captures at the pinned SHAs): Chefs' welcome page shows its accent-pink primary
// button (#FFA3B6) on the near-black page; the splash (white page, Uno logo, progress bar) has
// neither. Each app's signature also fails on the other app's capture (cross-checked).
export function appSignature(app, img) {
  const near = (i, rgb, tol) => Math.abs(img.pixels[i] - rgb[0]) <= tol && Math.abs(img.pixels[i + 1] - rgb[1]) <= tol && Math.abs(img.pixels[i + 2] - rgb[2]) <= tol;
  const count = (rgb, tol) => { let n = 0; for (let i = 0; i < img.pixels.length; i += 4) if (near(i, rgb, tol)) n++; return n; };
  const sig = APP_SIGNATURES[app];
  if (!sig) return { ok: false, detail: `no signature for ${app}` };
  const counts = sig.map((s) => ({ ...s, n: count(s.rgb, s.tol) }));
  return { ok: counts.every((c) => c.n >= c.min), detail: counts.map((c) => `${c.name}=${c.n}/${c.min}`).join(' ') };
}
const APP_SIGNATURES = {
  chefs: [{ name: 'accent_pink', rgb: [255, 163, 182], tol: 12, min: 5000 }, { name: 'page_dark', rgb: [15, 16, 18], tol: 6, min: 100000 }],
  // Gallery's Overview page: the dark Material surface (#302D37) and the lavender filled button
  // (#C7BFFF); the splash has neither.
  gallery: [{ name: 'surface_dark', rgb: [48, 45, 55], tol: 6, min: 100000 }, { name: 'filled_lavender', rgb: [199, 191, 255], tol: 12, min: 1500 }],
};

// The .NET runtime's native module (not a webcil assembly), the series' module identity.
function nativeModule(rec) {
  const hits = rec.wasm.filter((w) => /(^|\/)dotnet\.native\.[a-z0-9]+\.wasm$/.test(w.path));
  if (hits.length !== 1) throw new Error(`UPSTREAM_NATIVE_MODULE ${rec.app} ${hits.map((h) => h.path).join(',')}`);
  return hits[0];
}

// One upstream cold run: navigation, streaming trace, first content, and the record.
async function upstreamRun(ctx, report, rec, app, port, requests, run, root, expect) {
  const res = [];
  const browser = await ctx.launchBrowser(res);
  await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: hookScript('trace') });
  await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: LOADER_PROBE });
  // Both apps follow the browser's colour scheme, and the content markers describe their dark theme.
  // Without this the theme is whatever the machine reports: dark for the 10-06 numbers, light in CI.
  await browser.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  const reqFrom = requests.length;
  const navWallStart = Date.now();
  // root is the entry's directory: the bootstrapper's references are root-absolute.
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/` }, NAV_MS);
  const content = await firstContentScreencast(ctx, browser, navWallStart);
  const marker = await browser.evaluate('document.title');
  const timings = await browser.evaluate(PAGE_TIMINGS);
  const trace = JSON.parse(await browser.evaluate('JSON.stringify(window.__unoMeasure)'));
  const served = { requests: requests.slice(reqFrom) };
  // The visible capture backs the content marker.
  const shot = await browser.send('Page.captureScreenshot', { format: 'png' }, 30_000);
  const shotBytes = Buffer.from(shot.data, 'base64');
  writeFileSync(join(ctx.evidence, `upstream-${app}-cold-${run}.png`), shotBytes);
  const img = ctx.decodePng(shotBytes);
  const shotColors = new Set();
  for (let i = 0; i < img.pixels.length && shotColors.size < 64; i += 400) shotColors.add(img.pixels[i] << 16 | img.pixels[i + 1] << 8 | img.pixels[i + 2]);
  const sig = appSignature(app, img);
  const dark = await browser.evaluate("matchMedia('(prefers-color-scheme: dark)').matches");
  report.check(`upstream.${app}.cold.${run}.content_marker`, sig.ok && shotColors.size >= COLORS_MIN, `${sig.detail} colors=${shotColors.size} title="${marker}" dark_scheme=${dark}`);
  report.fact(`upstream.${app}.title`, marker);
  const perAsset = new Map();
  for (const r of served.requests) if (r.name) perAsset.set(r.name, (perAsset.get(r.name) ?? 0) + 1);
  const native = timings.resources.find((x) => /^dotnet\.native\.[a-z0-9]+\.wasm$/.test(x.name));
  const instantiateEnd = trace.instantiateEnd;
  const record = {
    schema: 1, series: 'upstream', app, backend: null, mode: 'cold', run,
    revision: rec.app_sha, build_id: rec.build_id,
    module_sha256: nativeModule(rec).sha256, manifest_sha256: sha(readFileSync(join(root, 'index.html'))),
    runner: runnerName(), browser: browser.version.Browser, viewport: timings.viewport,
    cache: 'no-store', compression: served.requests.some((r) => r.gzip) ? 'gzip-9' : 'identity',
    commands: ['node tools/wasm/test.mjs measure --case upstream --timeout-ms 3600000',
      `pwsh -NoProfile -File tools/wasm/publish-baseline.ps1 -OutRoot target/wasm/upstream`],
    unit: { time: 'ms', bytes: 'bytes' },
    bytes: {
      // Same instrument as the catalog: Resource Timing (decoded = raw, encoded = gzip on the wire).
      raw_total: timings.resources.reduce((s, r) => s + r.decoded, 0) + (timings.navigation.decoded ?? 0),
      gzip_total: timings.resources.reduce((s, r) => s + r.encoded, 0) + (timings.navigation.encoded ?? 0),
      encoded_total: timings.resources.reduce((s, r) => s + r.transfer, 0) + (timings.navigation.transfer ?? 0),
      through_first_content: timings.resources.filter((r) => r.end <= content.page_ms).reduce((s, r) => s + r.encoded, 0),
    },
    resources: timings.resources.map((r) => ({ name: r.name, encoded: r.encoded, decoded: r.decoded, transfer: r.transfer })),
    retries: Object.fromEntries([...perAsset].filter(([, n]) => n > 1)),
    content: { nonblank: true, colors: Math.min(content.colors, shotColors.size), marker: `title:${marker}; splash removed at ${Math.round(content.loader_removed)} ms` },
    timing: {
      fetch_start: native?.start ?? null, fetch_end: native?.end ?? null,
      instantiate_start: trace.instantiateStart, instantiate_end: instantiateEnd,
      runtime_ready: instantiateEnd, first_content: content.page_ms, presented: content.page_ms,
    },
    isolated: null, idle: null,
    method: {
      first_content: 'first nonblank screencast frame captured after the Uno splash (.uno-loader) was removed; page time from the frame metadata timestamp minus performance.timeOrigin',
      fetch: 'Resource Timing of the dotnet.native wasm module',
      instantiate: 'instantiateStreaming wrap (first call: the native runtime module)',
      runtime_ready: 'end of the native module instantiation (the managed app starts after it)',
      presented: 'equal to first_content for upstream: the screencast frame is the presentation proxy',
      marker: 'the document title, verified against the retained visible capture',
    },
    publish: { measurement_overrides: rec.measurement_overrides, out_dir: rec.out_dir, entry: rec.entry, wasm: rec.wasm.map((w) => w.path), trim: rec.config?.trim_log_lines?.length ?? null },
  };
  const got = rejectReason(() => validateRun(record, expect));
  report.check(`upstream.${app}.cold.${run}.valid`, got === 'ACCEPTED', got);
  writeFileSync(join(ctx.evidence, 'raw', `upstream-${app}-cold-${run}.json`), JSON.stringify(record, null, 2));
  await sleep(200);
  for (const d of res) { try { d(); } catch { /* best effort */ } }
  return record;
}

async function caseUpstream(ctx, report) {
  // Before the first delete; publish-baseline.ps1 has the same check and the reason for it.
  if (process.env.GITHUB_ACTIONS !== 'true' && process.env.UNO_UPSTREAM_REUSE_PUBLISH !== '1') throw new Error('CI_ONLY: tools/wasm/publish-baseline.ps1 builds third-party apps and runs only in GitHub Actions');
  const pins = expectedPins(ctx.repo);
  const outRoot = join(ctx.repo, 'target/wasm/upstream');
  // Only this case's own files: in CI the catalog series comes from another job.
  clearRaw(join(ctx.evidence, 'raw'), 'upstream-', 'blocked-');
  // Development only: UNO_UPSTREAM_REUSE_PUBLISH=1 measures the existing publications without
  // republishing. Such a run records it and always fails upstream.fresh_publish, so it can never
  // pass the gate (the same pattern as 10-05's UNO_PAIRS_REUSE_CANDIDATES).
  const reuse = process.env.UNO_UPSTREAM_REUSE_PUBLISH === '1';
  let r = { status: 0, error: null, stdout: 'REUSED (UNO_UPSTREAM_REUSE_PUBLISH=1)', stderr: '' };
  if (!reuse) {
    rmSync(outRoot, { recursive: true, force: true });
    // Both publishes are attempted even if the first fails; the collector keeps both outcomes.
    r = await ctx.runBounded('pwsh', ['-NoProfile', '-File', join(ctx.repo, 'tools/wasm/publish-baseline.ps1'), '-OutRoot', outRoot], { seconds: 2700 });
  } else report.fact('upstream_publish', 'REUSED (UNO_UPSTREAM_REUSE_PUBLISH=1)');
  mkdirSync(join(ctx.evidence, 'upstream'), { recursive: true });
  writeFileSync(join(ctx.evidence, 'upstream', 'publish.log'), `$ pwsh -NoProfile -File tools/wasm/publish-baseline.ps1 -OutRoot target/wasm/upstream\nexit=${r.error ?? r.status}\n${r.stdout}\n${r.stderr}`);
  report.check('upstream.script_ran', !r.error, `exit=${r.error ?? r.status}`);
  const recordsDir = join(outRoot, 'records');
  // The per-app records exist even when the summary write or the other app's loop died.
  const records = existsSync(recordsDir)
    ? readdirSync(recordsDir).filter((n) => /^chefs\.json$|^gallery\.json$/.test(n)).map((n) => readJson(join(recordsDir, n)))
    : [];
  if (records.length === 0) throw new Error(`UPSTREAM_RECORDS_MISSING ${recordsDir}`);
  const collected = collectPublishes(records, pins);
  report.check('upstream.both_attempted', records.length === 2, records.map((x) => `${x.app}:${x.status}`).join(','));
  report.check('upstream.pins_verified', collected.measured.every((a) => pins[a].app_sha) && records.every((x) => x.app_sha === pins[x.app].app_sha));
  report.fact('upstream', collected);
  const { blocked } = collected;
  for (const rec of records) {
    if (rec.status !== 'ok') continue;
    const root = join(outRoot, rec.out_dir, dirname(rec.entry));
    // The whole publish root, compressed before the first run.
    const files = readdirSync(root, { recursive: true }).filter((n) => statSync(join(root, n)).isFile()).map((n) => n.replaceAll('\\', '/'));
    const { server, port, requests } = await ctx.serve(root, files, {}, { gzip: true });
    ctx.resources.unshift(() => server.close());
    // From the pins and the served files, never from the publish record the runs are built from.
    const expect = {
      revision: pins[rec.app].app_sha,
      module_sha256: sha(readFileSync(join(outRoot, rec.out_dir, nativeModule(rec).path))),
      manifest_sha256: sha(readFileSync(join(root, 'index.html'))),
    };
    for (let run = 1; run <= SAMPLES; run++) await upstreamRun(ctx, report, rec, rec.app, port, requests, run, root, expect);
  }
  // A blocked cell is reported explicitly and prevents unqualified completion.
  for (const b of blocked) report.check(`upstream.${b.app}.measured`, false, `blocked: ${b.reason} (log ${b.log})`);
  report.check('upstream.fresh_publish', !reuse, reuse ? 'publications were reused; this run cannot pass' : 'published in this run');
  report.check('upstream.no_blocked_cells', blocked.length === 0, blocked.map((b) => `${b.app}: ${b.reason}`).join('; '));
}

// ---------------------------------------------------------------------------------------------
// report and completeness (10-06-3)
// ---------------------------------------------------------------------------------------------

// The metrics a series must expose, with units.
const REPORT_METRICS = (mode) => mode === 'isolated'
  ? { first_content_ms: 'ms', presented_ms: 'ms', instantiate_ms: 'ms', precompile_ms: 'ms', bytes_raw_total: 'bytes', bytes_gzip_total: 'bytes', bytes_through_first_content: 'bytes' }
  : { first_content_ms: 'ms', presented_ms: 'ms', instantiate_ms: 'ms', runtime_ready_ms: 'ms', bytes_raw_total: 'bytes', bytes_gzip_total: 'bytes', bytes_through_first_content: 'bytes' };

const median = (v) => { const s = [...v].sort((a, b) => a - b); return s[Math.floor(s.length / 2)]; };

// The series identity a raw file's name claims: catalog-<backend>-<mode>-<n>.json and
// upstream-<app>-<mode>-<n>.json. Used to catch warm/cold (or backend) mixing independently of
// the record's own fields.
function keyFromName(name) {
  const m = name.match(/^(catalog|upstream)-([a-z]+)-([a-z]+)-(\d+)\.json$/);
  if (!m) return null;
  const [, series, x, mode] = m;
  return series === 'catalog' ? `catalog:catalog:${x}:${mode}` : `upstream:${x}:-:${mode}`;
}

// The report generator: validates every raw record, groups by series, requires every series of
// REQUIRED_SERIES from one catalog build, recomputes totals, medians and min/max per metric, and
// returns the report object. A blocked app fails it, even beside samples.
export function generateReport(rawDir, { baselineDir, repo, expectedRevision }) {
  const names = existsSync(rawDir) ? readdirSync(rawDir).filter((n) => n.endsWith('.json')) : [];
  if (names.length === 0) throw new Error('REPORT_NO_RESULTS');
  const records = [];
  for (const n of names) {
    const rec = readJson(join(rawDir, n));
    if (rec.blocked) throw new Error(`REPORT_SERIES_BLOCKED ${rec.app} ${rec.reason ?? 'blocked'}`);
    if (rec.series !== 'catalog' && rec.series !== 'upstream') throw new Error(`REPORT_UNKNOWN_RECORD ${n}`);
    // Shape and completeness first: a record missing a required metric fails here, with its name.
    try {
      validateRun(rec, { revision: rec.revision, module_sha256: rec.module_sha256, manifest_sha256: rec.manifest_sha256 });
    } catch (e) {
      if (/FIELD_MISSING|RUN_SCHEMA|BYTES_ZERO/.test(e.message.split(' ').slice(0, 2).join(' ')) || /_MISSING/.test(e.message)) {
        throw new Error(`REPORT_METRIC_MISSING ${n} ${e.message}`);
      }
      throw new Error(`REPORT_INVALID ${n} ${e.message}`);
    }
    const named = keyFromName(n);
    if (named && named !== seriesKey(rec)) throw new Error(`REPORT_MODE_MIXED ${n} filename says ${named}, record says ${seriesKey(rec)}`);
    records.push(rec);
  }
  const groups = new Map();
  for (const rec of records) {
    const key = seriesKey(rec);
    if (!groups.has(key)) groups.set(key, []);
    const list = groups.get(key);
    if (list.some((x) => x.run === rec.run)) throw new Error(`REPORT_DUPLICATE_RUN ${key} run ${rec.run}`);
    list.push(rec);
  }
  const cells = [];
  for (const req of REQUIRED_SERIES) {
    const key = `${req.series}:${req.app}:${req.backend ?? '-'}:${req.mode}`;
    const runs = groups.get(key) ?? [];
    if (runs.length === 0) throw new Error(`REPORT_SERIES_MISSING ${key}`);
    if (runs.length !== req.count) throw new Error(`REPORT_SAMPLE_COUNT ${key} ${runs.length} != ${req.count}`);
    const expect = {
      revision: req.series === 'upstream' ? runs[0].revision : (expectedRevision ?? runs[0].revision),
      module_sha256: runs[0].module_sha256, manifest_sha256: runs[0].manifest_sha256,
    };
    if (runs.some((r) => r.revision !== expect.revision)) throw new Error(`REPORT_REVISION ${key}`);
    try {
      validateSeries(runs, expect, { mode: req.mode, count: req.count });
    } catch (e) {
      throw new Error(e.message.startsWith('SERIES_MODE_MIXED') ? `REPORT_MODE_MIXED ${key} ${e.message}` : `REPORT_INVALID ${key} ${e.message}`);
    }
    const metrics = {};
    const add = (name, pick, unit) => {
      const v = runs.map(pick).filter(finite);
      if (v.length !== runs.length) throw new Error(`REPORT_METRIC_MISSING ${key} ${name}`);
      metrics[name] = { unit, median: median(v), min: Math.min(...v), max: Math.max(...v) };
    };
    if (req.mode === 'isolated') {
      add('instantiate_ms', (r) => r.isolated?.instantiate_ms, 'ms');
      add('precompile_ms', (r) => r.isolated?.precompile_ms, 'ms');
    } else {
      add('first_content_ms', (r) => r.timing?.first_content, 'ms');
      add('presented_ms', (r) => r.timing?.presented, 'ms');
      add('runtime_ready_ms', (r) => r.timing?.runtime_ready, 'ms');
      add('instantiate_ms', (r) => r.timing?.instantiate_end - r.timing?.instantiate_start, 'ms');
    }
    add('bytes_raw_total', (r) => r.bytes?.raw_total, 'bytes');
    add('bytes_gzip_total', (r) => r.bytes?.gzip_total, 'bytes');
    add('bytes_through_first_content', (r) => r.bytes?.through_first_content, 'bytes');
    const idleRuns = runs.filter((r) => r.idle);
    const idle = idleRuns.length ? {
      frames_per_s: { unit: 'frames/s', median: median(idleRuns.map((r) => r.idle.frames_presented / r.idle.seconds)),
        min: Math.min(...idleRuns.map((r) => r.idle.frames_presented / r.idle.seconds)), max: Math.max(...idleRuns.map((r) => r.idle.frames_presented / r.idle.seconds)) },
      cpu_script_ms: { unit: 'ms', median: median(idleRuns.map((r) => r.idle.cpu_script_ms)), min: Math.min(...idleRuns.map((r) => r.idle.cpu_script_ms)), max: Math.max(...idleRuns.map((r) => r.idle.cpu_script_ms)) },
    } : null;
    cells.push({
      key, series: req.series, app: req.app, backend: req.backend, mode: req.mode, samples: runs.length,
      unit: { time: 'ms', bytes: 'bytes' },
      revision: runs[0].revision, build_id: runs[0].build_id, module_sha256: runs[0].module_sha256,
      runner: runs[0].runner, browser: runs[0].browser, viewport: runs[0].viewport, cache: runs[0].cache,
      compression: runs[0].compression, commands: runs[0].commands, metrics, idle,
      measurement_overrides: runs[0].publish?.measurement_overrides ?? null,
    });
  }
  // Each series was checked against itself; the backends and modes must also share one build.
  const catalog = records.filter((r) => r.series === 'catalog');
  const builds = new Set(catalog.map((r) => `${r.revision}/${r.module_sha256}`));
  if (builds.size !== 1) throw new Error(`REPORT_CATALOG_MIXED ${[...builds].join(' | ')}`);
  // The Phase 1 evidence ships unchanged beside the report; it is never rewritten here.
  const resultsBytes = readFileSync(join(baselineDir, 'results.json'));
  const baselineBytes = readFileSync(join(baselineDir, 'BASELINE.md'));
  const phase1 = JSON.parse(resultsBytes.toString('utf8').replace(/^\uFEFF/, ''));
  return {
    schema: 1, generated_at: new Date().toISOString(),
    catalog_manifest: { revision: catalog[0].revision, pins: catalog[0].pins ?? null },
    cells,
    phase1: {
      source: 'baseline/results.json (byte-identical copy beside this report)',
      cells: Object.entries(phase1).filter(([k]) => k !== '_meta').map(([k, v]) => ({
        cell: k, app: v.app, config: v.config, app_sha: v.app_sha,
        status: v.status ?? 'measured',
        publish_bytes: v.publish_bytes ?? null, zip_bytes: v.zip_bytes ?? null,
        labels: [
          v.cold_label === 'warm' ? 'warm (no reboot, no standby-list flush; Windows ZIP)' : null,
          k === 'gallery-untrimmed' ? 'untrimmed size ceiling, NOT the D-10 default-trimmed figure' : null,
          v.status === 'not_completed' || v.status === 'not_attempted' ? `${v.status.replace('_', ' ')} in Phase 1${v.failure?.reason ? ` (${v.failure.reason})` : ''}; no runs` : null,
        ].filter(Boolean),
      })),
    },
    claim: 'No ranking, budget or comparative performance claim is made by this report (SC4).',
    _history: { results_sha256: sha(resultsBytes), baseline_md_sha256: sha(baselineBytes) },
  };
}

function markdownReport(r) {
  const rows = r.cells.map((c) => `| ${c.key} | ${c.samples} | ${Object.entries(c.metrics).filter(([, v]) => v && v.median !== null)
    .map(([k, v]) => `${k} ${v.median}${v.unit === 'bytes' ? ' B' : ' ms'}` +
      ` (${v.min}..${v.max})`).join('<br>')} | ${c.browser} | ${c.cache}/${c.compression} | ${c.revision.slice(0, 12)} | ${c.measurement_overrides ? `${c.measurement_overrides.join(' ')} (measurement-only deviation; sizes are upper bounds)` : '-'} |`).join('\n');
  const p1 = r.phase1.cells.map((c) => `| ${c.cell} | ${c.status} | ${c.publish_bytes ?? '-'} | ${c.zip_bytes ?? '-'} | ${c.labels.join('; ')} |`).join('\n');
  return `# 10-06 WebAssembly measurement report

Revision ${r.catalog_manifest.revision}. Generated ${r.generated_at}.

**No ranking, budget or comparative performance claim is made by this report (SC4).**

## This phase: browser measurements (cold = five fresh profiles, warm = one labelled repeat)

| Series | Samples | Metrics: median (min..max) | Browser | Cache / compression | Revision | Overrides |
|---|---|---|---|---|---|---|
${rows}

## Phase 1 baseline (preserved beside this report, byte-identical copies)

| Cell | Status | publish_bytes | zip_bytes | Labels |
|---|---|---|---|---|
${p1}

The Gallery untrimmed cell is the fallback size ceiling, not the D-10 default-trimmed figure. The Phase 1 runs are warm Windows Desktop runs measured from ZIP contents.
`;
}

function caseCompleteness(ctx, report) {
  // A known five-sample fixture per required series, with deterministic values, plus warm
  // repeats and one blocked upstream record.
  const root = join(ctx.repo, 'target/wasm/fixtures/measure-completeness');
  rmSync(root, { recursive: true, force: true });
  mkdirSync(root, { recursive: true });
  const rev = 'a'.repeat(40);
  const moduleSha = 'c'.repeat(64); const manifestSha = 'd'.repeat(64);
  const mk = (req, n) => {
    const base = fixtureRun({ run: n, revision: rev, module_sha256: moduleSha, manifest_sha256: manifestSha,
      series: req.series, app: req.app, backend: req.backend, mode: req.mode });
    if (req.mode === 'isolated') {
      base.timing = null;
      base.isolated = { fetch_ms: 400 + n, precompile_ms: 1000 + n * 10, instantiate_ms: 300 + n * 5, bytes: 19_901_333, module_sha256: moduleSha };
    } else {
      base.timing = { ...base.timing, first_content: 2000 + n * 10, presented: 2100 + n * 10, runtime_ready: 1900 + n };
      base.bytes = { ...base.bytes, gzip_total: 20_000_000 + n * 1000, through_first_content: 19_000_000 + n * 500 };
    }
    base.content = { nonblank: true, colors: 480, marker: 'fixture' };
    return base;
  };
  const names = [];
  for (const req of REQUIRED_SERIES.filter((r) => !(r.series === 'upstream'))) {
    for (let n = 1; n <= req.count; n++) {
      const name = `catalog-${req.backend}-${req.mode}-${n}.json`;
      writeFileSync(join(root, name), JSON.stringify(mk(req, n)));
      names.push(name);
    }
  }
  for (const req of REQUIRED_SERIES.filter((r) => r.series === 'upstream')) {
    for (let n = 1; n <= req.count; n++) {
      const base = mk(req, n);
      base.timing = { fetch_start: 10, fetch_end: 1500, instantiate_start: 40, instantiate_end: 1600, runtime_ready: 1600, first_content: 3000 + n * 10, presented: 3000 + n * 10 };
      base.module_sha256 = 'e'.repeat(64);
      base.revision = req.app === 'chefs' ? 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211' : 'e724bfda8d59ac72398d6bfb7865d0e298e21354';
      const name = `upstream-${req.app}-${req.mode}-${n}.json`;
      writeFileSync(join(root, name), JSON.stringify(base));
      names.push(name);
    }
  }
  // A baseline dir with minimal Phase 1 content (excluded from real reports).
  const baselineDir = join(root, 'baseline');
  mkdirSync(baselineDir, { recursive: true });
  writeFileSync(join(baselineDir, 'results.json'), JSON.stringify({ 'chefs-default': { app: 'chefs', config: 'default', app_sha: 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211', status: 'measured', publish_bytes: 560760543, zip_bytes: 286657096, cold_label: 'warm' }, 'gallery-untrimmed': { app: 'gallery', config: 'untrimmed', app_sha: 'e724bfda8d59ac72398d6bfb7865d0e298e21354', status: 'measured', publish_bytes: 646330183, zip_bytes: 276735402, cold_label: 'warm' } }));
  writeFileSync(join(baselineDir, 'BASELINE.md'), '# Baseline\n');
  const gen = (dir, revExpected = rev) => generateReport(dir, { baselineDir, repo: ctx.repo, expectedRevision: revExpected });
  const r = gen(root);
  // Exact totals, medians and ranges on the fixture.
  const coldRaster = r.cells.find((c) => c.key === 'catalog:catalog:raster:cold');
  report.check('completeness.sample_counts', r.cells.every((c) => c.samples === (c.mode === 'warm' ? 1 : SAMPLES)), r.cells.map((c) => `${c.key}:${c.samples}`).join(','));
  report.check('completeness.exact_median', coldRaster.metrics.first_content_ms.median === 2030 && coldRaster.metrics.first_content_ms.min === 2010 && coldRaster.metrics.first_content_ms.max === 2050,
    JSON.stringify(coldRaster.metrics.first_content_ms));
  report.check('completeness.exact_range', coldRaster.metrics.bytes_gzip_total.min === 20_001_000 && coldRaster.metrics.bytes_gzip_total.max === 20_005_000
    && coldRaster.metrics.bytes_gzip_total.median === 20_003_000, JSON.stringify(coldRaster.metrics.bytes_gzip_total));
  report.check('completeness.required_series_all_present', r.cells.length === REQUIRED_SERIES.length, `${r.cells.length}`);
  const control = (name, reason, mutate) => {
    const dir = join(root, `../measure-completeness-${name}`);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    for (const n of names) copyFileSync(join(root, n), join(dir, n));
    mutate(dir);
    const got = rejectReason(() => gen(dir));
    report.check(`completeness.${name}_rejected`, got.startsWith(reason), got);
    rmSync(dir, { recursive: true, force: true });
  };
  const block = (dir) => writeFileSync(join(dir, 'blocked-gallery.json'), JSON.stringify({ blocked: true, app: 'gallery', reason: 'publish timeout', log: 'logs/gallery.log' }));
  const fileOf = (dir, stem) => join(dir, names.find((n) => n.includes(stem)));
  control('removed_run', 'REPORT_SAMPLE_COUNT', (dir) => rmSync(fileOf(dir, 'catalog-raster-cold-5')));
  control('duplicate_run', 'REPORT_DUPLICATE_RUN', (dir) => {
    const f = fileOf(dir, 'catalog-raster-cold-5');
    copyFileSync(fileOf(dir, 'catalog-raster-cold-4'), f);
  });
  control('substituted_revision', 'REPORT_REVISION', (dir) => {
    const f = fileOf(dir, 'catalog-raster-cold-3'); const x = readJson(f); x.revision = 'b'.repeat(40); writeFileSync(f, JSON.stringify(x));
  });
  control('absent_upstream', 'REPORT_SERIES_MISSING', (dir) => {
    for (const n of names.filter((n) => n.includes('upstream-gallery'))) rmSync(join(dir, n));
  });
  control('missing_metric', 'REPORT_METRIC_MISSING', (dir) => {
    const f = fileOf(dir, 'catalog-raster-cold-2'); const x = readJson(f); delete x.bytes; writeFileSync(f, JSON.stringify(x));
  });
  control('warm_cold_mixing', 'REPORT_MODE_MIXED', (dir) => {
    const f = fileOf(dir, 'catalog-raster-cold-3'); const x = readJson(f); x.mode = 'warm'; writeFileSync(f, JSON.stringify(x));
  });
  control('blocked_upstream', 'REPORT_SERIES_BLOCKED', (dir) => {
    // Remove the gallery upstream series and leave only a blocked record: the reason must be
    // reported, not silently dropped.
    for (const n of names.filter((n) => n.includes('upstream-gallery'))) rmSync(join(dir, n));
    block(dir);
  });
  control('blocked_with_samples', 'REPORT_SERIES_BLOCKED gallery', block);
  // Consistent in itself: only the comparison across series can see it.
  control('mixed_catalog_builds', 'REPORT_CATALOG_MIXED', (dir) => {
    for (const n of names.filter((n) => n.startsWith('catalog-webgl'))) {
      const x = readJson(join(dir, n)); x.module_sha256 = 'f'.repeat(64);
      if (x.isolated) x.isolated.module_sha256 = x.module_sha256;
      writeFileSync(join(dir, n), JSON.stringify(x));
    }
  });
  block(root);
  clearRaw(root, 'catalog-', 'blocked-');
  const left = readdirSync(root).filter((n) => n.endsWith('.json')).sort();
  report.check('completeness.clear_keeps_other_series', left.join() === names.filter((n) => n.startsWith('upstream-')).sort().join(), left.join(','));
  rmSync(root, { recursive: true, force: true });
}

function caseReport(ctx, report) {
  const rawDir = join(ctx.evidence, 'raw');
  const outDir = join(ctx.evidence, 'report');
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });
  clearRaw(rawDir, 'blocked-');
  // A blocked upstream app fails the report with its reason, whatever samples exist.
  const upstreamRecords = join(ctx.repo, 'target/wasm/upstream/records');
  if (existsSync(upstreamRecords)) {
    for (const n of readdirSync(upstreamRecords).filter((n) => /^chefs\.json$|^gallery\.json$/.test(n))) {
      const rec = readJson(join(upstreamRecords, n));
      if (rec.status !== 'ok') {
        writeFileSync(join(rawDir, `blocked-${rec.app}.json`), JSON.stringify({
          blocked: true, app: rec.app, reason: rec.failure?.reason ?? 'unknown', stage: rec.failure?.stage ?? null, log: rec.log ?? null,
        }));
      }
    }
  }
  // The revision anchor: UNO_MEASURE_REVISION (set by CI at the measured commit) or the records'
  // own consistent revision. A docs commit after the measurement must not invalidate the rows;
  // a substituted revision inside a series is still caught by the cross-record check.
  const revision = process.env.UNO_MEASURE_REVISION ?? null;
  const r = generateReport(rawDir, { baselineDir: join(ctx.repo, 'baseline'), repo: ctx.repo, expectedRevision: revision });
  // The Phase 1 evidence must ship unchanged beside the report.
  copyFileSync(join(ctx.repo, 'baseline/results.json'), join(outDir, 'results.json'));
  copyFileSync(join(ctx.repo, 'baseline/BASELINE.md'), join(outDir, 'BASELINE.md'));
  const resultsCopy = readFileSync(join(outDir, 'results.json'));
  const mdCopy = readFileSync(join(outDir, 'BASELINE.md'));
  report.check('report.history_byte_identical', sha(resultsCopy) === r._history.results_sha256 && sha(mdCopy) === r._history.baseline_md_sha256,
    `results ${r._history.results_sha256.slice(0, 12)} baseline ${r._history.baseline_md_sha256.slice(0, 12)}`);
  report.check('report.catalog_pins', r.catalog_manifest.pins?.sdk === '11.0.101' && r.catalog_manifest.pins?.workload_set === '11.0.100'
    && /^Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk\.[a-z0-9-]+\/11\.0\.0$/.test(r.catalog_manifest.pins?.pack ?? '')
    && r.catalog_manifest.pins?.revision === '6ea9c28c38cdd40c1032fa04400c9d16230ee180', JSON.stringify(r.catalog_manifest.pins));
  report.check('report.no_claims', r.claim.includes('No ranking, budget or comparative performance claim'), r.claim);
  report.check('report.phase1_labels', r.phase1.cells.every((c) => c.labels.some((l) => (c.status === 'not_completed' || c.status === 'not_attempted' ? l.startsWith('not ') : l.includes('warm'))))
    && r.phase1.cells.some((c) => c.cell === 'gallery-untrimmed' && c.labels.some((l) => l.includes('untrimmed size ceiling'))));
  writeFileSync(join(outDir, 'report.json'), JSON.stringify(r, null, 2));
  writeFileSync(join(outDir, 'report.md'), markdownReport(r));
  report.fact('report', { out: 'target/wasm/evidence/measure/report', cells: r.cells.map((c) => c.key) });
}

// ---------------------------------------------------------------------------------------------
// animated and animated-view (12.1-05)
// ---------------------------------------------------------------------------------------------

// Serves a copy of the package together with the two files.
async function serveAnimated(ctx) {
  const dir = join(ctx.evidence, 'animated-page');
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  ctx.resources.push(() => rmSync(dir, { recursive: true, force: true }));
  const files = ctx.pkg.manifest.files.map((f) => f.path);
  for (const name of files) copyFileSync(join(ctx.pkg.dir, name), join(dir, name));
  for (const name of ANIMATED.files) copyFileSync(join(ctx.repo, ANIMATED.dir, name), join(dir, name));
  const { server, port } = await ctx.serve(dir, [...files, ...ANIMATED.files]);
  ctx.resources.unshift(() => server.close());
  return port;
}

async function loadAnimatedPage(browser, port, backend) {
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started', `${backend} page`, NAV_MS);
}

// Puts one file on the page and waits until it is open.
async function openAnimated(browser, name) {
  await browser.evaluate(`(async () => {
    const file = new Uint8Array(await (await fetch(${JSON.stringify(name)})).arrayBuffer());
    const at = Module._uno_diag_animation_buffer(file.length) >>> 0;
    if (!at) throw new Error('no buffer for ' + file.length + ' bytes');
    Module.HEAPU8.set(file, at); // read after the call: the heap can have grown
    if (Module._uno_diag_animation_open() !== 0) throw new Error('not opened');
    unoHost.dispatchSignals();
  })()`);
  await browser.waitFor('Module._uno_diag_animation_step(0, 0, 0) === 0', `${name} to open`);
}

// The time of each step in ms. The steps of one evaluation run without a break.
async function timeSteps(browser, width, height) {
  const times = [];
  for (let from = 0; from < ANIMATED.warmUp + ANIMATED.steps; from += ANIMATED.group) {
    const to = Math.min(from + ANIMATED.group, ANIMATED.warmUp + ANIMATED.steps);
    times.push(...await browser.evaluate(`(() => {
      const times = [];
      for (let i = ${from}; i < ${to}; i++) {
        const start = performance.now();
        const result = Module._uno_diag_animation_step(i % ${ANIMATED.frames}, ${width}, ${height});
        times.push(performance.now() - start);
        if (result !== 0) throw new Error('step ' + i + ' failed');
      }
      return times;
    })()`));
  }
  return times.slice(ANIMATED.warmUp);
}

const medianAndHighest = (times) => {
  const sorted = [...times].sort((a, b) => a - b);
  return { count: sorted.length, median: sorted[sorted.length >> 1], highest: sorted[sorted.length - 1] };
};

async function caseAnimated(ctx, report) {
  const port = await serveAnimated(ctx);
  const browser = await ctx.launchBrowser(ctx.resources);
  await loadAnimatedPage(browser, port, 'raster');
  const steps = [];
  for (const name of ANIMATED.files) {
    await openAnimated(browser, name);
    if (name === ANIMATED.files[0]) {
      const refused = await browser.evaluate(`[Module._uno_diag_animation_buffer(0), Module._uno_diag_animation_buffer(64 * 1024 * 1024 + 1),
        Module._uno_diag_animation_open(), Module._uno_diag_animation_step(${ANIMATED.frames}, 0, 0),
        Module._uno_diag_animation_step(0, 960, 0), Module._uno_diag_animation_step(0, 4097, 1)]`);
      report.check('animated.bad_arguments_refused', refused.join() === '0,0,-1,-1,-1,-1', refused.join());
    }
    // As for a hidden page, so that the Image of the page does not play between the steps.
    await browser.evaluate('unoHost.onVisibility(false), true');
    for (const [width, height] of ANIMATED.scaled) {
      const times = medianAndHighest(await timeSteps(browser, width, height));
      steps.push({ file: name, size: `${width || ANIMATED.width} x ${height || ANIMATED.height}`, ...times });
    }
    await browser.evaluate('unoHost.onVisibility(true), true');
  }
  const playing = [];
  let renderer = '';
  // Headless Chrome draws steadily only while something takes its frames.
  await browser.send('Page.startScreencast', { format: 'jpeg', everyNthFrame: 1 });
  for (const backend of BACKENDS) {
    await loadAnimatedPage(browser, port, backend);
    for (const name of ANIMATED.files) {
      await openAnimated(browser, name);
      const from = await browser.evaluate('unoHost.presented');
      await browser.waitFor(`unoHost.presented > ${from + 1}`, `${name} to play`);
      // The page's clock, not the time that the callback gets: that one is the refresh, also for a late frame.
      const played = await browser.evaluate(`new Promise((done) => {
        const frames = [], pictures = []; const hooks = unoHost.surface.hooks; const end = performance.now() + ${ANIMATED.playMs};
        hooks.afterFrame = () => pictures.push(performance.now());
        const next = () => {
          frames.push(performance.now());
          if (performance.now() < end) { requestAnimationFrame(next); return; }
          hooks.afterFrame = null;
          done({ frames, pictures });
        };
        requestAnimationFrame(next);
      })`);
      const between = (times) => medianAndHighest(times.slice(1).map((t, i) => t - times[i]));
      const info = await browser.evaluate('unoHost.surface.info()');
      report.check(`animated.${backend}.${name}.backend`, info.backend === BACKENDS.indexOf(backend) + 1, `backend=${info.backend}`);
      renderer = info.gl.renderer ?? renderer;
      playing.push({ file: name, backend, frames: between(played.frames), pictures: between(played.pictures) });
    }
  }
  const ms = (time) => time.toFixed(1);
  const table = [
    `${browser.version.Browser}, ${runnerName().trim()}, WebGL: ${renderer}, commit ${ctx.pkg.manifest.revision}`,
    `${ANIMATED.steps} frames of ${ANIMATED.width} x ${ANIMATED.height} after ${ANIMATED.warmUp}; the limit is ${ANIMATED.limitMs} ms for the median`, '',
    '| File | Shown at | Median ms | Highest ms | Limit |', '|---|---|---|---|---|',
    ...steps.map((r) => `| ${r.file} | ${r.size} | ${ms(r.median)} | ${ms(r.highest)} | ${r.median > ANIMATED.limitMs ? 'OVER' : 'UNDER'} |`), '',
    `${ANIMATED.playMs / 1000} s of playing; the files have a new picture every 20 ms:`, '',
    '| File | Backend | Between two animation frames: median ms | Highest ms | Between two shown pictures: median ms | Highest ms | Pictures |',
    '|---|---|---|---|---|---|---|',
    ...playing.map((r) => `| ${r.file} | ${r.backend} | ${ms(r.frames.median)} | ${ms(r.frames.highest)} | ${ms(r.pictures.median)} | ${ms(r.pictures.highest)} | ${r.pictures.count + 1} |`), '',
  ].join('\n');
  console.log(table);
  writeFileSync(join(ctx.evidence, 'animated.md'), table);
  report.fact('animated', { browser: browser.version.Browser, runner: runnerName(), renderer, steps, playing });
  const valid = (r) => finite(r.median) && finite(r.highest) && r.median > 0;
  report.check('animated.all_rows', steps.length === ANIMATED.files.length * ANIMATED.scaled.length
    && steps.every((r) => r.count >= ANIMATED.steps && valid(r)), `rows=${steps.length} steps=${steps.map((r) => r.count).join()}`);
  report.check('animated.played', playing.length === ANIMATED.files.length * BACKENDS.length
    && playing.every((r) => valid(r.frames) && valid(r.pictures)), playing.map((r) => r.pictures.count + 1).join());
  report.check('animated.no_console_errors', browser.errors().length === 0, browser.errors().join(' | '));
}

async function caseAnimatedView(ctx, report) {
  const end = Date.now() + ctx.opts.timeoutMs - 5000;
  const port = await serveAnimated(ctx);
  const browser = await ctx.launchBrowser(ctx.resources, { visible: true });
  await loadAnimatedPage(browser, port, 'raster');
  await openAnimated(browser, ANIMATED.files[0]);
  report.check('animated-view.opened', browser.errors().length === 0, browser.errors().join(' | '));
  console.log(`${ANIMATED.files[0]} plays in ${browser.version.Browser}. Close the window to end.`);
  const why = await Promise.race([browser.closed.then(() => 'the window was closed'), sleep(end - Date.now()).then(() => 'the time was over')]);
  report.check('animated-view.ended', true, why);
}

// ---------------------------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------------------------

// Use the same recursive function for calibration and the call. The Wasm linear-memory
// stack is separate from this engine stack. Only calibration expects a RangeError.
function measureNesting(which, percent) {
  let depth = 0;
  function descend(level, target) {
    depth = level;
    if (level === target) return Module._uno_diag_nesting(which);
    return descend(level + 1, target);
  }
  try {
    descend(0, -1);
    throw new Error('no engine stack limit');
  } catch (e) {
    if (!(e instanceof RangeError) || !e.message.includes('Maximum call stack size exceeded')) throw e;
  }
  const maximum = depth;
  const used = Math.floor(maximum * percent / 100);
  try {
    return { maximum, used, levels: descend(0, used) };
  } catch (e) {
    if (!(e instanceof RangeError) || !e.message.includes('Maximum call stack size exceeded')) throw e;
    return { maximum, used, overflow: e.message };
  }
}

async function caseNesting(ctx, report) {
  const { manifest, dir } = ctx.pkg;
  const { server, port } = await ctx.serve(dir, manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  const trials = [];
  report.fact('nesting', { browser: browser.version.Browser, build: manifest.build_id, trials });
  for (const [which, pair] of ['ToolTip', 'AppBar'].entries()) {
    let baseline;
    let largest = 0;
    for (const percent of [0, 25, 50, 75]) {
      const name = `nesting.${pair}.${percent}`;
      const url = `http://127.0.0.1:${port}/?backend=raster&trial=${name}`;
      await browser.send('Page.navigate', { url }, NAV_MS);
      await browser.waitFor(`location.href === ${JSON.stringify(url)} && typeof unoHost !== "undefined" && unoHost.started`, name, NAV_MS);
      const trial = await browser.evaluate(`(${measureNesting})(${which}, ${percent})`);
      trials.push({ pair, percent, ...trial });
      const alive = await browser.evaluate('unoHost.started && Module._uno_diag_root() !== 0');
      const detail = JSON.stringify(trial);
      report.check(`${name}.responsive`, alive && trial.maximum > 0, detail);
      // Three quarters is exploratory. An overflow there is recorded, never a passing depth.
      if (percent === 75 && trial.overflow) continue;
      if (percent === 0) baseline = trial.levels;
      report.check(`${name}.recovered`, trial.levels > 0 && trial.levels === baseline, detail);
      largest = percent;
    }
    report.check(`nesting.${pair}.half`, largest >= 50, `largest=${largest}%`);
  }
  // As in app_faults.rs, even framework listeners must stop within 300 levels.
  for (const { pair, percent, levels } of trials) {
    if (percent === 0) report.check(`nesting.${pair}.limit`, levels <= 300, `levels=${levels}`);
  }
}

export async function prepare(ctx) {
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  if (cases.some((c) => c.startsWith('animated'))) {
    for (const name of ANIMATED.files) {
      const path = `${ANIMATED.dir}/${name}`;
      if (!existsSync(join(ctx.repo, path))) throw new Error(`${path} is missing; make it with: cargo run --release -p uno-imaging --example frame_time`);
    }
    ctx.pkg = await ctx.packageFor('Diagnostic');
  }
  if (cases.includes('nesting')) ctx.pkg = await ctx.packageFor('Diagnostic');
  if (cases.includes('catalog')) ctx.pkg = await ctx.packageFor('Release');
}

export async function run(ctx) {
  const report = ctx.report;
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  if (!existsSync(ctx.evidence)) mkdirSync(ctx.evidence, { recursive: true });
  for (const c of cases) {
    if (c === 'samples') await caseSamples(ctx, report);
    else if (c === 'provenance') await caseProvenance(ctx, report);
    else if (c === 'catalog') await caseCatalog(ctx, report);
    else if (c === 'upstream') await caseUpstream(ctx, report);
    else if (c === 'completeness') caseCompleteness(ctx, report);
    else if (c === 'report') caseReport(ctx, report);
    else if (c === 'nesting') await caseNesting(ctx, report);
    else if (c === 'animated') await caseAnimated(ctx, report);
    else if (c === 'animated-view') await caseAnimatedView(ctx, report);
    else throw new Error(`unknown measure case ${c}; expected ${CASES.join(', ')}`);
  }
}
