// input-fonts (10-04): real controls driven by trusted DOM input, and the committed font set.
//
//   node tools/wasm/test.mjs input-fonts [--case NAME] --timeout-ms N
//
// Cases (all by default):
//   routing   raster and WebGL2 at DPR 1 and 2, each with the host at its natural rect and then
//             offset and CSS-scaled: mouse, touch and pen taps click the Fluent Button once each
//             and paint, capture holds through a drag outside the host and releases, touch
//             cancellation releases without a click, the wheel scrolls in the DOM direction, Tab
//             and Shift+Tab move focus, a repeated key routes, browser shortcuts stay with the
//             browser, and invalid packets change nothing.
//
// Runs the Diagnostic package (tools/wasm/build.ps1 -Mode Diagnostic), rebuilt when stale. Input
// is trusted CDP input (Input.dispatchMouseEvent/TouchEvent/KeyEvent), so the page sees the same
// DOM events a user produces. Control outcomes come from diagnostic exports, never from the request.
import { join } from 'node:path';

const CASES = ['routing'];
const BACKENDS = { raster: 1, webgl: 2 };
const WAIT_MS = 15_000;
// Diagnostic controls, window DIPs (apps/catalog/src/main.rs `controls`).
const BUTTON = { x: 640, y: 400 };
const TEXT = { x: 710, y: 458 };
const SCROLL = { x: 710, y: 575 };
const OUTSIDE = { x: 1070, y: 780 }; // page CSS px, outside the host in every layout
const FOCUS = { 0: 'none', 1: 'DiagButton', 2: 'DiagText', 3: 'DiagScroll', '-1': 'other' };
const SURFACE_DIAGNOSTIC = /^uno-host-wasm: surface: /;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function diagnosticPackage(ctx, report) {
  const dir = join(ctx.repo, 'target/wasm/diagnostic');
  const digest = ctx.currentDigest();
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
    ctx.pwsh(['-Mode', 'Diagnostic', '-TimeoutSec', String(ctx.BUILD_S)], ctx.BUILD_S + 60);
    manifest = ctx.validatePackage(dir, 'Diagnostic');
  }
  return { dir, manifest, digest };
}

export async function prepare(ctx) {
  ctx.pkg = await diagnosticPackage(ctx, ctx.report);
}

async function boot(ctx, report, { backend, dpr, label }) {
  const { dir, manifest } = ctx.pkg;
  const { server, port } = await ctx.serve(dir, manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 800, deviceScaleFactor: dpr, mobile: false });
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, 60_000);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1 && unoHost.input', `${label} first frame`, 60_000);
  const build = browser.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check(`${label}.build_identity`, build === `UNO_BUILD ${manifest.build_id}`, build ?? 'no UNO_BUILD line');
  const state = await browser.evaluate('({ backend: Module._uno_surface_backend(), dpr: window.devicePixelRatio, w: Module._uno_frame_width() })');
  report.check(`${label}.backend_and_dpr`, state.backend === BACKENDS[backend] && state.dpr === dpr && state.w === Math.round(1024 * dpr), JSON.stringify(state));
  return browser;
}

const STATE = `({ clicks: Module._uno_diag_clicks(), focus: Module._uno_diag_focus(), scroll: Module._uno_diag_scroll(),
  presented: unoHost.presented, captured: Array.from(unoHost.input.captured), stats: Object.assign({}, unoHost.input.stats),
  domCapture: document.getElementById('uno-host').hasPointerCapture(1), accepted: Module._uno_input_stat(0), refused: Module._uno_input_stat(1) })`;

// Waits until no frame is outstanding and the last frame came after `presented`.
async function painted(browser, presented) {
  await browser.waitFor(`unoHost.presented > ${presented} && !unoHost.frameRequested`, 'next paint');
}

// One layout of the host: `offset` and `scale` are applied as CSS margin and transform, so the
// page maps a DIP point to client px through them; input.js must undo both.
function layout(offset, scale) {
  return (p) => ({ x: offset.x + p.x * scale, y: offset.y + p.y * scale });
}

