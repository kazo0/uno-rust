#!/usr/bin/env node
// CI-only (Ubuntu browser job, ADR 0002): the public Release catalog on Firefox or WebKit through
// Playwright, on raster and WebGL2. Chromium runs through Node/CDP (tools/wasm/test.mjs); this
// driver exists because CDP cannot reach the other engines. Never run locally.
//
//   node tools/wasm/playwright.mjs --engine firefox|webkit --package DIR --points FILE --out FILE
//     --revision SHA --windows-run ID
//
// Playwright is loaded from UNO_PLAYWRIGHT_DIR, the job's verified `npm ci --ignore-scripts` install
// of tools/wasm/package-lock.json (playwright 1.66.1, outside the source tree). The points file is
// the Chromium Diagnostic run's `live-points.json` for the same Release revision. Each backend
// replays the live steps by real input, checks that every step changes the visible page, opens a second
// page and returns, and (WebGL) forces a context loss and restore, then writes one engine report.
// Hide and return counts as checked only when the engine really hid the page. Headless Firefox and
// WebKit did not (run 51347495688); the report then carries a NOT COVERED note and no assertion.
// A backend the engine cannot provide is reported with its actual backend, never as passed.
import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { inflateSync } from 'node:zlib';

const ENGINES = ['firefox', 'webkit'];
const BACKENDS = { raster: 1, webgl: 2 };
const MIN_CHANGED = 1500;
const MIN_SMALL = 100;
const WAIT_MS = 15_000;
// GPU-less CI runner: Firefox blocklists software WebGL, so force it on, like Chrome's SwiftShader
// opt-in (tools/wasm/test.mjs). Headless Firefox on Linux then creates WebGL contexts through GLX,
// which needs an X server the job does not run; MOZ_WEBGL_FORCE_EGL sends it to EGL instead, where
// Mesa's llvmpipe works without a display. `env` replaces the whole environment, hence the spread.
// WebKit needs nothing.
const launchOptions = (engine) => (engine === 'firefox' ? {
  headless: true,
  firefoxUserPrefs: { 'webgl.force-enabled': true },
  ...(process.platform === 'linux' ? { env: { ...process.env, MOZ_WEBGL_FORCE_EGL: '1' } } : {}),
} : { headless: true });
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.wasm': 'application/wasm', '.json': 'application/json', '.txt': 'text/plain; charset=utf-8', '.data': 'application/octet-stream' };

const sha = (b) => createHash('sha256').update(b).digest('hex');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function args(argv) {
  const o = {};
  for (let i = 0; i < argv.length; i += 2) {
    const k = argv[i]; const v = argv[i + 1];
    if (!k?.startsWith('--') || v === undefined) throw new Error(`bad argument ${k}`);
    o[k.slice(2)] = v;
  }
  for (const k of ['engine', 'package', 'points', 'out', 'revision', 'windows-run']) if (!o[k]) throw new Error(`--${k} is required`);
  if (!ENGINES.includes(o.engine)) throw new Error(`--engine must be one of ${ENGINES.join(', ')}`);
  return o;
}

// The Release package exactly as its manifest lists it (allow-list, sizes, hashes, revision).
function validateRelease(dir, revision) {
  const m = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8').replace(/^\uFEFF/, ''));
  if (m.kind !== 'Release') throw new Error(`PACKAGE_KIND ${m.kind}`);
  if (m.revision !== revision) throw new Error(`PACKAGE_REVISION ${m.revision} != ${revision}`);
  for (const f of m.files) {
    const bytes = readFileSync(join(dir, f.path));
    if (bytes.length !== f.bytes || sha(bytes) !== f.sha256) throw new Error(`PACKAGE_HASH_MISMATCH ${f.path}`);
  }
  if (m.exports.some((e) => /uno_(diag|probe|shell|case)|uno_diagnostic_build/.test(e))) throw new Error('PACKAGE_HAS_DIAGNOSTICS');
  return m;
}

function serve(dir, files) {
  const allowed = new Set(files);
  const server = createServer((req, res) => {
    const port = server.address().port;
    if (req.headers.host !== `127.0.0.1:${port}`) return res.writeHead(421).end();
    let path = decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname);
    if (path === '/') path = '/index.html';
    const name = /^\/[A-Za-z0-9._-]+$/.test(path) && !path.includes('..') ? path.slice(1) : null;
    if (!name || !allowed.has(name)) return res.writeHead(404).end();
    res.writeHead(200, { 'Content-Type': MIME[extname(name)] ?? 'application/octet-stream', 'Cache-Control': 'no-store' });
    res.end(readFileSync(join(dir, name)));
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => r(server)));
}

