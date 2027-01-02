// catalog (10-05): the production Fluent catalog in the browser.
//
//   node tools/wasm/test.mjs catalog [--case NAME] --timeout-ms N
//
// Cases (all but `ci` by default):
//   live      The public Release package and the matching Diagnostic package (`--scene shell`) on
//             raster and WebGL2. Real CDP clicks visit every registered page (ten families and
//             Settings), change the theme (light, dark, high contrast) and text scale (100/150/200 %),
//             edit a TextBox, select a page, hide the tab while the selection animates, force a
//             WebGL context loss and restore, then edit and navigate again. RangeProgress must keep
//             animating and Buttons, visited after every page, must not draw at all. The Release run proves
//             visible changes only (no test hooks exist there); the Diagnostic run confirms page
//             registry and shell::current_page identities, selection and focus after every
//             transition, and that a page with platform prefixes shows its `wasm:` part and not its
//             `desktop:` part. A blank or disconnected shell, or a public build exposing diagnostic
//             exports, fails.
//   artifacts Offline (no builds, browsers or downloads): the real Windows-reference transfer
//             validator accepts a valid miniature inventory and rejects, each on its own copy, a
//             changed run id, SHA, PNG digest, sidecar and mask, a duplicate stem, an unsafe path, a
//             missing stem, a changed policy and a wholly masked original, for the precise reason.
//   pairs     Runs the Windows oracle gate (10-VALIDATION sequence) unless a transferred set is
//             given (UNO_WINDOWS_REFERENCES + UNO_WINDOWS_RUN_ID), stages the fresh Windows catalog
//             candidates with their frozen sidecars in target/browser/desktop, validates them, then
//             renders every frozen case in a fresh Diagnostic module (`--case <stem>`) on raster once
//             and WebGL2 three times and compares each lossless readback with
//             `cargo xtask image-diff --policy` (software / GL policies, unchanged). Negative
//             controls run first: removed sidecar, changed mask and stale SHA on copies of the real
//             set, and an XOR-0x80 copy of a reference under each policy, which must exit 1 with
//             differing == compared > 0.
//   reports   Offline: the CI engine-report verifier accepts a complete synthetic Chromium,
//             Firefox and WebKit matrix and rejects each missing engine, a missing backend, a stale
//             Windows run and a silently skipped backend.
//   ci        The Ubuntu browser job: link, surface, pump, input-fonts and catalog live/pairs on
//             Chromium (Node/CDP) against the transferred same-run Windows references, then Firefox
//             and WebKit through the CI-only Playwright driver; a missing engine report is injected
//             first and must be rejected. Never runs without the transferred inputs.
//
// Diagnostic arguments reach the module through a document-start script that appends them to
// `Module.arguments`; Release builds accept only `--scale` and never read them.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cpus } from 'node:os';
import { crc32, deflateSync } from 'node:zlib';

import {
  STRICT_POLICIES, boundedCheck, browserPolicy, browserSidecar, maskToRgba, policyNumber, referenceBinding,
  refDir, residual, rgbaToMask, validateBrowserRefs,
} from './browser-refs.mjs';
import * as browserRefs from './browser-refs.mjs';

const CASES = ['live', 'artifacts', 'pairs', 'reports', 'ci', 'references'];
// Without --case: everything except the recursive CI aggregation and the reference regeneration;
// offline cases first.
const DEFAULT_CASES = ['artifacts', 'reports', 'live', 'pairs'];
const NEEDS_PACKAGES = ['live', 'pairs', 'references'];
const BACKENDS = { raster: 1, webgl: 2 };
const WAIT_MS = 15_000;
const NAV_MS = 60_000;
// apps/catalog/src/pages.rs FAMILIES, then Settings (shell target ids 0..10).
const PAGES = ['Buttons', 'Toggles', 'RangeProgress', 'TextInput', 'Lists', 'Dropdowns', 'FlyoutsDialogs',
  'CommandsLayout', 'NavigationView', 'TabView', 'Settings'];
// Settings radio buttons (target ids 11..16) and the TextInput page's empty TextBox (17).
const CHOICE = { light: 11, dark: 12, highcontrast: 13, ts100: 14, ts150: 15, ts200: 16 };
const TEXT_EMPTY = 17;
// uno_shell_settings: theme * 10 + text-scale index.
const SETTINGS = { light: 0, dark: 10, highcontrast: 20 };
// Pixels that must change for a step to count as a visible change: a page or theme change, and a
// focus or typing change (a blinking caret alone is about 20 px).
const MIN_CHANGED = 1500;
const MIN_SMALL = 100;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (b) => createHash('sha256').update(b).digest('hex');

// Appends `args` to the page's `Module.arguments` before the glue reads them.
export function argumentsScript(args) {
  return `(() => { let m; Object.defineProperty(window, 'Module', { configurable: true, get() { return m; },
    set(v) { if (v && Array.isArray(v.arguments) && !v.__unoArgs) { v.arguments = v.arguments.concat(${JSON.stringify(args)}); v.__unoArgs = true; } m = v; } }); })()`;
}

async function open(ctx, report, pkg, { backend, args = [], label, dpr = 1 }) {
  const { server, port } = await ctx.serve(pkg.dir, pkg.manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  if (dpr !== 1) await browser.send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 800, deviceScaleFactor: dpr, mobile: false });
  if (args.length) await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: argumentsScript(args) });
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', `${label} first frame`, NAV_MS);
  const build = browser.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check(`${label}.build_identity`, build === `UNO_BUILD ${pkg.manifest.build_id}`, build ?? 'no UNO_BUILD line');
  // F3 (10-05): the live window follows the viewport, so expect the module's frame to match the
  // page's viewport at the current DPR (the runner keeps the 1100x800 default for live runs).
  const state = await browser.evaluate('({ backend: Module._uno_surface_backend(), w: Module._uno_frame_width(), h: Module._uno_frame_height(), vw: window.innerWidth, vh: window.innerHeight, dpr: window.devicePixelRatio || 1 })');
  report.check(`${label}.backend`, state.backend === BACKENDS[backend]
    && state.w === Math.round(state.vw * state.dpr) && state.h === Math.round(state.vh * state.dpr), JSON.stringify(state));
  browser.port = port;
  return browser;
}

// The visible page (the host region), decoded.
async function screenshot(ctx, browser) {
  const shot = await browser.send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1024, height: 720, scale: 1 } }, 30_000);
  const bytes = Buffer.from(shot.data, 'base64');
  return { bytes, hash: sha(bytes), ...ctx.decodePng(bytes) };
}

function changedPixels(a, b) {
  if (a.width !== b.width || a.height !== b.height) return -1;
  let n = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    if (Math.abs(a.pixels[i] - b.pixels[i]) > 8 || Math.abs(a.pixels[i + 1] - b.pixels[i + 1]) > 8 || Math.abs(a.pixels[i + 2] - b.pixels[i + 2]) > 8) n++;
  }
  return n;
}

function colors(img) {
  const set = new Set();
  for (let i = 0; i < img.pixels.length && set.size < 64; i += 4) set.add(img.pixels[i] << 16 | img.pixels[i + 1] << 8 | img.pixels[i + 2]);
  return set.size;
}

// Waits until the module presented a frame after `presented` and no frame is outstanding, then
// lets transitions finish (frames continue while a storyboard runs).
async function quiet(browser, presented) {
  await browser.waitFor(`unoHost.presented > ${presented}`, 'next paint');
  const end = Date.now() + 4000;
  let last = -1;
  while (Date.now() < end) {
    await sleep(150);
    const now = await browser.evaluate('unoHost.presented');
    if (now === last && (await browser.evaluate('!unoHost.frameRequested'))) break;
    last = now;
  }
}

// Frames presented and animation-frame callbacks run over two seconds without input.
async function framesInTwoSeconds(browser) {
  const read = () => browser.evaluate('({ presented: unoHost.presented, callbacks: unoHost.surface.callbacks })');
  const start = await read();
  await sleep(2000);
  const end = await read();
  return { presented: end.presented - start.presented, callbacks: end.callbacks - start.callbacks };
}

async function click(browser, at) {
  const p = { x: at.x, y: at.y, button: 'none' };
  await browser.send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...p });
  await browser.send('Input.dispatchMouseEvent', { type: 'mousePressed', ...p, button: 'left', buttons: 1, clickCount: 1 });
  await browser.send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...p, button: 'left', buttons: 0, clickCount: 1 });
}

// Diagnostic identity, read through the shell exports (never from the request).
const SHELL = `({ page: Module._uno_shell_page(), selected: Module._uno_shell_selected(), settings: Module._uno_shell_settings(),
  focus: Module._uno_shell_focus(), text: Module._uno_shell_text_len(), presented: unoHost.presented, backend: Module._uno_surface_backend() })`;

// The ordered live steps. `target` is a shell target id; `expect` is checked against SHELL in the
// Diagnostic run. Every step must also change the visible page in both runs.
function steps() {
  const list = [];
  for (let i = 1; i < PAGES.length; i++) list.push({ name: `visit.${PAGES[i]}`, target: i, expect: { page: i, selected: i } });
  for (const [name, settings] of [['dark', SETTINGS.dark], ['highcontrast', SETTINGS.highcontrast], ['light', SETTINGS.light]]) {
    list.push({ name: `theme.${name}`, target: CHOICE[name], expect: { page: 10, settings } });
  }
  for (const [name, index] of [['ts150', 1], ['ts200', 2], ['ts100', 0]]) {
    list.push({ name: `text.${name}`, target: CHOICE[name], expect: { page: 10, settings: SETTINGS.light + index } });
  }
  list.push({ name: 'visit.Buttons', target: 0, expect: { page: 0, selected: 0 } });
  list.push({ name: 'edit.navigate', target: 3, expect: { page: 3, selected: 3 } });
  list.push({ name: 'edit.focus', target: TEXT_EMPTY, expect: { page: 3 }, small: true });
  list.push({ name: 'edit.type', insert: 'Uno', expect: { page: 3, text: 3 }, small: true });
  list.push({ name: 'select.Lists', target: 4, expect: { page: 4, selected: 4 }, recover: true });
  list.push({ name: 'after.navigate', target: 3, expect: { page: 3, selected: 3 } });
  list.push({ name: 'after.focus', target: TEXT_EMPTY, expect: { page: 3 }, small: true });
  list.push({ name: 'after.type', insert: 'ab', expect: { page: 3, text: 2 }, small: true });
  list.push({ name: 'after.Buttons', target: 0, expect: { page: 0, selected: 0 } });
  return list;
}

