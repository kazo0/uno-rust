#!/usr/bin/env node
// Phase 10 browser verifier. Node built-ins only: node:http for a loopback static server and the
// built-in WebSocket for the Chrome DevTools protocol (CDP covers Chromium; Firefox/WebKit run
// under Playwright in CI, 10-05).
//
//   node tools/wasm/test.mjs <scenario> [--case NAME] [--timeout-ms N] [--package DIR] [--rebuild]
//
// Scenarios: link (inline, 10-01) and surface, pump, input-fonts, catalog, measure, each in its own
// module tools/wasm/scenarios/<name>.mjs exporting `run(ctx)`. Unknown or missing scenarios fail.
// Packages are built or validated in the scenario's `prepare`, which has its own bound (two builds);
// --timeout-ms bounds the scenario's `run` alone. --package stands in for the kind its manifest
// declares, and a run that does not use it fails.
// Navigation is limited to 60 s, each wait to 15 s and each capture to 30 s. Every failure, timeout,
// missing assertion or console error exits nonzero; sockets, browser and profile are always disposed.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { gzipSync, inflateSync } from 'node:zlib';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SCENARIOS = ['link', 'surface', 'pump', 'input-fonts', 'catalog', 'measure'];
const LINK_CASES = ['package', 'boot', 'missing-wasm'];
const NAV_MS = 60_000;
const WAIT_MS = 15_000;
const CAPTURE_MS = 30_000;
const BUILD_S = 1200;
const PREPARE_MS = (2 * (BUILD_S + 60) + 120) * 1000; // `catalog --case live` builds both kinds
const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.data': 'application/octet-stream',
  '.css': 'text/css; charset=utf-8',
  '.ttf': 'font/ttf',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml',
};

// ---------------------------------------------------------------------------------------------
// Arguments
// ---------------------------------------------------------------------------------------------

function parseArgs(argv) {
  const opts = { scenario: argv[0], case: null, timeoutMs: null, packageDir: null, rebuild: false };
  for (let i = 1; i < argv.length; i++) {
    const a = argv[i];
    const value = () => {
      if (i + 1 >= argv.length) throw new Error(`${a} needs a value`);
      return argv[++i];
    };
    if (a === '--case') opts.case = value();
    else if (a === '--timeout-ms') {
      opts.timeoutMs = Number(value());
      if (!Number.isInteger(opts.timeoutMs) || opts.timeoutMs <= 0) throw new Error('--timeout-ms needs a positive integer');
    } else if (a === '--package') opts.packageDir = resolve(value());
    else if (a === '--rebuild') opts.rebuild = true;
    else throw new Error(`unknown argument ${a}`);
  }
  if (!opts.scenario) throw new Error(`missing scenario; expected one of ${SCENARIOS.join(', ')}`);
  if (!SCENARIOS.includes(opts.scenario)) throw new Error(`unknown scenario ${opts.scenario}; expected one of ${SCENARIOS.join(', ')}`);
  if (opts.timeoutMs === null) throw new Error('--timeout-ms is required');
  return opts;
}

// ---------------------------------------------------------------------------------------------
// Assertions and reporting
// ---------------------------------------------------------------------------------------------

