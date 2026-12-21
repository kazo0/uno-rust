// surface (10-02): presentation through two independently verified renderers.
//
//   node tools/wasm/test.mjs surface [--case NAME] --timeout-ms N
//
// Cases (all by default):
//   cadence          raster and WebGL2 at DPR 1 and 2: 30 changing frames on distinct rAF
//                    callbacks, orientation, size and alpha probes, two distinct visible frames,
//                    zero/oversize rejection and one rAF stream
//   unavailable      no WebGL2 at all: raster presents with a diagnostic; a forced-GL assertion
//                    rejects it (expected failure)
//   ganesh           WebGL2 acquired, Ganesh setup fails (unparsable GLSL version): raster presents
//   acquire-lost     WebGL2 acquired already lost: raster presents
//   loss             two WEBGL_lose_context cycles with state changes before, during and after;
//                    same root, zero calls against the lost context, one frame stream
//   restore-failure  restoration cannot reacquire WebGL2: raster stays usable with a diagnostic
//   visibility       hidden cancels the rAF, shown reaches the scheduler slot and repaints; the
//                    surface script schedules no timers of its own
//   resize           F3 (10-05 post-checkpoint): the live window follows the browser viewport.
//                    Resizing the CDP viewport resizes the module's frame and the canvas backing
//                    store (the page calls _uno_resize; the test never does), a resize is recorded
//                    in the surface events, a fresh frame presents, and a DPR change resizes the
//                    backing store again. Restoring the viewport restores the frame.
//
// Runs the Diagnostic package (test scene with a state-driven marker), rebuilt from the current
// tree when it is missing or stale. Backend identity is read from the module and the GL context,
// never from the request.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const CASES = ['cadence', 'unavailable', 'ganesh', 'acquire-lost', 'loss', 'restore-failure', 'visibility', 'resize'];
const FRAMES = 30;
const RASTER = 1;
const WEBGL = 2;
const NAMES = { 1: 'raster', 2: 'webgl' };
const WAIT_MS = 15_000;
// The expected diagnostic lines (stderr → console.error) per fallback; anything else fails.
const SURFACE_DIAGNOSTIC = /^uno-host-wasm: surface: /;
const RESIZE_DIAGNOSTIC = /^uno-host-wasm: resize: invalid size/;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Installed before any page script: rAF bookkeeping, calls against a lost context, and the
// fault injected for the case (getContext on #uno-gl only).
function instrumentation(fault) {
  return `(() => {
    const u = window.__uno = { fault: ${JSON.stringify(fault)}, failGetContext: false, getContext: 0, acquired: 0,
      outstanding: new Set(), maxOutstanding: 0, staleCalls: 0, staleNames: [] };
    const raf = window.requestAnimationFrame.bind(window), caf = window.cancelAnimationFrame.bind(window);
    window.requestAnimationFrame = (cb) => {
      const id = raf((t) => { u.outstanding.delete(id); cb(t); });
      u.outstanding.add(id); u.maxOutstanding = Math.max(u.maxOutstanding, u.outstanding.size);
      return id;
    };
    window.cancelAnimationFrame = (id) => { u.outstanding.delete(id); caf(id); };
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (type, attrs) {
      if (this.id === 'uno-gl' && /webgl/.test(type)) {
        u.getContext++;
        if (u.fault === 'unavailable' || u.failGetContext) return null;
        const ctx = getContext.call(this, type, attrs);
        if (ctx && !this.__unoAcquired) {
          this.__unoAcquired = true; u.acquired++;
          if (u.fault === 'lose-on-acquire') ctx.getExtension('WEBGL_lose_context').loseContext();
        }
        return ctx;
      }
      return getContext.call(this, type, attrs);
    };
    const proto = WebGL2RenderingContext.prototype;
    for (const name of Object.getOwnPropertyNames(proto)) {
      const d = Object.getOwnPropertyDescriptor(proto, name);
      if (name === 'constructor' || !d || typeof d.value !== 'function') continue;
      const f = d.value;
      proto[name] = function (...args) {
        if (name === 'getParameter' && args[0] === 0x8B8C && u.fault === 'bad-glsl') return 'bogus';
        if (name !== 'isContextLost' && name !== 'getExtension' && window.unoHost && unoHost.surface && unoHost.surface.lost) {
          u.staleCalls++; if (u.staleNames.length < 16) u.staleNames.push(name);
        }
        return f.apply(this, args);
      };
    }
  })();`;
}