async function mouse(browser, type, at, extra = {}) {
  await browser.send('Input.dispatchMouseEvent', { type, x: at.x, y: at.y, button: 'none', ...extra });
}

async function tap(browser, at, pointerType) {
  if (pointerType === 'touch') {
    await browser.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: at.x, y: at.y, id: 3 }] });
    await browser.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    return;
  }
  await mouse(browser, 'mouseMoved', at, { pointerType });
  await mouse(browser, 'mousePressed', at, { button: 'left', buttons: 1, clickCount: 1, pointerType });
  await mouse(browser, 'mouseReleased', at, { button: 'left', buttons: 0, clickCount: 1, pointerType });
}

async function key(browser, code, keyName, vk, { modifiers = 0, autoRepeat = false } = {}) {
  await browser.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', code, key: keyName, windowsVirtualKeyCode: vk, modifiers, autoRepeat });
  await browser.send('Input.dispatchKeyEvent', { type: 'keyUp', code, key: keyName, windowsVirtualKeyCode: vk, modifiers });
}

async function routingLayout(ctx, report, browser, label, place) {
  const read = () => browser.evaluate(STATE);
  // Mouse, touch and pen each click once and paint.
  for (const device of ['mouse', 'touch', 'pen']) {
    const before = await read();
    await tap(browser, place(BUTTON), device);
    await painted(browser, before.presented);
    const after = await read();
    report.check(`${label}.${device}.click_once`, after.clicks - before.clicks === 1, `${before.clicks} -> ${after.clicks}`);
    report.check(`${label}.${device}.capture_released`, after.stats.captures - before.stats.captures === 1
      && after.stats.releases - before.stats.releases === 1 && after.captured.length === 0 && !after.domCapture, JSON.stringify(after.stats));
    report.check(`${label}.${device}.next_paint`, after.presented > before.presented, `${before.presented} -> ${after.presented}`);
  }

  // Capture survives a drag outside the host and is released on the outside release.
  {
    const before = await read();
    await mouse(browser, 'mouseMoved', place(BUTTON));
    await mouse(browser, 'mousePressed', place(BUTTON), { button: 'left', buttons: 1, clickCount: 1 });
    // Moves are rAF-aligned: wait for the outside move to reach the module.
    const sent = (await read()).stats.sent;
    await mouse(browser, 'mouseMoved', OUTSIDE, { button: 'left', buttons: 1 });
    await browser.waitFor(`unoHost.input.stats.sent > ${sent}`, 'outside move routed');
    const held = await read();
    report.check(`${label}.capture.held_outside`, held.domCapture && held.captured.includes(1), JSON.stringify({ dom: held.domCapture, captured: held.captured }));
    await mouse(browser, 'mouseReleased', OUTSIDE, { button: 'left', buttons: 0, clickCount: 1 });
    await sleep(50);
    const after = await read();
    report.check(`${label}.capture.released_outside`, after.captured.length === 0 && !after.domCapture && after.stats.lost === before.stats.lost, JSON.stringify(after.stats));
    // Core gap (button.rs, deviation 06-09): IsPressed is not tracked on captured moves, so the
    // outside release may still click. Recorded, not asserted.
    report.fact(`${label}.capture.outside_release_clicks`, after.clicks - before.clicks);
    await mouse(browser, 'mouseMoved', place({ x: 300, y: 300 }));
  }

  // Touch cancellation releases capture without a click.
  {
    const before = await read();
    await browser.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: place(BUTTON).x, y: place(BUTTON).y, id: 4 }] });
    const held = await read();
    await browser.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
    await sleep(50);
    const after = await read();
    report.check(`${label}.cancel.releases_without_click`, held.captured.length === 1 && after.captured.length === 0
      && after.clicks === before.clicks && after.stats.releases > held.stats.releases, JSON.stringify({ held: held.captured, after: after.captured, clicks: after.clicks - before.clicks }));
  }

  // The wheel scrolls in the DOM direction.
  {
    const before = await read();
    await mouse(browser, 'mouseMoved', place(SCROLL));
    await mouse(browser, 'mouseWheel', place(SCROLL), { deltaX: 0, deltaY: 120 });
    await browser.waitFor(`Module._uno_diag_scroll() > ${before.scroll}`, 'scroll down');
    await sleep(300);
    const down = await read();
    await mouse(browser, 'mouseWheel', place(SCROLL), { deltaX: 0, deltaY: -120 });
    await browser.waitFor(`Module._uno_diag_scroll() < ${down.scroll}`, 'scroll up');
    await sleep(300);
    const up = await read();
    report.check(`${label}.wheel.direction`, down.scroll > before.scroll && up.scroll < down.scroll, `${before.scroll} -> ${down.scroll} -> ${up.scroll}`);
  }

  // Tab and Shift+Tab move focus; a repeated key routes once per event.
  {
    await tap(browser, place(BUTTON), 'mouse');
    await sleep(50);
    const start = await read();
    report.check(`${label}.focus.start`, FOCUS[start.focus] === 'DiagButton', FOCUS[start.focus]);
    await key(browser, 'Tab', 'Tab', 9);
    const tab = await read();
    report.check(`${label}.focus.tab`, FOCUS[tab.focus] === 'DiagText', FOCUS[tab.focus]);
    await key(browser, 'Tab', 'Tab', 9, { modifiers: 8 });
    const back = await read();
    report.check(`${label}.focus.shift_tab`, FOCUS[back.focus] === 'DiagButton', FOCUS[back.focus]);
    const sent = back.stats.sent;
    await browser.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', code: 'Tab', key: 'Tab', windowsVirtualKeyCode: 9 });
    await browser.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', code: 'Tab', key: 'Tab', windowsVirtualKeyCode: 9, autoRepeat: true });
    await browser.send('Input.dispatchKeyEvent', { type: 'keyUp', code: 'Tab', key: 'Tab', windowsVirtualKeyCode: 9 });
    const repeat = await read();
    report.check(`${label}.key.repeat_routes`, repeat.stats.sent - sent === 3 && repeat.refused === back.refused && FOCUS[repeat.focus] !== 'DiagText',
      `sent +${repeat.stats.sent - sent} focus ${FOCUS[repeat.focus]}`);
    await key(browser, 'F12', 'F12', 123);
    const shortcut = await read();
    report.check(`${label}.key.browser_shortcut_not_routed`, shortcut.stats.shortcuts > repeat.stats.shortcuts && shortcut.stats.sent === repeat.stats.sent);
  }
}