// RGB(A) 8-bit non-interlaced PNG (Playwright screenshots).
function decodePng(buffer) {
  let pos = 8; let width = 0; let height = 0; let colorType = 0; const idat = [];
  while (pos < buffer.length) {
    const len = buffer.readUInt32BE(pos); const type = buffer.toString('latin1', pos + 4, pos + 8);
    const data = buffer.subarray(pos + 8, pos + 8 + len);
    if (type === 'IHDR') { width = data.readUInt32BE(0); height = data.readUInt32BE(4); colorType = data[9]; }
    else if (type === 'IDAT') idat.push(data);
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

function changed(a, b) {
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

async function waitFor(page, expr, what, ms = WAIT_MS) {
  try {
    await page.waitForFunction(expr, null, { timeout: ms, polling: 50 });
  } catch (e) {
    throw new Error(`TIMEOUT waiting for ${what}: ${e.message.split('\n')[0]}`);
  }
}

async function quiet(page, presented) {
  await waitFor(page, `unoHost.presented > ${presented}`, 'next paint');
  let last = -1;
  for (let i = 0; i < 26; i++) {
    await sleep(150);
    const now = await page.evaluate('unoHost.presented');
    if (now === last && await page.evaluate('!unoHost.frameRequested')) return;
    last = now;
  }
}

async function shot(page) {
  return decodePng(await page.screenshot({ clip: { x: 0, y: 0, width: 1024, height: 720 }, type: 'png' }));
}

async function runBackend(pw, engine, url, backend, points, log) {
  const checks = [];
  const check = (name, ok, detail = '') => {
    checks.push({ name, ok: Boolean(ok), detail: String(detail) });
    console.log(`${ok ? 'PASS' : 'FAIL'} ${engine}.${backend}.${name} ${detail}`);
    if (!ok) throw new Error(`assertion failed: ${engine}.${backend}.${name} ${detail}`);
  };
  const browser = await pw[engine].launch(launchOptions(engine));
  const result = { ok: false, assertions: 0, actual_backend: null, checks };
  try {
    const context = await browser.newContext({ viewport: { width: 1100, height: 800 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto(`${url}?backend=${backend}`, { timeout: 60_000 });
    await waitFor(page, 'typeof unoHost !== "undefined" && unoHost.started && unoHost.presented >= 1', 'first frame', 60_000);
    const actual = await page.evaluate('Module._uno_surface_backend()');
    result.actual_backend = Object.keys(BACKENDS).find((k) => BACKENDS[k] === actual) ?? `unknown:${actual}`;
    if (result.actual_backend !== backend) {
      // The engine's own reason (webglcontextcreationerror.statusMessage) on a scratch canvas.
      const why = await page.evaluate(`(() => { const c = document.createElement('canvas'); let m = 'no event';
        c.addEventListener('webglcontextcreationerror', (e) => { m = e.statusMessage || '(empty statusMessage)'; });
        const gl = c.getContext('webgl2'); return gl ? 'webgl2 created on a scratch canvas' : m; })()`);
      log.push(`${engine}.${backend} context creation: ${why}`);
      errors.push(`engine: ${why}`);
    }
    check('backend', result.actual_backend === backend, `actual=${result.actual_backend} ${errors.join(' | ')}`); // the host's fallback reason is on stderr
    const exposed = await page.evaluate('Object.keys(Module).filter((k) => /^_uno_(diag|probe|shell|case)/.test(k) || k === "_uno_diagnostic_build")');
    check('no_test_exports', exposed.length === 0, exposed.join(','));
    await quiet(page, 0);
    let before = await shot(page);
    check('start.nonblank', colors(before) >= 16, `colors=${colors(before)}`);
    for (const step of points.steps) {
      const presented = await page.evaluate('unoHost.presented');
      if (step.insert !== null) await page.keyboard.insertText(step.insert);
      else {
        const at = points.points[backend]?.[step.name];
        if (!at) throw new Error(`no recorded point for ${backend} ${step.name}`);
        await page.mouse.click(at.x, at.y);
      }
      await quiet(page, presented);
      const after = await shot(page);
      const n = changed(before, after);
      check(`${step.name}.visible`, n >= (step.small ? MIN_SMALL : MIN_CHANGED), `changed=${n}`);
      check(`${step.name}.nonblank`, colors(after) >= 8, `colors=${colors(after)}`);
      before = after;
      if (step.recover) {
        // Hide behind a second page and return; the shell keeps painting the same selection.
        const other = await context.newPage();
        const hid = await waitFor(page, 'document.visibilityState === "hidden"', 'hidden').then(() => true, () => false);
        await sleep(400);
        const p0 = await page.evaluate('unoHost.presented');
        await other.close();
        await page.bringToFront();
        await waitFor(page, 'document.visibilityState === "visible"', 'visible');
        await page.evaluate('unoHost.requestFrame(), true');
        await quiet(page, p0);
        const back = await shot(page);
        if (hid) check('tab.same_page', changed(before, back) < MIN_CHANGED && colors(back) >= 8, `changed=${changed(before, back)}`);
        else {
          console.log(`NOT_COVERED ${engine}.${backend}.tab.same_page the page never became hidden`);
          log.push(`${engine}.${backend}: hide/return NOT COVERED, the page never became hidden`);
        }
        if (backend === 'webgl') {
          const p1 = await page.evaluate('unoHost.presented');
          await page.evaluate(`(() => { window.__unoLose = document.getElementById('uno-gl').getContext('webgl2').getExtension('WEBGL_lose_context'); __unoLose.loseContext(); return true; })()`);
          await waitFor(page, 'Module._uno_surface_backend() === 1', 'raster after loss');
          await quiet(page, p1);
          const lost = await shot(page);
          check('gl.lost_presents_raster', colors(lost) >= 8 && changed(before, lost) < MIN_CHANGED, `changed=${changed(before, lost)}`);
          const p2 = await page.evaluate('unoHost.presented');
          await page.evaluate('__unoLose.restoreContext(), true');
          await waitFor(page, 'Module._uno_surface_backend() === 2', 'WebGL after restoration');
          await quiet(page, p2);
          const restored = await shot(page);
          check('gl.restored_same_page', changed(lost, restored) < MIN_CHANGED && colors(restored) >= 8, `changed=${changed(lost, restored)}`);
        }
      }
    }
    const unexpected = errors.filter((e) => !/WebGL context lost|the WebGL context is lost/.test(e));
    check('no_console_errors', unexpected.length === 0, unexpected.join(' | '));
    result.ok = true;
  } finally {
    result.assertions = checks.length;
    await browser.close();
  }
  return result;
}

async function main() {
  const o = args(process.argv.slice(2));
  const dir = process.env.UNO_PLAYWRIGHT_DIR;
  if (!dir || !existsSync(join(dir, 'node_modules/playwright/package.json'))) throw new Error('UNO_PLAYWRIGHT_DIR does not hold the verified Playwright install');
  const pkg = JSON.parse(readFileSync(join(dir, 'node_modules/playwright/package.json'), 'utf8'));
  if (pkg.version !== '1.66.1') throw new Error(`PLAYWRIGHT_VERSION ${pkg.version} != 1.66.1`);
  const pw = createRequire(join(dir, 'package.json'))('playwright');
  const manifest = validateRelease(o.package, o.revision);
  const points = JSON.parse(readFileSync(o.points, 'utf8'));
  if (points.revision !== o.revision || points.build !== manifest.build_id) throw new Error(`POINTS_STALE ${points.revision}/${points.build}`);
  const server = await serve(o.package, manifest.files.map((f) => f.path));
  const url = `http://127.0.0.1:${server.address().port}/`;
  const log = [];
  const report = { engine: o.engine, browser_version: null, revision: o.revision, windows_run_id: o['windows-run'], playwright: pkg.version, build_id: manifest.build_id, backends: {}, notes: log };
  let failed = null;
  try {
    const probe = await pw[o.engine].launch(launchOptions(o.engine));
    report.browser_version = `${o.engine} ${probe.version()}`;
    await probe.close();
    for (const backend of Object.keys(BACKENDS)) {
      try {
        report.backends[backend] = await runBackend(pw, o.engine, url, backend, points, log);
      } catch (e) {
        failed ??= e.message;
        report.backends[backend] = { ok: false, assertions: 0, actual_backend: null, failure: e.message };
      }
    }
  } finally {
    server.close();
    writeFileSync(o.out, JSON.stringify(report, null, 2));
  }
  if (failed) {
    console.error(`PLAYWRIGHT_FAILED ${o.engine} ${failed}`);
    process.exit(1);
  }
  console.log(`PLAYWRIGHT_OK ${o.engine} ${report.browser_version}`);
}

main().catch((e) => { console.error(`PLAYWRIGHT_FAILED ${e.message}`); process.exit(1); });