// In-page probes of the current frame readback (straight RGBA, top row first) or of decoded
// screenshot pixels. Expected scene (DIPs): red 512x360 at the top left, green 512x360 at the
// bottom right, blue elsewhere, 50% white 96x96 at (800,120), white 48x48 marker at
// (32 + 8 * (state % 50), 560).
const PROBE = `(px, w, h, dpr) => {
  const at = (x, y) => { const o = (Math.floor(y * dpr) * w + Math.floor(x * dpr)) * 4; return [px[o], px[o + 1], px[o + 2], px[o + 3]]; };
  const near = (a, b, tol) => a.every((v, i) => Math.abs(v - b[i]) <= tol);
  const corners = {
    topLeft: near(at(10, 10), [255, 0, 0, 255], 2), topRight: near(at(1014, 10), [0, 0, 255, 255], 2),
    bottomLeft: near(at(10, 710), [0, 0, 255, 255], 2), bottomRight: near(at(1014, 710), [0, 255, 0, 255], 2),
    alpha: near(at(848, 168), [128, 128, 255, 255], 3),
  };
  const row = Math.floor(584 * dpr); let marker = -1; let sum = 0;
  for (let x = 0; x < Math.floor(512 * dpr); x++) {
    const o = (row * w + x) * 4;
    sum = (sum * 31 + px[o] + px[o + 1] * 7 + px[o + 2] * 13) >>> 0;
    if (marker < 0 && px[o] > 200 && px[o + 1] > 200 && px[o + 2] > 200) marker = x / dpr;
  }
  return { corners, ok: Object.values(corners).every(Boolean), marker, rowSum: sum, alphaPx: at(848, 168) };
}`;

const READ_FRAME = `(() => {
  const w = Module._uno_frame_width(), h = Module._uno_frame_height();
  const ptr = Module._uno_pixels_ptr(), len = Module._uno_pixels_len();
  const heap = Module.HEAPU8; // fresh view after every module call
  if (!w || !h || len !== w * h * 4 || ptr <= 0 || ptr + len > heap.length) return { w, h, len, invalid: true };
  const px = heap.subarray(ptr, ptr + len);
  return { w, h, len, ...(${PROBE})(px, w, h, window.devicePixelRatio || 1) };
})()`;

const expectedMarker = (state) => 32 + 8 * (state % 50);

async function diagnosticPackage(ctx, report) {
  const dir = join(ctx.repo, 'target/wasm/diagnostic');
  const digest = ctx.pwsh(['-Mode', 'Digest'], 120).trim().split(/\r?\n/).pop();
  let manifest = null;
  if (!ctx.opts.rebuild) {
    try {
      manifest = ctx.validatePackage(dir, 'Diagnostic');
      if (manifest.source_digest !== digest) manifest = null;
    } catch {
      manifest = null;
    }
  }
  if (!manifest) {
    console.log('building Diagnostic from the current tree');
    ctx.pwsh(['-Mode', 'Diagnostic', '-TimeoutSec', '1200'], 1260);
    manifest = ctx.validatePackage(dir, 'Diagnostic');
  }
  report.check('package.same_build', manifest.source_digest === digest, `digest=${digest.slice(0, 16)} build=${manifest.build_id}`);
  report.check('package.surface_script', manifest.optional_scripts.includes('surface.js'), manifest.optional_scripts.join(','));
  for (const e of ['_uno_surface_set_backend', '_uno_surface_lost', '_uno_surface_restored', '_uno_diag_set_state', '_uno_diag_root']) {
    if (!manifest.exports.includes(e)) report.check(`package.export.${e}`, false);
  }
  return { dir, manifest };
}

// Boots one page: fresh Chrome, emulated DPR, instrumentation, then the package over HTTP.
async function boot(ctx, report, { backend, dpr = 1, fault = null, label }) {
  const { dir, manifest } = ctx.pkg;
  const files = manifest.files.map((f) => f.path);
  const { server, port } = await ctx.serve(dir, files);
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  // The live window now follows the viewport (F3), so the diagnostic scene runs at its fixed
  // 1024x720 window: pin the viewport to exactly that.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor: dpr, mobile: false });
  await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: instrumentation(fault) });
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, 60_000);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', `${label} first frame`, 60_000);
  const build = browser.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check(`${label}.build_identity`, build === `UNO_BUILD ${manifest.build_id}`, build ?? 'no UNO_BUILD line');
  report.check(`${label}.diagnostic_package`, await browser.evaluate('Module._uno_diagnostic_build()') === 1);
  return browser;
}

// The backend assertion every case uses. Identity comes from the module (and, for WebGL, from a
// live context with a renderer string), never from the requested mode.
function requireBackend(expected, info) {
  if (info.backend !== expected) throw new Error(`backend is ${NAMES[info.backend] ?? info.backend}, required ${NAMES[expected]}`);
  if (expected === WEBGL && !(info.gl.renderer && info.gl.drawingBuffer)) throw new Error('no live WebGL2 context');
}