// Hides the tab during the selection animation, returns, and (WebGL) forces a context loss and
// restoration. Selection, page and focus must survive each transition and input must still work.
async function recover(ctx, report, browser, label, backend, diag) {
  const before = diag ? await browser.evaluate(SHELL) : null;
  const other = await browser.send('Target.createTarget', { url: 'about:blank' });
  await browser.waitFor('document.visibilityState === "hidden"', 'hidden by a second tab');
  await sleep(400);
  const presented = await browser.evaluate('unoHost.presented');
  await browser.send('Page.bringToFront');
  await browser.waitFor('document.visibilityState === "visible"', 'visible again');
  await quiet(browser, presented);
  await browser.send('Target.closeTarget', { targetId: other.targetId });
  const shotTab = await screenshot(ctx, browser);
  report.check(`${label}.tab.nonblank`, colors(shotTab) >= 8, `colors=${colors(shotTab)}`);
  if (diag) {
    const after = await browser.evaluate(SHELL);
    report.check(`${label}.tab.selection_kept`, after.page === before.page && after.selected === before.selected && after.focus === before.focus,
      `${JSON.stringify(before)} -> ${JSON.stringify(after)}`);
  }
  if (backend !== 'webgl') return;
  const lostAt = await browser.evaluate('unoHost.presented');
  await browser.evaluate(`(() => { window.__unoLose = document.getElementById('uno-gl').getContext('webgl2').getExtension('WEBGL_lose_context'); __unoLose.loseContext(); return true; })()`);
  await browser.waitFor('Module._uno_surface_backend() === 1', 'raster after loss');
  await quiet(browser, lostAt);
  const shotLost = await screenshot(ctx, browser);
  report.check(`${label}.gl.lost_presents_raster`, colors(shotLost) >= 8, `colors=${colors(shotLost)}`);
  const restoredAt = await browser.evaluate('unoHost.presented');
  await browser.evaluate('__unoLose.restoreContext(), true');
  await browser.waitFor('Module._uno_surface_backend() === 2', 'WebGL after restoration');
  await quiet(browser, restoredAt);
  const shotRestored = await screenshot(ctx, browser);
  report.check(`${label}.gl.restored_nonblank`, colors(shotRestored) >= 8 && changedPixels(shotLost, shotRestored) < MIN_CHANGED,
    `colors=${colors(shotRestored)} changed_vs_raster=${changedPixels(shotLost, shotRestored)}`);
  if (diag) {
    const after = await browser.evaluate(SHELL);
    report.check(`${label}.gl.selection_kept`, after.page === before.page && after.selected === before.selected && after.focus === before.focus && after.backend === 2,
      `${JSON.stringify(before)} -> ${JSON.stringify(after)}`);
  }
}

// One live run. The Diagnostic run records each target's point (window DIPs = CSS px at DPR 1)
// before the click; the Release run replays the same points, so both drive the same layout.
async function liveRun(ctx, report, pkg, backend, diag, points) {
  const label = `live.${diag ? 'diagnostic' : 'release'}.${backend}`;
  const browser = await open(ctx, report, pkg, { backend, label, args: diag ? ['--scene', 'shell'] : [] });
  report.fact('browser', browser.version.Browser);
  const exportsSeen = await browser.evaluate('Object.keys(Module).filter((k) => /^_uno_(diag|probe|shell|case)/.test(k) || k === "_uno_diagnostic_build")');
  if (diag) report.check(`${label}.shell_exports`, exportsSeen.includes('_uno_shell_page'), exportsSeen.join(','));
  else report.check(`${label}.no_test_exports`, exportsSeen.length === 0, exportsSeen.join(','));
  if (diag && backend === 'raster') {
    // 1: the loader has the `wasm:` part, 4: the compiled page has it. 2 and 8 would be `desktop:` parts.
    const parts = await browser.evaluate('Module._uno_diag_platform()');
    report.check(`${label}.platform_parts`, parts === 5, `parts=${parts}`);
  }
  await quiet(browser, 0);
  let shot = await screenshot(ctx, browser);
  report.check(`${label}.start.nonblank`, colors(shot) >= 16, `colors=${colors(shot)}`);
  if (diag) {
    const s = await browser.evaluate(SHELL);
    report.check(`${label}.start.buttons`, s.page === 0 && s.selected === 0 && s.settings === SETTINGS.light, JSON.stringify(s));
  }
  const visited = new Set([0]);
  const frames = [{ step: 'start', hash: shot.hash }];
  for (const step of steps()) {
    const presented = await browser.evaluate('unoHost.presented');
    if (step.target !== undefined) {
      let at;
      if (diag) {
        // F3 (10-05): the live window fills the viewport (1100x800 here), so the shell's targets
        // can sit outside the old fixed 1024x720 window; bound them by the page viewport.
        at = await browser.evaluate(`({ x: Module._uno_shell_point(${step.target}, 0), y: Module._uno_shell_point(${step.target}, 1), vw: window.innerWidth, vh: window.innerHeight })`);
        report.check(`${label}.${step.name}.target`, at.x >= 0 && at.y >= 0 && at.x < at.vw && at.y < at.vh, JSON.stringify(at));
        points.set(step.name, at);
      } else {
        at = points.get(step.name);
        if (!at) throw new Error(`no recorded point for ${step.name}`);
      }
      await click(browser, at);
    } else {
      await browser.send('Input.insertText', { text: step.insert });
    }
    await quiet(browser, presented);
    const next = await screenshot(ctx, browser);
    const changed = changedPixels(shot, next);
    report.check(`${label}.${step.name}.visible`, changed >= (step.small ? MIN_SMALL : MIN_CHANGED), `changed=${changed}`);
    report.check(`${label}.${step.name}.nonblank`, colors(next) >= 8, `colors=${colors(next)}`);
    frames.push({ step: step.name, hash: next.hash, changed });
    if (step.name === 'visit.RangeProgress') {
      const n = await framesInTwoSeconds(browser);
      report.check(`${label}.${step.name}.animates`, n.presented > 10, JSON.stringify(n));
    } else if (step.name === 'visit.Buttons') {
      // Every page was visited: nothing a page left behind may keep the host drawing.
      const n = await framesInTwoSeconds(browser);
      report.check(`${label}.${step.name}.idle`, n.presented === 0 && n.callbacks === 0, JSON.stringify(n));
    }
    if (diag) {
      const s = await browser.evaluate(SHELL);
      const bad = Object.entries(step.expect).filter(([k, v]) => s[k] !== v);
      report.check(`${label}.${step.name}.identity`, bad.length === 0, JSON.stringify(s));
      if (s.page >= 0) visited.add(s.page);
    } else if (step.expect.page !== undefined) visited.add(step.expect.page);
    shot = next;
    if (step.recover) await recover(ctx, report, browser, label, backend, diag);
  }
  report.check(`${label}.all_pages_visited`, visited.size === PAGES.length, [...visited].sort((a, b) => a - b).join(','));
  const errors = browser.errors().filter((e) => !/WebGL context lost|the WebGL context is lost/.test(e ?? ''));
  report.check(`${label}.no_console_errors`, errors.length === 0, errors.join(' | '));
  writeFileSync(join(ctx.evidence, `${label}.png`), shot.bytes);
  // What the module says it draws with after the whole run, not what the run asked for.
  const code = await browser.evaluate('Module._uno_surface_backend()');
  const actual = Object.keys(BACKENDS).find((k) => BACKENDS[k] === code) ?? `unknown:${code}`;
  await browser.evaluate('unoHost.teardown(), true');
  return { label, backend, actual_backend: actual, frames, visited: [...visited] };
}

async function caseLive(ctx, report) {
  const { Release: release, Diagnostic: diagnostic } = ctx.packages;
  report.check('live.packages_same_source', release.manifest.source_digest === diagnostic.manifest.source_digest
    && release.manifest.revision === diagnostic.manifest.revision, `${release.manifest.build_id} / ${diagnostic.manifest.build_id}`);
  const runs = [];
  const recorded = {};
  for (const backend of Object.keys(BACKENDS)) {
    const points = new Map();
    runs.push(await liveRun(ctx, report, diagnostic, backend, true, points));
    runs.push(await liveRun(ctx, report, release, backend, false, points));
    recorded[backend] = Object.fromEntries(points);
  }
  // The Playwright engines (CI) replay these points on the same Release revision.
  writeFileSync(join(ctx.evidence, 'live-points.json'), JSON.stringify({ revision: release.manifest.revision, build: release.manifest.build_id,
    steps: steps().map((st) => ({ name: st.name, insert: st.insert ?? null, small: Boolean(st.small), recover: Boolean(st.recover), page: st.expect.page ?? null })),
    points: recorded }, null, 2));
  report.fact('live', { revision: release.manifest.revision, release: release.manifest.build_id, diagnostic: diagnostic.manifest.build_id, runs });
}

// ---------------------------------------------------------------------------------------------
// PNG encoding (lossless straight RGBA8)
// ---------------------------------------------------------------------------------------------