class Report {
  constructor(scenario) {
    this.scenario = scenario;
    this.assertions = [];
    this.facts = {};
  }
  check(name, ok, detail = '') {
    this.assertions.push({ name, ok: Boolean(ok), detail: String(detail) });
    console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${detail !== '' ? ` ${detail}` : ''}`);
    if (!ok) throw new Error(`assertion failed: ${name} ${detail}`);
  }
  fact(key, value) {
    this.facts[key] = value;
  }
}

function sha256(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Windows keeps a killed process's files locked for a moment. rmSync's own retry options do not wait
// on Node 24.8.0, so this pauses between tries.
function removeFolder(dir) {
  for (let i = 0; i < 25; i++) {
    try {
      rmSync(dir, { recursive: true, force: true });
      return;
    } catch { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 200); }
  }
  console.warn(`folder not removed: ${dir}`);
}

function dispose(ctx) {
  while (ctx.resources.length) { try { ctx.resources.shift()(); } catch { /* best effort */ } }
}

// ---------------------------------------------------------------------------------------------
// Package: build identity and allow-list
// ---------------------------------------------------------------------------------------------

async function pwsh(args, seconds, env = {}) {
  const r = await runBounded('pwsh', ['-NoProfile', '-File', join(REPO, 'tools/wasm/build.ps1'), ...args], { seconds, env });
  if (r.status !== 0) throw new Error(`build.ps1 ${args.join(' ')} ${r.error ?? `exited ${r.status}`}\n${r.stdout.slice(-2000)}\n${r.stderr.slice(-2000)}`);
  return r.stdout;
}

async function currentDigest() {
  const out = (await pwsh(['-Mode', 'Digest'], 120)).trim().split(/\r?\n/).pop();
  if (!/^[0-9a-f]{64}$/.test(out)) throw new Error(`bad source digest output: ${out}`);
  return out;
}

function readManifest(dir) {
  const path = join(dir, 'manifest.json');
  if (!existsSync(path)) throw new Error(`PACKAGE_MANIFEST_MISSING ${path}`);
  return JSON.parse(readFileSync(path, 'utf8').replace(/^\uFEFF/, ''));
}

// Validates a staged package against its manifest: exact allow-list, sizes and hashes. Returns
// the manifest or throws with a specific reason (used by the damaged-package control).
function validatePackage(dir, kind) {
  const manifest = readManifest(dir);
  if (manifest.schema !== 1 || manifest.kind !== kind) throw new Error(`PACKAGE_KIND ${manifest.kind}`);
  const allowed = new Set(['index.html', 'catalog.js', 'catalog.wasm', 'NOTICES.txt', ...manifest.optional_scripts, ...(manifest.data_files ?? [])]);
  const listed = new Map(manifest.files.map((f) => [f.path, f]));
  for (const name of allowed) if (!listed.has(name)) throw new Error(`PACKAGE_FILE_UNLISTED ${name}`);
  for (const name of readdirSync(dir)) {
    if (name === 'manifest.json') continue;
    if (!allowed.has(name) || !listed.has(name)) throw new Error(`PACKAGE_FILE_EXTRA ${name}`);
  }
  for (const [name, f] of listed) {
    if (!allowed.has(name)) throw new Error(`PACKAGE_FILE_NOT_ALLOWED ${name}`);
    const bytes = readFileSync(join(dir, name));
    if (bytes.length !== f.bytes) throw new Error(`PACKAGE_SIZE_MISMATCH ${name} ${bytes.length} != ${f.bytes}`);
    if (sha256(bytes) !== f.sha256) throw new Error(`PACKAGE_HASH_MISMATCH ${name}`);
  }
  return manifest;
}

// The one way a scenario gets a package. A valid package of the current tree is used as it is; any
// other is built first. `--package DIR` stands in for the kind DIR's own manifest declares, and is
// used or refused, never rebuilt. The digest is taken once, so both kinds come from one tree.
async function packageFor(ctx, kind) {
  const digest = ctx.digest ??= await currentDigest();
  const { packageDir, rebuild } = ctx.opts;
  const supplied = Boolean(packageDir) && readManifest(packageDir).kind === kind;
  ctx.packageUsed ||= supplied;
  const dir = supplied ? packageDir : join(REPO, 'target/wasm', kind.toLowerCase());
  let manifest = null;
  if (supplied || !rebuild) {
    try {
      manifest = validatePackage(dir, kind);
      if (manifest.source_digest !== digest) throw new Error(`PACKAGE_STALE built from ${manifest.source_digest}, the tree is ${digest}`);
    } catch (e) {
      if (supplied) throw new Error(`supplied package ${dir} refused: ${e.message}`);
      manifest = null;
    }
  }
  if (!manifest) {
    console.log(`building ${kind} from the current tree`);
    await pwsh(['-Mode', kind, '-TimeoutSec', String(BUILD_S)], BUILD_S + 60);
    manifest = validatePackage(dir, kind);
  }
  ctx.report.check('package.same_build', manifest.source_digest === digest, `kind=${kind} digest=${digest.slice(0, 16)} build=${manifest.build_id} dir=${dir}`);
  return { dir, manifest, digest };
}

// ---------------------------------------------------------------------------------------------
// Loopback static server
// ---------------------------------------------------------------------------------------------

// Serves exactly the listed files (paths under `dir`, with forward slashes) on 127.0.0.1. Validates
// Host, answers nothing outside the list and sends no COOP/COEP or credentials. `overrides` maps a
// file to { status } to stage a broken launch. With `options.gzip` (10-06 measure) every file is read
// and compressed at gzip level 9 before the server listens, so no run pays for it, and is served that
// way when the client accepts it; each request record carries the raw and encoded byte counts so
// transfer measurements can be validated against the server's own accounting.
function serve(dir, files, overrides = {}, options = {}) {
  const allowed = new Set(files);
  const requests = [];
  const gzipped = options.gzip ? new Map(files.map((name) => {
    const raw = readFileSync(join(dir, name));
    return [name, { raw, gz: gzipSync(raw, { level: 9 }) }];
  })) : null;
  const server = createServer((req, res) => {
    const host = req.headers.host;
    const port = server.address().port;
    const type = (name) => MIME[extname(name).toLowerCase()] ?? 'application/octet-stream';
    let path;
    try {
      path = decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname);
    } catch {
      path = null;
    }
    requests.push({ url: req.url, host });
    if (host !== `127.0.0.1:${port}`) return res.writeHead(421).end();
    if (req.method !== 'GET' && req.method !== 'HEAD') return res.writeHead(405).end();
    if (path === '/') path = '/index.html';
    const name = path?.slice(1);
    if (!allowed.has(name)) return res.writeHead(404).end();
    if (overrides[name]) return res.writeHead(overrides[name].status).end();
    if (gzipped) {
      const body = gzipped.get(name);
      const accepts = /\bgzip\b/.test(String(req.headers['accept-encoding'] ?? ''));
      const last = requests[requests.length - 1];
      last.name = name; last.raw = body.raw.length; last.encoded = accepts ? body.gz.length : body.raw.length; last.gzip = accepts;
      res.writeHead(200, {
        'Content-Type': type(name), 'Cache-Control': 'no-store',
        ...(accepts ? { 'Content-Encoding': 'gzip', Vary: 'Accept-Encoding' } : {}),
      });
      res.end(req.method === 'HEAD' ? undefined : (accepts ? body.gz : body.raw));
      return;
    }
    const body = readFileSync(join(dir, name));
    res.writeHead(200, { 'Content-Type': type(name), 'Cache-Control': 'no-store' });
    res.end(req.method === 'HEAD' ? undefined : body);
  });
  return new Promise((resolveServer) => {
    server.listen(0, '127.0.0.1', () => resolveServer({ server, port: server.address().port, requests }));
  });
}

async function rawRequest(port, path, host) {
  const { request } = await import('node:http');
  return new Promise((resolveReq, reject) => {
    const req = request({ host: '127.0.0.1', port, path, headers: { host }, method: 'GET' }, (res) => {
      res.resume();
      res.on('end', () => resolveReq(res.statusCode));
    });
    req.on('error', reject);
    req.end();
  });
}

// ---------------------------------------------------------------------------------------------
// Chrome over CDP
// ---------------------------------------------------------------------------------------------

function chromePath() {
  if (process.env.CHROME && existsSync(process.env.CHROME)) return process.env.CHROME;
  const candidates = process.platform === 'win32'
    ? ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe']
    : ['/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/chromium', '/usr/bin/chromium-browser'];
  const found = candidates.find((c) => existsSync(c));
  if (!found) throw new Error('Chrome not found; set CHROME');
  return found;
}

// Kills a process with everything it started. Elsewhere than Windows the process table is read once and
// the process dies first, so it cannot start more; a detached group would escape an outer kill.
function killTree(child) {
  if (!child?.pid || child.exitCode !== null || child.signalCode !== null) return;
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
    return;
  }
  const table = (spawnSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).stdout ?? '').trim().split('\n')
    .map((line) => line.trim().split(/\s+/).map(Number));
  const tree = [child.pid];
  for (const parent of tree) tree.push(...table.filter(([, ppid]) => ppid === parent).map(([pid]) => pid));
  for (const pid of tree) { try { process.kill(pid, 'SIGKILL'); } catch { /* already gone */ } }
}

// Children still running; `main` kills them when a scenario ends early.
const running = new Set();
function track(child) {
  running.add(child);
  child.on('exit', () => running.delete(child));
  return child;
}

// Runs one process with a wall-clock limit and collects its output. On timeout the whole tree is
// killed and the result resolves even if a pipe stays open. `error` is set when it did not finish.
function runBounded(cmd, args, { seconds, env = {} }) {
  const started = Date.now();
  return new Promise((done) => {
    const child = track(spawn(cmd, args, { cwd: REPO, env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'] }));
    const out = []; const err = [];
    child.stdout.on('data', (b) => out.push(b));
    child.stderr.on('data', (b) => err.push(b));
    let timer;
    const finish = (status, error) => {
      clearTimeout(timer);
      done({ status, error, stdout: Buffer.concat(out).toString('utf8'), stderr: Buffer.concat(err).toString('utf8'), ms: Date.now() - started });
    };
    timer = setTimeout(() => { killTree(child); finish(-1, `TIMEOUT after ${seconds} s`); }, seconds * 1000);
    child.on('error', (e) => finish(-1, e.message));
    child.on('close', (code, signal) => finish(code ?? -1, signal ? `killed by ${signal}` : null));
  });
}

async function withTimeout(promise, ms, what) {
  let timer;
  try {
    return await Promise.race([promise, new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(`TIMEOUT ${what} after ${ms} ms`)), ms); })]);
  } finally {
    clearTimeout(timer);
  }
}

// Profiles of browsers not disposed yet; `main` removes them when a scenario ends early.
const profiles = new Set();

// Launches a disposable headless Chrome and returns a CDP session on its blank page. The caller
// must call `dispose()`. With `visible` a person sees the window, and the page has the window's size;
// `closed` resolves when the page is gone.
async function launchBrowser(resources, { visible = false } = {}) {
  const profile = mkdtempSync(join(tmpdir(), 'uno-cdp-'));
  profiles.add(profile);
  resources.push(() => { removeFolder(profile); profiles.delete(profile); });
  const chrome = track(spawn(chromePath(), [
    // Without the feature a window behind another one counts as hidden, and a hidden page does nothing.
    visible ? '--disable-features=CalculateNativeWinOcclusion' : '--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-extensions',
    '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--window-size=1100,800',
    // GPU-less Linux (CI): Chrome 137+ gives WebGL no context unless SwiftShader is opted into,
    // and the host then falls back to raster. Windows keeps its default (WARP) unchanged.
    ...(process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : []),
    'about:blank',
  ], { stdio: ['ignore', 'ignore', 'pipe'] }));
  resources.unshift(() => killTree(chrome));
  let stderr = '';
  const cdpPort = await withTimeout(new Promise((resolvePort, reject) => {
    chrome.stderr.on('data', (b) => {
      stderr += b.toString();
      const m = stderr.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//);
      if (m) resolvePort(Number(m[1]));
    });
    chrome.on('exit', (code) => reject(new Error(`chrome exited ${code}: ${stderr.slice(-400)}`)));
  }), WAIT_MS, 'chrome start');
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    const list = await (await fetch(`http://127.0.0.1:${cdpPort}/json/list`)).json();
    target = list.find((t) => t.type === 'page');
    if (!target) await sleep(100);
  }
  if (!target) throw new Error('no page target');
  const version = await (await fetch(`http://127.0.0.1:${cdpPort}/json/version`)).json();
  const page = await connectPage(target.webSocketDebuggerUrl, resources, visible);
  // A second tab, in front of the first one, with the same functions.
  const openTab = async () => {
    const { targetId } = await page.send('Target.createTarget', { url: 'about:blank' });
    const list = await (await fetch(`http://127.0.0.1:${cdpPort}/json/list`)).json();
    return connectPage(list.find((t) => t.id === targetId).webSocketDebuggerUrl, resources, visible);
  };
  return { ...page, openTab, version, profile };
}