function checkBackend(report, name, expected, info) {
  let reason = '';
  try { requireBackend(expected, info); } catch (e) { reason = e.message; }
  report.check(name, reason === '', reason || `${NAMES[info.backend]}${info.gl.renderer ? ` renderer=${info.gl.renderer}` : ''}`);
}

// Drives `count` frames, each on its own rAF callback, moving the marker one state per frame.
// Returns one record per frame with the readback probe taken before the buffer is discarded.
function drive(browser, count) {
  return browser.evaluate(`new Promise((resolve) => {
    const s = unoHost.surface; const base = Module._uno_diag_state(); const out = []; let n = 0;
    s.hooks.beforeFrame = () => { Module._uno_diag_set_state(base + n + 1); };
    s.hooks.afterFrame = (r) => {
      n++;
      out.push({ ...r, state: Module._uno_diag_state(), probe: ${READ_FRAME} });
      if (n < ${count}) unoHost.requestFrame();
      else { s.hooks.beforeFrame = s.hooks.afterFrame = null; resolve(out); }
    };
    unoHost.requestFrame();
  })`, 60_000);
}

// One state change through the real frame path; resolves with that frame's record.
function step(browser, state) {
  return browser.evaluate(`new Promise((resolve) => {
    const s = unoHost.surface;
    s.hooks.beforeFrame = () => { Module._uno_diag_set_state(${state}); };
    s.hooks.afterFrame = (r) => { s.hooks.beforeFrame = s.hooks.afterFrame = null; resolve({ ...r, state: Module._uno_diag_state(), probe: ${READ_FRAME} }); };
    unoHost.requestFrame();
  })`, WAIT_MS);
}

// Screenshot of the host region in device pixels, probed with the same scene expectations.
async function screenshot(ctx, browser, file) {
  const shot = await browser.send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1024, height: 720, scale: 1 } }, 30_000);
  const bytes = Buffer.from(shot.data, 'base64');
  writeFileSync(join(ctx.evidence, file), bytes);
  const png = ctx.decodePng(bytes);
  const dpr = png.width / 1024;
  const probe = new Function(`return ${PROBE}`)()(png.pixels, png.width, png.height, dpr);
  return { width: png.width, height: png.height, ...probe };
}

function unexpectedErrors(browser, allowed = []) {
  return browser.errors().filter((e) => !allowed.some((re) => re.test(e ?? '')));
}

// ---------------------------------------------------------------------------------------------