export function encodePng(width, height, rgba) {
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) Buffer.from(rgba.buffer, rgba.byteOffset + y * stride, stride).copy(raw, y * (stride + 1) + 1);
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
    const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
    const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body) >>> 0);
    return Buffer.concat([len, body, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

// ---------------------------------------------------------------------------------------------
// Windows reference transfer (T-10-13)
// ---------------------------------------------------------------------------------------------

const STEM = /^catalog-[a-z0-9]+(-[a-z0-9]+)+$/;
const MANIFEST = 'windows-manifest.json';

const readJson = (path) => JSON.parse(readFileSync(path, 'utf8').replace(/^\uFEFF/, ''));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// The frozen inventory: every tests/golden/catalog-*.json sidecar (the Phase 8 stems), its digest
// and its exclusions. Exclusions come from these originals only.
export function frozenInventory(goldenDir) {
  const frozen = new Map();
  for (const name of readdirSync(goldenDir).filter((n) => /^catalog-.*\.json$/.test(n)).sort()) {
    const bytes = readFileSync(join(goldenDir, name));
    const stem = name.slice(0, -5);
    if (!existsSync(join(goldenDir, `${stem}.png`))) throw new Error(`FROZEN_PNG_MISSING ${stem}`);
    frozen.set(stem, { sidecar_sha256: sha(bytes), exclude: JSON.parse(bytes.toString('utf8')).exclude ?? null });
  }
  return frozen;
}

// The binding a transfer must match: run, commit, source, policies and the committed fonts.
export function expectedBinding(repo, runId, revision, sourceDigest) {
  const assets = readFileSync(join(repo, 'crates/uno-host-wasm/src/assets.rs'), 'utf8');
  const fonts = [...assets.matchAll(/sha256: "([0-9a-f]{64})"/g)].map((m) => m[1]).sort();
  return {
    run_id: runId, sha: revision, source_digest: sourceDigest, fonts,
    policies: { software: sha(readFileSync(join(repo, 'image-diff-policy.toml'))), gl: sha(readFileSync(join(repo, 'image-diff-policy-gl.toml'))) },
  };
}

// Validates a staged or transferred Windows reference directory against the expected binding and
// the frozen inventory. Returns the validated entries or throws with one precise reason.
export function validateTransfer(dir, binding, frozen, { width = 1024, height = 720 } = {}) {
  const path = join(dir, MANIFEST);
  if (!existsSync(path)) throw new Error('TRANSFER_MANIFEST_MISSING');
  const m = readJson(path);
  if (m.schema !== 1) throw new Error(`TRANSFER_SCHEMA ${m.schema}`);
  if (m.run_id !== binding.run_id) throw new Error(`TRANSFER_RUN_ID ${m.run_id} != ${binding.run_id}`);
  if (m.sha !== binding.sha) throw new Error(`TRANSFER_SHA ${m.sha} != ${binding.sha}`);
  if (m.source_digest !== binding.source_digest) throw new Error('TRANSFER_SOURCE_DIGEST');
  if (!same(m.policies, binding.policies)) throw new Error('TRANSFER_POLICY');
  if (!same(m.fonts, binding.fonts)) throw new Error('TRANSFER_FONTS');
  if (!Array.isArray(m.entries)) throw new Error('TRANSFER_ENTRIES');
  const seen = new Set();
  for (const e of m.entries) {
    if (typeof e.stem !== 'string' || !STEM.test(e.stem) || e.png !== `${e.stem}.png` || e.sidecar !== `${e.stem}.json`) {
      throw new Error(`TRANSFER_UNSAFE_PATH ${JSON.stringify([e.stem, e.png, e.sidecar])}`);
    }
    if (seen.has(e.stem)) throw new Error(`TRANSFER_DUPLICATE ${e.stem}`);
    seen.add(e.stem);
  }
  for (const stem of frozen.keys()) if (!seen.has(stem)) throw new Error(`TRANSFER_MISSING ${stem}`);
  for (const stem of seen) if (!frozen.has(stem)) throw new Error(`TRANSFER_EXTRA ${stem}`);
  const listed = new Set([MANIFEST, ...m.entries.flatMap((e) => [e.png, e.sidecar])]);
  for (const name of readdirSync(dir)) if (!listed.has(name)) throw new Error(`TRANSFER_UNLISTED ${name}`);
  for (const e of m.entries) {
    const f = frozen.get(e.stem);
    if (!existsSync(join(dir, e.png))) throw new Error(`TRANSFER_PNG_MISSING ${e.stem}`);
    const png = readFileSync(join(dir, e.png));
    if (sha(png) !== e.png_sha256) throw new Error(`TRANSFER_DIGEST ${e.stem}`);
    if (!existsSync(join(dir, e.sidecar))) throw new Error(`TRANSFER_SIDECAR_MISSING ${e.stem}`);
    const sidecar = readFileSync(join(dir, e.sidecar));
    if (sha(sidecar) !== e.sidecar_sha256) throw new Error(`TRANSFER_SIDECAR ${e.stem}`);
    const exclude = JSON.parse(sidecar.toString('utf8')).exclude ?? null;
    if (!same(exclude, f.exclude) || !same(e.exclude, f.exclude)) throw new Error(`TRANSFER_MASK ${e.stem}`);
    if (e.sidecar_sha256 !== f.sidecar_sha256) throw new Error(`TRANSFER_SIDECAR_STALE ${e.stem}`);
    const img = pngSize(png);
    if (img.width !== width || img.height !== height) throw new Error(`TRANSFER_SIZE ${e.stem} ${img.width}x${img.height}`);
    if (whollyMasked(exclude, width, height)) throw new Error(`TRANSFER_WHOLLY_MASKED ${e.stem}`);
  }
  return m;
}

// The IHDR size of a PNG; anything else is refused.
function pngSize(png) {
  if (png.length < 24 || png.readUInt32BE(0) !== 0x89504e47 || png.toString('latin1', 12, 16) !== 'IHDR') throw new Error('TRANSFER_NOT_PNG');
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20) };
}

function whollyMasked(exclude, width, height) {
  return (exclude ?? []).some((x) => x.rect && x.rect[0] <= 0 && x.rect[1] <= 0 && x.rect[2] >= width && x.rect[3] >= height);
}

function inMask(exclude, x, y) {
  return (exclude ?? []).some((e) => x >= e.rect[0] && y >= e.rect[1] && x < e.rect[2] && y < e.rect[3]);
}

// Stages fresh Windows candidates with copies of their frozen sidecars and the binding manifest.
export function stageWindows(outDir, binding, frozen, candidatesDir, goldenDir, notBefore) {
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });
  const entries = [];
  for (const stem of frozen.keys()) {
    const candidate = join(candidatesDir, `${stem}.png`);
    if (!existsSync(candidate)) throw new Error(`STAGE_CANDIDATE_MISSING ${stem}`);
    if (statSync(candidate).mtimeMs < notBefore) throw new Error(`STAGE_CANDIDATE_STALE ${stem}`);
    copyFileSync(candidate, join(outDir, `${stem}.png`));
    copyFileSync(join(goldenDir, `${stem}.json`), join(outDir, `${stem}.json`));
    const sidecar = readFileSync(join(outDir, `${stem}.json`));
    entries.push({ stem, png: `${stem}.png`, png_sha256: sha(readFileSync(join(outDir, `${stem}.png`))), sidecar: `${stem}.json`,
      sidecar_sha256: sha(sidecar), exclude: JSON.parse(sidecar.toString('utf8')).exclude ?? null });
  }
  writeFileSync(join(outDir, MANIFEST), JSON.stringify({ schema: 1, ...binding, os: process.platform, entries }, null, 2));
}

// The Windows CI job (after its oracle gate): stages the fresh catalog candidates with their frozen
// sidecars for this workflow run and validates the result with the same validator the browser job
// uses. `notBefore` is the oracle start (ms since the epoch), so stale candidates are refused.
export function stageTransfer(repo, outDir, runId, notBefore) {
  const run = (cmd, args) => {
    const r = spawnSync(cmd, args, { cwd: repo, encoding: 'utf8' });
    if (r.status !== 0) throw new Error(`${cmd} ${args.join(' ')} exited ${r.status}: ${r.stderr}`);
    return r.stdout.trim();
  };
  const revision = run('git', ['rev-parse', 'HEAD']);
  const digest = run('pwsh', ['-NoProfile', '-File', join(repo, 'tools/wasm/build.ps1'), '-Mode', 'Digest']).split(/\r?\n/).pop();
  const frozen = frozenInventory(join(repo, 'tests/golden'));
  const binding = expectedBinding(repo, runId, revision, digest);
  stageWindows(outDir, binding, frozen, join(repo, 'target/golden-candidates'), join(repo, 'tests/golden'), notBefore);
  const m = validateTransfer(outDir, binding, frozen);
  console.log(`WINDOWS_REFERENCES_OK run=${runId} sha=${revision} entries=${m.entries.length}`);
  return m;
}

// ---------------------------------------------------------------------------------------------
// artifacts: the real transfer validator against a miniature inventory (offline)
// ---------------------------------------------------------------------------------------------

function miniature(root) {
  rmSync(root, { recursive: true, force: true });
  const golden = join(root, 'golden');
  const staged = join(root, 'staged');
  const candidates = join(root, 'candidates');
  for (const d of [golden, staged, candidates]) mkdirSync(d, { recursive: true });
  const stems = ['catalog-mini-light-ts100-100', 'catalog-mini-dark-ts100-100'];
  stems.forEach((stem, i) => {
    const rgba = Buffer.alloc(8 * 4 * 4, 40 + i * 80);
    writeFileSync(join(golden, `${stem}.png`), encodePng(8, 4, rgba));
    writeFileSync(join(candidates, `${stem}.png`), encodePng(8, 4, rgba));
    writeFileSync(join(golden, `${stem}.json`), JSON.stringify({ scene: stem, exclude: i ? [{ rect: [0, 0, 2, 2], reason: 'mini' }] : [] }, null, 2));
  });
  return { golden, staged, candidates, stems };
}

function copyDir(from, to) {
  rmSync(to, { recursive: true, force: true });
  mkdirSync(to, { recursive: true });
  for (const n of readdirSync(from)) copyFileSync(join(from, n), join(to, n));
  return to;
}

function rejectReason(fn) {
  try { fn(); } catch (e) { return e.message; }
  return 'ACCEPTED';
}

// Each mutation runs on its own copy of a valid staged directory and must fail with `reason`.
function transferControls(report, prefix, base, binding, frozen, mutations, size) {
  for (const [name, reason, mutate] of mutations) {
    const dir = copyDir(base, `${base}-${name}`);
    const m = readJson(join(dir, MANIFEST));
    const expect = mutate(dir, m) ?? binding;
    writeFileSync(join(dir, MANIFEST), JSON.stringify(m, null, 2));
    const got = rejectReason(() => validateTransfer(dir, expect, frozen, size));
    report.check(`${prefix}.${name}_rejected`, got.startsWith(reason), got);
    rmSync(dir, { recursive: true, force: true });
  }
}

