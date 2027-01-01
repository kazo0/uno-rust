// `pump` scenario (10-03): the browser pump against the dispatcher.
//
//   unit        pump.js and the index.html slots in a Node vm with a scripted clock, timers,
//               MessageChannel and a model of the host's drain contract (exact counters)
//   post        32-post burst with a nested 33rd, an independent heartbeat, a visible change
//   deadline    stale and invalid samples, 100 ms superseded by 20 ms, cancellation, stale
//               timer generation, a settled 500 ms idle window
//   visibility  a real second tab hides the page for 5+ periods; one late tick and one fresh
//               frame on return, then posted work paints
//   restart     the catalog ends and starts ten times on one page, with raster and with WebGL2
//   idle        five seconds in which a page at rest and a hidden page with an animation do nothing
//
// Live cases use the Diagnostic package (probe exports, never public), rebuilt from the current
// tree unless a same-build package exists. The page records every drain/frame call and the probe
// ids it ran, so turns are reconstructed from the module calls themselves.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import vm from 'node:vm';

import { argumentsScript } from './catalog.mjs';

const CASES = ['unit', 'post', 'deadline', 'visibility', 'restart', 'idle'];
const PROBE_EXPORTS = ['_uno_probe_post', '_uno_probe_timer', '_uno_probe_stop', '_uno_probe_take'];
const NAV_MS = 60_000;
const SETTLED = '!unoHost.frameRequested && !unoHost.wakeQueued';
const IDLE = `${SETTLED} && !unoHost.timer`;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------------------------------------
// Trace checker (pure; the duplicate control feeds it a damaged copy)
// ---------------------------------------------------------------------------------------------

// `turns`: module calls in order, each `{ ids }`. Returns null when the burst ran together in
// one call and the nested id alone in a later one, each id exactly once; otherwise the reason.
export function checkPostTrace(turns, burst, nested) {
  const wanted = new Set([...burst, nested]);
  const seen = new Set();
  const active = [];
  turns.forEach((turn, index) => {
    const ids = turn.ids.filter((id) => wanted.has(id));
    if (ids.length) active.push({ index, ids });
  });
  for (const turn of active) {
    for (const id of turn.ids) {
      if (seen.has(id)) return `DUPLICATE ${id}`;
      seen.add(id);
    }
  }
  if (seen.size !== wanted.size) return `MISSING ${[...wanted].filter((id) => !seen.has(id)).join(',')}`;
  if (active.length !== 2) return `TURNS ${active.length}`;
  const [one, two] = active;
  if (one.ids.join(',') !== burst.join(',')) return `FIRST_TURN ${one.ids.join(',')}`;
  if (two.ids.length !== 1 || two.ids[0] !== nested) return `SECOND_TURN ${two.ids.join(',')}`;
  return null;
}

// ---------------------------------------------------------------------------------------------
// unit: deterministic harness
// ---------------------------------------------------------------------------------------------

// A model of the host's drain contract (crates/uno-host-wasm `BrowserHost`, uno-host
// `Dispatcher`): clamped clock, wake on empty-to-nonempty, posted work drained before it runs,
// one fire per pump for late timers, `-1` idle / `0` due / remaining ms.
function hostModel() {
  const m = {
    now: 0, signals: 0, queue: [], timers: new Map(), ran: [], calls: [], frames: 0, visible: true,
    nested: null, dirty: false, asked: -1, resizes: [],
    post(id) {
      const wasEmpty = m.queue.length === 0;
      m.queue.push(id);
      if (wasEmpty) m.signals |= 1;
    },
    addTimer(id, interval, repeat) { m.timers.set(id, { due: m.now + interval, interval, repeat }); },
    removeTimer(id) { return m.timers.delete(id); },
    next() {
      if (m.queue.length) return 0;
      let due = Infinity;
      for (const t of m.timers.values()) due = Math.min(due, t.due);
      return due === Infinity ? null : due;
    },
    pump(t) {
      m.now = Math.max(m.now, t);
      const ids = [];
      for (const id of m.queue.splice(0)) {
        ids.push(id);
        if (m.nested && m.nested[0] === id) m.post(m.nested[1]);
        if (m.nested && m.nested[1] === id) m.dirty = true;
      }
      for (const [id, timer] of [...m.timers]) {
        if (timer.due > m.now) continue;
        ids.push(id);
        if (!timer.repeat) { m.timers.delete(id); continue; }
        timer.due += timer.interval;
        if (timer.due <= m.now) timer.due = m.now + timer.interval;
      }
      m.ran.push(...ids);
      return ids;
    },
    delay() {
      const due = m.next();
      if (due === null) return -1;
      return due <= m.now ? 0 : due - m.now;
    },
  };
  const valid = (t) => typeof t === 'number' && Number.isFinite(t) && t >= 0;
  m.Module = {
    _uno_signals() { const bits = m.signals; m.signals = 0; return bits; },
    _uno_drain(t) {
      if (!valid(t)) return -2;
      const ids = m.pump(t);
      m.calls.push({ kind: 'drain', t, ids });
      if (m.dirty) { m.dirty = false; m.signals |= 2; }
      return m.delay();
    },
    _uno_next(t) {
      if (!valid(t)) return -2;
      m.asked = t;
      if (m.dirty) m.signals |= 2;
      const due = m.next();
      if (due === null) return -1;
      return due <= t ? 0 : due - t;
    },
    _uno_frame(t) {
      if (!valid(t)) return -1;
      const ids = m.pump(t);
      m.calls.push({ kind: 'frame', t, ids });
      m.frames++;
      const due = m.next();
      if (due !== null && due <= m.now) m.signals |= 1;
      return m.frames;
    },
    _uno_visibility(v) {
      if (v && !m.visible) m.signals |= 3;
      m.visible = Boolean(v);
    },
    _uno_resize() { m.resizes.push({ asked: m.asked }); m.signals |= 2; return 0; },
    _uno_teardown() {},
    _uno_surface_backend() { return 1; },
  };
  return m;
}

// Virtual browser: a scripted clock, setTimeout, MessageChannel tasks and rAF callbacks.
function virtualBrowser() {
  const v = { time: 0, timeouts: [], tasks: [], rafs: [], nextHandle: 1, errors: [], listeners: [], hidden: false };
  v.clock = () => v.time;
  v.setTimeout = (fn, ms) => {
    const handle = v.nextHandle++;
    v.timeouts.push({ handle, at: v.time + Math.max(0, ms), fn });
    return handle;
  };
  v.clearTimeout = (handle) => { v.timeouts = v.timeouts.filter((t) => t.handle !== handle); };
  v.MessageChannel = class {
    constructor() {
      const port1 = { onmessage: null };
      this.port1 = port1;
      this.port2 = { postMessage: (data) => v.tasks.push(() => port1.onmessage({ data })) };
    }
  };
  v.requestAnimationFrame = (cb) => { v.rafs.push(cb); return v.rafs.length; };
  // Runs queued tasks, then one rAF batch, until nothing is runnable at the current time.
  v.settle = () => {
    for (let guard = 0; guard < 1000; guard++) {
      if (v.tasks.length) { v.tasks.shift()(); continue; }
      const due = v.timeouts.filter((t) => t.at <= v.time).sort((a, b) => a.at - b.at)[0];
      if (due) { v.clearTimeout(due.handle); due.fn(); continue; }
      if (v.rafs.length) { const batch = v.rafs.splice(0); for (const cb of batch) cb(v.time); continue; }
      return;
    }
    throw new Error('virtual browser did not settle');
  };
  // Advances to `t`, firing timeouts at their own times.
  v.advance = (t) => {
    for (;;) {
      v.settle();
      const next = v.timeouts.map((x) => x.at).filter((at) => at <= t).sort((a, b) => a - b)[0];
      if (next === undefined) break;
      v.time = next;
    }
    v.time = t;
    v.settle();
  };
  return v;
}