// One tab over its DevTools socket.
async function connectPage(url, resources, visible) {
  const ws = new WebSocket(url);
  resources.unshift(() => { try { ws.close(); } catch { /* closed */ } });
  const closed = new Promise((resolveClosed) => { ws.onclose = resolveClosed; });
  const pending = new Map();
  const events = [];
  let nextId = 0;
  ws.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.id && pending.has(msg.id)) {
      const done = pending.get(msg.id);
      pending.delete(msg.id);
      done(msg);
    } else if (msg.method) {
      events.push(msg);
    }
  };
  await withTimeout(new Promise((resolveWs, reject) => { ws.onopen = resolveWs; ws.onerror = () => reject(new Error('websocket failed')); }), WAIT_MS, 'cdp connect');
  const send = (method, params = {}, ms = WAIT_MS) => withTimeout(new Promise((resolveMsg) => {
    const id = ++nextId;
    pending.set(id, resolveMsg);
    ws.send(JSON.stringify({ id, method, params }));
  }), ms, method).then((msg) => {
    if (msg.error) throw new Error(`${method}: ${msg.error.message}`);
    return msg.result;
  });
  const evaluate = async (expression, ms = WAIT_MS) => {
    const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, ms);
    if (r.exceptionDetails) throw new Error(`evaluate failed: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
    return r.result.value;
  };
  const waitFor = async (expression, what, ms = WAIT_MS) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await evaluate(`Boolean(${expression})`)) return true;
      await sleep(50);
    }
    throw new Error(`TIMEOUT waiting for ${what} (${expression})`);
  };
  // Console errors, exceptions and log errors observed so far.
  const errors = () => events.filter((e) =>
    e.method === 'Runtime.exceptionThrown'
    || (e.method === 'Runtime.consoleAPICalled' && e.params.type === 'error')
    || (e.method === 'Log.entryAdded' && e.params.entry.level === 'error'))
    .map((e) => e.params.exceptionDetails?.exception?.description ?? e.params.entry?.text
      ?? e.params.args?.map((a) => a.value ?? a.description).join(' '));
  const consoleLines = () => events.filter((e) => e.method === 'Runtime.consoleAPICalled')
    .map((e) => e.params.args.map((a) => a.value ?? a.description).join(' '));
  await send('Runtime.enable');
  await send('Log.enable');
  await send('Page.enable');
  // A 1100 x 800 CSS px viewport at DPR 1, so the whole 1024 x 720 host is inside it (headless
  // --window-size leaves a 705 px tall viewport, which clips the host's bottom rows from
  // screenshots). Scenarios that need another DPR override this again.
  if (!visible) await send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 800, deviceScaleFactor: 1, mobile: false });
  await send('Target.setDiscoverTargets', { discover: true });
  // Headless Chrome produces BeginFrames (and so rAF) only while something consumes frames.
  ws.addEventListener('message', (e) => {
    const msg = JSON.parse(e.data);
    if (msg.method === 'Page.screencastFrame') {
      ws.send(JSON.stringify({ id: ++nextId, method: 'Page.screencastFrameAck', params: { sessionId: msg.params.sessionId } }));
    }
  });
  return { send, evaluate, waitFor, errors, consoleLines, events, closed };
}

// ---------------------------------------------------------------------------------------------
// PNG decoding (screenshots), RGB(A) 8-bit, non-interlaced
// ---------------------------------------------------------------------------------------------

function decodePng(buffer) {
  if (buffer.readUInt32BE(0) !== 0x89504e47) throw new Error('not a PNG');
  let pos = 8; let width = 0; let height = 0; let colorType = 0; const idat = [];
  while (pos < buffer.length) {
    const len = buffer.readUInt32BE(pos); const type = buffer.toString('latin1', pos + 4, pos + 8);
    const data = buffer.subarray(pos + 8, pos + 8 + len);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0); height = data.readUInt32BE(4); colorType = data[9];
      if (data[8] !== 8 || data[12] !== 0 || (colorType !== 2 && colorType !== 6)) throw new Error('unsupported PNG');
    } else if (type === 'IDAT') idat.push(data);
    pos += 12 + len;
  }
  const bpp = colorType === 6 ? 4 : 3; const stride = width * bpp;
  const raw = inflateSync(Buffer.concat(idat)); const out = Buffer.alloc(width * height * 4);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]; const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let x = 0; x < stride; x++) {
      const a = x >= bpp ? line[x - bpp] : 0; const b = prev[x]; const c = x >= bpp ? prev[x - bpp] : 0;
      let v = line[x];
      if (filter === 1) v += a; else if (filter === 2) v += b; else if (filter === 3) v += (a + b) >> 1;
      else if (filter === 4) { const p = a + b - c; const pa = Math.abs(p - a); const pb = Math.abs(p - b); const pc = Math.abs(p - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      line[x] = v & 0xff;
    }
    for (let x = 0; x < width; x++) {
      const o = (y * width + x) * 4;
      out[o] = line[x * bpp]; out[o + 1] = line[x * bpp + 1]; out[o + 2] = line[x * bpp + 2]; out[o + 3] = bpp === 4 ? line[x * bpp + 3] : 255;
    }
    prev = line;
  }
  return { width, height, pixels: out };
}

// ---------------------------------------------------------------------------------------------
// link (10-01-3)
// ---------------------------------------------------------------------------------------------

// Reads the page state the link checks need in one evaluation.
const PAGE_STATE = `(() => ({
  crossOriginIsolated: self.crossOriginIsolated,
  sharedHeap: typeof SharedArrayBuffer !== 'undefined' && Module.HEAPU8.buffer instanceof SharedArrayBuffer,
  heapBytes: Module.HEAPU8.length,
  presented: unoHost.presented,
  width: Module._uno_frame_width(), height: Module._uno_frame_height(),
  abi: Module._uno_host_abi_version(),
  diagnosticExport: typeof Module._uno_diagnostic_build,
  dpr: window.devicePixelRatio,
  userAgent: navigator.userAgent,
}))()`;

// Production readback (the Rust frame in the heap) vs what the 2D canvas holds, hashed in-page.
const READBACK = `(async () => {
  const w = Module._uno_frame_width(), h = Module._uno_frame_height();
  const ptr = Module._uno_pixels_ptr(), len = Module._uno_pixels_len();
  const heap = Module.HEAPU8.slice(ptr, ptr + len);
  const canvas = unoHost.canvas.getContext('2d').getImageData(0, 0, w, h).data;
  const digest = async (bytes) => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))).map((b) => b.toString(16).padStart(2, '0')).join('');
  const colors = new Set(); let opaque = 0;
  for (let i = 0; i < heap.length; i += 4) { if (heap[i + 3] === 255) opaque++; if (colors.size < 64) colors.add(heap[i] << 16 | heap[i + 1] << 8 | heap[i + 2]); }
  return { w, h, len, heap: await digest(heap), canvas: await digest(canvas), colors: colors.size, opaque, sample: Array.from(heap.slice(0, 4)) };
})()`;

const SETTLED = '!unoHost.frameRequested && !unoHost.wakeQueued && !unoHost.timer';

async function bootPage(browser, url) {
  await browser.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
  await browser.send('Page.navigate', { url }, NAV_MS);
}

async function linkBoot(ctx, report) {
  const { manifest, dir } = ctx.pkg;
  const files = manifest.files.map((f) => f.path).concat('manifest.json');
  const { server, port, requests } = await serve(dir, files);
  ctx.resources.unshift(() => server.close());
  // The server's own controls: wrong Host and traversal are refused before any file access.
  report.check('server.host_validated', await rawRequest(port, '/index.html', 'evil.example') === 421);
  report.check('server.traversal_rejected', await rawRequest(port, '/../Cargo.toml', `127.0.0.1:${port}`) === 404
    && await rawRequest(port, '/%2e%2e/Cargo.toml', `127.0.0.1:${port}`) === 404);
  report.check('server.unlisted_rejected', await rawRequest(port, '/link.map', `127.0.0.1:${port}`) === 404);

  const browser = await launchBrowser(ctx.resources);
  report.fact('browser', browser.version.Browser);
  // The live window now follows the viewport (F3, 10-05); the link boot checks assert the fixed
  // 1024x720 window, so pin the viewport to exactly that.
  await browser.send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 720, deviceScaleFactor: 1, mobile: false });
  await bootPage(browser, `http://127.0.0.1:${port}/`);
  await browser.waitFor('typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', 'first presented frame', NAV_MS);
  const state = await browser.evaluate(PAGE_STATE);
  report.fact('page', state);
  report.check('page.cross_origin_isolated_false', state.crossOriginIsolated === false);
  report.check('page.heap_nonshared', state.sharedHeap === false);
  report.check('page.abi_v1', state.abi === 1);
  report.check('page.public_build_has_no_diagnostics', state.diagnosticExport === 'undefined');
  report.check('page.frame_size', state.width === Math.round(1024 * state.dpr) && state.height === Math.round(720 * state.dpr), `${state.width}x${state.height} dpr=${state.dpr}`);
  const build = browser.consoleLines().find((l) => l.startsWith('UNO_BUILD '));
  report.check('page.build_identity', build === `UNO_BUILD ${manifest.build_id}`, build ?? 'no UNO_BUILD line');

  // Let startup settle (the JPEG decodes on a later pump and asks for its own frame) so the
  // readbacks below compare one stable frame.
  await browser.waitFor(SETTLED, 'settled startup');
  await sleep(250);
  await browser.waitFor(SETTLED, 'settled startup');
  // Frame 1 is nonblank and the canvas holds exactly the production readback.
  const first = await browser.evaluate(READBACK);
  report.fact('frame1', first);
  report.check('frame1.nonblank', first.colors >= 2 && first.opaque > 0, `colors=${first.colors} opaque=${first.opaque}`);
  report.check('frame1.canvas_equals_readback', first.heap === first.canvas, first.heap.slice(0, 16));

  // A second requested frame reaches the same root through the one-shot rAF default.
  await browser.waitFor(SETTLED, 'settled before frame 2');
  const before = await browser.evaluate('unoHost.presented');
  await browser.evaluate('unoHost.requestFrame(), true');
  await browser.waitFor(`unoHost.presented > ${before}`, 'second presented frame');
  await browser.waitFor(SETTLED, 'settled after frame 2');
  const second = await browser.evaluate(READBACK);
  const frameNumber = await browser.evaluate('Module._uno_frame(performance.now())');
  report.check('frame2.presented', second.heap === second.canvas && second.colors >= 2, `presented=${before + 1}`);
  report.check('frame2.same_root', frameNumber === (await browser.evaluate('unoHost.presented')) + 1, `next frame number ${frameNumber}`);
  await browser.evaluate('unoHost.present(), true');

  // Visible pixels: the screenshot's canvas region equals the production readback.
  const shot = await browser.send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1024, height: 720, scale: 1 } }, CAPTURE_MS);
  const png = decodePng(Buffer.from(shot.data, 'base64'));
  writeFileSync(join(ctx.evidence, 'link-screenshot.png'), Buffer.from(shot.data, 'base64'));
  const pixels = await browser.evaluate(`Array.from(Module.HEAPU8.slice(Module._uno_pixels_ptr(), Module._uno_pixels_ptr() + Module._uno_pixels_len()))`, CAPTURE_MS);
  let differing = 0;
  if (state.dpr === 1 && png.width === 1024 && png.height === 720) {
    for (let i = 0; i < png.pixels.length; i += 4) {
      if (png.pixels[i] !== pixels[i] || png.pixels[i + 1] !== pixels[i + 1] || png.pixels[i + 2] !== pixels[i + 2]) differing++;
    }
  } else differing = -1;
  report.check('visible.screenshot_equals_readback', differing === 0, `differing=${differing}/${png.width * png.height}`);

  // The nonshared heap grows safely: a 4096 x 2048 frame forces growth, the presenter re-reads
  // the heap view and the canvas still matches; then the original size returns.
  const heapBefore = await browser.evaluate('Module.HEAPU8.length');
  report.check('grow.resize_accepted', await browser.evaluate('Module._uno_resize(4096, 2048, 1)') === 0);
  const grown = await browser.evaluate('(() => { const n = Module._uno_frame(performance.now()); unoHost.present(); return { n, heap: Module.HEAPU8.length, w: Module._uno_frame_width() }; })()');
  const grownReadback = await browser.evaluate(READBACK, CAPTURE_MS);
  report.check('grow.heap_grew', grown.heap > heapBefore && grown.w === 4096, `${heapBefore} -> ${grown.heap}`);
  report.check('grow.canvas_equals_readback', grownReadback.heap === grownReadback.canvas);
  // The cap rejection is reported once on stderr (console.error); that one line is expected.
  const errorsBefore = browser.errors().length;
  report.check('grow.oversize_rejected', await browser.evaluate('Module._uno_resize(8192, 8192, 1)') === -1);
  await sleep(100);
  const capErrors = browser.errors().slice(errorsBefore);
  report.check('grow.oversize_reported', capErrors.length === 1 && capErrors[0].includes('exceeds the RGBA cap'), capErrors.join(' | '));
  const expectedErrors = new Set(capErrors);
  report.check('grow.restored', await browser.evaluate('Module._uno_resize(1024, 720, window.devicePixelRatio || 1)') === 0);

  // Visibility slot: hidden then shown asks for one fresh drain and frame.
  const presentedBefore = await browser.evaluate('unoHost.presented');
  await browser.evaluate('unoHost.onVisibility(false), unoHost.onVisibility(true), true');
  await browser.waitFor(`unoHost.presented > ${presentedBefore}`, 'frame after visibility resume');
  report.check('visibility.resume_frame', true);

  // No workers or helper threads.
  const targets = await browser.send('Target.getTargets');
  // Chrome's own component service workers (chrome-extension://...) are not the page's.
  const origin = `http://127.0.0.1:${port}`;
  const workers = targets.targetInfos.filter((t) => /worker/.test(t.type) && !t.url.startsWith('chrome-extension://'));
  report.fact('browser_workers', targets.targetInfos.filter((t) => /worker/.test(t.type)).map((t) => `${t.type} ${t.url}`));
  report.check('page.no_workers', workers.length === 0 && !targets.targetInfos.some((t) => t.type !== 'page' && t.url.startsWith(origin)),
    workers.map((t) => `${t.type} ${t.url}`).join(','));
  const errors = browser.errors().filter((e) => !expectedErrors.has(e));
  report.check('page.no_console_errors', errors.length === 0, errors.join(' | '));
  report.fact('requests', requests.length);
  await browser.evaluate('unoHost.teardown(), true');
}