function caseArtifacts(ctx, report) {
  const root = join(ctx.repo, 'target/wasm/fixtures/catalog-artifacts');
  const mini = miniature(root);
  const frozen = frozenInventory(mini.golden);
  const binding = { run_id: 'mini-run-1', sha: '0'.repeat(39) + '1', source_digest: 'f'.repeat(64), fonts: ['a'.repeat(64)], policies: { software: 'b'.repeat(64), gl: 'c'.repeat(64) } };
  stageWindows(mini.staged, binding, frozen, mini.candidates, mini.golden, 0);
  const size = { width: 8, height: 4 };
  report.check('artifacts.valid_accepted', rejectReason(() => validateTransfer(mini.staged, binding, frozen, size)) === 'ACCEPTED');
  const flip = (dir, file) => { const b = readFileSync(join(dir, file)); b[b.length - 20] ^= 0x01; writeFileSync(join(dir, file), b); };
  transferControls(report, 'artifacts', mini.staged, binding, frozen, [
    ['run_id', 'TRANSFER_RUN_ID', (d, x) => { x.run_id = 'mini-run-0'; }],
    ['sha', 'TRANSFER_SHA', (d, x) => { x.sha = '0'.repeat(39) + '2'; }],
    ['digest', 'TRANSFER_DIGEST', (d) => flip(d, `${mini.stems[0]}.png`)],
    ['sidecar', 'TRANSFER_SIDECAR', (d) => { writeFileSync(join(d, `${mini.stems[0]}.json`), JSON.stringify({ scene: mini.stems[0], exclude: [], extra: 1 })); }],
    ['mask', 'TRANSFER_MASK', (d, x) => { x.entries[1].exclude = [{ rect: [0, 0, 3, 3], reason: 'mini' }]; }],
    ['duplicate', 'TRANSFER_DUPLICATE', (d, x) => { x.entries.push({ ...x.entries[0] }); }],
    ['unsafe_path', 'TRANSFER_UNSAFE_PATH', (d, x) => { x.entries[0].png = `../${x.entries[0].stem}.png`; }],
    ['missing', 'TRANSFER_MISSING', (d, x) => { x.entries.pop(); }],
    ['policy', 'TRANSFER_POLICY', (d, x) => { x.policies.gl = 'd'.repeat(64); }],
    ['mask_whole', 'TRANSFER_MASK', (d, x) => { x.entries[0].exclude = [{ rect: [0, 0, 8, 4], reason: 'all' }]; }],
  ], size);
  // A frozen original that masks the whole image is refused even when every digest agrees.
  const whole = copyDir(mini.staged, `${mini.staged}-whole`);
  const wholeGolden = copyDir(mini.golden, `${mini.golden}-whole`);
  const all = JSON.stringify({ scene: mini.stems[0], exclude: [{ rect: [0, 0, 8, 4], reason: 'all' }] });
  writeFileSync(join(whole, `${mini.stems[0]}.json`), all);
  writeFileSync(join(wholeGolden, `${mini.stems[0]}.json`), all);
  const wm = readJson(join(whole, MANIFEST));
  const we = wm.entries.find((e) => e.stem === mini.stems[0]);
  we.sidecar_sha256 = sha(Buffer.from(all)); we.exclude = JSON.parse(all).exclude;
  writeFileSync(join(whole, MANIFEST), JSON.stringify(wm, null, 2));
  const got = rejectReason(() => validateTransfer(whole, binding, frozenInventory(wholeGolden), size));
  report.check('artifacts.wholly_masked_original_rejected', got.startsWith('TRANSFER_WHOLLY_MASKED'), got);
  browserArtifacts(ctx, report, root, mini);
  rmSync(root, { recursive: true, force: true });
}

// Offline: the browser reference validator and the bounded residual check on a miniature set.
function browserArtifacts(ctx, report, root, mini) {
  const frozen = frozenInventory(mini.golden);
  const binding = { skia_archive_sha256: 'a'.repeat(64), fonts: [{ file: 'f.ttf', sha256: 'b'.repeat(64) }],
    policies: { software: 'c'.repeat(64), gl: 'd'.repeat(64), browser: { growth: 0.1, dilation: 1 } } };
  const dir = join(root, 'golden-browser');
  mkdirSync(join(dir, 'raster'), { recursive: true });
  mkdirSync(join(dir, 'raster-residual'), { recursive: true });
  const entries = [];
  for (const stem of mini.stems) {
    const side = readJson(join(mini.golden, `${stem}.json`));
    const png = encodePng(8, 4, Buffer.alloc(8 * 4 * 4, 90));
    writeFileSync(join(dir, 'raster', `${stem}.png`), png);
    const text = JSON.stringify({ scene: stem, exclude: side.exclude ?? [] });
    writeFileSync(join(dir, 'raster', `${stem}.json`), text);
    const res = encodePng(8, 4, maskToRgba(new Uint8Array(32)));
    writeFileSync(join(dir, 'raster-residual', `${stem}.png`), res);
    entries.push({ stem, png: `${stem}.png`, png_sha256: sha(png), sidecar: `${stem}.json`, sidecar_sha256: sha(Buffer.from(text)), exclude: side.exclude ?? [],
      residual: { png: `${stem}.png`, png_sha256: sha(res), count: 0, compared: 32, channel_threshold: 4 } });
  }
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify({ schema: 1, binding, generated: { revision: 'r', windows_run_id: 'w' }, backends: { raster: { deterministic: true, entries } } }));
  report.check('artifacts.browser_refs_valid_accepted', rejectReason(() => validateBrowserRefs(dir, binding, frozen)) === 'ACCEPTED');
  const stem = mini.stems[0];
  const mutate = (name, reason, fn, expectBinding = binding) => {
    const copy = join(root, `golden-browser-${name}`);
    copyDir2(dir, copy);
    fn(copy);
    const got = rejectReason(() => validateBrowserRefs(copy, expectBinding, frozen));
    report.check(`artifacts.browser_${name}_rejected`, got.startsWith(reason), got);
  };
  const editManifest = (d, f) => { const m = readJson(join(d, 'manifest.json')); f(m); writeFileSync(join(d, 'manifest.json'), JSON.stringify(m)); };
  mutate('sidecar_removed', 'BROWSER_SIDECAR_MISSING', (d) => rmSync(join(d, 'raster', `${stem}.json`)));
  mutate('mask', 'BROWSER_MASK', (d) => editManifest(d, (m) => { m.backends.raster.entries[0].exclude = [{ rect: [0, 0, 1, 1], reason: 'x' }]; }));
  mutate('stale', 'BROWSER_STALE skia_archive_sha256', () => {}, { ...binding, skia_archive_sha256: 'e'.repeat(64) });
  mutate('digest', 'BROWSER_DIGEST', (d) => { const p = join(d, 'raster', `${stem}.png`); const b = readFileSync(p); b[b.length - 20] ^= 1; writeFileSync(p, b); });
  mutate('extra_file', 'BROWSER_UNLISTED', (d) => writeFileSync(join(d, 'raster', 'notes.txt'), 'x'));
  mutate('missing_raster', 'BROWSER_BACKEND_MISSING raster', (d) => editManifest(d, (m) => { delete m.backends.raster; }));
  mutate('unsafe_path', 'BROWSER_UNSAFE_PATH', (d) => editManifest(d, (m) => { m.backends.raster.entries[0].png = '../x.png'; }));

  // The platform map (10-12): each supported runner has its own set, and nothing falls back to
  // another runner's.
  const dirOf = (platform) => { try { return browserRefs.refDir(platform); } catch (e) { return e.message; } };
  report.check('artifacts.browser_refs_win32_dir', dirOf('win32') === 'tests/golden-browser', dirOf('win32'));
  report.check('artifacts.browser_refs_linux_dir', dirOf('linux') === 'tests/golden-browser-linux', dirOf('linux'));
  report.check('artifacts.browser_refs_unsupported_platform_rejected', dirOf('darwin').startsWith('BROWSER_REFS_UNSUPPORTED_PLATFORM darwin'), dirOf('darwin'));
  const dirs = Object.keys(browserRefs.REF_DIRS ?? {}).map(dirOf);
  report.check('artifacts.browser_refs_one_dir_per_platform', dirs.length >= 2 && new Set(dirs).size === dirs.length, dirs.join(','));
  // The check `pairs` runs on the resolved directory: a set never generated is a named failure.
  const strict = { check: (name, ok, detail) => { if (!ok) throw new Error(detail); } };
  const absent = rejectReason(() => requireBrowserRefs(strict, join(root, 'never-generated')));
  report.check('artifacts.browser_refs_missing_manifest_rejected', absent.startsWith('BROWSER_REFS_MISSING'), absent);
  const present = rejectReason(() => requireBrowserRefs(strict, dir));
  report.check('artifacts.browser_refs_present_accepted', present === 'ACCEPTED', present);

  // Bounded residual check: 2 measured residual pixels on a 16 x 8 image, dilation 1, growth 10 %.
  const img = (f) => { const px = Buffer.alloc(16 * 8 * 4, 200); f(px); return { width: 16, height: 8, pixels: px }; };
  const set = (px, x, y, v) => { const o = (y * 16 + x) * 4; px[o] = v; };
  const windows = img(() => {});
  const mask = new Uint8Array(128); mask[2 * 16 + 3] = 1; mask[2 * 16 + 4] = 1;
  const policy = { growth: 0.1, dilation: 1 };
  const same2 = boundedCheck(img((px) => { set(px, 3, 2, 0); set(px, 4, 2, 0); }), windows, mask, 2, 4, [], policy);
  report.check('artifacts.residual_within_measured_accepted', same2.ok && same2.count === 2, JSON.stringify(same2));
  const outside = boundedCheck(img((px) => { set(px, 3, 2, 0); set(px, 14, 7, 0); }), windows, mask, 2, 4, [], policy);
  report.check('artifacts.residual_non_text_rejected', !outside.ok && outside.reason.startsWith('NON_TEXT_DIFF'), outside.reason);
  const grown = boundedCheck(img((px) => { set(px, 3, 2, 0); set(px, 4, 2, 0); set(px, 5, 2, 0); }), windows, mask, 2, 4, [], policy);
  report.check('artifacts.residual_growth_rejected', !grown.ok && grown.reason.startsWith('RESIDUAL_GREW'), grown.reason);
  const masked = boundedCheck(img((px) => { set(px, 14, 7, 0); }), windows, mask, 2, 4, [{ rect: [12, 6, 16, 8], reason: 'm' }], policy);
  report.check('artifacts.residual_frozen_mask_respected', masked.ok && masked.count === 0, JSON.stringify(masked));
}

// ---------------------------------------------------------------------------------------------
// pairs: the Windows oracle gate, the staged references and every browser case against them
// ---------------------------------------------------------------------------------------------