function loadPage(repo) {
  const html = readFileSync(join(repo, 'apps/catalog/web/index.html'), 'utf8');
  const inline = html.match(/<script>([\s\S]*?)<\/script>/);
  if (!inline) throw new Error('index.html has no inline slot script');
  const pump = readFileSync(join(repo, 'apps/catalog/web/pump.js'), 'utf8');
  const v = virtualBrowser();
  const model = hostModel();
  // One object for each id. As in a browser, a new `textContent` takes the children away.
  const elements = {};
  const element = (id) => elements[id] ??= {
    attributes: {}, children: [],
    setAttribute(name, value) { this.attributes[name] = value; },
    removeAttribute(name) { delete this.attributes[name]; },
    set textContent(text) { this.children = [text]; },
  };
  const canvas = Object.assign(element('uno-canvas'), { clientWidth: 1024, clientHeight: 720, width: 1024, height: 720 });
  element('uno-failure').hidden = true;
  element('uno-host').children.push(canvas, element('uno-failure'));
  const document = {
    get hidden() { return v.hidden; },
    getElementById: element,
    addEventListener: (type, fn) => v.listeners.push({ type, fn }),
  };
  const sandbox = {
    document, window: { devicePixelRatio: 1 }, performance: { now: () => v.time },
    setTimeout: v.setTimeout, clearTimeout: v.clearTimeout, MessageChannel: v.MessageChannel,
    requestAnimationFrame: (cb) => v.requestAnimationFrame(cb),
    console: { log() {}, error: (...a) => v.errors.push(a.join(' ')) },
  };
  vm.createContext(sandbox);
  vm.runInContext(inline[1], sandbox, { filename: 'index.html' });
  vm.runInContext(pump, sandbox, { filename: 'pump.js' });
  sandbox.Module = model.Module;
  const host = sandbox.unoHost;
  host.present = () => { host.presented++; };
  const setHidden = (hidden) => {
    v.hidden = hidden;
    for (const l of v.listeners) if (l.type === 'visibilitychange') l.fn();
  };
  return { v, model, host, setHidden, canvas, element, sandbox };
}

function caseUnit(ctx, report) {
  const { v, model, host, setHidden } = loadPage(ctx.repo);
  const stats = host.pumpStats;
  const facts = {};
  report.check('unit.pump_js_loaded', typeof host.recheck === 'function' && typeof host.onTimer === 'function');
  // The content root asks for its first frame; start (postRun) sends one rAF and arms nothing.
  model.signals |= 2;
  host.start();
  v.settle();
  report.check('unit.start_idle', model.frames === 1 && stats.drains === 0 && !host.timer && v.timeouts.length === 0,
    `frames=${model.frames} drains=${stats.drains} timeouts=${v.timeouts.length}`);

  // Burst: one queued turn for 32 posts; repeated wakes coalesce; the nested post runs alone on
  // the following turn; the content change reaches one frame request.
  model.nested = [1, 33];
  for (let id = 1; id <= 32; id++) model.post(id);
  const syncRan = model.ran.length;
  host.dispatchSignals();
  for (let i = 0; i < 5; i++) host.wake();
  report.check('unit.post_not_synchronous', syncRan === 0 && model.calls.every((c) => c.ids.length === 0), `ran=${syncRan}`);
  report.check('unit.post_one_pending_wake', stats.queued === 1 && stats.coalesced === 5 && v.tasks.length === 1,
    `queued=${stats.queued} coalesced=${stats.coalesced} tasks=${v.tasks.length}`);
  const mark = model.calls.length;
  const framesBefore = model.frames;
  v.settle();
  const burstCalls = model.calls.slice(mark);
  const reason = checkPostTrace(burstCalls, Array.from({ length: 32 }, (_, i) => i + 1), 33);
  report.check('unit.post_trace', reason === null, reason ?? `turns=${stats.turns}`);
  report.check('unit.post_two_turns', stats.turns === 2 && stats.queued === 2, `turns=${stats.turns} queued=${stats.queued}`);
  report.check('unit.post_frame', model.frames === framesBefore + 1, `frames=${model.frames - framesBefore}`);
  const damaged = burstCalls.map((c) => ({ ids: [...c.ids] }));
  damaged.find((c) => c.ids.includes(33)).ids.push(5);
  const control = checkPostTrace(damaged, Array.from({ length: 32 }, (_, i) => i + 1), 33);
  report.check('unit.control_duplicate_rejected', control === 'DUPLICATE 5', control);
  facts.post = { ...stats };

  // Deadlines at 0, 20, 100 and 500 ms: the earlier timer replaces the armed timeout, the
  // cancelled one never runs, nothing is armed afterwards.
  const [T100, T20, T30, REP] = [2100, 2020, 2030, 2007];
  const t0 = 1000;
  v.advance(t0);
  // Timers count from the dispatcher's last pump, so the clock advances first (as input does).
  host.drain();
  model.addTimer(T100, 100, false);
  host.dispatchSignals();
  const armed100 = host.timerMs;
  const gen100 = host.timerGen;
  model.addTimer(T20, 20, false);
  host.dispatchSignals();
  report.check('unit.deadline_replaced', armed100 === 100 && host.timerMs === 20 && v.timeouts.length === 1,
    `armed=${armed100}->${host.timerMs} timeouts=${v.timeouts.length}`);
  report.check('unit.stale_generation_rejected', host.onTimer(gen100) === false && stats.staleTimers === 1);
  const drainsAt0 = stats.drains;
  v.advance(t0 + 20);
  const ranAt20 = model.calls.filter((c) => c.ids.includes(T20)).map((c) => c.t);
  report.check('unit.deadline_20_first', ranAt20.length === 1 && ranAt20[0] === t0 + 20 && stats.drains === drainsAt0 + 1 && host.timerMs === 80,
    `ran=${ranAt20} rearmed=${host.timerMs}`);
  model.removeTimer(T100);
  host.dispatchSignals();
  report.check('unit.cancel_disarms', !host.timer && v.timeouts.length === 0, `timeouts=${v.timeouts.length}`);
  const quiet = { ...stats, calls: model.calls.length, frames: model.frames };
  v.advance(t0 + 100);
  v.advance(t0 + 500);
  report.check('unit.cancelled_never_runs', !model.ran.includes(T100));
  report.check('unit.idle_500ms_no_work', stats.turns === quiet.turns && stats.drains === quiet.drains && model.calls.length === quiet.calls
    && model.frames === quiet.frames && v.rafs.length === 0 && v.timeouts.length === 0 && v.tasks.length === 0,
    `turns=${stats.turns - quiet.turns} calls=${model.calls.length - quiet.calls}`);
  facts.deadline = { ...stats };

  // A stale sample clamps (time never regresses: a 30 ms timer is due 30 ms after the latest
  // sample, not after the stale one); invalid samples never reach the module.
  host.drain();
  const latest = model.now;
  const callsBefore = model.calls.length;
  host.clock = () => 50;
  host.drain();
  report.check('unit.stale_sample_clamped', latest === t0 + 500 && model.now === latest, `now=${model.now}`);
  host.clock = () => Number.NaN;
  host.drain();
  host.clock = () => -1;
  host.drain();
  host.clock = () => Infinity;
  host.drain();
  host.clock = v.clock;
  report.check('unit.invalid_samples_rejected', stats.invalidTime === 3 && model.calls.length === callsBefore + 1,
    `invalid=${stats.invalidTime} calls=${model.calls.length - callsBefore}`);
  model.addTimer(T30, 30, false);
  host.dispatchSignals();
  report.check('unit.no_time_regression', host.timerMs === 30, `armed=${host.timerMs}`);
  // An early firing (before the deadline) rechecks and re-arms for the remainder.
  v.time = t0 + 510;
  report.check('unit.early_fire_rearms', host.onTimer(host.timerGen) === true && host.timerMs === 20 && !model.ran.includes(T30),
    `armed=${host.timerMs}`);
  v.advance(t0 + 530);
  report.check('unit.rearmed_fires_once', model.ran.filter((id) => id === T30).length === 1);

  // Hidden: no timeouts, no turns and no frames for 7 periods; resume delivers one late tick
  // in one drain and one fresh frame, then rearms one period ahead.
  model.addTimer(REP, 100, true);
  host.dispatchSignals();
  v.advance(t0 + 750);
  const ticksVisible = model.ran.filter((id) => id === REP).length;
  setHidden(true);
  const hiddenMark = { ...stats, calls: model.calls.length, frames: model.frames };
  report.check('unit.hide_cancels', !host.timer && !host.wakeQueued && v.timeouts.length === 0, `timeouts=${v.timeouts.length}`);
  model.post(900);
  host.dispatchSignals();
  v.advance(t0 + 1500);
  report.check('unit.hidden_no_work', model.calls.length === hiddenMark.calls && model.frames === hiddenMark.frames
    && stats.drains === hiddenMark.drains && v.rafs.length === 0 && v.timeouts.length === 0 && v.tasks.length === 0
    && stats.hiddenSignals >= 1, `calls=${model.calls.length - hiddenMark.calls} hiddenSignals=${stats.hiddenSignals}`);
  const resumeMark = model.calls.length;
  setHidden(false);
  v.settle();
  const resumed = model.calls.slice(resumeMark);
  const lateTicks = resumed.flatMap((c) => c.ids).filter((id) => id === REP).length;
  report.check('unit.resume_one_late_tick', ticksVisible === 2 && lateTicks === 1 && resumed[0].ids.includes(REP) && resumed[0].ids.includes(900),
    `visible=${ticksVisible} late=${lateTicks} first=${resumed[0]?.kind}`);
  report.check('unit.resume_one_frame', model.frames === hiddenMark.frames + 1 && host.timerMs === 100 && stats.resumes === 1,
    `frames=${model.frames - hiddenMark.frames} armed=${host.timerMs}`);
  unitIdleMinutes(ctx, report);
  unitStartAgain(ctx, report);
  unitScaleChanges(ctx, report);
  report.check('unit.no_console_errors', v.errors.length === 0, v.errors.join(' | '));
  facts.final = { ...stats };
  report.fact('unit', facts);
}

