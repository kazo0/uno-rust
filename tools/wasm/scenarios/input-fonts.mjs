// input-fonts (10-04): real controls driven by trusted DOM input, and the committed font set.
//
//   node tools/wasm/test.mjs input-fonts [--case NAME] --timeout-ms N
//
// Cases (all by default):
//   routing   raster and WebGL2 at DPR 1 and 2, each with the host at its natural rect and then
//             offset and CSS-scaled: mouse, touch and pen taps click the Fluent Button once each
//             and paint, capture holds through a drag outside the host and releases there without
//             a click, touch cancellation does too, two fingers arrive as two pointers and do not
//             zoom the page, the wheel scrolls in the DOM direction, Tab
//             and Shift+Tab move focus, a repeated key routes, browser shortcuts stay with the
//             browser, and invalid packets change nothing.
//   editing   raster and WebGL2: plain text, a typed key, emoji and IME composition insert once;
//             cancellation and blur leave the text; both final composition event orders commit once;
//             malformed, oversized and lone-surrogate transfers are refused; trusted copy, cut and
//             paste go through one event-scoped buffer; a denied or untrusted paste and a paste
//             with focus elsewhere change nothing although the core holds an older copy; no text
//             payload reaches the console.
//   fonts     the committed font package against the Desktop export: the manifest accounts for
//             every shipped font byte with its committed SHA-256, and at raster/WebGL2 x DPR 1/2 the
//             browser's shared corpus export (shaping, layout, baselines, Skia metrics, symbols,
//             fallback) equals `target/wasm/evidence/input-fonts/desktop-metrics.json` (written by
//             `cargo test -p catalog --test browser_metrics` from the same source digest) exactly, three
//             repeats each. A package copy with one corrupt font byte must not start; its page
//             shows a message and calls nothing in the module again.
//   page      raster at DPR 1: the page takes the keyboard before any click, the browser's context
//             menu stays closed, Shift+Insert pastes once from the system clipboard, Shift+Delete
//             cuts once to it, keys without a code and edits that arrive only as input reach the core once, committed IME text
//             leaves the hidden textarea, and the DPR media query is well formed. A composition that
//             the core ends (the focus goes to a Button, to another box or to a PasswordBox, or other
//             code sets the text, also inside of a composition event) ends in the browser too: nothing
//             more of it reaches the core, and the next one commits once.
//
// Runs the Diagnostic package (tools/wasm/build.ps1 -Mode Diagnostic), rebuilt when stale. Input
// is trusted CDP input (Input.dispatchMouseEvent/TouchEvent/KeyEvent), so the page sees the same
// DOM events a user produces. Control outcomes come from diagnostic exports, never from the request.
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';

import { argumentsScript } from './catalog.mjs';

const CASES = ['routing', 'editing', 'fonts', 'page'];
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

const diagnosticPackage = (ctx) => ctx.packageFor('Diagnostic');

export async function prepare(ctx) {
  ctx.pkg = await diagnosticPackage(ctx, ctx.report);
}