const ORACLE = [
  ['cargo', ['test', '--locked', '-p', 'catalog', '--test', 'catalog_pages', '--test', 'catalog_a11y', '--test', 'catalog_live_win32', '--test', 'golden_sidecars', '--test', 'browser_metrics']],
  ['cargo', ['test', '-p', 'uno-host-headless', '--tests', '--', 'golden']],
  ['cargo', ['test', '-p', 'hello', '--test', 'combined', '--', 'golden']],
  ['cargo', ['test', '-p', 'catalog', '--test', 'goldens_catalog']],
  ['cargo', ['xtask', 'image-diff', '--all']],
];
const ORACLE_S = 3600;
const PAIR_S = 120;
const GL_REPEATS = 3;
const POLICIES = { software: 'image-diff-policy.toml', gl: 'image-diff-policy-gl.toml' };

async function runLogged(ctx, cmd, args, log, seconds) {
  const r = await ctx.runBounded(cmd, args, { seconds });
  writeFileSync(log, `$ ${cmd} ${args.join(' ')}\nexit=${r.error ? `error ${r.error}` : r.status} elapsed_ms=${r.ms}\n--- stdout\n${r.stdout}\n--- stderr\n${r.stderr}`);
  return r;
}

// The 10-VALIDATION Windows sequence, in order, stopping at the first failure.
async function windowsOracle(ctx, report, dir) {
  mkdirSync(dir, { recursive: true });
  const deadline = Date.now() + ORACLE_S * 1000;
  const steps = [];
  for (const [i, [cmd, args]] of ORACLE.entries()) {
    const left = Math.max(1, Math.floor((deadline - Date.now()) / 1000));
    const r = await runLogged(ctx, cmd, args, join(dir, `oracle-${i + 1}.log`), left);
    steps.push({ command: `${cmd} ${args.join(' ')}`, exit: r.status, elapsed_ms: r.ms });
    report.check(`oracle.${i + 1}`, r.status === 0, `${cmd} ${args.join(' ')} exit=${r.status} (${Math.round(r.ms / 1000)} s)`);
  }
  return steps;
}

// image-diff in pair mode: the child exit first, then the measured line for this pair.
async function imageDiff(ctx, candidate, reference, policy, out, log) {
  const r = await runLogged(ctx, 'cargo', ['xtask', 'image-diff', candidate, reference, '--policy', policy, '--out', out], log, PAIR_S);
  const line = r.stdout.split(/\r?\n/).find((l) => l.startsWith('IMAGE-DIFF ')) ?? '';
  const m = line.match(/differing=(\d+)\/(\d+) .*RESULT=(PASS|FAIL)/);
  return { exit: r.status, line, differing: m ? Number(m[1]) : null, compared: m ? Number(m[2]) : null, result: m ? m[3] : null };
}

// Pixel control: XOR every unmasked RGB channel of a verified reference with 0x80 (|delta| 128),
// keeping alpha, masked pixels, the original and its sidecar. Must fail on every compared pixel.
async function xorControl(ctx, report, refDir, stem, exclude, policyName, outDir, label = `pairs.control.xor_${policyName}`) {
  mkdirSync(outDir, { recursive: true });
  const ref = ctx.decodePng(readFileSync(join(refDir, `${stem}.png`)));
  const px = Buffer.from(ref.pixels);
  for (let y = 0; y < ref.height; y++) for (let x = 0; x < ref.width; x++) {
    if (inMask(exclude, x, y)) continue;
    const o = (y * ref.width + x) * 4;
    px[o] ^= 0x80; px[o + 1] ^= 0x80; px[o + 2] ^= 0x80;
  }
  const tag = label.replace(/[^a-z0-9]+/gi, '-');
  const candidate = join(outDir, `${tag}-${stem}.png`);
  writeFileSync(candidate, encodePng(ref.width, ref.height, px));
  const r = await imageDiff(ctx, candidate, join(refDir, `${stem}.png`), POLICIES[policyName], join(outDir, `${tag}-diff.png`), join(outDir, `${tag}.log`));
  report.check(label, r.exit === 1 && r.result === 'FAIL' && r.compared > 0 && r.differing === r.compared,
    `exit=${r.exit} ${r.line}`);
  return r;
}

async function captureCases(ctx, report, pkg, backend, stems, outDir, repeat) {
  mkdirSync(outDir, { recursive: true });
  const { server, port } = await ctx.serve(pkg.dir, pkg.manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  ctx.browserVersion = browser.version.Browser;
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  const results = [];
  let script = null;
  for (const stem of stems) {
    if (script) await browser.send('Page.removeScriptToEvaluateOnNewDocument', { identifier: script });
    script = (await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: argumentsScript(['--case', stem, '--backend', backend]) })).identifier;
    const errorsBefore = browser.errors().length;
    await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, 60_000);
    await browser.waitFor('typeof Module !== "undefined" && Module._uno_case_status && Module._uno_case_status() !== 0', `${backend} ${stem}`, 30_000);
    const info = await browser.evaluate(`({ status: Module._uno_case_status(), backend: Module._uno_case_backend(), w: Module._uno_case_width(), h: Module._uno_case_height(), len: Module._uno_case_len() })`);
    report.check(`pairs.${backend}.${repeat}.${stem}.captured`, info.status === 1 && info.backend === BACKENDS[backend] && info.w === 1024 && info.h === 720 && info.len === 1024 * 720 * 4,
      JSON.stringify(info));
    const b64 = await browser.evaluate(`(() => { const p = Module._uno_case_ptr(), n = Module._uno_case_len(); const b = Module.HEAPU8.subarray(p, p + n); let s = '';
      for (let i = 0; i < n; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); return btoa(s); })()`, 30_000);
    const rgba = Buffer.from(b64, 'base64');
    writeFileSync(join(outDir, `${stem}.png`), encodePng(info.w, info.h, rgba));
    const errors = browser.errors().slice(errorsBefore);
    report.check(`pairs.${backend}.${repeat}.${stem}.no_console_errors`, errors.length === 0, errors.join(' | '));
    if (results.length === 0) {
      // Visible check, separate from the lossless readback: the presented page shows the same
      // scene the right way up (it keeps running on the real clock, so only coarse agreement).
      await browser.waitFor('unoHost.presented >= 1', 'presented');
      await sleep(300);
      const shot = await screenshot(ctx, browser);
      writeFileSync(join(ctx.evidence, `visible-${backend}-${repeat}-${stem}.png`), shot.bytes);
      // The readback is straight RGBA over the cases' transparent clear; the live frames that follow
      // clear to the root visual background (white in Light, black in Dark and in the high-contrast
      // palette's window color), so compare against the readback composited over that.
      const bg = /-light-/.test(stem) ? 255 : 0;
      const over = Buffer.alloc(rgba.length);
      for (let i = 0; i < rgba.length; i += 4) {
        const a = rgba[i + 3] / 255;
        for (let c = 0; c < 3; c++) over[i + c] = Math.round(rgba[i + c] * a + bg * (1 - a));
        over[i + 3] = 255;
      }
      const changed = changedPixels(shot, { width: info.w, height: info.h, pixels: over });
      report.check(`pairs.${backend}.${repeat}.visible_matches_readback`, changed >= 0 && changed < info.w * info.h * 0.02, `changed=${changed}`);
    }
    results.push({ stem, sha256: sha(rgba) });
  }
  if (script) await browser.send('Page.removeScriptToEvaluateOnNewDocument', { identifier: script });
  return results;
}

async function listCases(ctx, pkg) {
  const { server, port } = await ctx.serve(pkg.dir, pkg.manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: argumentsScript(['--case', 'list']) });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/` }, 60_000);
  await browser.waitFor('typeof Module !== "undefined" && Module._uno_case_status && Module._uno_case_status() !== 0', 'case list', 30_000);
  const line = browser.consoleLines().find((l) => l.startsWith('UNO_CASE_KEYS '));
  return line ? line.slice('UNO_CASE_KEYS '.length).split(',') : [];
}

function pairControls(ctx, report, staged, binding, frozen, controlsDir) {
  // Transfer controls on copies of the real staged set: removed sidecar, changed mask, stale SHA.
  const base = copyDir(staged, join(controlsDir, 'staged'));
  const stem = [...frozen.keys()][0];
  transferControls(report, 'pairs.control', base, binding, frozen, [
    ['sidecar_removed', 'TRANSFER_SIDECAR_MISSING', (d) => { rmSync(join(d, `${stem}.json`)); }],
    ['mask_changed', 'TRANSFER_MASK', (d, m) => {
      const side = readJson(join(d, `${stem}.json`));
      side.exclude = [...(side.exclude ?? []), { rect: [0, 0, 16, 16], reason: 'control' }];
      const text = JSON.stringify(side, null, 2);
      writeFileSync(join(d, `${stem}.json`), text);
      const e = m.entries.find((x) => x.stem === stem);
      e.sidecar_sha256 = sha(Buffer.from(text)); e.exclude = side.exclude;
    }],
    ['stale_sha', 'TRANSFER_SHA', (d, m) => { m.sha = execGit(ctx, ['rev-parse', 'HEAD~1']); }],
  ]);
  rmSync(base, { recursive: true, force: true });
}

function execGit(ctx, args) {
  const r = spawnSync('git', args, { cwd: ctx.repo, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')} failed`);
  return r.stdout.trim();
}

