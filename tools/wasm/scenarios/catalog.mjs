// catalog (10-05): the production Fluent catalog in the browser.
//
//   node tools/wasm/test.mjs catalog [--case NAME] --timeout-ms N
//
// Cases (all but `ci` by default):
//   live      The public Release package and the matching Diagnostic package (`--scene shell`) on
//             raster and WebGL2. Real CDP clicks visit every registered page (ten families and
//             Settings), change the theme (light, dark, high contrast) and text scale (100/150/200 %),
//             edit a TextBox, select a page, hide the tab while the selection animates, force a
//             WebGL context loss and restore, then edit and navigate again. The Release run proves
//             visible changes only (no test hooks exist there); the Diagnostic run confirms page
//             registry and shell::current_page identities, selection and focus after every
//             transition. A blank or disconnected shell, or a public build exposing diagnostic
//             exports, fails.
//
// Diagnostic arguments reach the module through a document-start script that appends them to
// `Module.arguments`; Release builds accept only `--scale` and never read them.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const CASES = ['live'];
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

function packageFor(ctx, kind) {
  const dir = join(ctx.repo, 'target/wasm', kind.toLowerCase());
  const digest = ctx.digest ?? (ctx.digest = ctx.currentDigest());
  let manifest = null;
  if (!ctx.opts.rebuild) {
    try {
      manifest = ctx.validatePackage(dir, kind);
      if (manifest.source_digest !== digest) manifest = null;
    } catch {
      manifest = null;
    }
  }
  if (!manifest) {
    console.log(`building ${kind} from the current tree`);
    ctx.pwsh(['-Mode', kind, '-TimeoutSec', String(ctx.BUILD_S)], ctx.BUILD_S + 60);
    manifest = ctx.validatePackage(dir, kind);
  }
  return { dir, manifest };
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
  const state = await browser.evaluate('({ backend: Module._uno_surface_backend(), w: Module._uno_frame_width(), h: Module._uno_frame_height() })');
  report.check(`${label}.backend`, state.backend === BACKENDS[backend] && state.w === 1024 * dpr && state.h === 720 * dpr, JSON.stringify(state));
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
  const exportsSeen = await browser.evaluate('Object.keys(Module).filter((k) => /^_uno_(diag|probe|shell|case)/.test(k) || k === "_uno_diagnostic_build")');
  if (diag) report.check(`${label}.shell_exports`, exportsSeen.includes('_uno_shell_page'), exportsSeen.join(','));
  else report.check(`${label}.no_test_exports`, exportsSeen.length === 0, exportsSeen.join(','));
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
        at = await browser.evaluate(`({ x: Module._uno_shell_point(${step.target}, 0), y: Module._uno_shell_point(${step.target}, 1) })`);
        report.check(`${label}.${step.name}.target`, at.x >= 0 && at.y >= 0 && at.x < 1024 && at.y < 720, JSON.stringify(at));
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
  await browser.evaluate('unoHost.teardown(), true');
  return { label, frames, visited: [...visited] };
}

async function caseLive(ctx, report) {
  const { Release: release, Diagnostic: diagnostic } = ctx.packages;
  report.check('live.packages_same_source', release.manifest.source_digest === diagnostic.manifest.source_digest
    && release.manifest.revision === diagnostic.manifest.revision, `${release.manifest.build_id} / ${diagnostic.manifest.build_id}`);
  const runs = [];
  for (const backend of Object.keys(BACKENDS)) {
    const points = new Map();
    runs.push(await liveRun(ctx, report, diagnostic, backend, true, points));
    runs.push(await liveRun(ctx, report, release, backend, false, points));
  }
  report.fact('live', { revision: release.manifest.revision, release: release.manifest.build_id, diagnostic: diagnostic.manifest.build_id, runs });
}

// Builds or validates the packages under the runner's separate build bound.
export async function prepare(ctx) {
  const cases = ctx.case ? [ctx.case] : CASES;
  if (cases.some((c) => ['live'].includes(c))) {
    ctx.packages = { Release: packageFor(ctx, 'Release'), Diagnostic: packageFor(ctx, 'Diagnostic') };
  }
}

export async function run(ctx) {
  const report = ctx.report;
  const cases = ctx.case ? [ctx.case] : CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown catalog case ${c}; expected ${CASES.join(', ')}`);
  if (!existsSync(ctx.evidence)) mkdirSync(ctx.evidence, { recursive: true });
  if (cases.includes('live')) await caseLive(ctx, report);
}