// Control: the same package with catalog.wasm missing must not boot, and the failure must be the
// missing module (an abort naming the Wasm), not a timeout elsewhere.
async function linkMissingWasm(ctx, report) {
  const { manifest, dir } = ctx.pkg;
  const files = manifest.files.map((f) => f.path);
  const { server, port } = await serve(dir, files, { 'catalog.wasm': { status: 404 } });
  ctx.resources.unshift(() => server.close());
  const browser = await launchBrowser(ctx.resources);
  await bootPage(browser, `http://127.0.0.1:${port}/`);
  const end = Date.now() + WAIT_MS;
  let aborted = false;
  while (Date.now() < end && !aborted) {
    aborted = browser.errors().some((e) => /catalog\.wasm|Aborted|both async and sync fetching of the wasm failed/i.test(e ?? ''));
    if (!aborted) await sleep(100);
  }
  const presented = await browser.evaluate('typeof unoHost === "undefined" ? -1 : unoHost.presented');
  report.check('control.missing_wasm_aborts', aborted, browser.errors().slice(0, 2).join(' | '));
  report.check('control.missing_wasm_no_frame', presented === 0, `presented=${presented}`);
  dispose(ctx);
  report.check('control.profile_removed', !existsSync(browser.profile), browser.profile);
}

// Control: a git call that fails while the digest is taken is an error, never a clean tree.
async function linkDigestGitFailure(ctx, report) {
  let reason = '';
  try {
    await pwsh(['-Mode', 'Digest'], 120, { GIT_CONFIG_COUNT: '1', GIT_CONFIG_KEY_0: 'diff.algorithm', GIT_CONFIG_VALUE_0: 'bogus' });
  } catch (e) { reason = e.message; }
  const code = reason.match(/SOURCE_DIGEST_GIT_FAILED: git diff [\w -]*/)?.[0];
  report.check('control.digest_git_failure', code, code ?? 'digest succeeded');
}