// Calls that carry no time, on a page that has been idle for nine minutes.
function unitIdleMinutes(ctx, report) {
  const { v, model, host, setHidden, canvas } = loadPage(ctx.repo);
  host.start();
  v.settle();
  host.drain();
  model.addTimer(1, 600_000, false);
  host.dispatchSignals();
  const armed = host.timerMs;
  v.time = 540_000;
  host.dispatchSignals();
  report.check('unit.recheck_uses_the_clock', armed === 600_000 && host.timerMs === 60_000 && model.ran.length === 0,
    `armed=${armed}->${host.timerMs}`);
  setHidden(true);
  canvas.clientWidth = 800;
  setHidden(false);
  report.check('unit.resize_hears_the_clock', model.resizes.length === 1 && model.resizes[0].asked === 540_000, JSON.stringify(model.resizes));
}

// `start` on a module without a host: one that cannot start, then one that can.
function unitStartAgain(ctx, report) {
  const { model, host, canvas, element } = loadPage(ctx.repo);
  const region = element('uno-host'), message = element('uno-failure');
  const asked = [];
  let backend = 0, answer = -1;
  model.Module._uno_surface_backend = () => backend;
  model.Module._uno_start = (scale) => { asked.push(scale); return answer; };
  const state = () => `role=${region.attributes.role} message hidden=${message.hidden} canvas on the page=${region.children.includes(canvas)}`;
  host.start();
  report.check('unit.a_failed_start_shows_the_message', !host.started && asked.join() === '1' && region.attributes.role === 'alert'
    && !message.hidden && region.children.includes(canvas), `asked=${asked} ${state()}`);
  answer = 0;
  host.start();
  report.check('unit.a_good_start_after_it_is_seen', host.started && region.attributes.role === undefined
    && message.hidden && region.children.includes(canvas), state());
  backend = 1;
  host.start();
  report.check('unit.a_started_page_asks_nothing', host.started && asked.length === 2, `asked=${asked}`);
}

// surface.js on an idle page whose scale changes more than once, with the same size in CSS pixels: no
// resize event and no frame comes, only the `change` of a media query that begins or stops to match.
function unitScaleChanges(ctx, report) {
  const { sandbox, model, element } = loadPage(ctx.repo);
  const region = Object.assign(element('uno-host'), { clientWidth: 1024, clientHeight: 720, insertBefore() {} });
  element('uno-canvas').parentNode = region;
  const gl = () => Object.assign(element('uno-gl'), { style: {}, addEventListener() {}, removeEventListener() {} });
  element('uno-canvas').style = {};
  sandbox.document.createElement = gl;
  Object.assign(sandbox, { URLSearchParams, location: { search: '' }, cancelAnimationFrame() {} });
  sandbox.window.addEventListener = () => {};
  const queries = [];
  const matches = (query) => query === `(resolution: ${sandbox.window.devicePixelRatio}dppx)`;
  sandbox.matchMedia = (query) => {
    const q = { query, was: matches(query), fns: new Set(), addEventListener: (_, fn) => q.fns.add(fn), removeEventListener: (_, fn) => q.fns.delete(fn) };
    queries.push(q);
    return q;
  };
  Object.assign(model.Module, { _uno_surface_set_backend() {}, _uno_surface_generation: () => 1 });
  const heard = [];
  model.Module._uno_resize = (width, height, scale) => { heard.push(scale); return 0; };
  vm.runInContext(readFileSync(join(ctx.repo, 'apps/catalog/web/surface.js'), 'utf8'), sandbox, { filename: 'surface.js' });
  sandbox.unoHost.start();
  for (const scale of [2, 1.5, 1.5, 1]) {
    sandbox.window.devicePixelRatio = scale;
    for (const q of [...queries]) {
      const changed = matches(q.query) !== q.was;
      q.was = matches(q.query);
      if (changed) for (const fn of [...q.fns]) fn();
    }
  }
  report.check('unit.each_change_of_the_scale_is_heard', heard.join() === '2,1.5,1', `heard=${heard}`);
}