async function cadenceCell(ctx, report, backend, dpr) {
  const label = `cadence.${NAMES[backend]}@${dpr}`;
  const browser = await boot(ctx, report, { backend: NAMES[backend], dpr, label });
  const info = await browser.evaluate('unoHost.surface.info()');
  report.fact(`${label}.info`, info);
  checkBackend(report, `${label}.backend`, backend, info);
  const backing = [Math.round(1024 * dpr), Math.round(720 * dpr)];
  const surfaceSize = backend === WEBGL ? [info.gl.drawingBuffer.width, info.gl.drawingBuffer.height] : [info.raster.width, info.raster.height];
  report.check(`${label}.backing_size`, info.dpr === dpr && surfaceSize[0] === backing[0] && surfaceSize[1] === backing[1]
    && info.frame.width === backing[0] && info.frame.height === backing[1], `${surfaceSize.join('x')} dpr=${info.dpr}`);
  if (backend === WEBGL) {
    report.check(`${label}.gl_attributes`, info.gl.attributes.stencil === true && info.gl.attributes.antialias === false
      && info.gl.fbo === 0 && info.gl.samples === 0 && info.gl.stencil >= 8, JSON.stringify({ fbo: info.gl.fbo, samples: info.gl.samples, stencil: info.gl.stencil, interface: info.gl.interface }));
  }
  await browser.evaluate('Module._uno_surface_capture(1), true');

  const before = await browser.evaluate('({ requests: unoHost.surface.requests, callbacks: unoHost.surface.callbacks })');
  const records = await drive(browser, FRAMES);
  writeFileSync(join(ctx.evidence, `${label}.frames.json`), JSON.stringify(records, null, 1));
  const after = await browser.evaluate('({ requests: unoHost.surface.requests, callbacks: unoHost.surface.callbacks, max: __uno.maxOutstanding })');
  report.check(`${label}.submissions`, records.length === FRAMES && records.every((r) => r.id > 0), `${records.length} frames`);
  report.check(`${label}.distinct_callbacks`, records.every((r, i) => i === 0 || (r.t > records[i - 1].t && r.id === records[i - 1].id + 1))
    && after.callbacks - before.callbacks >= FRAMES, `t=${records[0].t.toFixed(1)}..${records.at(-1).t.toFixed(1)} ids=${records[0].id}..${records.at(-1).id}`);
  report.check(`${label}.backend_every_frame`, records.every((r) => r.backend === backend && r.generation === info.generation));
  const bad = records.filter((r) => r.probe.invalid || !r.probe.ok || Math.abs(r.probe.marker - expectedMarker(r.state)) > 1);
  report.check(`${label}.rendered_state_and_probes`, bad.length === 0,
    bad.length ? JSON.stringify(bad[0].probe) : `markers ${records[0].probe.marker}..${records.at(-1).probe.marker} alpha=${records[0].probe.alphaPx}`);
  report.check(`${label}.unique_frames`, new Set(records.map((r) => r.probe.rowSum)).size === FRAMES);
  // Controls: the same probe rejects a vertically flipped copy of this frame, and the
  // uniqueness check rejects a stalled stream (one frame repeated).
  const flipped = await browser.evaluate(`(() => {
    const w = Module._uno_frame_width(), h = Module._uno_frame_height(), p = Module._uno_pixels_ptr();
    const src = Module.HEAPU8.slice(p, p + w * h * 4), out = new Uint8Array(src.length);
    for (let y = 0; y < h; y++) out.set(src.subarray((h - 1 - y) * w * 4, (h - y) * w * 4), y * w * 4);
    return (${PROBE})(out, w, h, window.devicePixelRatio || 1);
  })()`, 30_000);
  report.check(`${label}.control.flip_rejected`, !flipped.ok && !flipped.corners.topLeft && !flipped.corners.bottomRight, JSON.stringify(flipped.corners));
  report.check(`${label}.control.stall_rejected`, new Set(records.map(() => records[0].probe.rowSum)).size !== FRAMES);
  report.check(`${label}.single_raf_stream`, after.max <= 1, `max outstanding ${after.max}`);

  // Coalescing: five requests before the callback runs register one rAF.
  const coalesce = await browser.evaluate(`new Promise((resolve) => {
    const s = unoHost.surface; const r0 = s.requests, c0 = s.coalesced, k0 = s.callbacks;
    for (let i = 0; i < 5; i++) unoHost.requestFrame();
    setTimeout(() => resolve({ requests: s.requests - r0, coalesced: s.coalesced - c0, callbacks: s.callbacks - k0, max: __uno.maxOutstanding }), 300);
  })`);
  report.check(`${label}.coalesced`, coalesce.requests === 1 && coalesce.coalesced === 4 && coalesce.callbacks === 1 && coalesce.max <= 1, JSON.stringify(coalesce));

  // Visible output: two screenshots at different states differ, both with correct probes.
  const shotA = await screenshot(ctx, browser, `${label}.a.png`);
  const stateA = await browser.evaluate('Module._uno_diag_state()');
  await step(browser, stateA + 7);
  await sleep(150);
  const shotB = await screenshot(ctx, browser, `${label}.b.png`);
  report.fact(`${label}.screenshots`, { a: { size: [shotA.width, shotA.height], marker: shotA.marker, corners: shotA.corners }, b: { marker: shotB.marker, corners: shotB.corners } });
  report.check(`${label}.visible_orientation`, shotA.ok && shotB.ok && shotA.width === backing[0], JSON.stringify(shotA.corners));
  report.check(`${label}.visible_motion`, Math.abs(shotA.marker - expectedMarker(stateA)) <= 1 && Math.abs(shotB.marker - expectedMarker(stateA + 7)) <= 1
    && shotA.rowSum !== shotB.rowSum, `marker ${shotA.marker} -> ${shotB.marker}`);

  // Zero and oversize sizes are rejected before allocation; presentation continues.
  const rejected = await browser.evaluate(`[Module._uno_resize(0, 720, ${dpr}), Module._uno_resize(1024, 720, NaN), Module._uno_resize(8192, 8192, 1)]`);
  report.check(`${label}.bad_sizes_rejected`, rejected.every((r) => r === -1), rejected.join(','));
  const still = await step(browser, stateA + 8);
  report.check(`${label}.presents_after_rejection`, still.backend === backend && still.probe.ok && still.probe.w === backing[0]);
  if (backend === RASTER) {
    // The 2D canvas holds exactly the readback (fresh heap view after any growth).
    const same = await browser.evaluate(`(async () => {
      const w = Module._uno_frame_width(), h = Module._uno_frame_height(), p = Module._uno_pixels_ptr();
      const a = Module.HEAPU8.slice(p, p + w * h * 4), b = unoHost.canvas.getContext('2d').getImageData(0, 0, w, h).data;
      const d = async (x) => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', x))).join(',');
      return (await d(a)) === (await d(b));
    })()`, 30_000);
    report.check(`${label}.canvas_equals_readback`, same);
  }
  const errors = unexpectedErrors(browser, [RESIZE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  report.check(`${label}.no_fallback`, !browser.errors().some((e) => SURFACE_DIAGNOSTIC.test(e ?? '')));
  await browser.evaluate('unoHost.teardown(), true');
}

async function runCadence(ctx, report) {
  for (const backend of [RASTER, WEBGL]) for (const dpr of [1, 2]) await cadenceCell(ctx, report, backend, dpr);
}

// Raster must present and change, the 2D canvas must be the one shown, and the input parent
// must be unchanged.
async function requireUsableRaster(browser, report, label, state) {
  const rec = await step(browser, state);
  const shown = await browser.evaluate(`({ raster: getComputedStyle(unoHost.canvas).visibility, gl: getComputedStyle(document.getElementById('uno-gl')).display,
    parent: unoHost.canvas.parentNode.id, glParent: document.getElementById('uno-gl').parentNode.id })`);
  report.check(`${label}.raster_presents_state`, rec.backend === RASTER && rec.probe.ok && Math.abs(rec.probe.marker - expectedMarker(state)) <= 1,
    `marker=${rec.probe.marker} state=${state}`);
  report.check(`${label}.raster_canvas_shown`, shown.raster === 'visible' && shown.gl === 'none' && shown.parent === 'uno-host' && shown.glParent === 'uno-host', JSON.stringify(shown));
  return rec;
}

async function runUnavailable(ctx, report) {
  const label = 'unavailable';
  const browser = await boot(ctx, report, { backend: 'webgl', fault: 'unavailable', label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  const info = await browser.evaluate('unoHost.surface.info()');
  const u = await browser.evaluate('({ getContext: __uno.getContext, acquired: __uno.acquired, events: unoHost.surface.events.map((e) => e.what) })');
  report.fact(label, { info, u });
  report.check(`${label}.requested_webgl_tried`, u.getContext >= 1 && u.acquired === 0, JSON.stringify(u));
  checkBackend(report, `${label}.backend`, RASTER, info);
  report.check(`${label}.event`, u.events.includes('webgl-unavailable'), u.events.join(','));
  await requireUsableRaster(browser, report, label, 11);
  await requireUsableRaster(browser, report, `${label}.again`, 12);
  // Expected failure: the forced-GL assertion rejects this raster run.
  let reason = '';
  try { requireBackend(WEBGL, info); } catch (e) { reason = e.message; }
  report.check('control.forced_gl_rejects_raster', reason === 'backend is raster, required webgl', reason || 'accepted raster');
  const diag = browser.errors().filter((e) => SURFACE_DIAGNOSTIC.test(e ?? ''));
  report.check(`${label}.diagnostic`, diag.length === 1 && /WebGL unavailable/.test(diag[0]), diag.join(' | '));
  const errors = unexpectedErrors(browser, [SURFACE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

// Post-acquisition failures: the context is acquired, then Ganesh setup or the context fails.
async function runAcquiredFailure(ctx, report, label, fault, reason) {
  const browser = await boot(ctx, report, { backend: 'webgl', fault, label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  // Ganesh setup, or the first frame on the acquired context, fails; either way raster presents.
  await browser.waitFor('Module._uno_surface_backend() === 1 && unoHost.surface.frames.some((f) => f.backend === 1)', 'raster after the acquired context failed');
  const info = await browser.evaluate('unoHost.surface.info()');
  const u = await browser.evaluate('({ acquired: __uno.acquired, stale: __uno.staleCalls, events: unoHost.surface.events.map((e) => e.what) })');
  report.fact(label, { info, u });
  report.check(`${label}.acquired_then_failed`, u.acquired === 1, JSON.stringify(u));
  checkBackend(report, `${label}.backend`, RASTER, info);
  await requireUsableRaster(browser, report, label, 21);
  await requireUsableRaster(browser, report, `${label}.again`, 22);
  const diag = browser.errors().filter((e) => SURFACE_DIAGNOSTIC.test(e ?? ''));
  report.check(`${label}.diagnostic`, diag.length >= 1 && reason.test(diag[0]), diag.join(' | '));
  const errors = unexpectedErrors(browser, [SURFACE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

async function loseOnce(ctx, browser, report, label, state, root) {
  const gen0 = await browser.evaluate('Module._uno_surface_generation()');
  const supported = await browser.evaluate(`(() => { const x = document.getElementById('uno-gl').getContext('webgl2').getExtension('WEBGL_lose_context'); window.__unoLose = x; return Boolean(x); })()`);
  report.check(`${label}.loss_extension`, supported);
  const presented = await browser.evaluate('unoHost.presented');
  await browser.evaluate('__unoLose.loseContext(), true');
  await browser.waitFor(`unoHost.surface.lost && Module._uno_surface_backend() === 1 && unoHost.presented > ${presented}`, `${label} raster after loss`);
  await sleep(100);
  const fallback = await browser.evaluate(`({ state: Module._uno_diag_state(), root: Module._uno_diag_root(), gen: Module._uno_surface_generation(), probe: ${READ_FRAME} })`);
  report.check(`${label}.fallback_preserves_state`, fallback.root === root && fallback.state === state && fallback.gen > gen0
    && fallback.probe.ok && Math.abs(fallback.probe.marker - expectedMarker(state)) <= 1, JSON.stringify({ ...fallback, probe: fallback.probe.marker }));
  await screenshot(ctx, browser, `${label}.fallback.png`);
  await requireUsableRaster(browser, report, `${label}.during_fallback`, state + 1);
  const stale = await browser.evaluate('({ n: __uno.staleCalls, names: __uno.staleNames })');
  report.check(`${label}.no_stale_gl_calls`, stale.n === 0, JSON.stringify(stale));
  // Control: one deliberate call on the lost context is counted (the detector is live).
  const control = await browser.evaluate(`(() => { const n0 = __uno.staleCalls; document.getElementById('uno-gl').getContext('webgl2').getError(); const n = __uno.staleCalls - n0; __uno.staleCalls = n0; __uno.staleNames.length = 0; return n; })()`);
  report.check(`${label}.control.stale_call_detected`, control === 1, `counted ${control}`);

  await browser.evaluate('__unoLose.restoreContext(), true');
  await browser.waitFor('!unoHost.surface.lost && Module._uno_surface_backend() === 2 && unoHost.surface.frames.at(-1).backend === 2', `${label} WebGL after restore`);
  const restored = await browser.evaluate(`({ state: Module._uno_diag_state(), root: Module._uno_diag_root(), gen: Module._uno_surface_generation(), probe: ${READ_FRAME}, info: unoHost.surface.info() })`);
  report.check(`${label}.restored_repaints_tree`, restored.root === root && restored.state === state + 1 && restored.gen > fallback.gen
    && restored.probe.ok && Math.abs(restored.probe.marker - expectedMarker(state + 1)) <= 1, `marker=${restored.probe.marker} gen=${restored.gen}`);
  checkBackend(report, `${label}.restored_backend`, WEBGL, restored.info);
  const after = await step(browser, state + 2);
  report.check(`${label}.changes_after_restore`, after.backend === WEBGL && after.probe.ok && Math.abs(after.probe.marker - expectedMarker(state + 2)) <= 1, `marker=${after.probe.marker}`);
  await screenshot(ctx, browser, `${label}.restored.png`);
  return state + 2;
}

async function runLoss(ctx, report) {
  const label = 'loss';
  const browser = await boot(ctx, report, { backend: 'webgl', label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  const info = await browser.evaluate('unoHost.surface.info()');
  report.fact(`${label}.info`, info);
  checkBackend(report, `${label}.backend`, WEBGL, info);
  const root = await browser.evaluate('Module._uno_diag_root()');
  report.check(`${label}.root`, root > 0);
  // A state change before the first loss.
  let state = 30;
  const pre = await step(browser, state);
  report.check(`${label}.pre_loss_state`, pre.backend === WEBGL && pre.probe.ok && Math.abs(pre.probe.marker - expectedMarker(state)) <= 1, `marker=${pre.probe.marker}`);
  await screenshot(ctx, browser, `${label}.pre-loss.png`);
  state = await loseOnce(ctx, browser, report, `${label}.cycle1`, state, root);
  state = await loseOnce(ctx, browser, report, `${label}.cycle2`, state, root);
  const u = await browser.evaluate('({ max: __uno.maxOutstanding, events: unoHost.surface.events.map((e) => e.what + "@" + e.generation) })');
  report.fact(`${label}.events`, u.events);
  report.check(`${label}.single_frame_stream`, u.max <= 1, `max outstanding ${u.max}`);
  report.check(`${label}.transitions`, u.events.filter((e) => e.startsWith('lost')).length === 2 && u.events.filter((e) => e.startsWith('restored')).length === 2, u.events.join(','));
  const diag = browser.errors().filter((e) => SURFACE_DIAGNOSTIC.test(e ?? ''));
  // One loss report per cycle: from the event, or from a rAF frame that met the lost context
  // before the event was dispatched (the failure-after-acquisition path presents raster too).
  report.check(`${label}.diagnostics`, diag.length === 2 && diag.every((d) => /context lost|WebGL frame failed: the WebGL context is lost/.test(d)), diag.join(' | '));
  const errors = unexpectedErrors(browser, [SURFACE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

async function runVisibility(ctx, report) {
  const label = 'visibility';
  const browser = await boot(ctx, report, { backend: 'webgl', label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  checkBackend(report, `${label}.backend`, WEBGL, await browser.evaluate('unoHost.surface.info()'));
  await step(browser, 7);
  // Page visibility is driven through the real event with document.hidden overridden.
  await browser.evaluate(`(() => {
    window.__unoHidden = false; window.__unoSlot = [];
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => window.__unoHidden });
    const slot = unoHost.onVisibility; unoHost.onVisibility = (v) => { __unoSlot.push(v); slot(v); };
  })(), true`);
  await browser.evaluate('unoHost.requestFrame(), true');
  const hidden = await browser.evaluate(`(() => {
    __unoHidden = true; document.dispatchEvent(new Event('visibilitychange'));
    const r0 = unoHost.surface.requests; unoHost.requestFrame();
    return { raf: unoHost.surface.raf, outstanding: __uno.outstanding.size, refused: unoHost.surface.requests === r0, slot: __unoSlot.slice() };
  })()`);
  report.check(`${label}.hidden_cancels_raf`, hidden.raf === 0 && hidden.outstanding === 0 && hidden.refused && hidden.slot.join() === 'false', JSON.stringify(hidden));
  const presented = await browser.evaluate('unoHost.presented');
  await browser.evaluate('__unoHidden = false, document.dispatchEvent(new Event("visibilitychange")), true');
  await browser.waitFor(`unoHost.presented > ${presented}`, 'frame after resume');
  const shown = await browser.evaluate(`({ slot: __unoSlot.slice(), backend: Module._uno_surface_backend(), probe: ${READ_FRAME} })`);
  report.check(`${label}.shown_reaches_slot_and_repaints`, shown.slot.join() === 'false,true' && shown.backend === WEBGL && shown.probe.ok
    && Math.abs(shown.probe.marker - expectedMarker(7)) <= 1, JSON.stringify({ slot: shown.slot, marker: shown.probe.marker }));
  const script = readFileSync(join(ctx.pkg.dir, 'surface.js'), 'utf8');
  report.check(`${label}.surface_adds_no_timer`, !/\bset(Timeout|Interval)\s*\(/.test(script));
  const errors = unexpectedErrors(browser);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

async function runRestoreFailure(ctx, report) {
  const label = 'restore-failure';
  const browser = await boot(ctx, report, { backend: 'webgl', label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  checkBackend(report, `${label}.backend`, WEBGL, await browser.evaluate('unoHost.surface.info()'));
  const root = await browser.evaluate('Module._uno_diag_root()');
  await step(browser, 40);
  await browser.evaluate(`(() => { window.__unoLose = document.getElementById('uno-gl').getContext('webgl2').getExtension('WEBGL_lose_context'); __unoLose.loseContext(); })(), true`);
  await browser.waitFor('unoHost.surface.lost && Module._uno_surface_backend() === 1', 'raster after loss');
  await browser.evaluate('__uno.failGetContext = true, __unoLose.restoreContext(), true');
  await browser.waitFor('unoHost.surface.events.some((e) => e.what === "restore-failed")', 'failed restoration');
  const u = await browser.evaluate('({ root: Module._uno_diag_root(), state: Module._uno_diag_state(), backend: Module._uno_surface_backend() })');
  report.check(`${label}.raster_kept`, u.backend === RASTER && u.root === root && u.state === 40, JSON.stringify(u));
  await requireUsableRaster(browser, report, label, 41);
  const diag = browser.errors().filter((e) => SURFACE_DIAGNOSTIC.test(e ?? ''));
  report.check(`${label}.diagnostic`, diag.some((d) => /WebGL unavailable/.test(d)), diag.join(' | '));
  const errors = unexpectedErrors(browser, [SURFACE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

// F3 (10-05 post-checkpoint): the live window tracks the browser viewport. The page's surface
// script must call _uno_resize itself (the test only changes the emulated viewport), the module's
// frame and the 2D canvas backing store must follow, and a fresh frame must present at the new
// size. Restoring the viewport restores the fixed window and the scene keeps rendering.
async function runResize(ctx, report) {
  const label = 'resize';
  const browser = await boot(ctx, report, { backend: 'raster', dpr: 1, label });
  await browser.evaluate('Module._uno_surface_capture(1), true');
  const initial = await browser.evaluate(`({ w: Module._uno_frame_width(), h: Module._uno_frame_height(),
    len: Module._uno_pixels_len(), presented: unoHost.presented, events: unoHost.surface.events.map((e) => e.what) })`);
  report.check(`${label}.initial_window`, initial.w === 1024 && initial.h === 720 && initial.len === 1024 * 720 * 4,
    JSON.stringify(initial));
  report.check(`${label}.no_spurious_resize`, !initial.events.includes('resize'), initial.events.join(','));

  // Shrink the viewport: the page must resize the module's window and the canvas backing store.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 900, height: 640, deviceScaleFactor: 1, mobile: false });
  let followed = true;
  try {
    await browser.waitFor('Module._uno_frame_width() === 900 && Module._uno_frame_height() === 640', 'viewport resize reflected', 10_000);
  } catch { followed = false; }
  const shrunk = await browser.evaluate(`({ w: Module._uno_frame_width(), h: Module._uno_frame_height(),
    len: Module._uno_pixels_len(), cw: unoHost.canvas.width, ch: unoHost.canvas.height,
    presented: unoHost.presented, events: unoHost.surface.events.map((e) => e.what) })`);
  report.check(`${label}.viewport_follows`, followed && shrunk.w === 900 && shrunk.h === 640, JSON.stringify(shrunk));
  report.check(`${label}.backing_store_follows`, followed && shrunk.cw === 900 && shrunk.ch === 640, `${shrunk.cw}x${shrunk.ch}`);
  report.check(`${label}.resize_recorded`, followed && shrunk.events.includes('resize'), shrunk.events.join(','));
  report.check(`${label}.frame_presented`, followed && shrunk.presented > initial.presented && shrunk.len === 900 * 640 * 4,
    `presented ${initial.presented} -> ${shrunk.presented}`);

  // A DPR change on an unchanged viewport: under CDP emulation neither the resolution media
  // query nor the size observer fires, so the page also re-checks the DPR on every frame it
  // presents. One requested frame is enough for the page to notice and resize the backing store.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 900, height: 640, deviceScaleFactor: 2, mobile: false });
  await browser.evaluate('unoHost.requestFrame(), true');
  let scaled = true;
  try {
    await browser.waitFor('Module._uno_frame_width() === 1800 && Module._uno_frame_height() === 1280', 'DPR resize reflected', 10_000);
  } catch { scaled = false; }
  const dpr = await browser.evaluate(`({ w: Module._uno_frame_width(), h: Module._uno_frame_height(), dpr: window.devicePixelRatio || 1,
    cw: unoHost.canvas.width, ch: unoHost.canvas.height, len: Module._uno_pixels_len() })`);
  report.check(`${label}.dpr_follows`, scaled && dpr.dpr === 2 && dpr.w === 1800 && dpr.h === 1280, JSON.stringify(dpr));
  report.check(`${label}.dpr_backing_store_follows`, scaled && dpr.cw === 1800 && dpr.ch === 1280 && dpr.len === 1800 * 1280 * 4,
    `${dpr.cw}x${dpr.ch}`);

  // Back to the fixed window at DPR 1: the frame restores and the scene still renders.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor: 1, mobile: false });
  await browser.waitFor('Module._uno_frame_width() === 1024 && Module._uno_frame_height() === 720', 'viewport restored', 10_000);
  const state = await browser.evaluate('Module._uno_diag_state()');
  const rec = await step(browser, state + 1);
  report.check(`${label}.scene_renders_after_restore`, rec.backend === RASTER && rec.probe.ok
    && Math.abs(rec.probe.marker - expectedMarker(state + 1)) <= 1, `marker=${rec.probe.marker}`);
  const errors = unexpectedErrors(browser, [RESIZE_DIAGNOSTIC]);
  report.check(`${label}.no_unexpected_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
}

export async function run(ctx) {
  const { report } = ctx;
  const cases = ctx.case ? [ctx.case] : CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown surface case ${c}; expected ${CASES.join(', ')}`);
  ctx.pkg = await diagnosticPackage(ctx, report);
  report.fact('build_id', ctx.pkg.manifest.build_id);
  report.fact('revision', ctx.pkg.manifest.revision);
  const runners = {
    cadence: runCadence,
    unavailable: runUnavailable,
    ganesh: (c, r) => runAcquiredFailure(c, r, 'ganesh', 'bad-glsl', /Ganesh setup failed/),
    'acquire-lost': (c, r) => runAcquiredFailure(c, r, 'acquire-lost', 'lose-on-acquire', /lost/),
    loss: runLoss,
    'restore-failure': runRestoreFailure,
    visibility: runVisibility,
    resize: runResize,
  };
  for (const c of cases) {
    // Each case starts from a clean resource list; earlier browsers are already disposed.
    await runners[c](ctx, report);
    while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
  }
}