async function invalidPackets(report, browser, label) {
  const before = await browser.evaluate(STATE);
  const results = await browser.evaluate(`(() => {
    const t = performance.now(), P = (k, id, dev, x, y, st, b, m, pr, tw, w, mode, time) => Module._uno_input_pointer(k, id, dev, x, y, st, b, m, pr, 0, 0, tw, 0, 0, w, mode, time);
    return {
      control: P(3, 1, 2, 5, 5, 65536, -1, 0, 0, 0, 0, 0, t),
      kind: P(99, 1, 2, 640, 400, 65537, 0, 0, 0.5, 0, 0, 0, t),
      device: P(4, 1, 7, 640, 400, 65537, 0, 0, 0.5, 0, 0, 0, t),
      nan: P(4, 1, 2, NaN, 400, 65537, 0, 0, 0.5, 0, 0, 0, t),
      inf: P(4, 1, 2, 640, Infinity, 65537, 0, 0, 0.5, 0, 0, 0, t),
      pressure: P(4, 1, 2, 640, 400, 65537, 0, 0, 7, 0, 0, 0, t),
      bits: P(4, 1, 2, 640, 400, 65537 | 128, 0, 0, 0.5, 0, 0, 0, t),
      twist: P(4, 1, 2, 640, 400, 65537, 0, 0, 0.5, 400, 0, 0, t),
      wheelMode: P(6, 1, 2, 710, 575, 65536, -1, 0, 0, 0, 100, 9, t),
      wheelNaN: P(6, 1, 2, 710, 575, 65536, -1, 0, 0, 0, NaN, 0, t),
      time: P(4, 1, 2, 640, 400, 65537, 0, 0, 0.5, 0, 0, 0, NaN),
      negativeTime: P(4, 1, 2, 640, 400, 65537, 0, 0, 0.5, 0, 0, 0, -5),
      keyZero: Module._uno_input_key(10, 0, 0, 0, t),
      keyRange: Module._uno_input_key(10, 300, 0, 0, t),
      keyKind: Module._uno_input_key(4, 9, 0, 0, t),
      keyMods: Module._uno_input_key(10, 9, 99, 0, t),
      window: Module._uno_input_window(3, t),
    };
  })()`);
  await browser.evaluate('unoHost.dispatchSignals(), true');
  await sleep(100);
  const after = await browser.evaluate(STATE);
  const refused = Object.entries(results).filter(([k, v]) => k !== 'control' && v !== -1);
  report.check(`${label}.invalid.control_accepted`, results.control === 0 || results.control === 1, `control=${results.control}`);
  report.check(`${label}.invalid.all_refused`, refused.length === 0, JSON.stringify(results));
  report.check(`${label}.invalid.no_state_change`, after.clicks === before.clicks && after.focus === before.focus
    && after.scroll === before.scroll && after.captured.length === 0, JSON.stringify({ before: [before.clicks, before.focus, before.scroll], after: [after.clicks, after.focus, after.scroll] }));
  report.check(`${label}.invalid.refusals_counted`, after.refused - before.refused === Object.keys(results).length - 1, `${before.refused} -> ${after.refused}`);
}