async function boot(ctx, report, { backend, dpr, label, args = [] }) {
  const { dir, manifest } = ctx.pkg;
  const { server, port } = await ctx.serve(dir, manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  // The live window now follows the viewport (F3); the controls scene asserts the fixed
  // 1024x720 window, so pin the viewport to exactly that.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor: dpr, mobile: false });
  if (args.length) await browser.send('Page.addScriptToEvaluateOnNewDocument', { source: argumentsScript(args) });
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
    report.check(`${label}.capture.outside_release_does_not_click`, after.clicks === before.clicks, `${before.clicks} -> ${after.clicks}`);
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

  // Two fingers at once (13-10): each one is a pointer of its own, and the browser does not zoom its page.
  {
    const before = await read();
    const fingers = (type, way) => browser.send('Input.dispatchTouchEvent', { type, touchPoints: [[-30 - way, 5], [30 + way, 6]]
      .map(([x, id]) => ({ ...place({ x: BUTTON.x + x, y: BUTTON.y }), id })) });
    await fingers('touchStart', 0);
    const held = await read();
    report.check(`${label}.two_fingers.both_captured`, held.captured.length === 2 && held.stats.captures - before.stats.captures === 2, JSON.stringify(held.captured));
    for (let way = 15; way <= 120; way += 15) { await fingers('touchMove', way); await sleep(20); }
    // Both are beside the button now, so the release does not click.
    await browser.waitFor(`unoHost.input.stats.sent >= ${held.stats.sent + 2}`, 'moves of both fingers');
    await browser.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await sleep(50);
    const after = await read();
    const zoom = await browser.evaluate('visualViewport.scale');
    report.check(`${label}.two_fingers.none_refused`, after.stats.refused === before.stats.refused && after.refused === before.refused, `${before.refused} -> ${after.refused}`);
    report.check(`${label}.two_fingers.both_released`, after.captured.length === 0 && after.stats.releases - before.stats.releases === 2
      && after.stats.lost === before.stats.lost && after.clicks === before.clicks, JSON.stringify(after.stats));
    report.check(`${label}.two_fingers.no_page_zoom`, zoom === 1, `scale=${zoom}`);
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

// FNV-1a over UTF-16 code units: the value check without the text crossing into logs.
function fnv(text) {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return hash;
}

const TEXT_STATE = `({ len: Module._uno_diag_text_len(), hash: Module._uno_diag_text_hash() >>> 0, selection: Module._uno_diag_selection(),
  focus: Module._uno_diag_focus(), stats: Object.assign({}, unoHost.input.stats), active: document.activeElement && document.activeElement.id,
  ime: [0, 1, 2, 3, 4, 6].map((f) => Module._uno_ime_state(f)),
  sink: ['left', 'top', 'height'].map((side) => parseFloat(document.getElementById('uno-input').style[side])) })`;

// The hidden text field stands at the caret rectangle of the module, inside the TextBox (560, 440, 300 x 36).
const sinkAtCaret = ({ ime, sink }) => ime[0] === 1 && ime[1] > 560 && ime[1] < 860 && ime[2] > 440 && ime[2] + ime[4] < 476
  && [ime[1], ime[2], ime[4]].every((value, i) => Math.abs(value - sink[i]) < 0.01);

async function editingCell(ctx, report, backend) {
  const label = `editing.${backend}`;
  const browser = await boot(ctx, report, { backend, dpr: 1, label });
  const read = () => browser.evaluate(TEXT_STATE);
  let expected = '';
  const expectValue = async (name, value, detail = '') => {
    expected = value;
    await browser.waitFor(`(Module._uno_diag_text_hash() >>> 0) === ${fnv(value)}`, name).catch(() => {});
    const s = await read();
    report.check(`${label}.${name}`, s.len === value.length && s.hash === fnv(value),
      `len=${s.len} want=${value.length} hash=${s.hash} caret=${s.selection >>> 16}+${s.selection & 0xffff} ${detail}`);
    return s;
  };
  const keyDown = (code, keyName, vk, modifiers = 0, commands) => browser.send('Input.dispatchKeyEvent',
    { type: 'rawKeyDown', code, key: keyName, windowsVirtualKeyCode: vk, modifiers, ...(commands ? { commands } : {}) });
  const keyUp = (code, keyName, vk, modifiers = 0) => browser.send('Input.dispatchKeyEvent', { type: 'keyUp', code, key: keyName, windowsVirtualKeyCode: vk, modifiers });
  const shortcut = async (code, keyName, vk, command) => { await keyDown(code, keyName, vk, 2, command ? [command] : undefined); await keyUp(code, keyName, vk, 2); await sleep(50); };

  // Focus through a user gesture: the TextBox has focus and the textarea follows it.
  await tap(browser, TEXT, 'mouse');
  await sleep(100);
  const focused = await read();
  report.check(`${label}.focus`, focused.focus === 2 && focused.active === 'uno-input' && focused.ime[0] === 1, JSON.stringify({ focus: focused.focus, active: focused.active, ime: focused.ime }));

  report.check(`${label}.ime.at_caret_of_empty_box`, sinkAtCaret(focused), JSON.stringify({ ime: focused.ime, sink: focused.sink }));

  // Plain text, a typed key (keydown routed and its character inserted once) and an emoji.
  await browser.send('Input.insertText', { text: 'ab' });
  await expectValue('plain_text_once', 'ab');
  // The caret has its new place after the frame, and no input call follows it.
  await sleep(100);
  const typed = await read();
  report.check(`${label}.ime.at_caret_after_the_frame`, sinkAtCaret(typed) && typed.sink[0] > focused.sink[0],
    JSON.stringify({ ime: typed.ime, sink: typed.sink, before: focused.sink }));
  await browser.send('Input.dispatchKeyEvent', { type: 'keyDown', code: 'KeyC', key: 'c', text: 'c', windowsVirtualKeyCode: 67 });
  await browser.send('Input.dispatchKeyEvent', { type: 'keyUp', code: 'KeyC', key: 'c', windowsVirtualKeyCode: 67 });
  await expectValue('typed_key_once', 'abc');
  await browser.send('Input.insertText', { text: '\u{1F600}' });
  await expectValue('emoji_once', 'abc\u{1F600}');

  // IME composition commits once; an emptied composition cancels; blur cancels.
  const beforeIme = await read();
  await browser.send('Input.imeSetComposition', { text: 'k', selectionStart: 1, selectionEnd: 1 });
  await browser.send('Input.imeSetComposition', { text: '\u304B', selectionStart: 1, selectionEnd: 1 });
  await sleep(50);
  const composing = await read();
  report.check(`${label}.composition.uncommitted_while_open`, composing.hash === fnv(expected), `len=${composing.len}`);
  await browser.send('Input.insertText', { text: '\u304B' });
  const committed = await expectValue('composition.commit_once', 'abc\u{1F600}\u304B');
  report.check(`${label}.composition.counts`, committed.stats.starts - beforeIme.stats.starts === 1 && committed.stats.commits - beforeIme.stats.commits === 1
    && committed.stats.updates - beforeIme.stats.updates >= 2, JSON.stringify(committed.stats));
  report.check(`${label}.composition.ime_followed_caret`, committed.ime[0] === 1 && committed.ime[5] > focused.ime[5], JSON.stringify(committed.ime));
  await browser.send('Input.imeSetComposition', { text: 'x', selectionStart: 1, selectionEnd: 1 });
  await browser.send('Input.imeSetComposition', { text: '', selectionStart: 0, selectionEnd: 0 });
  await sleep(50);
  const cancelled = await expectValue('composition.cancel_unchanged', expected);
  report.check(`${label}.composition.cancel_counted`, cancelled.stats.cancels > committed.stats.cancels, JSON.stringify(cancelled.stats));
  // Blur closes an open composition exactly once: the browser either commits it (Chrome) or
  // leaves it open, and then the host cancels it. Never both, never neither.
  const beforeBlur = await read();
  await browser.send('Input.imeSetComposition', { text: 'y', selectionStart: 1, selectionEnd: 1 });
  await browser.evaluate('document.getElementById("uno-input").blur(), true');
  await sleep(50);
  const blurred = await read();
  const blurCommits = blurred.stats.commits - beforeBlur.stats.commits, blurCancels = blurred.stats.cancels - beforeBlur.stats.cancels;
  report.fact(`${label}.composition.blur_outcome`, blurCommits ? 'browser-commit' : 'host-cancel');
  report.check(`${label}.composition.blur_closes_once`, blurCommits + blurCancels === 1 && !(await browser.evaluate('unoHost.input.composing')),
    `commits=${blurCommits} cancels=${blurCancels}`);
  await expectValue('composition.blur_no_duplicate', blurCommits ? expected + 'y' : expected);
  await tap(browser, TEXT, 'mouse');
  await keyDown('End', 'End', 35); await keyUp('End', 'End', 35);
  await sleep(50);
  const refocused = await read();
  report.check(`${label}.refocus_caret_at_end`, refocused.focus === 2 && refocused.selection === (expected.length << 16),
    `focus=${refocused.focus} caret=${refocused.selection >>> 16}+${refocused.selection & 0xffff} len=${refocused.len}`);

  // Both final event orders (synthetic, logic level): compositionend before or after the input.
  for (const [order, char] of [['end-then-input', 'q'], ['input-then-end', 'r']]) {
    await browser.evaluate(`(() => {
      const t = document.getElementById('uno-input');
      t.dispatchEvent(new CompositionEvent('compositionstart', { data: '' }));
      t.dispatchEvent(new CompositionEvent('compositionupdate', { data: '${char}' }));
      const before = new InputEvent('beforeinput', { inputType: 'insertCompositionText', data: '${char}', isComposing: true, cancelable: false });
      const input = new InputEvent('input', { inputType: 'insertCompositionText', data: '${char}', isComposing: ${order === 'input-then-end'} });
      const end = new CompositionEvent('compositionend', { data: '${char}' });
      t.dispatchEvent(before);
      if ('${order}' === 'end-then-input') { t.dispatchEvent(end); t.dispatchEvent(input); } else { t.dispatchEvent(input); t.dispatchEvent(end); }
    })(), true`);
    await expectValue(`composition.order.${order}`, expected + char);
  }

  // Malformed transfers are refused with no change.
  const malformed = await browser.evaluate(`(() => {
    const t = performance.now(), stage = (units) => { const p = Module._uno_input_text_buffer(units.length); new Uint16Array(Module.HEAPU8.buffer, p, units.length).set(units); };
    const r = {};
    stage([0x61]); r.mismatch = Module._uno_input_text(12, 2, 0, 0, t);
    stage([0xD800]); r.loneSurrogate = Module._uno_input_text(12, 1, 0, 0, t);
    stage([0x61, 0x62]); r.caretPastEnd = Module._uno_input_text(14, 2, 1, 5, t);
    stage([0x61, 0xD83D, 0xDE00]); r.caretSplitsPair = Module._uno_input_text(14, 3, 2, 0, t);
    stage([0x61]); r.kind = Module._uno_input_text(4, 1, 0, 0, t);
    stage([0x61]); r.time = Module._uno_input_text(12, 1, 0, 0, NaN);
    r.emptyChar = Module._uno_input_text(12, 0, 0, 0, t);
    r.oversizedBuffer = Module._uno_input_text_buffer(512 * 1024 + 1);
    r.oversizedPaste = Module._uno_clipboard_command(3, 512 * 1024 + 1, t);
    r.copyWithText = (stage([0x61]), Module._uno_clipboard_command(1, 1, t));
    r.unknownCommand = Module._uno_clipboard_command(9, 0, t);
    return r;
  })()`);
  await browser.evaluate('unoHost.dispatchSignals(), true');
  report.check(`${label}.malformed.refused`, Object.values(malformed).every((v) => v === -1 || v === 0) && malformed.oversizedBuffer === 0
    && Object.entries(malformed).filter(([k]) => k !== 'oversizedBuffer').every(([, v]) => v === -1), JSON.stringify(malformed));
  await expectValue('malformed.no_change', expected);

  // Trusted copy, cut and paste through one event-scoped buffer.
  await shortcut('KeyA', 'a', 65);
  const selected = await read();
  report.check(`${label}.clipboard.select_all`, selected.selection === expected.length, `selection=${selected.selection >>> 16}+${selected.selection & 0xffff}`);
  await shortcut('KeyC', 'c', 67, 'copy');
  const copied = await expectValue('clipboard.copy_keeps_text', expected);
  report.check(`${label}.clipboard.copy_once`, copied.stats.copies - selected.stats.copies === 1 && copied.stats.clipboardKeys - selected.stats.clipboardKeys === 1, JSON.stringify(copied.stats));
  const full = expected;
  await shortcut('KeyX', 'x', 88, 'cut');
  const cut = await expectValue('clipboard.cut_removes', '');
  report.check(`${label}.clipboard.cut_once`, cut.stats.cuts - copied.stats.cuts === 1, JSON.stringify(cut.stats));
  await shortcut('KeyV', 'v', 86, 'paste');
  const pasted = await expectValue('clipboard.paste_restores', full);
  report.check(`${label}.clipboard.paste_once`, pasted.stats.pastes - cut.stats.pastes === 1, JSON.stringify(pasted.stats));

  // Denied and untrusted pastes change neither value nor selection, although the core's own
  // clipboard still holds the earlier copy (stale local data).
  await shortcut('KeyA', 'a', 65);
  const held = await read();
  const denied = await browser.evaluate(`(() => {
    const t = performance.now(), noop = () => {};
    unoHost.input.clipboardEvent(3, { isTrusted: true, preventDefault: noop, timeStamp: t, clipboardData: { types: [], getData: () => '' } });
    unoHost.input.clipboardEvent(3, { isTrusted: true, preventDefault: noop, timeStamp: t, clipboardData: null });
    unoHost.input.clipboardEvent(2, { isTrusted: true, preventDefault: noop, timeStamp: t, clipboardData: { setData() { throw new Error('denied'); } } });
    const dt = new DataTransfer(); dt.setData('text/plain', 'untrusted');
    document.getElementById('uno-input').dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    return Object.assign({}, unoHost.input.stats);
  })()`);
  await sleep(50);
  const afterDenied = await read();
  report.check(`${label}.clipboard.denied_counted`, denied.denied - held.stats.denied === 3 && denied.untrusted - held.stats.untrusted === 1, JSON.stringify(denied));
  report.check(`${label}.clipboard.denied_no_change`, afterDenied.hash === held.hash && afterDenied.selection === held.selection,
    `len=${afterDenied.len} selection=${afterDenied.selection} was ${held.selection}`);

  // A paste while another control has focus does not reach the text.
  await tap(browser, BUTTON, 'mouse');
  await sleep(50);
  const away = await read();
  await shortcut('KeyV', 'v', 86, 'paste');
  const afterAway = await read();
  report.check(`${label}.clipboard.focus_elsewhere_no_change`, away.focus === 1 && afterAway.hash === away.hash, `focus=${away.focus} len=${afterAway.len}`);

  // Payloads never reach diagnostics.
  const lines = browser.consoleLines().concat(browser.errors());
  const leaked = lines.filter((l) => /abc|\u304B|untrusted|\u{1F600}/u.test(l ?? ''));
  report.check(`${label}.no_payload_in_console`, leaked.length === 0, `${leaked.length} lines`);
  const errors = browser.errors().filter((e) => !SURFACE_DIAGNOSTIC.test(e ?? ''));
  report.check(`${label}.no_console_errors`, errors.length === 0, errors.join(' | '));
  report.fact(`${label}.stats`, (await read()).stats);
  await browser.evaluate('unoHost.teardown(), true');
}

async function runEditing(ctx, report) {
  for (const backend of ['raster', 'webgl']) {
    await editingCell(ctx, report, backend);
    while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
  }
}

// fresh = 1 is the Desktop test's procedure; 0 measures over the app's live, warm font state.
const METRICS = (fresh) => `(() => { const n = Module._uno_diag_metrics(${fresh}), p = Module._uno_diag_metrics_ptr();
  return n ? new TextDecoder().decode(Module.HEAPU8.slice(p, p + n)) : ''; })()`;

// Raw numeric and discrete deltas between two metric trees (first `limit` differences).
function deltas(a, b, path = '', out = [], limit = 20) {
  if (out.length >= limit) return out;
  if (typeof a === 'number' && typeof b === 'number') {
    if (a !== b) out.push(`${path}: desktop ${a} browser ${b} (delta ${b - a})`);
  } else if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) out.push(`${path}: length desktop ${a.length} browser ${b.length}`);
    for (let i = 0; i < Math.min(a.length, b.length); i++) deltas(a[i], b[i], `${path}[${i}]`, out, limit);
  } else if (a && b && typeof a === 'object' && typeof b === 'object') {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) deltas(a[k], b[k], `${path}.${a.id ?? a.path ?? ''}${k}`, out, limit);
  } else if (a !== b) out.push(`${path}: desktop ${JSON.stringify(a)} browser ${JSON.stringify(b)}`);
  return out;
}