// The Windows side of every pair run: the oracle gate (or the transferred CI set), staging and
// validation. Returns the validated set and its binding.
async function windowsReferences(ctx, report, pkg, label) {
  const root = join(ctx.repo, 'target/browser');
  const frozen = frozenInventory(join(ctx.repo, 'tests/golden'));
  report.check(`${label}.frozen_inventory`, frozen.size === 65, `frozen=${frozen.size}`);
  const revision = execGit(ctx, ['rev-parse', 'HEAD']);
  const transferred = process.env.UNO_WINDOWS_REFERENCES;
  let runId; let staged;
  if (transferred) {
    // CI browser job: only the transferred, validated Windows set; never regenerated here.
    runId = process.env.UNO_WINDOWS_RUN_ID;
    if (!runId) throw new Error('UNO_WINDOWS_RUN_ID is required with UNO_WINDOWS_REFERENCES');
    staged = transferred;
  } else {
    if (process.platform !== 'win32') throw new Error('PAIRS_NEEDS_WINDOWS_REFERENCES: set UNO_WINDOWS_REFERENCES and UNO_WINDOWS_RUN_ID (the browser job never regenerates them)');
    runId = `local-${revision.slice(0, 12)}-${Date.now()}`;
    let started = Date.now();
    if (process.env.UNO_PAIRS_REUSE_CANDIDATES === '1') {
      // Development only: reuse existing Windows candidates without rerunning the oracle. The run
      // records it and fails its oracle check at the end, so it can never pass the gate.
      started = 0;
      ctx.oracleSkipped = true;
      report.fact('oracle', 'SKIPPED (UNO_PAIRS_REUSE_CANDIDATES=1)');
    } else report.fact('oracle', await windowsOracle(ctx, report, join(ctx.evidence, 'oracle')));
    staged = join(root, 'desktop');
    stageWindows(staged, expectedBinding(ctx.repo, runId, revision, pkg.manifest.source_digest), frozen, join(ctx.repo, 'target/golden-candidates'),
      join(ctx.repo, 'tests/golden'), started);
  }
  const binding = expectedBinding(ctx.repo, runId, revision, pkg.manifest.source_digest);
  const transfer = validateTransfer(staged, binding, frozen);
  report.check(`${label}.references_validated`, transfer.entries.length === frozen.size, `run=${runId} entries=${transfer.entries.length}`);
  const keys = await listCases(ctx, pkg);
  report.check(`${label}.case_keys_equal_frozen`, same([...keys].sort(), [...frozen.keys()].sort()), `browser=${keys.length} frozen=${frozen.size}`);
  return { root, frozen, revision, runId, staged, binding, transfer };
}

// Browser candidates: raster once, WebGL three times, each case in a fresh module.
async function renderCandidates(ctx, report, pkg, stems, root) {
  const runs = [{ backend: 'raster', repeat: 1, dir: join(root, 'software'), policy: 'software' }];
  for (let k = 1; k <= GL_REPEATS; k++) runs.push({ backend: 'webgl', repeat: k, dir: join(root, `webgl-${k}`), policy: 'gl' });
  for (const r of runs) {
    rmSync(r.dir, { recursive: true, force: true });
    await captureCases(ctx, report, pkg, r.backend, stems, r.dir, r.repeat);
  }
  return runs;
}

// Whether every WebGL repeat produced byte-identical PNGs for every case.
function webglDeterministic(runs, stems) {
  const gl = runs.filter((r) => r.backend === 'webgl');
  const differing = stems.filter((stem) => new Set(gl.map((r) => sha(readFileSync(join(r.dir, `${stem}.png`))))).size !== 1);
  return { deterministic: differing.length === 0, differing };
}

const STRICT_T = (repo, backend) => policyNumber(join(repo, STRICT_POLICIES[backend]), 'channel_threshold');