async function routingCell(ctx, report, backend, dpr) {
  const label = `routing.${backend}@${dpr}`;
  const browser = await boot(ctx, report, { backend, dpr, label });
  await routingLayout(ctx, report, browser, `${label}.natural`, layout({ x: 0, y: 0 }, 1));
  // Offset and CSS-scaled host: the page maps through the host rect.
  await browser.evaluate(`(() => { const h = document.getElementById('uno-host'); h.style.marginLeft = '37px'; h.style.marginTop = '23px';
    h.style.transformOrigin = '0 0'; h.style.transform = 'scale(0.75)'; })(), true`);
  await routingLayout(ctx, report, browser, `${label}.offset_scaled`, layout({ x: 37, y: 23 }, 0.75));
  await invalidPackets(report, browser, label);
  const errors = browser.errors().filter((e) => !SURFACE_DIAGNOSTIC.test(e ?? ''));
  report.check(`${label}.no_console_errors`, errors.length === 0, errors.join(' | '));
  report.fact(`${label}.stats`, await browser.evaluate('unoHost.input.stats'));
  await browser.evaluate('unoHost.teardown(), true');
}

async function runRouting(ctx, report) {
  for (const backend of ['raster', 'webgl']) {
    for (const dpr of [1, 2]) {
      await routingCell(ctx, report, backend, dpr);
      while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
    }
  }
}

export async function run(ctx) {
  const { report } = ctx;
  const cases = ctx.case ? [ctx.case] : CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown input-fonts case ${c}; expected ${CASES.join(', ')}`);
  ctx.pkg ??= await diagnosticPackage(ctx, report);
  report.check('package.same_build', ctx.pkg.manifest.source_digest === ctx.pkg.digest, `build=${ctx.pkg.manifest.build_id}`);
  report.check('package.input_script', ctx.pkg.manifest.optional_scripts.includes('input.js'), ctx.pkg.manifest.optional_scripts.join(','));
  report.fact('build_id', ctx.pkg.manifest.build_id);
  report.fact('revision', ctx.pkg.manifest.revision);
  const runners = { routing: runRouting };
  for (const c of cases) await runners[c](ctx, report);
}