// Control: a damaged copy of the package (one byte of catalog.js changed) fails validation with
// the hash mismatch before anything is served.
function linkDamagedPackage(ctx, report) {
  const copy = join(ctx.evidence, 'damaged-package');
  rmSync(copy, { recursive: true, force: true });
  mkdirSync(copy, { recursive: true });
  for (const name of readdirSync(ctx.pkg.dir)) copyFileSync(join(ctx.pkg.dir, name), join(copy, name));
  const js = readFileSync(join(copy, 'catalog.js'));
  js[Math.floor(js.length / 2)] ^= 0x20;
  writeFileSync(join(copy, 'catalog.js'), js);
  let reason = '';
  try { validatePackage(copy, 'Release'); } catch (e) { reason = e.message; }
  rmSync(copy, { recursive: true, force: true });
  report.check('control.damaged_package_rejected', reason.startsWith('PACKAGE_HASH_MISMATCH catalog.js'), reason);
}

// Control: a timeout ends the whole tree. The child starts a long-lived grandchild that shares its
// stdout, so a kill of the child alone leaves both the grandchild and an open pipe. The grandchild is
// detached because on Windows Node's other children end with it, whoever kills it.
async function linkTimeoutKillsTree(ctx, report) {
  const idle = 'setInterval(() => {}, 1000)';
  const child = `console.log(require('node:child_process').spawn(process.execPath, ['-e', '${idle}'], { detached: true, stdio: ['ignore', 'inherit', 'ignore'] }).pid); ${idle}`;
  const r = await runBounded(process.execPath, ['-e', child], { seconds: 2 });
  const pid = Number(r.stdout);
  report.check('control.timeout_reported', r.error?.startsWith('TIMEOUT') && pid > 0, `${r.error} after ${r.ms} ms, grandchild ${pid}`);
  const alive = () => { try { return process.kill(pid, 0); } catch { return false; } };
  for (let i = 0; i < 50 && alive(); i++) await sleep(100);
  const survived = alive();
  if (survived) process.kill(pid, 'SIGKILL');
  report.check('control.timeout_kills_tree', !survived, `grandchild ${pid} ${survived ? 'survived' : 'gone'}`);
}