async function runFonts(ctx, report) {
  const file = join(ctx.repo, 'target/wasm/evidence/input-fonts/desktop-metrics.json');
  report.check('fonts.desktop_export_present', existsSync(file), `${file} (cargo test -p catalog --test browser_metrics)`);
  const text = readFileSync(file, 'utf8');
  const tagged = JSON.parse(text);
  const raw = text.slice(text.indexOf('"metrics":') + '"metrics":'.length, -1);
  const sha = (b) => createHash('sha256').update(b).digest('hex');
  report.check('fonts.desktop_export_tagged', sha(raw) === tagged.metrics_sha256, tagged.metrics_sha256);
  report.check('fonts.desktop_same_source', tagged.source_digest === ctx.pkg.manifest.source_digest, `desktop ${tagged.source_digest || 'no digest'} package ${ctx.pkg.manifest.source_digest}`);
  report.fact('fonts.desktop_metrics_sha256', tagged.metrics_sha256);

  // The manifest accounts for every shipped font byte, with the committed hashes.
  const files = ctx.pkg.manifest.package_files;
  const fonts = files.filter((f) => f.font);
  const desktopFonts = tagged.metrics.fonts;
  report.check('fonts.manifest_faces', fonts.length === 8 && fonts.every((f, i) => f.path === desktopFonts[i].path && f.sha256 === desktopFonts[i].sha256
    && f.bytes === desktopFonts[i].bytes && f.bytes > 0), JSON.stringify(fonts.map((f) => [f.path, f.bytes])));
  const dataBytes = readFileSync(join(ctx.pkg.dir, 'catalog.data')).length;
  report.check('fonts.manifest_accounts_for_data', files.reduce((n, f) => n + f.bytes, 0) === dataBytes, `${dataBytes} bytes`);

  for (const backend of ['raster', 'webgl']) {
    for (const dpr of [1, 2]) {
      const label = `fonts.${backend}@${dpr}`;
      const browser = await boot(ctx, report, { backend, dpr, label });
      // The live app state first (recorded, not asserted), then the Desktop procedure.
      const live = await browser.evaluate(METRICS(0), 60_000);
      const liveDiffs = live === raw ? [] : deltas(tagged.metrics, JSON.parse(live), '', [], 40);
      report.fact(`${label}.live_state_deltas`, liveDiffs);
      for (let repeat = 1; repeat <= 3; repeat++) {
        const json = await browser.evaluate(METRICS(1), 60_000);
        const same = json === raw;
        let detail = `${json.length} bytes sha ${sha(json).slice(0, 16)}`;
        if (!same) {
          let browserTree = null;
          try { browserTree = JSON.parse(json); } catch { /* reported below */ }
          const diffs = browserTree ? deltas(tagged.metrics, browserTree) : ['browser export is not JSON'];
          writeFileSync(join(ctx.evidence, `${label}.metrics.json`), json);
          detail += ` deltas: ${diffs.join(' | ')}`;
        }
        report.check(`${label}.repeat${repeat}.equals_desktop`, same, detail);
      }
      const errors = browser.errors().filter((e) => !SURFACE_DIAGNOSTIC.test(e ?? ''));
      report.check(`${label}.no_console_errors`, errors.length === 0, errors.join(' | '));
      await browser.evaluate('unoHost.teardown(), true');
      while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
    }
  }

  // Control: one corrupt font byte in an isolated package copy stops startup before layout.
  const copy = join(ctx.evidence, 'corrupt-font-package');
  rmSync(copy, { recursive: true, force: true });
  mkdirSync(copy, { recursive: true });
  for (const name of readdirSync(ctx.pkg.dir)) copyFileSync(join(ctx.pkg.dir, name), join(copy, name));
  // The packager's own metadata (in catalog.js) places each file in catalog.data.
  const glue = readFileSync(join(copy, 'catalog.js'), 'utf8');
  const placed = glue.match(/filename:"\/package\/Fonts\/OpenSans-Regular\.ttf",start:(\d+),end:(\d+)/);
  report.check('fonts.control.face_located', placed !== null, placed ? `${placed[1]}..${placed[2]}` : 'no packager entry');
  const data = readFileSync(join(copy, 'catalog.data'));
  data[Number(placed[1]) + 1000] ^= 0x01;
  writeFileSync(join(copy, 'catalog.data'), data);
  const { server, port } = await ctx.serve(copy, ctx.pkg.manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/` }, 60_000);
  const end = Date.now() + WAIT_MS;
  let rejected = [];
  while (Date.now() < end && rejected.length === 0) {
    rejected = browser.errors().filter((e) => /FONT_HASH_MISMATCH Fonts\/OpenSans-Regular\.ttf/.test(e ?? ''));
    if (!rejected.length) await sleep(100);
  }
  await sleep(500);
  const state = await browser.evaluate('({ presented: typeof unoHost === "undefined" ? -1 : unoHost.presented, frame: typeof Module._uno_frame_width === "function" ? Module._uno_frame_width() : -1 })');
  report.check('fonts.control.corrupt_face_rejected', rejected.length === 1, rejected[0] ?? browser.errors().slice(0, 3).join(' | '));
  report.check('fonts.control.no_layout_or_frame', state.presented === 0 && state.frame === 0, JSON.stringify(state));
  const shown = await browser.evaluate(`(() => { const h = document.getElementById('uno-host');
    return { started: unoHost.started, role: h.getAttribute('role'), text: h.innerText.trim() }; })()`);
  const repeats = browser.consoleLines().concat(browser.errors()).filter((l) => /drain failed/.test(l ?? ''));
  const all = collector(report);
  all.check('fonts.control.page_not_started', shown.started === false, `started=${shown.started}`);
  all.check('fonts.control.message_shown', shown.role === 'alert' && /could not start/.test(shown.text), JSON.stringify(shown));
  all.check('fonts.control.no_core_call_repeats', repeats.length === 0, `${repeats.length} lines: ${repeats[0] ?? ''}`);
  all.finish();
  rmSync(copy, { recursive: true, force: true });
}

// `report.check` stops at the first failure. This runs every check of a group and then reports all
// of them, failures last, so one build shows each failing check.
function collector(report) {
  const results = [];
  const check = (name, ok, detail = '') => results.push([name, Boolean(ok), detail]);
  return {
    check,
    // A step that throws fails its own check only.
    async step(name, run) { try { await run(); } catch (e) { check(name, false, e.message); } },
    finish() {
      let failure = null;
      for (const r of results.filter(([, ok]) => ok).concat(results.filter(([, ok]) => !ok))) {
        try { report.check(...r); } catch (e) { failure ??= e; }
      }
      if (failure) throw failure;
    },
  };
}

// Records the DOM events the page saw and every key the page sent to the module, so a check that
// expects nothing can prove its event arrived. `menus` holds `defaultPrevented` as `window` saw it.
const RECORD = `(() => {
  const seen = window.__seen = { keys: [], dom: {}, menus: [], queries: [] };
  for (const type of ['keydown', 'keyup', 'beforeinput', 'paste', 'copy', 'cut'])
    window.addEventListener(type, (e) => { const k = type === 'beforeinput' ? e.inputType : type; seen.dom[k] = (seen.dom[k] ?? 0) + 1; }, true);
  window.addEventListener('contextmenu', (e) => seen.menus.push(e.defaultPrevented));
  const send = Module._uno_input_key;
  Module._uno_input_key = (kind, vk, ...rest) => { seen.keys.push(kind === 10 ? vk : -vk); return send(kind, vk, ...rest); };
  const media = window.matchMedia;
  window.matchMedia = (query) => { seen.queries.push(query); return media.call(window, query); };
})(), true`;

// Records the kind of every text packet. `__during` holds a kind: right after that packet, and before
// the page looks at the module again, other code puts "Z" in the box, as a handler of an app can.
// `__last` is the last thing the browser did: put text in the textarea (input), or leave it (blur).
const TEXT_KINDS = `(() => {
  const send = Module._uno_input_text, paste = window.__paste = () => {
    new Uint16Array(Module.HEAPU8.buffer, Module._uno_input_text_buffer(1), 1)[0] = 90;
    return Module._uno_clipboard_command(3, 1, performance.now());
  };
  window.__kinds = [];
  for (const type of ['input', 'blur']) document.getElementById('uno-input').addEventListener(type, (e) => { if (e.isTrusted) window.__last = type; });
  Module._uno_input_text = (kind, ...rest) => {
    window.__kinds.push(kind);
    const result = send(kind, ...rest);
    if (window.__during === kind) { window.__during = 0; paste(); }
    return result;
  };
})(), true`;
const [START, UPDATE, COMMIT, CANCEL] = [13, 14, 15, 16];
const COMPOSITION = `(() => { const t = document.getElementById('uno-input'), s = unoHost.input.stats;
  return { kinds: __kinds, last: window.__last, composing: unoHost.input.composing, active: document.activeElement === t, rest: t.value === ' ',
    starts: s.starts, commits: s.commits, cancels: s.cancels }; })()`;
const compose = (browser, text) => browser.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
// An input method that ends its composition late and with the whole text.
const LATE_END = `(() => { const t = document.getElementById('uno-input');
  t.dispatchEvent(new CompositionEvent('compositionupdate', { data: 'ka' }));
  t.dispatchEvent(new CompositionEvent('compositionend', { data: 'ka' }));
  t.dispatchEvent(new InputEvent('input', { inputType: 'insertCompositionText', data: 'ka' })); })(), true`;

// Opens a composition, lets `end` make the core end it, and says what is wrong with the page after it;
// then one composition of "x" must commit once. `sent` are the kinds before the end.
async function endedByTheCore(browser, end, { sent = [START, UPDATE], text = 'k' } = {}) {
  const before = await browser.evaluate(`__kinds = [], ${COMPOSITION}`);
  await compose(browser, text);
  await end();
  await sleep(100);
  const ended = await browser.evaluate(COMPOSITION);
  await browser.evaluate(LATE_END);
  await sleep(50);
  const late = await browser.evaluate(COMPOSITION);
  const quiet = (s) => JSON.stringify(s.kinds) === JSON.stringify(sent) && s.last === 'blur' && !s.composing && s.active && s.rest
    && s.starts - before.starts === 1 && s.cancels - before.cancels === 1 && s.commits === before.commits;
  return { ok: quiet(ended) && quiet(late), detail: JSON.stringify({ before, ended, late }) };
}
async function commitsOnce(browser) {
  const before = await browser.evaluate(`__kinds = [], ${COMPOSITION}`);
  await compose(browser, 'x');
  await browser.send('Input.insertText', { text: 'x' });
  await sleep(100);
  const s = await browser.evaluate(COMPOSITION);
  const count = (kind) => s.kinds.filter((k) => k === kind).length;
  return { ok: count(START) === 1 && count(COMMIT) === 1 && count(CANCEL) === 0 && s.last === 'input' && !s.composing && s.rest
    && s.starts - before.starts === 1 && s.commits - before.commits === 1 && s.cancels === before.cancels, detail: JSON.stringify({ before, s }) };
}

// Two text boxes and a PasswordBox: the TextInput page of the catalog. Box B is its empty TextBox, box A
// the one after it.
async function compositionAcrossBoxes(ctx, report, { check, step }) {
  const label = 'page.boxes';
  const browser = await boot(ctx, report, { backend: 'raster', dpr: 1, label, args: ['--scene', 'shell'] });
  await browser.evaluate(TEXT_KINDS);
  const click = async (at) => { await tap(browser, at, 'mouse'); await sleep(200); };
  const point = (id) => browser.evaluate(`({ x: Module._uno_shell_point(${id}, 0), y: Module._uno_shell_point(${id}, 1) })`);
  const focus = () => browser.evaluate('({ id: Module._uno_shell_focus(), ime: [0, 1, 2, 4].map((f) => Module._uno_ime_state(f)) })');
  // The text of the box with the focus, through the copy of the module.
  const value = async () => {
    await key(browser, 'KeyA', 'a', 65, { modifiers: 2 });
    return browser.evaluate(`(() => { const ok = Module._uno_clipboard_command(1, 0, performance.now()) === 1, p = Module._uno_clipboard_result_ptr();
      const text = ok ? new TextDecoder('utf-16le').decode(Module.HEAPU8.slice(p, p + 2 * Module._uno_clipboard_result_len())) : '';
      Module._uno_clipboard_clear(); return text; })()`);
  };
  await click(await point(3));
  await browser.waitFor('Module._uno_shell_page() === 3', 'the TextInput page');
  await sleep(500);
  const b = await point(17);
  await click(b);
  const inB = await focus();
  await key(browser, 'Tab', 'Tab', 9);
  await sleep(200);
  const inA = await focus();
  const a = { x: inA.ime[1] + 2, y: inA.ime[2] + inA.ime[3] / 2 };
  check(`${label}.setup`, inB.ime[0] === 1 && inA.ime[0] === 1 && inA.id !== inB.id && a.y > b.y, JSON.stringify({ inB, inA }));
  // The PasswordBox has no caret to report: two more tab stops, then the first point below A that takes the focus there.
  await key(browser, 'Tab', 'Tab', 9);
  await key(browser, 'Tab', 'Tab', 9);
  await sleep(200);
  const inPassword = await focus();
  await click(a); // a tap on nothing leaves the focus where it is
  let password = null;
  for (let y = a.y + 20; !password && y < 720; y += 12) {
    await tap(browser, { x: b.x, y }, 'mouse');
    if ((await focus()).id === inPassword.id) password = { x: b.x, y };
  }
  check(`${label}.setup_password`, password && inPassword.ime[0] === 0 && inPassword.id !== inA.id, JSON.stringify({ inPassword, password }));

  for (const [name, target, other] of [['next_box', b, inB.id], ['password', password, inPassword.id]]) {
    await step(`${label}.${name}`, async () => {
      await click(a);
      await value(); // selects all
      await browser.send('Input.insertText', { text: 'ab' });
      const ended = await endedByTheCore(browser, () => tap(browser, target, 'mouse'));
      const s = await focus();
      check(`${label}.${name}.ends_the_composition`, ended.ok && s.id === other && (await browser.evaluate('Module._uno_shell_text_len()')) === 0, `focus=${s.id} want=${other} ${ended.detail}`);
      const next = await commitsOnce(browser);
      const text = await value();
      check(`${label}.${name}.next_one_commits_once`, next.ok && text === (name === 'password' ? '' : 'x'), `len=${text.length} ${next.detail}`);
      await click(a);
      const old = await value();
      check(`${label}.${name}.old_text_stays`, old === 'ab', `len=${old.length}`);
      await click(b);
      await value();
      await key(browser, 'Delete', 'Delete', 46);
    });
  }
  const errors = browser.errors();
  check(`${label}.no_console_errors`, errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
  while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
}

async function runPage(ctx, report) {
  const browser = await boot(ctx, report, { backend: 'raster', dpr: 1, label: 'page' });
  const { check, step, finish } = collector(report);
  // A headless page has no focus of its own. A user's page has it, so start again with it.
  await browser.send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await browser.evaluate('window.__before = true');
  await browser.send('Page.reload');
  await browser.waitFor('!window.__before && typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', 'page start with focus', 60_000);
  await browser.evaluate(RECORD);
  report.fact('page.has_focus', await browser.evaluate('document.hasFocus()'));
  const read = () => browser.evaluate(TEXT_STATE);
  // Runs `act` and returns the DOM events seen and the keys sent (up as negative) because of it.
  const during = async (act) => {
    await browser.evaluate('__seen.keys = [], __seen.dom = {}, __seen.menus = [], __seen.queries = [], true');
    await act();
    await sleep(100);
    return browser.evaluate('__seen');
  };
  const down = (code, keyName, vk, modifiers = 0, commands = []) =>
    browser.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', code, key: keyName, windowsVirtualKeyCode: vk, modifiers, commands });
  const up = (code, keyName, vk, modifiers = 0) =>
    browser.send('Input.dispatchKeyEvent', { type: 'keyUp', code, key: keyName, windowsVirtualKeyCode: vk, modifiers });
  const press = async (...args) => { await down(...args); await up(...args.slice(0, 4)); };
  const edit = (inputType, isComposing = false) => browser.evaluate(`document.getElementById('uno-input').dispatchEvent(
    new InputEvent('beforeinput', { inputType: '${inputType}', isComposing: ${isComposing}, bubbles: true, cancelable: true })), true`);
  const sent = (seen, keys) => JSON.stringify(seen.keys) === JSON.stringify(keys);
  // Focus the TextBox with the caret at the end of exactly `text`.
  const type = async (text) => {
    await tap(browser, TEXT, 'mouse');
    await press('KeyA', 'a', 65, 2);
    await browser.send('Input.insertText', { text });
    await browser.waitFor(`(Module._uno_diag_text_hash() >>> 0) === ${fnv(text)} && Module._uno_diag_focus() === 2`, `the TextBox holds ${text.length} characters`);
  };

  // WR-03: nothing has clicked or touched the page yet.
  await step('page.focus.at_start', async () => {
    const s = await read();
    check('page.focus.at_start', s.active === 'uno-input' && s.focus === 1, `active=${s.active} focus=${FOCUS[s.focus]}`);
  });
  await step('page.focus.tab_without_a_click', async () => {
    const seen = await during(() => press('Tab', 'Tab', 9));
    const s = await read();
    check('page.focus.tab_without_a_click', seen.dom.keydown === 1 && FOCUS[s.focus] === 'DiagText', `focus=${FOCUS[s.focus]} ${JSON.stringify(seen)}`);
  });

  // WR-04.
  await step('page.context_menu.prevented', async () => {
    await type('ab');
    const seen = await during(async () => {
      await mouse(browser, 'mousePressed', TEXT, { button: 'right', buttons: 2, clickCount: 1 });
      await mouse(browser, 'mouseReleased', TEXT, { button: 'right', buttons: 0, clickCount: 1 });
    });
    await press('Escape', 'Escape', 27); // closes the app's flyout
    await sleep(300);
    check('page.context_menu.prevented', JSON.stringify(seen.menus) === '[true]', JSON.stringify(seen.menus));
  });

  // CR-01.
  await step('page.shift_insert.pastes_once', async () => {
    await type('ab');
    await press('KeyA', 'a', 65, 2);
    await press('KeyC', 'c', 67, 2, ['copy']);
    await press('End', 'End', 35);
    const before = await read();
    const seen = await during(() => press('Insert', 'Insert', 45, 8, ['paste']));
    const s = await read();
    check('page.shift_insert.pastes_once', before.stats.copies > 0 && s.len === 4 && s.hash === fnv('abab')
      && s.stats.pastes - before.stats.pastes === 1 && seen.dom.paste === 1, `len=${s.len} pastes=${s.stats.pastes - before.stats.pastes} ${JSON.stringify(seen)}`);
  });
  await step('page.shift_delete.cuts_once', async () => {
    await type('ab');
    await press('KeyA', 'a', 65, 2);
    const before = await read();
    const seen = await during(() => press('Delete', 'Delete', 46, 8, ['cut']));
    const s = await read();
    check('page.shift_delete.cuts_once', s.len === 0 && s.stats.cuts - before.stats.cuts === 1 && seen.dom.cut === 1,
      `len=${s.len} cuts=${s.stats.cuts - before.stats.cuts} ${JSON.stringify(seen)}`);
  });
  await step('page.ctrl_insert.copies_once', async () => {
    await type('ab');
    await press('KeyA', 'a', 65, 2);
    const before = await read();
    const seen = await during(() => press('Insert', 'Insert', 45, 2, ['copy']));
    const s = await read();
    check('page.ctrl_insert.copies_once', s.len === 2 && s.stats.copies - before.stats.copies === 1 && seen.dom.copy === 1,
      `len=${s.len} copies=${s.stats.copies - before.stats.copies} ${JSON.stringify(seen)}`);
  });

  // WR-05, keys without a code: the rows of Uno's When_OnNativeKeyboardEvent_Has_No_Code_Maps_The_Key.
  for (const [name, vk, mapped] of [['Backspace', 8, true], ['Delete', 46, true], ['ArrowLeft', 37, true], ['Enter', 13, true],
    ['-', 189, false], ['.', 190, false]]) {
    const label = `page.no_code.${{ '-': 'minus', '.': 'period' }[name] ?? name}`;
    await step(label, async () => {
      await type('abc');
      const seen = await during(() => press('', name, vk));
      check(label, seen.dom.keydown === 1 && seen.dom.keyup === 1 && sent(seen, mapped ? [vk, -vk] : []), JSON.stringify(seen));
    });
  }
  // A held modifier is released even though another key came in between.
  await step('page.no_code.held_shift', async () => {
    await type('abc');
    const seen = await during(async () => {
      await down('', 'Shift', 16, 8);
      await press('', 'ArrowLeft', 37, 8);
      await up('', 'Shift', 16);
    });
    check('page.no_code.held_shift', sent(seen, [16, 37, -37, -16]), JSON.stringify(seen));
  });
  await step('page.no_code.ime_key_up', async () => {
    await type('abc');
    const seen = await during(async () => { await down('', 'Unidentified', 229); await up('', 'Enter', 13); });
    check('page.no_code.ime_key_up', seen.dom.keydown === 1 && seen.dom.keyup === 1 && sent(seen, []), JSON.stringify(seen));
  });

  // WR-05, edits that arrive only as input.
  await step('page.input_only.delete', async () => {
    await type('abc');
    const seen = await during(() => edit('deleteContentBackward'));
    const s = await read();
    check('page.input_only.delete', s.hash === fnv('ab') && sent(seen, [8, -8]), `len=${s.len} ${JSON.stringify(seen)}`);
  });
  for (const inputType of ['insertLineBreak', 'insertParagraph']) {
    await step(`page.input_only.${inputType}`, async () => {
      await type('abc');
      const seen = await during(() => edit(inputType));
      check(`page.input_only.${inputType}`, sent(seen, [13, -13]), JSON.stringify(seen));
    });
  }
  await step('page.input_only.composition', async () => {
    await type('abc');
    const seen = await during(async () => { await edit('insertCompositionText'); await edit('deleteContentBackward', true); });
    const s = await read();
    check('page.input_only.composition', s.hash === fnv('abc') && sent(seen, []) && Object.values(seen.dom).reduce((n, v) => n + v, 0) === 2, JSON.stringify(seen));
  });
  // The Button does not handle Backspace, so the browser also raises the edit.
  await step('page.input_only.not_twice', async () => {
    await tap(browser, BUTTON, 'mouse');
    const focus = (await read()).focus;
    const seen = await during(() => press('Backspace', 'Backspace', 8));
    check('page.input_only.not_twice', FOCUS[focus] === 'DiagButton' && seen.dom.deleteContentBackward === 1 && sent(seen, [8, -8]), `focus=${FOCUS[focus]} ${JSON.stringify(seen)}`);
  });

  // IN-03.
  await step('page.ime.textarea_cleared', async () => {
    await type('ab');
    await browser.send('Input.imeSetComposition', { text: 'x', selectionStart: 1, selectionEnd: 1 });
    await browser.send('Input.insertText', { text: 'x' });
    await sleep(100);
    const s = await read();
    const rest = await browser.evaluate(`(() => { const t = document.getElementById('uno-input'); return [t.value.length, t.value === ' ', t.selectionStart, t.selectionEnd]; })()`);
    check('page.ime.textarea_cleared', s.hash === fnv('abx') && JSON.stringify(rest) === '[1,true,0,1]', `len=${s.len} textarea=${JSON.stringify(rest)}`);
  });

  // WR-01 of phase 14: the core ends a composition, and the browser is told.
  await browser.evaluate(TEXT_KINDS);
  const toTheEnd = async () => { await tap(browser, TEXT, 'mouse'); await press('End', 'End', 35); };
  const nextOne = async (name, text) => {
    await toTheEnd();
    const next = await commitsOnce(browser);
    const s = await read();
    check(`${name}.next_one_commits_once`, next.ok && s.hash === fnv(text), `len=${s.len} want=${text.length} ${next.detail}`);
  };
  await step('page.composition.button', async () => {
    await type('ab');
    const ended = await endedByTheCore(browser, () => tap(browser, BUTTON, 'mouse'));
    const s = await read();
    check('page.composition.button', ended.ok && s.focus === 1 && s.hash === fnv('ab'), `len=${s.len} focus=${FOCUS[s.focus]} ${ended.detail}`);
    await nextOne('page.composition.button', 'abx');
  });
  await step('page.composition.text_by_code', async () => {
    await type('ab');
    const ended = await endedByTheCore(browser, () => browser.evaluate('unoHost.input.after(__paste()), true'));
    const s = await read();
    check('page.composition.text_by_code', ended.ok && s.hash === fnv('abZ'), `len=${s.len} ${ended.detail}`);
    await nextOne('page.composition.text_by_code', 'abZx');
  });
  // Work of the dispatcher sets the text, and the browser speaks before the page has looked.
  await step('page.composition.text_by_a_timer', async () => {
    await type('ab');
    const ended = await endedByTheCore(browser, () => browser.evaluate(`__paste(), ${LATE_END}`));
    const s = await read();
    check('page.composition.text_by_a_timer', ended.ok && s.hash === fnv('abZ'), `len=${s.len} ${ended.detail}`);
    await nextOne('page.composition.text_by_a_timer', 'abZx');
  });
  await step('page.composition.off_before_the_start', async () => {
    await type('ab');
    const seen = await browser.evaluate(`(() => { __kinds = [];
      for (const mods of [0, 4]) for (const kind of [10, 11]) Module._uno_input_key(kind, 9, mods, 0, performance.now());
      document.getElementById('uno-input').dispatchEvent(new CompositionEvent('compositionstart', { data: '' }));
      ${LATE_END}; return __kinds; })()`);
    const s = await read();
    check('page.composition.off_before_the_start', s.focus === 2 && JSON.stringify(seen) === JSON.stringify([START, UPDATE, COMMIT]) && s.len >= 2,
      `focus=${FOCUS[s.focus]} len=${s.len} ${JSON.stringify(seen)}`);
  });
  // A handler of the app sets the text inside of a composition event.
  for (const [name, kind, sent] of [['start', START, [START]], ['update', UPDATE, [START, UPDATE]]]) {
    await step(`page.composition.inside_${name}`, async () => {
      await type('ab');
      await browser.evaluate(`__during = ${kind}, true`);
      const ended = await endedByTheCore(browser, async () => {}, { sent });
      const s = await read();
      check(`page.composition.inside_${name}`, ended.ok && s.hash === fnv('abZ'), `len=${s.len} ${ended.detail}`);
      await nextOne(`page.composition.inside_${name}`, 'abZx');
    });
  }
  await step('page.composition.inside_commit', async () => {
    await type('ab');
    await browser.evaluate(`__during = ${COMMIT}, true`);
    await nextOne('page.composition.inside_commit', 'abxZ');
  });

  // IN-01. The number is not checked: the page builds the query from the ratio it had before.
  await step('page.dpr_query.well_formed', async () => {
    const seen = await during(async () => {
      for (const deviceScaleFactor of [2, 1]) {
        await browser.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor, mobile: false });
        await browser.waitFor(`Module._uno_frame_width() === ${1024 * deviceScaleFactor}`, `a frame at DPR ${deviceScaleFactor}`);
      }
    });
    check('page.dpr_query.well_formed', seen.queries.length > 0 && seen.queries.every((q) => /^\(resolution: [\d.]+dppx\)$/.test(q)), JSON.stringify(seen.queries));
  });

  const errors = browser.errors();
  check('page.no_console_errors', errors.length === 0, errors.join(' | '));
  await browser.evaluate('unoHost.teardown(), true');
  while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
  await step('page.boxes', () => compositionAcrossBoxes(ctx, report, { check, step }));
  finish();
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
  const runners = { routing: runRouting, editing: runEditing, fonts: runFonts, page: runPage };
  for (const c of cases) await runners[c](ctx, report);
}
