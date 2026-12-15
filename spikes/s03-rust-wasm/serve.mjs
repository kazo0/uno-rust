// Loopback static server (web/ first, then the cargo output dir) plus an optional headless-Chrome
// driver over the DevTools protocol. No npm dependencies: node:http + the built-in WebSocket.
//
//   node serve.mjs <port>
//   node serve.mjs <port> --chrome <chrome.exe> [--screenshots <dir>]
//
// The driver exists because `--dump-dom --virtual-time-budget` does not drive requestAnimationFrame:
// with real time and CDP the page runs at the compositor's frame rate, which is what the spike needs.
import { createServer } from 'node:http';
import { readFile, writeFile } from 'node:fs/promises';
import { extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';

const root = fileURLToPath(new URL('.', import.meta.url));
const roots = [join(root, 'web'), join(root, 'target', 'wasm32-unknown-emscripten', 'release')];
const args = process.argv.slice(2);
const port = Number(args[0] ?? 8137);
const chromePath = args.includes('--chrome') ? args[args.indexOf('--chrome') + 1] : null;
const shotDir = args.includes('--screenshots') ? args[args.indexOf('--screenshots') + 1] : null;
const pageUrl = `http://127.0.0.1:${port}/`;

const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
};

const server = createServer(async (req, res) => {
  let path = decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname);
  if (path === '/') path = '/index.html';
  if (path.includes('..') || path.includes('\\')) {
    res.writeHead(403).end();
    return;
  }
  for (const dir of roots) {
    try {
      const data = await readFile(join(dir, path));
      res.writeHead(200, { 'Content-Type': types[extname(path)] ?? 'application/octet-stream' });
      res.end(data);
      return;
    } catch {
      // try the next root
    }
  }
  res.writeHead(404).end();
});

server.listen(port, '127.0.0.1', async () => {
  console.log(`serving ${roots.join(' and ')} on ${pageUrl}`);
  if (!chromePath) return;
  try {
    await drive();
  } catch (e) {
    console.error(`driver failed: ${e.message}`);
    process.exitCode = 1;
  } finally {
    server.close();
  }
});

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function drive() {
  const profile = join(process.env.TEMP ?? '.', `s03-cdp-${process.pid}`);
  const chrome = spawn(
    chromePath,
    [
      '--headless=new',
      '--disable-gpu',
      '--no-first-run',
      '--remote-allow-origins=*',
      '--remote-debugging-port=0',
      `--user-data-dir=${profile}`,
      pageUrl,
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );
  let stderr = '';
  const portPromise = new Promise((resolve, reject) => {
    chrome.stderr.on('data', (b) => {
      stderr += b.toString();
      const m = stderr.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//);
      if (m) resolve(Number(m[1]));
    });
    chrome.on('exit', (code) => reject(new Error(`chrome exited ${code}: ${stderr.slice(-400)}`)));
  });
  const cdpPort = await portPromise;

  let target;
  for (let i = 0; i < 50 && !target; i++) {
    const list = await (await fetch(`http://127.0.0.1:${cdpPort}/json/list`)).json();
    target = list.find((t) => t.type === 'page' && t.url.startsWith(pageUrl));
    if (!target) await sleep(100);
  }
  if (!target) throw new Error('no page target');

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  const pending = new Map();
  let nextId = 0;
  ws.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.method === 'Page.screencastFrame') {
      // Ack so the next BeginFrame is produced; without it the screencast stalls after one frame.
      ws.send(JSON.stringify({ id: ++nextId, method: 'Page.screencastFrameAck', params: { sessionId: msg.params.sessionId } }));
      return;
    }
    const done = pending.get(msg.id);
    if (done) {
      pending.delete(msg.id);
      done(msg);
    }
  };
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(new Error('websocket failed'));
  });
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const id = ++nextId;
      pending.set(id, resolve);
      ws.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, returnByValue: true });
    return r.result?.result?.value;
  };

  try {
    await send('Runtime.enable');
    await send('Log.enable');
    // Headless Chrome produces compositor frames only while something consumes them;
    // a screencast keeps BeginFrames coming, which is what drives requestAnimationFrame.
    await send('Page.enable');
    await send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
    // Wait for the module, then for at least 60 rAF-driven frames.
    let frames = 0;
    for (let i = 0; i < 150 && frames < 60; i++) {
      frames = Number((await evaluate('window.__frames || 0')) ?? 0);
      if (frames < 60) await sleep(100);
    }
    if (shotDir && frames >= 60) {
      const shot1 = await send('Page.captureScreenshot', { format: 'png' });
      await writeFile(join(shotDir, 'screenshot-1.png'), Buffer.from(shot1.result.data, 'base64'));
      await sleep(500);
      const shot2 = await send('Page.captureScreenshot', { format: 'png' });
      await writeFile(join(shotDir, 'screenshot-2.png'), Buffer.from(shot2.result.data, 'base64'));
    }

    // glue.js writes the final marker after 120 frames.
    let text = '';
    for (let i = 0; i < 150; i++) {
      text = String((await evaluate("document.getElementById('result').textContent")) ?? '');
      if (/FRAMES=\d+/.test(text)) break;
      await sleep(100);
    }
    console.log(text);
  } finally {
    await send('Page.stopScreencast');
    ws.close();
    chrome.kill();
  }
}