// ---------------------------------------------------------------------------------------------
// Live cases
// ---------------------------------------------------------------------------------------------

export async function prepare(ctx) {
  const cases = selectedCases(ctx);
  if (!cases.some((c) => c !== 'unit')) return;
  const { dir, manifest } = await ctx.packageFor('Diagnostic');
  ctx.report.check('package.pump_script', manifest.optional_scripts.includes('pump.js')
    && readFileSync(join(dir, 'pump.js'), 'utf8') === readFileSync(join(ctx.repo, 'apps/catalog/web/pump.js'), 'utf8'));
  ctx.report.check('package.probe_exports', PROBE_EXPORTS.every((e) => manifest.exports.includes(e)));
  ctx.pkg = { dir, manifest };
  ctx.report.fact('build_id', manifest.build_id);
  ctx.report.fact('revision', manifest.revision);
}

// Page instrumentation: wraps the drain/frame exports to record each call and the probe ids it
// ran, counts rAF requests and outstanding callbacks, and logs visibility edges.
const INSTRUMENT = `(() => {
  const P = window.__probe = { turns: [], rafCalls: 0, rafOutstanding: 0, rafMax: 0, frames: 0, vis: [], edges: [], after: null };
  P.take = () => { const ids = []; for (let id = Module._uno_probe_take(); id >= 0; id = Module._uno_probe_take()) ids.push(id); return ids; };
  P.take();
  for (const name of ['_uno_drain', '_uno_frame']) {
    const f = Module[name];
    Module[name] = function (t) {
      const r = f(t);
      const ids = P.take();
      P.turns.push({ kind: name.slice(5), t, r, ids, at: performance.now() });
      if (P.after && ids.length) P.after(ids);
      return r;
    };
  }
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => {
    P.rafCalls++; P.rafOutstanding++; P.rafMax = Math.max(P.rafMax, P.rafOutstanding);
    return raf((t) => { P.rafOutstanding--; P.frames++; cb(t); });
  };
  P.snap = () => ({ at: performance.now(), turns: P.turns.length, frames: P.frames, rafCalls: P.rafCalls, stats: { ...unoHost.pumpStats },
    presented: unoHost.presented, timer: unoHost.timer, wakeQueued: unoHost.wakeQueued, state: document.visibilityState });
  // Each edge twice: before the page's handler (window capture) and after it (document).
  window.addEventListener('visibilitychange', () => P.edges.push(P.snap()), true);
  document.addEventListener('visibilitychange', () => P.vis.push(P.snap()));
  return true;
})()`;

// SHA-256 of the last presented frame's production readback (heap RGBA).
const FRAME_HASH = `(async () => {
  const p = Module._uno_pixels_ptr(), n = Module._uno_pixels_len();
  const d = await crypto.subtle.digest('SHA-256', Module.HEAPU8.slice(p, p + n));
  return { hash: Array.from(new Uint8Array(d)).map((b) => b.toString(16).padStart(2, '0')).join(''), w: Module._uno_frame_width(), presented: unoHost.presented };
})()`;

async function openPage(ctx, report, name) {
  const { manifest, dir } = ctx.pkg;
  const { server, port } = await ctx.serve(dir, manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  const browser = await ctx.launchBrowser(ctx.resources);
  report.fact('browser', browser.version.Browser);
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url: `http://127.0.0.1:${port}/` }, NAV_MS);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', `${name} first frame`, NAV_MS);
  const build = browser.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check(`${name}.build_identity`, build === `UNO_BUILD ${manifest.build_id}`, build ?? 'no UNO_BUILD line');
  report.check(`${name}.pump_installed`, await browser.evaluate('typeof unoHost.pumpStats === "object" && typeof Module._uno_probe_post === "function"'));
  await browser.waitFor(IDLE, `${name} settled startup`);
  await sleep(250);
  await browser.waitFor(IDLE, `${name} settled startup`);
  await browser.evaluate(INSTRUMENT);
  return browser;
}

function finish(browser, report, name) {
  const errors = browser.errors();
  report.check(`${name}.no_console_errors`, errors.length === 0, errors.join(' | '));
}

const HEART = 9001;