// Regeneration (reviewed update path): `node tools/wasm/test.mjs catalog --case references
// --timeout-ms 3600000`. Runs the Windows oracle, renders every case (raster once, WebGL three
// times), requires byte-identical WebGL repeats for a WebGL set, measures each case's residual
// against the same-run Windows capture and writes this platform's set (browser-refs.mjs REF_DIRS).
// The Linux set is generated only by the ci.yml dispatch input browser_references=regenerate. The
// review report (target/wasm/evidence/catalog/reference-update.json plus old-vs-new diff counts)
// and `git diff --stat` of the set go with the change; a fresh `--case pairs` run must then pass.
async function caseReferences(ctx, report) {
  const REF_DIR = refDir();
  const pkg = ctx.packages.Diagnostic;
  const win = await windowsReferences(ctx, report, pkg, 'references');
  report.check('references.oracle_ran', !ctx.oracleSkipped, ctx.oracleSkipped ? 'references are never generated without the Windows oracle' : '');
  const stems = [...win.frozen.keys()];
  const runs = await renderCandidates(ctx, report, pkg, stems, win.root);
  const det = webglDeterministic(runs, stems);
  report.fact('references.webgl_determinism', det);
  const out = join(ctx.repo, REF_DIR);
  const previous = existsSync(join(out, 'manifest.json')) ? readJson(join(out, 'manifest.json')) : null;
  const oldDir = join(win.root, 'reference-previous');
  rmSync(oldDir, { recursive: true, force: true });
  if (previous) copyDir2(out, oldDir);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const generated = { revision: win.revision, windows_run_id: win.runId, diagnostic_build: pkg.manifest.build_id, browser: ctx.browserVersion ?? 'Chrome', cpu: cpus()[0]?.model ?? 'unknown', date: new Date().toISOString() };
  const binding = referenceBinding(ctx.repo, pkg.manifest.skia.sha256, browserPolicy(ctx.repo));
  const fonts = binding.fonts;
  const manifest = { schema: 1, binding, generated, backends: {} };
  const update = [];
  for (const backend of Object.keys(BACKENDS)) {
    if (backend === 'webgl' && !det.deterministic) {
      manifest.backends.webgl = { deterministic: false, differing: det.differing, entries: [] };
      continue;
    }
    const src = runs.find((r) => r.backend === backend && r.repeat === 1).dir;
    const t = STRICT_T(ctx.repo, backend);
    mkdirSync(join(out, backend)); mkdirSync(join(out, `${backend}-residual`));
    const entries = [];
    for (const stem of stems) {
      const frozenSide = readJson(join(ctx.repo, 'tests/golden', `${stem}.json`));
      copyFileSync(join(src, `${stem}.png`), join(out, backend, `${stem}.png`));
      const sideText = JSON.stringify(browserSidecar(stem, backend, frozenSide, generated, fonts), null, 2) + '\n';
      writeFileSync(join(out, backend, `${stem}.json`), sideText);
      const cand = ctx.decodePng(readFileSync(join(src, `${stem}.png`)));
      const winImg = ctx.decodePng(readFileSync(join(win.staged, `${stem}.png`)));
      const res = residual(cand, winImg, t, frozenSide.exclude);
      const resPng = encodePng(res.width, res.height, maskToRgba(res.mask));
      writeFileSync(join(out, `${backend}-residual`, `${stem}.png`), resPng);
      entries.push({ stem, png: `${stem}.png`, png_sha256: sha(readFileSync(join(out, backend, `${stem}.png`))), sidecar: `${stem}.json`,
        sidecar_sha256: sha(Buffer.from(sideText)), exclude: frozenSide.exclude ?? [],
        residual: { png: `${stem}.png`, png_sha256: sha(resPng), count: res.count, compared: res.compared, channel_threshold: t } });
      const old = previous && join(oldDir, backend, `${stem}.png`);
      if (old && existsSync(old)) {
        const changed = residual(cand, ctx.decodePng(readFileSync(old)), 0, []).count;
        update.push({ backend, stem, changed_vs_previous: changed });
      } else update.push({ backend, stem, changed_vs_previous: null });
    }
    manifest.backends[backend] = { deterministic: true, repeats: backend === 'webgl' ? GL_REPEATS : 1, policy: STRICT_POLICIES[backend], entries };
  }
  writeFileSync(join(out, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
  writeFileSync(join(ctx.evidence, 'reference-update.json'), JSON.stringify({ generated, previous: previous?.generated ?? null, update }, null, 2));
  const checked = validateBrowserRefs(out, binding, win.frozen);
  report.check('references.written_and_valid', Boolean(checked.backends.raster), `raster=${checked.backends.raster.entries.length} webgl=${checked.backends.webgl.entries.length} deterministic=${det.deterministic}`);
  const counts = (b) => (manifest.backends[b]?.entries ?? []).map((e) => e.residual.count);
  report.fact('references', { generated, residual: Object.fromEntries(Object.keys(BACKENDS).map((b) => [b, { min: Math.min(...counts(b)), max: Math.max(...counts(b)) }])) });
}

function copyDir2(from, to) {
  mkdirSync(to, { recursive: true });
  for (const n of readdirSync(from, { withFileTypes: true })) {
    if (n.isDirectory()) copyDir2(join(from, n.name), join(to, n.name));
    else copyFileSync(join(from, n.name), join(to, n.name));
  }
}

// Fails by name when this platform's set was never generated.
function requireBrowserRefs(report, dir) {
  const ok = existsSync(join(dir, 'manifest.json'));
  report.check('pairs.browser_references_present', ok, ok ? dir : `BROWSER_REFS_MISSING ${dir} has no manifest.json; generate the set through the reviewed --case references path`);
}

// Controls on copies of the committed browser set: each must fail for its own reason.
function browserRefControls(ctx, report, binding, frozen, controls) {
  const REF_DIR = refDir();
  const base = join(controls, 'golden-browser');
  rmSync(base, { recursive: true, force: true });
  copyDir2(join(ctx.repo, REF_DIR), base);
  const stem = [...frozen.keys()][0];
  const cases = [
    ['sidecar_removed', 'BROWSER_SIDECAR_MISSING', (d) => rmSync(join(d, 'raster', `${stem}.json`))],
    ['mask_changed', 'BROWSER_MASK', (d) => {
      const m = readJson(join(d, 'manifest.json'));
      const side = readJson(join(d, 'raster', `${stem}.json`));
      side.exclude = [...(side.exclude ?? []), { rect: [0, 0, 16, 16], reason: 'control' }];
      const text = JSON.stringify(side, null, 2) + '\n';
      writeFileSync(join(d, 'raster', `${stem}.json`), text);
      const e = m.backends.raster.entries.find((x) => x.stem === stem);
      e.sidecar_sha256 = sha(Buffer.from(text)); e.exclude = side.exclude;
      writeFileSync(join(d, 'manifest.json'), JSON.stringify(m));
    }],
    ['stale_skia', 'BROWSER_STALE skia_archive_sha256', (d) => {
      const m = readJson(join(d, 'manifest.json')); m.binding.skia_archive_sha256 = '0'.repeat(64); writeFileSync(join(d, 'manifest.json'), JSON.stringify(m));
    }],
    ['stale_policy', 'BROWSER_STALE policies', (d) => {
      const m = readJson(join(d, 'manifest.json')); m.binding.policies.software = '0'.repeat(64); writeFileSync(join(d, 'manifest.json'), JSON.stringify(m));
    }],
    ['digest', 'BROWSER_DIGEST', (d) => { const p = join(d, 'raster', `${stem}.png`); const b = readFileSync(p); b[b.length - 20] ^= 1; writeFileSync(p, b); }],
    ['residual_digest', 'BROWSER_RESIDUAL_DIGEST', (d) => { const p = join(d, 'raster-residual', `${stem}.png`); const b = readFileSync(p); b[b.length - 20] ^= 1; writeFileSync(p, b); }],
    ['missing_stem', 'BROWSER_MISSING', (d) => {
      const m = readJson(join(d, 'manifest.json')); m.backends.raster.entries = m.backends.raster.entries.filter((x) => x.stem !== stem); writeFileSync(join(d, 'manifest.json'), JSON.stringify(m));
    }],
  ];
  for (const [name, reason, mutate] of cases) {
    const dir = join(controls, `golden-browser-${name}`);
    rmSync(dir, { recursive: true, force: true });
    copyDir2(base, dir);
    mutate(dir);
    const got = rejectReason(() => validateBrowserRefs(dir, binding, frozen));
    report.check(`pairs.control.browser_${name}_rejected`, got.startsWith(reason), got);
    rmSync(dir, { recursive: true, force: true });
  }
  rmSync(base, { recursive: true, force: true });
}

async function casePairs(ctx, report) {
  const REF_DIR = refDir();
  const pkg = ctx.packages.Diagnostic;
  const win = await windowsReferences(ctx, report, pkg, 'pairs');
  const { root, frozen, revision, runId, staged, binding, transfer } = win;
  const policy = browserPolicy(ctx.repo);
  const refBinding = referenceBinding(ctx.repo, pkg.manifest.skia.sha256, policy);
  requireBrowserRefs(report, join(ctx.repo, REF_DIR));
  const refs = validateBrowserRefs(join(ctx.repo, REF_DIR), refBinding, frozen);
  report.check('pairs.browser_references_validated', Boolean(refs.backends.raster?.deterministic),
    `generated at ${refs.generated.revision} run ${refs.generated.windows_run_id}; webgl deterministic=${Boolean(refs.backends.webgl?.deterministic)}`);
  report.check('pairs.browser_references_from_another_run', refs.generated.windows_run_id !== runId, `refs ${refs.generated.windows_run_id} / this run ${runId}`);

  // Negative controls first, outside the positive inventory.
  const controls = join(root, 'controls');
  rmSync(controls, { recursive: true, force: true });
  pairControls(ctx, report, staged, binding, frozen, controls);
  browserRefControls(ctx, report, refBinding, frozen, controls);
  const masked = transfer.entries.find((e) => (e.exclude ?? []).length > 0) ?? transfer.entries[0];
  const xor = {
    software: await xorControl(ctx, report, staged, masked.stem, masked.exclude, 'software', controls),
    gl: await xorControl(ctx, report, staged, masked.stem, masked.exclude, 'gl', controls),
    browser_raster: await xorControl(ctx, report, join(ctx.repo, REF_DIR, 'raster'), masked.stem, masked.exclude, 'software', controls, 'pairs.control.xor_browser_raster'),
  };
  if (refs.backends.webgl?.deterministic) {
    xor.browser_webgl = await xorControl(ctx, report, join(ctx.repo, REF_DIR, 'webgl'), masked.stem, masked.exclude, 'gl', controls, 'pairs.control.xor_browser_webgl');
  }

  const stems = [...frozen.keys()];
  const runs = await renderCandidates(ctx, report, pkg, stems, root);
  const det = webglDeterministic(runs, stems);
  report.check('pairs.webgl.repeats_identical', !refs.backends.webgl?.deterministic || det.deterministic, det.differing.slice(0, 8).join(','));

  // Bounded-check controls on real data: a changed pixel far from any text, and a residual that
  // grew past the margin, must each fail for their own reason.
  {
    const rasterRun = runs.find((r) => r.backend === 'raster');
    const e = refs.backends.raster.entries.find((x) => x.stem === masked.stem);
    const cand = ctx.decodePng(readFileSync(join(rasterRun.dir, `${masked.stem}.png`)));
    const winImg = ctx.decodePng(readFileSync(join(staged, `${masked.stem}.png`)));
    const mask = rgbaToMask(ctx.decodePng(readFileSync(join(ctx.repo, REF_DIR, 'raster-residual', `${masked.stem}.png`))));
    const t = STRICT_T(ctx.repo, 'raster');
    const allowed = new Uint8Array(mask.length);
    for (let i = 0; i < mask.length; i++) allowed[i] = mask[i];
    let spot = -1;
    for (let y = cand.height - 2; y > 0 && spot < 0; y--) for (let x = cand.width - 2; x > 0; x--) {
      let near = false;
      for (let dy = -2; dy <= 2 && !near; dy++) for (let dx = -2; dx <= 2; dx++) if (allowed[(y + dy) * cand.width + x + dx]) { near = true; break; }
      if (!near && !(e.exclude ?? []).some((r) => x >= r.rect[0] && y >= r.rect[1] && x < r.rect[2] && y < r.rect[3])) { spot = y * cand.width + x; break; }
    }
    const moved = { ...cand, pixels: Buffer.from(cand.pixels) };
    moved.pixels[spot * 4] ^= 0x80;
    const nonText = boundedCheck(moved, winImg, mask, e.residual.count, t, e.exclude, policy);
    report.check('pairs.control.windows_non_text_pixel_rejected', !nonText.ok && nonText.reason.startsWith('NON_TEXT_DIFF'), nonText.reason);
    const grew = boundedCheck(cand, winImg, mask, Math.floor(e.residual.count / 2), t, e.exclude, policy);
    report.check('pairs.control.windows_residual_growth_rejected', !grew.ok && grew.reason.startsWith('RESIDUAL_GREW'), grew.reason);
  }

  // Positive pairs: every candidate against its browser reference under the unchanged strict
  // policy, and against the same-run Windows capture under the bounded residual check.
  const pairs = [];
  const bounded = [];
  for (const r of runs) {
    const set = refs.backends[r.backend];
    const diffs = join(root, `diff-${r.policy}-${r.repeat}`);
    rmSync(diffs, { recursive: true, force: true });
    mkdirSync(diffs, { recursive: true });
    const t = STRICT_T(ctx.repo, r.backend);
    for (const stem of stems) {
      const e = set?.deterministic ? set.entries.find((x) => x.stem === stem) : null;
      if (e) {
        const res = await imageDiff(ctx, join(r.dir, `${stem}.png`), join(ctx.repo, REF_DIR, r.backend, `${stem}.png`), POLICIES[r.policy],
          join(diffs, `${stem}.png`), join(diffs, `${stem}.log`));
        pairs.push({ backend: r.backend, repeat: r.repeat, stem, ...res });
      }
      const resEntry = e ?? refs.backends.raster.entries.find((x) => x.stem === stem);
      const maskDir = e ? `${r.backend}-residual` : 'raster-residual';
      const mask = rgbaToMask(ctx.decodePng(readFileSync(join(ctx.repo, REF_DIR, maskDir, `${stem}.png`))));
      const cand = ctx.decodePng(readFileSync(join(r.dir, `${stem}.png`)));
      const winImg = ctx.decodePng(readFileSync(join(staged, `${stem}.png`)));
      const b = boundedCheck(cand, winImg, mask, resEntry.residual.count, t, frozen.get(stem).exclude, policy);
      bounded.push({ backend: r.backend, repeat: r.repeat, stem, ...b });
    }
  }
  // The JavaScript residual uses image-diff's rule: cross-check one pair per backend.
  for (const backend of Object.keys(BACKENDS)) {
    const b = bounded.find((x) => x.backend === backend);
    const r = runs.find((x) => x.backend === backend && x.repeat === 1);
    const res = await imageDiff(ctx, join(r.dir, `${b.stem}.png`), join(staged, `${b.stem}.png`), POLICIES[r.policy], join(controls, `xcheck-${backend}.png`), join(controls, `xcheck-${backend}.log`));
    report.check(`pairs.${backend}.residual_rule_matches_image_diff`, res.differing === b.count && res.compared === b.compared, `image-diff ${res.differing}/${res.compared} js ${b.count}/${b.compared}`);
  }
  writeFileSync(join(ctx.evidence, 'pairs.json'), JSON.stringify({ revision, run_id: runId, references: refs.generated, policy, xor, pairs, windows_bounded: bounded }, null, 2));
  const fraction = (xs) => xs.map((x) => x.count / x.compared);
  report.fact('windows_residual', Object.fromEntries(Object.keys(BACKENDS).map((backend) => {
    const f = fraction(bounded.filter((x) => x.backend === backend));
    return [backend, { min: Math.min(...f), max: Math.max(...f) }];
  })));
  report.check('pairs.oracle_ran', !ctx.oracleSkipped, ctx.oracleSkipped ? 'the Windows oracle was skipped; this run cannot pass' : '');
  for (const backend of Object.keys(BACKENDS)) {
    const expected = backend === 'raster' ? stems.length : stems.length * GL_REPEATS;
    const set = pairs.filter((p) => p.backend === backend);
    const bad = set.filter((p) => p.exit !== 0 || p.result !== 'PASS' || p.differing === null);
    report.check(`pairs.${backend}.browser_reference_count`, set.length === (refs.backends[backend]?.deterministic ? expected : 0), `${set.length}/${expected}`);
    report.check(`pairs.${backend}.browser_reference_all_pass`, bad.length === 0,
      `${set.length - bad.length}/${set.length} pass; failing: ${bad.slice(0, 12).map((p) => `${p.stem}#${p.repeat}=${p.differing}/${p.compared} exit=${p.exit}`).join(', ')}`);
    const wb = bounded.filter((x) => x.backend === backend);
    const wbad = wb.filter((x) => !x.ok);
    report.check(`pairs.${backend}.windows_bounded_count`, wb.length === expected, `${wb.length}/${expected}`);
    report.check(`pairs.${backend}.windows_bounded_all_pass`, wbad.length === 0,
      `${wb.length - wbad.length}/${wb.length} within the measured residual + margin; failing: ${wbad.slice(0, 8).map((x) => `${x.stem}#${x.repeat} ${x.reason}`).join('; ')}`);
  }
}

// ---------------------------------------------------------------------------------------------
// reports: the per-engine browser report verifier (offline controls) and ci aggregation
// ---------------------------------------------------------------------------------------------

export const ENGINES = ['chromium', 'firefox', 'webkit'];
const REPORT_BACKENDS = ['raster', 'webgl'];

// Validates one CI browser report directory: exactly one report per required engine, each for
// this revision and Windows run, with both backends passed and nonzero assertions.
export function validateReports(dir, expect) {
  const files = existsSync(dir) ? readdirSync(dir).filter((n) => n.endsWith('.json')) : [];
  for (const name of files) if (!ENGINES.includes(name.slice(0, -5))) throw new Error(`REPORT_UNKNOWN ${name}`);
  // Presence first, so a missing engine is reported as missing whatever the others contain.
  for (const engine of ENGINES) if (!files.includes(`${engine}.json`)) throw new Error(`REPORT_ENGINE_MISSING ${engine}`);
  const out = {};
  for (const engine of ENGINES) {
    const r = readJson(join(dir, `${engine}.json`));
    if (r.engine !== engine) throw new Error(`REPORT_ENGINE_MISMATCH ${engine} ${r.engine}`);
    if (r.revision !== expect.revision) throw new Error(`REPORT_REVISION ${engine}`);
    if (r.windows_run_id !== expect.windows_run_id) throw new Error(`REPORT_STALE_WINDOWS_RUN ${engine} ${r.windows_run_id}`);
    if (typeof r.browser_version !== 'string' || !r.browser_version) throw new Error(`REPORT_BROWSER_VERSION ${engine}`);
    for (const backend of REPORT_BACKENDS) {
      const b = r.backends?.[backend];
      if (!b) throw new Error(`REPORT_BACKEND_MISSING ${engine}/${backend}`);
      if (b.ok !== true) throw new Error(`REPORT_FAILED ${engine}/${backend}`);
      if (!(b.assertions > 0)) throw new Error(`REPORT_ZERO_ASSERTIONS ${engine}/${backend}`);
      if (b.actual_backend !== backend) throw new Error(`REPORT_BACKEND_IDENTITY ${engine}/${backend} ${b.actual_backend}`);
    }
    out[engine] = r;
  }
  return out;
}

function caseReports(ctx, report) {
  const root = join(ctx.repo, 'target/wasm/fixtures/catalog-reports');
  rmSync(root, { recursive: true, force: true });
  const expect = { revision: 'a'.repeat(40), windows_run_id: 'run-7' };
  const good = join(root, 'good');
  mkdirSync(good, { recursive: true });
  for (const engine of ENGINES) {
    writeFileSync(join(good, `${engine}.json`), JSON.stringify({ engine, browser_version: `${engine} 1.0`, revision: expect.revision, windows_run_id: expect.windows_run_id,
      backends: Object.fromEntries(REPORT_BACKENDS.map((b) => [b, { ok: true, assertions: 12, actual_backend: b }])) }));
  }
  report.check('reports.complete_matrix_accepted', rejectReason(() => validateReports(good, expect)) === 'ACCEPTED');
  const control = (name, reason, mutate) => {
    const dir = copyDir(good, join(root, name));
    mutate(dir);
    const got = rejectReason(() => validateReports(dir, expect));
    report.check(`reports.${name}_rejected`, got.startsWith(reason), got);
  };
  for (const engine of ENGINES) control(`missing_${engine}`, `REPORT_ENGINE_MISSING ${engine}`, (d) => rmSync(join(d, `${engine}.json`)));
  control('missing_backend', 'REPORT_BACKEND_MISSING firefox/webgl', (d) => {
    const r = readJson(join(d, 'firefox.json')); delete r.backends.webgl; writeFileSync(join(d, 'firefox.json'), JSON.stringify(r));
  });
  control('stale_windows_run', 'REPORT_STALE_WINDOWS_RUN', (d) => {
    const r = readJson(join(d, 'webkit.json')); r.windows_run_id = 'run-6'; writeFileSync(join(d, 'webkit.json'), JSON.stringify(r));
  });
  control('silent_skip', 'REPORT_FAILED webkit/raster', (d) => {
    const r = readJson(join(d, 'webkit.json')); r.backends.raster.ok = 'skipped'; writeFileSync(join(d, 'webkit.json'), JSON.stringify(r));
  });
  rmSync(root, { recursive: true, force: true });
}

// ci (Ubuntu browser job): runs every browser scenario on Chromium/CDP against the transferred
// Windows references, then Firefox and WebKit through the CI-only Playwright driver, and accepts
// only a complete engine matrix. A missing engine report is injected first and must be rejected.
async function caseCi(ctx, report) {
  const runId = process.env.UNO_WINDOWS_RUN_ID;
  const refs = process.env.UNO_WINDOWS_REFERENCES;
  if (!runId || !refs || !existsSync(join(refs, MANIFEST))) {
    throw new Error('CI_INPUTS_MISSING: the ci case needs the same-run Windows artifact (UNO_WINDOWS_REFERENCES, UNO_WINDOWS_RUN_ID); it never regenerates references');
  }
  if (!process.env.UNO_PLAYWRIGHT_DIR || !existsSync(join(process.env.UNO_PLAYWRIGHT_DIR, 'node_modules/playwright/package.json'))) {
    throw new Error('CI_INPUTS_MISSING: UNO_PLAYWRIGHT_DIR (the verified CI-only Playwright install) is not set; Firefox and WebKit cannot run');
  }
  const revision = execGit(ctx, ['rev-parse', 'HEAD']);
  const reports = join(ctx.evidence, 'reports');
  rmSync(reports, { recursive: true, force: true });
  mkdirSync(reports, { recursive: true });
  const node = process.execPath;
  // Every engine reports even when an earlier scenario fails (one failure must not hide the
  // others); each failure is recorded as it happens and the case still fails at the end.
  const failures = [];
  const record = (name, ok, detail) => { try { report.check(name, ok, detail); } catch (e) { failures.push(e.message); } };
  const scenarios = [['link'], ['surface'], ['pump'], ['input-fonts'], ['catalog', '--case', 'live'], ['catalog', '--case', 'pairs']];
  // Guards against a hang, not limits of quality. `pump` starts the catalog more than 20 times.
  const limits = { catalog: '3600000', pump: '900000' };
  const results = {};
  for (const args of scenarios) {
    const name = args.join('-').replace(/--case-/, '');
    const r = await runLogged(ctx, node, [join(ctx.repo, 'tools/wasm/test.mjs'), ...args, '--timeout-ms', limits[args[0]] ?? '300000'],
      join(reports, `cdp-${name}.log`), 5400);
    results[name] = r.status;
    const childReport = join(ctx.repo, 'target/wasm/evidence', args[0], 'report.json');
    if (existsSync(childReport)) copyFileSync(childReport, join(reports, `cdp-${name}.report.json`));
    record(`ci.chromium.${name}`, r.status === 0, `exit=${r.status}`);
  }
  // Chromium's engine report: the live run's per-backend assertions (both packages) and outcome.
  const live = readJson(join(reports, 'cdp-catalog-live.report.json'));
  const perBackend = (b) => live.assertions.filter((a) => a.name.includes(`.${b}.`));
  const actual = (b) => [...new Set((live.facts?.live?.runs ?? []).filter((r) => r.backend === b).map((r) => r.actual_backend))].join('+') || null;
  const chromium = { engine: 'chromium', browser_version: live.facts?.browser ?? null, revision, windows_run_id: runId, scenarios: results,
    backends: Object.fromEntries(Object.keys(BACKENDS).map((b) => [b, { ok: live.ok && perBackend(b).every((a) => a.ok), assertions: perBackend(b).length, actual_backend: actual(b) }])) };
  // Engine reports get their own directory: validateReports rejects any other file in it.
  const engineDir = join(reports, 'engines');
  mkdirSync(engineDir, { recursive: true });
  writeFileSync(join(engineDir, 'chromium.json'), JSON.stringify(chromium, null, 2));
  for (const engine of ['firefox', 'webkit']) {
    const r = await runLogged(ctx, node, [join(ctx.repo, 'tools/wasm/playwright.mjs'), '--engine', engine, '--package', join(ctx.repo, 'target/wasm/release'),
      '--points', join(ctx.repo, 'target/wasm/evidence/catalog/live-points.json'), '--out', join(engineDir, `${engine}.json`),
      '--revision', revision, '--windows-run', runId], join(reports, `${engine}.log`), 1800);
    record(`ci.${engine}`, r.status === 0, `exit=${r.status}`);
  }
  const injected = copyDir(engineDir, join(ctx.evidence, 'reports-missing-engine'));
  rmSync(join(injected, 'webkit.json'), { force: true });
  const got = rejectReason(() => validateReports(injected, { revision, windows_run_id: runId }));
  record('ci.missing_engine_rejected', got.startsWith('REPORT_ENGINE_MISSING webkit'), got);
  rmSync(injected, { recursive: true, force: true });
  const engines = Object.fromEntries(ENGINES.map((e) => [e, existsSync(join(engineDir, `${e}.json`)) ? readJson(join(engineDir, `${e}.json`)) : null]));
  report.fact('ci', Object.fromEntries(Object.entries(engines).map(([k, v]) => [k, v && { browser: v.browser_version, backends: v.backends, notes: v.notes ?? [] }])));
  const complete = rejectReason(() => validateReports(engineDir, { revision, windows_run_id: runId }));
  record('ci.engine_matrix_complete', complete === 'ACCEPTED', complete);
  if (failures.length) throw new Error(`${failures.length} failed: ${failures.join(' | ')}`);
}

// Builds or validates the packages under the runner's separate build bound.
export async function prepare(ctx) {
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown catalog case ${c}; expected ${CASES.join(', ')}`);
  ctx.packages = {};
  if (cases.includes('live')) ctx.packages.Release = await ctx.packageFor('Release');
  if (cases.some((c) => NEEDS_PACKAGES.includes(c))) ctx.packages.Diagnostic = await ctx.packageFor('Diagnostic');
}

export async function run(ctx) {
  const report = ctx.report;
  const cases = ctx.case ? [ctx.case] : DEFAULT_CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown catalog case ${c}; expected ${CASES.join(', ')}`);
  if (!existsSync(ctx.evidence)) mkdirSync(ctx.evidence, { recursive: true });
  for (const c of cases) {
    if (c === 'artifacts') caseArtifacts(ctx, report);
    else if (c === 'reports') caseReports(ctx, report);
    else if (c === 'live') await caseLive(ctx, report);
    else if (c === 'pairs') await casePairs(ctx, report);
    else if (c === 'ci') await caseCi(ctx, report);
    else if (c === 'references') await caseReferences(ctx, report);
  }
}