// Control: a folder in use (another process's working directory) is removed once it is released.
async function linkLockedFolder(ctx, report) {
  const dir = mkdtempSync(join(tmpdir(), 'uno-locked-'));
  const holder = track(spawn(process.execPath, ['-e', 'console.log(1); setTimeout(() => {}, 700)'], { cwd: dir, stdio: ['ignore', 'pipe', 'ignore'] }));
  await new Promise((ready) => holder.stdout.once('data', ready)); // it takes the folder only once it runs
  removeFolder(dir);
  report.check('control.locked_folder_removed', !existsSync(dir), dir);
}

async function prepareLink(ctx) {
  if (ctx.case && !LINK_CASES.includes(ctx.case)) throw new Error(`unknown link case ${ctx.case}; expected ${LINK_CASES.join(', ')}`);
  ctx.pkg = await ctx.packageFor('Release');
}

async function runLink(ctx) {
  const { report } = ctx;
  const cases = ctx.case ? [ctx.case] : LINK_CASES;
  report.fact('build_id', ctx.pkg.manifest.build_id);
  report.fact('revision', ctx.pkg.manifest.revision);
  report.fact('files', ctx.pkg.manifest.files);
  if (cases.includes('package')) {
    linkDamagedPackage(ctx, report);
    await linkDigestGitFailure(ctx, report);
    await linkTimeoutKillsTree(ctx, report);
    await linkLockedFolder(ctx, report);
  }
  if (cases.includes('missing-wasm')) await linkMissingWasm(ctx, report);
  if (cases.includes('boot')) await linkBoot(ctx, report);
}