async function casePost(ctx, report) {
  const b = await openPage(ctx, report, 'post');
  // An independent heartbeat: a repeating 50 ms dispatcher timer, started after a drain so it
  // counts from the current time.
  report.check('post.heartbeat_started', await b.evaluate(`(unoHost.drain(), Module._uno_probe_timer(${HEART}, 50, 1) === 0 && (unoHost.dispatchSignals(), unoHost.timerMs > 0))`));
  await sleep(300);
  const pre = await b.evaluate(FRAME_HASH);
  const mark = await b.evaluate('__probe.turns.length');
  const posted = await b.evaluate(`(() => {
    __probe.rafMax = __probe.rafOutstanding;
    const s = unoHost.pumpStats, q0 = s.queued;
    const r = Module._uno_probe_post(1, 32, 33);
    const sync = __probe.take();
    unoHost.dispatchSignals();
    const q1 = s.queued, pending = unoHost.wakeQueued, c0 = s.coalesced;
    for (let i = 0; i < 5; i++) unoHost.wake();
    return { r, sync, queuedByPost: q1 - q0, pending, coalesced: s.coalesced - c0, queuedByRepeats: s.queued - q1, at: performance.now() };
  })()`);
  report.check('post.accepted', posted.r === 0);
  report.check('post.not_synchronous', posted.sync.length === 0, `ran during post: ${posted.sync.join(',')}`);
  report.check('post.one_pending_wake', posted.pending && posted.queuedByPost <= 1 && posted.queuedByRepeats === 0 && posted.coalesced === 5,
    JSON.stringify(posted));
  await b.waitFor('__probe.turns.some((t) => t.ids.includes(33))', 'nested post');
  await b.waitFor(`${SETTLED} && __probe.turns.slice(${mark}).some((t, i, a) => t.kind === 'frame' && a.slice(0, i).some((u) => u.ids.includes(33)))`, 'frame after nested post');
  await sleep(300);
  const trace = await b.evaluate(`({ turns: __probe.turns.slice(${mark}), all: __probe.turns, rafMax: __probe.rafMax, stats: unoHost.pumpStats })`);
  const post = await b.evaluate(FRAME_HASH);
  const burst = Array.from({ length: 32 }, (_, i) => i + 1);
  const reason = checkPostTrace(trace.turns, burst, 33);
  report.check('post.burst_then_nested', reason === null, reason ?? '');
  const burstAt = trace.turns.findIndex((t) => t.ids.includes(1));
  const nestedAt = trace.turns.findIndex((t) => t.ids.includes(33));
  report.check('post.burst_on_a_drain_turn', trace.turns[burstAt].kind === 'drain' && trace.turns[burstAt].t > 0, `kind=${trace.turns[burstAt].kind} t=${trace.turns[burstAt].t}`);
  report.check('post.nested_on_following_turn', nestedAt > burstAt && trace.turns[nestedAt].t > 0, `burst=#${burstAt} nested=#${nestedAt} (${trace.turns[nestedAt].kind})`);
  report.check('post.rechecks_run_nothing', trace.all.filter((t) => t.t === 0).every((t) => t.ids.length === 0));
  report.check('post.one_frame_request', trace.rafMax <= 1, `rafMax=${trace.rafMax}`);
  const frameAfter = trace.turns.slice(nestedAt + 1).find((t) => t.kind === 'frame');
  report.check('post.changed_frame_presented', frameAfter && post.presented > pre.presented && post.hash !== pre.hash,
    `presented ${pre.presented}->${post.presented} hash ${pre.hash.slice(0, 12)}->${post.hash.slice(0, 12)}`);
  // Heartbeat: keeps ticking through the burst; no gap longer than four periods.
  const beats = trace.all.filter((t) => t.ids.includes(HEART)).map((t) => t.at);
  const gaps = beats.slice(1).map((at, i) => at - beats[i]);
  const before = beats.filter((at) => at < posted.at).length;
  const after = beats.filter((at) => at > trace.turns[nestedAt].at).length;
  report.check('post.heartbeat_responsive', before >= 3 && after >= 3 && Math.max(...gaps) < 200,
    `before=${before} after=${after} maxGap=${Math.round(Math.max(...gaps))}ms`);
  report.check('post.heartbeat_once_per_call', trace.all.every((t) => t.ids.filter((id) => id === HEART).length <= 1));
  // Control: the checker rejects a trace with a duplicated callback.
  const damaged = trace.turns.map((t) => ({ ids: [...t.ids] }));
  damaged[nestedAt].ids.push(5);
  const control = checkPostTrace(damaged, burst, 33);
  report.check('post.control_duplicate_rejected', control === 'DUPLICATE 5', control);
  // Stop the heartbeat: the recheck disarms and the page goes idle.
  report.check('post.heartbeat_stopped', await b.evaluate(`Module._uno_probe_stop(${HEART}) === 0 && (unoHost.dispatchSignals(), true)`));
  await b.waitFor(IDLE, 'idle after heartbeat');
  report.fact('post', { posted, stats: trace.stats, beats: beats.length, maxGapMs: Math.round(Math.max(...gaps)), burstTurn: trace.turns[burstAt], nestedTurn: trace.turns[nestedAt], pre, post });
  finish(b, report, 'post');
}

async function caseDeadline(ctx, report) {
  const b = await openPage(ctx, report, 'deadline');
  // Stale and invalid samples: the stale one clamps, invalid ones never reach the module; a 30 ms
  // timer started afterwards fires 30 ms later (time did not regress).
  const samples = await b.evaluate(`(() => {
    const clock = unoHost.clock, mark = __probe.turns.length, invalid0 = unoHost.pumpStats.invalidTime;
    unoHost.drain();
    unoHost.clock = () => 5; unoHost.drain();
    unoHost.clock = () => NaN; unoHost.drain();
    unoHost.clock = () => -1; unoHost.drain();
    unoHost.clock = clock;
    const calls = __probe.turns.slice(mark).map((t) => ({ t: t.t, r: t.r }));
    __probe.t30 = performance.now();
    const ok = Module._uno_probe_timer(30, 30, 0) === 0;
    unoHost.dispatchSignals();
    return { calls, invalid: unoHost.pumpStats.invalidTime - invalid0, ok, armed: unoHost.timerMs };
  })()`);
  report.check('deadline.stale_sample_clamped', samples.calls.length === 2 && samples.calls[1].t === 5 && samples.calls[1].r === -1, JSON.stringify(samples.calls));
  report.check('deadline.invalid_samples_rejected', samples.invalid === 2);
  report.check('deadline.timer_armed_from_latest_sample', samples.ok && samples.armed >= 29 && samples.armed <= 30, `armed=${samples.armed}`);
  await b.waitFor('__probe.turns.some((t) => t.ids.includes(30))', '30 ms timer');
  const t30 = await b.evaluate('__probe.turns.find((t) => t.ids.includes(30)).at - __probe.t30');
  report.check('deadline.no_time_regression', t30 >= 28, `fired after ${t30.toFixed(1)} ms`);
  await b.waitFor(IDLE, 'idle after 30 ms timer');

  // 0 ms: arm 100 ms, then 20 ms replaces it. The replaced handle's generation is rejected. At
  // the 20 ms tick a separate task cancels the 100 ms timer.
  const seq = await b.evaluate(`(() => {
    unoHost.drain();
    const t0 = __probe.t0 = performance.now(), s = unoHost.pumpStats, drains0 = s.drains;
    const okA = Module._uno_probe_timer(100, 100, 0) === 0; unoHost.dispatchSignals();
    const a = unoHost.timerMs, genA = unoHost.timerGen, armed0 = s.armed;
    const okB = Module._uno_probe_timer(20, 20, 0) === 0; unoHost.dispatchSignals();
    const bMs = unoHost.timerMs;
    const stale = unoHost.onTimer(genA);
    __probe.after = (ids) => {
      if (!ids.includes(20)) return;
      setTimeout(() => {
        __probe.cancel = { at: performance.now() - t0, result: Module._uno_probe_stop(100) };
        unoHost.dispatchSignals();
        __probe.cancel.timer = unoHost.timer; __probe.cancel.timerMs = unoHost.timerMs;
      }, 0);
    };
    return { okA, okB, a, b: bMs, armedByReplace: s.armed - armed0, stale, staleTimers: s.staleTimers, drainsByStale: s.drains - drains0 };
  })()`);
  report.check('deadline.replaced_by_earlier', seq.okA && seq.okB && seq.a === 100 && seq.b === 20 && seq.armedByReplace === 1, JSON.stringify(seq));
  report.check('deadline.stale_generation_rejected', seq.stale === false && seq.staleTimers >= 1 && seq.drainsByStale === 0);
  await b.waitFor('__probe.cancel !== undefined', 'cancel after the 20 ms tick');
  await b.waitFor('performance.now() - __probe.t0 > 150', '100 ms deadline passed');
  const after = await b.evaluate(`(() => {
    const ticks = (id) => __probe.turns.filter((t) => t.ids.includes(id)).map((t) => +(t.at - __probe.t0).toFixed(1));
    return { at20: ticks(20), at100: ticks(100), cancel: __probe.cancel };
  })()`);
  report.check('deadline.earlier_runs_first_once', after.at20.length === 1 && after.at20[0] >= 19 && after.at20[0] < 100, `20ms tick at ${after.at20}`);
  report.check('deadline.cancel_disarms', after.cancel.result === 0 && after.cancel.timer === 0 && after.cancel.timerMs === -1 && after.cancel.at < 100,
    JSON.stringify(after.cancel));
  report.check('deadline.cancelled_never_runs', after.at100.length === 0, `100ms ticks at ${after.at100}`);

  // A settled 500 ms idle window: no pump turn, drain, recheck, frame or rAF request.
  await b.waitFor(IDLE, 'idle before window');
  const w0 = await b.evaluate('__probe.snap()');
  await sleep(500);
  const w1 = await b.evaluate('__probe.snap()');
  const delta = { turns: w1.turns - w0.turns, frames: w1.frames - w0.frames, rafCalls: w1.rafCalls - w0.rafCalls,
    pumpTurns: w1.stats.turns - w0.stats.turns, drains: w1.stats.drains - w0.stats.drains, rechecks: w1.stats.rechecks - w0.stats.rechecks,
    window: Math.round(w1.at - w0.at) };
  report.check('deadline.idle_500ms_no_work', delta.window >= 500 && delta.turns === 0 && delta.frames === 0 && delta.rafCalls === 0
    && delta.pumpTurns === 0 && delta.drains === 0 && delta.rechecks === 0 && !w1.timer && !w1.wakeQueued, JSON.stringify(delta));
  report.fact('deadline', { samples, t30, seq, after, idle: delta, stats: w1.stats });
  finish(b, report, 'deadline');
}

async function caseVisibility(ctx, report) {
  const b = await openPage(ctx, report, 'visibility');
  const REPEATER = 7;
  // Activate the page before hiding it. A headless page has no focus, so its first activation would
  // otherwise happen on return, about 25 ms after the resumed frame was requested, and draw the
  // focus change as a second frame.
  await b.evaluate("(window.dispatchEvent(new Event('focus')), true)");
  await b.waitFor(IDLE, 'page activated');
  await sleep(250);
  await b.waitFor(IDLE, 'page activated');
  report.check('visibility.repeater_started', await b.evaluate(`(unoHost.drain(), Module._uno_probe_timer(${REPEATER}, 100, 1) === 0 && (unoHost.dispatchSignals(), unoHost.timerMs > 0))`));
  await sleep(350);
  // A second real tab takes the foreground: the page receives a real visibilitychange.
  const other = await b.send('Target.createTarget', { url: 'about:blank' });
  await b.waitFor('document.visibilityState === "hidden" && __probe.vis.length >= 1', 'page hidden by the second tab');
  const hiddenAt = await b.evaluate('__probe.vis[0]');
  report.check('visibility.hidden_edge', hiddenAt.state === 'hidden' && !hiddenAt.timer && !hiddenAt.wakeQueued, JSON.stringify(hiddenAt));
  // Stay hidden for at least five repeater periods; resize the device scale while hidden.
  await sleep(650);
  await b.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor: 2, mobile: false });
  await sleep(50);
  const resumeMark = await b.evaluate('__probe.turns.length');
  await b.send('Page.bringToFront');
  await b.waitFor('document.visibilityState === "visible" && __probe.vis.length >= 2', 'page visible again');
  await b.waitFor(`${SETTLED} && __probe.turns.slice(${resumeMark}).some((t) => t.kind === 'frame')`, 'resumed frame');
  await sleep(50);
  const v = await b.evaluate(`({ vis: __probe.vis, edges: __probe.edges, resumed: __probe.turns.slice(${resumeMark}), all: __probe.turns, rafMax: __probe.rafMax, stats: unoHost.pumpStats, width: Module._uno_frame_width(), dpr: window.devicePixelRatio })`);
  // hide: after the page handled hiding; show: the visible edge before the page handled it.
  const [hide, show] = [v.vis[0], v.edges[1]];
  const hiddenMs = show.at - hide.at;
  report.check('visibility.both_edges', v.edges.length === 2 && v.vis.length === 2 && hide.state === 'hidden' && show.state === 'visible'
    && hiddenMs >= 500, `hidden for ${Math.round(hiddenMs)} ms`);
  const during = v.all.filter((t) => t.at > hide.at && t.at < show.at);
  report.check('visibility.hidden_no_work', during.length === 0 && show.frames === hide.frames && show.rafCalls === hide.rafCalls
    && show.stats.drains === hide.stats.drains && show.stats.turns === hide.stats.turns && show.stats.armed === hide.stats.armed,
    `calls=${during.length} frames=${show.frames - hide.frames} raf=${show.rafCalls - hide.rafCalls} drains=${show.stats.drains - hide.stats.drains}`);
  const ticksBefore = v.all.filter((t) => t.at < hide.at && t.ids.includes(REPEATER)).length;
  const firstWork = v.resumed.find((t) => t.ids.length);
  const lateTicks = v.resumed.filter((t) => t.at - show.at < 90).flatMap((t) => t.ids).filter((id) => id === REPEATER).length;
  report.check('visibility.one_late_tick', ticksBefore >= 2 && firstWork && firstWork.ids.filter((id) => id === REPEATER).length === 1 && lateTicks === 1,
    `before=${ticksBefore} first=${firstWork?.kind}:${firstWork?.ids} late=${lateTicks}`);
  const resumedFrames = v.resumed.filter((t) => t.kind === 'frame' && t.at - show.at < 90).length;
  report.check('visibility.one_fresh_frame', resumedFrames === 1 && v.rafMax <= 1 && v.stats.resumes === 1, `frames=${resumedFrames} rafMax=${v.rafMax}`);
  report.check('visibility.scale_rechecked', v.dpr === 2 && v.width === 2048, `dpr=${v.dpr} width=${v.width}`);
  // Work posted after the return paints.
  const pre = await b.evaluate(FRAME_HASH);
  report.check('visibility.post_after_resume', await b.evaluate('Module._uno_probe_post(500, 1, 501) === 0 && (unoHost.dispatchSignals(), true)'));
  await b.waitFor(`__probe.turns.some((t) => t.ids.includes(501)) && ${SETTLED} && unoHost.presented > ${pre.presented}`, 'posted work painted');
  const post = await b.evaluate(FRAME_HASH);
  report.check('visibility.posted_work_paints', post.hash !== pre.hash, `${pre.hash.slice(0, 12)}->${post.hash.slice(0, 12)}`);
  report.check('visibility.repeater_stopped', await b.evaluate(`Module._uno_probe_stop(${REPEATER}) === 0 && (unoHost.dispatchSignals(), true)`));
  await b.waitFor(IDLE, 'idle after repeater');
  await b.send('Target.closeTarget', { targetId: other.targetId });
  report.fact('visibility', { hide, show, resumedEdge: v.vis[1], hiddenMs: Math.round(hiddenMs), firstWork, resumedFrames, stats: v.stats });
  finish(b, report, 'visibility');
}

// Opens the shell of the diagnostic package (not its test scene) in `tab`.
async function openShell(ctx, report, tab, label, { backend = 'raster', script = '' } = {}) {
  const { manifest, dir } = ctx.pkg;
  const { server, port } = await ctx.serve(dir, manifest.files.map((f) => f.path));
  ctx.resources.unshift(() => server.close());
  await tab.send('Emulation.setDeviceMetricsOverride', { width: REGION.width, height: REGION.height, deviceScaleFactor: 1, mobile: false });
  // Else the first page has the focus and the later ones, after a click, may not.
  await tab.send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await tab.send('Page.addScriptToEvaluateOnNewDocument', { source: `${argumentsScript(['--scene', 'shell'])};${script}` });
  await tab.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await tab.send('Page.navigate', { url: `http://127.0.0.1:${port}/?backend=${backend}` }, NAV_MS);
  await tab.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', `${label} first frame`, NAV_MS);
  const build = tab.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check(`${label}.build_identity`, build === `UNO_BUILD ${manifest.build_id}`, build ?? 'no UNO_BUILD line');
}