// ---------------------------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------------------------

async function main() {
  let opts;
  try {
    opts = parseArgs(process.argv.slice(2));
  } catch (e) {
    console.error(`usage: node tools/wasm/test.mjs <${SCENARIOS.join('|')}> [--case NAME] --timeout-ms N [--package DIR] [--rebuild]\n${e.message}`);
    process.exit(2);
  }
  const evidence = join(REPO, 'target/wasm/evidence', opts.scenario);
  mkdirSync(evidence, { recursive: true });
  const report = new Report(opts.scenario);
  const ctx = { opts, case: opts.case, evidence, resources: [], repo: REPO, report, packageFor: (kind) => packageFor(ctx, kind), runBounded, serve, launchBrowser, decodePng };
  const started = Date.now();
  let failure = null;
  try {
    let scenario = { prepare: prepareLink, run: runLink };
    if (opts.scenario !== 'link') {
      const module = join(REPO, 'tools/wasm/scenarios', `${opts.scenario}.mjs`);
      if (!existsSync(module)) throw new Error(`scenario module missing: ${module}`);
      scenario = await import(pathToFileURL(module).href);
      if (typeof scenario.prepare !== 'function' || typeof scenario.run !== 'function') throw new Error(`${module} must export prepare(ctx) and run(ctx)`);
    }
    await withTimeout(scenario.prepare(ctx), PREPARE_MS, `prepare ${opts.scenario}`);
    if (opts.packageDir && !ctx.packageUsed) throw new Error(`PACKAGE_UNUSED ${opts.scenario} ${opts.case ?? 'all cases'} does not use ${opts.packageDir}`);
    await withTimeout(scenario.run(ctx), opts.timeoutMs, `scenario ${opts.scenario}`);
    if (report.assertions.length === 0) throw new Error('no assertions ran');
  } catch (e) {
    failure = e.message;
  } finally {
    for (const child of running) killTree(child);
    dispose(ctx);
    for (const profile of profiles) removeFolder(profile);
  }
  const result = {
    scenario: opts.scenario, case: opts.case, ok: !failure, failure,
    elapsed_ms: Date.now() - started, assertions: report.assertions, facts: report.facts,
  };
  writeFileSync(join(evidence, 'report.json'), JSON.stringify(result, null, 2));
  if (failure) {
    console.error(`${opts.scenario.toUpperCase()}_FAILED ${failure}`);
    process.exit(1);
  }
  console.log(`${opts.scenario.toUpperCase()}_OK assertions=${report.assertions.length} elapsed_ms=${result.elapsed_ms}`);
  process.exit(0);
}

main();