// Not the 1024 x 720 that a host has before the page tells it the size of its region.
const REGION = { width: 1100, height: 760 };

// Waits for a frame after `presented`, then until none came for 150 ms and none is asked for.
async function rest(tab, presented, what) {
  await tab.waitFor(`${SETTLED} && unoHost.presented > ${presented}`, what);
  for (let last = -1; ;) {
    const now = await tab.evaluate(`(${SETTLED}) ? unoHost.presented : -1`);
    if (now >= 0 && now === last) return now;
    last = now;
    await sleep(150);
  }
}

async function clickShell(tab, id) {
  const at = await tab.evaluate(`({ x: Module._uno_shell_point(${id}, 0), y: Module._uno_shell_point(${id}, 1), presented: unoHost.presented })`);
  const p = { x: at.x, y: at.y, button: 'none' };
  await tab.send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...p });
  await tab.send('Input.dispatchMouseEvent', { type: 'mousePressed', ...p, button: 'left', buttons: 1, clickCount: 1 });
  await tab.send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...p, button: 'left', buttons: 0, clickCount: 1 });
  return at;
}

// Ids of `uno_shell_point`: two families and the empty text box of the TextInput page.
const TOGGLES = 1, RANGE_PROGRESS = 2, TEXT_INPUT = 3, TEXT_EMPTY = 17;

// Counts the listeners of the page, before any of its scripts runs.
const COUNT_LISTENERS = `(() => {
  const on = window.__listeners = [];
  const { addEventListener: add, removeEventListener: remove } = EventTarget.prototype;
  const same = (type, fn, options) => (l) => l.type === type && l.fn === fn && l.capture === Boolean(options?.capture ?? options);
  EventTarget.prototype.addEventListener = function (type, fn, options) {
    if (!on.some((l) => l.target === this && same(type, fn, options)(l))) on.push({ target: this, type, fn, capture: Boolean(options?.capture ?? options) });
    return add.call(this, type, fn, options);
  };
  EventTarget.prototype.removeEventListener = function (type, fn, options) {
    const i = on.findIndex((l) => l.target === this && same(type, fn, options)(l));
    if (i >= 0) on.splice(i, 1);
    return remove.call(this, type, fn, options);
  };
})()`;

// Hides or shows the page through its own listeners, and returns what the module heard.
const setHidden = (tab, hidden) => tab.evaluate(`(() => {
  const calls = [], real = Module._uno_visibility;
  Module._uno_visibility = (v) => { calls.push(v); return real(v); };
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => ${hidden} });
  document.dispatchEvent(new Event('visibilitychange'));
  Module._uno_visibility = real;
  return { calls, presented: unoHost.presented, frameRequested: unoHost.frameRequested, timer: unoHost.timer };
})()`);

// What a page that has ended answers. None of it may print a line.
const AFTER_END = `(() => {
  const t = performance.now();
  const answers = [Module._uno_drain(t), Module._uno_next(t), Module._uno_frame(t), Module._uno_resize(800, 600, 1),
    Module._uno_input_key(10, 65, 0, 0, t), Module._uno_input_pointer(3, 1, 2, 9, 9, 65536, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, t),
    Module._uno_signals(), Module._uno_surface_backend()];
  Module._uno_visibility(0); Module._uno_visibility(1);
  unoHost.drain(); unoHost.recheck(); unoHost.wake(); unoHost.dispatchSignals(); unoHost.requestFrame(); unoHost.teardown();
  return { answers, idle: !unoHost.frameRequested && !unoHost.wakeQueued && !unoHost.timer && !unoHost.started, listeners: __listeners.length };
})()`;

async function restartOn(ctx, report, backend, code) {
  const label = `restart.${backend}`;
  const b = await ctx.launchBrowser(ctx.resources);
  await openShell(ctx, report, b, label, { backend, script: COUNT_LISTENERS });
  const starts = [], carets = [], heap = {}, hashes = {};
  let listeners = null;
  // A WebGL frame can be read back only when the module was told before it.
  const look = async (cycle, scale) => {
    const from = await b.evaluate('(Module._uno_surface_capture(1), unoHost.requestFrame(), unoHost.presented)');
    await b.waitFor(`Module._uno_frame_width() === ${REGION.width * scale} && Module._uno_frame_height() === ${REGION.height * scale}`, `${label} ${cycle} the size of the region`);
    await rest(b, from, `${label} ${cycle} rest`);
    const seen = await b.evaluate(FRAME_HASH);
    const info = await b.evaluate('({ backend: Module._uno_surface_backend(), width: Module._uno_frame_width(), height: Module._uno_frame_height(), fbo: Module._uno_surface_gl_info(1), page: Module._uno_shell_page() })');
    starts.push({ cycle, scale, ...info, hash: seen.hash.slice(0, 12) });
    report.check(`${label}.${cycle}.backend_and_size`, info.backend === code && info.width === REGION.width * scale
      && info.height === REGION.height * scale && info.page === 0, JSON.stringify(info));
    hashes[scale] ??= seen.hash;
    report.check(`${label}.${cycle}.first_picture`, seen.hash === hashes[scale], `${seen.hash.slice(0, 12)} at ${scale}`);
    return seen;
  };
  // The place of the input method in a text box, empty and with a text. The app ends with the focus in it.
  const typeInto = async (cycle) => {
    await clickShell(b, TEXT_INPUT);
    await b.waitFor('Module._uno_shell_page() === 3', `${label} ${cycle} the TextInput page`);
    await sleep(500); // the page comes in with an animation
    await clickShell(b, TEXT_EMPTY);
    await b.waitFor('Module._uno_ime_state(0) === 1', `${label} ${cycle} the text box has the focus`);
    await sleep(100);
    const caret = () => b.evaluate(`({ sink: ['left', 'top', 'height'].map((k) => parseFloat(unoHost.input.sink.style[k])), ime: [1, 2, 4].map((i) => Module._uno_ime_state(i)) })`);
    const empty = await caret();
    await b.send('Input.insertText', { text: 'abc' });
    await b.waitFor('Module._uno_shell_text_len() === 3', `${label} ${cycle} the text`);
    await sleep(100);
    return { empty, typed: await caret() };
  };
  // Cycle 0 is the start with the page. Each later one ends the app before it and starts it again.
  for (let cycle = 0; cycle <= 10; cycle++) {
    const scale = cycle === 5 ? 2 : 1;
    if (cycle > 0) {
      await b.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: REGION.width - 4, y: REGION.height - 4, button: 'none' });
      await b.evaluate('unoHost.teardown(), true');
      const ended = await b.evaluate(AFTER_END);
      listeners ??= ended.listeners;
      report.check(`${label}.${cycle}.the_end_is_quiet`, ended.answers.join() === '-2,-2,-1,-1,-1,-1,0,0' && ended.idle
        && ended.listeners === listeners, `${JSON.stringify(ended)} listeners at the first end: ${listeners}`);
      await b.send('Emulation.setDeviceMetricsOverride', { ...REGION, deviceScaleFactor: scale, mobile: false });
      await b.waitFor(`window.devicePixelRatio === ${scale}`, 'the scale of the display');
      const started = await b.evaluate('(unoHost.start(), { started: unoHost.started, backend: Module._uno_surface_backend() })');
      report.check(`${label}.${cycle}.started`, started.started && started.backend === code, JSON.stringify(started));
    }
    const first = await look(cycle, scale);

    const hidden = await setHidden(b, true);
    const shown = await setHidden(b, false);
    report.check(`${label}.${cycle}.visibility_is_heard_once`, hidden.calls.join() === '0' && shown.calls.join() === '1'
      && !hidden.frameRequested && !hidden.timer, JSON.stringify({ hidden, shown }));
    await rest(b, shown.presented, `${label} ${cycle} shown again`);
    const again = await b.evaluate(FRAME_HASH);
    report.check(`${label}.${cycle}.same_picture_after_hide`, again.hash === first.hash, again.hash.slice(0, 12));

    const clicked = await clickShell(b, TOGGLES);
    await b.waitFor('Module._uno_shell_page() === 1', `${label} ${cycle} the page behind the click`);
    await rest(b, clicked.presented, `${label} ${cycle} clicked`);
    const after = await b.evaluate(FRAME_HASH);
    report.check(`${label}.${cycle}.a_click_changes_the_picture`, after.hash !== first.hash, after.hash.slice(0, 12));
    heap[cycle] = await b.evaluate('Module.HEAPU8.length');
    if (cycle % 10 === 0) carets.push(await typeInto(cycle));
  }
  // Cycle 5 has the largest frame.
  report.check(`${label}.the_memory_stays`, heap[10] === heap[5], JSON.stringify(heap));
  const [fresh, last] = carets;
  const atCaret = (c) => c.sink.every((v, i) => Math.abs(v - c.ime[i]) < 0.01);
  report.check(`${label}.caret_at_its_place`, atCaret(last.empty) && atCaret(last.typed) && last.typed.sink[0] > last.empty.sink[0]
    && JSON.stringify(last) === JSON.stringify(fresh), JSON.stringify({ fresh, last }));
  report.fact(label, { region: REGION, starts, heap, listeners_after_an_end: listeners });
  const lines = b.consoleLines().filter((l) => !l.startsWith('UNO_BUILD ')).concat(b.errors());
  report.check(`${label}.nothing_on_the_console`, lines.length === 0, lines.join(' | '));
  // A start that fails, as with a scale that the host refuses, and then one that works.
  const canvas = `document.getElementById('${backend === 'webgl' ? 'uno-gl' : 'uno-canvas'}')`;
  const shown = `({ text: document.getElementById('uno-host').innerText.trim(), role: document.getElementById('uno-host').getAttribute('role'),
    started: unoHost.started, canvas: (${canvas}?.getBoundingClientRect().width ?? -1) })`;
  await b.evaluate('(unoHost.teardown(), window.__start = Module._uno_start, Module._uno_start = () => -1, unoHost.start(), true)');
  const refused = await b.evaluate(shown);
  report.check(`${label}.a_failed_start_shows_the_message`, refused.text === 'The app could not start.' && refused.role === 'alert'
    && !refused.started && refused.canvas === 0, JSON.stringify(refused));
  await b.evaluate('(Module._uno_start = window.__start, unoHost.start(), true)');
  await look('after_a_failed_start', 1);
  const good = await b.evaluate(shown);
  report.check(`${label}.a_good_start_after_it_is_seen`, good.text === '' && good.role === null && good.started
    && good.canvas === REGION.width, JSON.stringify(good));
  await b.evaluate('unoHost.teardown(), true');
}

async function caseRestart(ctx, report) {
  await restartOn(ctx, report, 'raster', 1);
  await restartOn(ctx, report, 'webgl', 2);
}

// Two tabs of one browser, so that one wait serves both.
async function caseIdle(ctx, report) {
  const behind = await ctx.launchBrowser(ctx.resources);
  await openShell(ctx, report, behind, 'idle.behind');
  await rest(behind, 0, 'idle.behind rest');
  await clickShell(behind, RANGE_PROGRESS);
  await behind.waitFor('Module._uno_shell_page() === 2', 'the RangeProgress page');
  await behind.send('Emulation.setFocusEmulationEnabled', { enabled: false }); // it keeps a tab visible
  const front = await behind.openTab();
  await behind.waitFor('document.hidden', 'the first tab is behind the second');
  await openShell(ctx, report, front, 'idle.front');
  await rest(front, 0, 'idle.front rest');
  const clicked = await clickShell(front, TOGGLES);
  await front.waitFor('Module._uno_shell_page() === 1', 'the Toggles page');
  await rest(front, clicked.presented, 'idle.front clicked');
  await front.waitFor(IDLE, 'no timer is left');
  const tabs = { front, behind };
  for (const tab of Object.values(tabs)) await tab.evaluate(INSTRUMENT);
  const snap = async () => Object.fromEntries(await Promise.all(Object.entries(tabs).map(async ([name, tab]) => [name, await tab.evaluate('__probe.snap()')])));
  const before = await snap();
  await sleep(5000);
  const after = await snap();
  for (const name of Object.keys(tabs)) {
    const [a, z] = [before[name], after[name]];
    const { at: _a, ...was } = a;
    const { at: _z, ...is } = z;
    report.check(`idle.${name}.five_seconds_no_work`, z.at - a.at >= 5000 && z.state === (name === 'front' ? 'visible' : 'hidden')
      && !z.timer && !z.wakeQueued && JSON.stringify(was) === JSON.stringify(is), JSON.stringify({ before: was, after: is }));
  }
  report.fact('idle', { before, after });
  await behind.send('Page.bringToFront');
  await behind.waitFor('!document.hidden', 'the first tab is in front again');
  await behind.waitFor(`unoHost.presented > ${after.behind.presented + 10}`, 'the animation runs again');
  report.check('idle.behind.shows_its_page_again', await behind.evaluate('Module._uno_shell_page() === 2 && Module._uno_frame_width() === window.innerWidth'));
  for (const [name, tab] of Object.entries(tabs)) finish(tab, report, `idle.${name}`);
}

function selectedCases(ctx) {
  const cases = ctx.case ? [ctx.case] : CASES;
  for (const c of cases) if (!CASES.includes(c)) throw new Error(`unknown pump case ${c}; expected ${CASES.join(', ')}`);
  return cases;
}

export async function run(ctx) {
  const { report } = ctx;
  const cases = selectedCases(ctx);
  if (cases.includes('unit')) caseUnit(ctx, report);
  if (cases.includes('post')) await casePost(ctx, report);
  if (cases.includes('deadline')) await caseDeadline(ctx, report);
  if (cases.includes('visibility')) await caseVisibility(ctx, report);
  if (cases.includes('restart')) await caseRestart(ctx, report);
  if (cases.includes('idle')) await caseIdle(ctx, report);
}
