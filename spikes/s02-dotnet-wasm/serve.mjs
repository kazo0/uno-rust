// Loopback static server for the published wwwroot plus a headless-Chrome driver over the DevTools
// protocol (adapted from spikes/s03-rust-wasm/serve.mjs). No npm dependencies: node:http + the
// built-in WebSocket (Node 22+).
//
//   node serve.mjs <wwwroot> <port>
//   node serve.mjs <wwwroot> <port> --chrome <chrome> [--page "/?panic=1"]
//
// The driver loads the page, waits until #result holds a terminal marker (DONE, PANIC_TRAPPED= or
// ERROR=), and prints the console messages followed by `RESULT: <#result text>`.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join } from 'node:path';
import { tmpdir } from 'node:os';
import { spawn } from 'node:child_process';

const args = process.argv.slice(2);
const root = args[0];
const port = Number(args[1] ?? 8138);
const opt = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : null);
const chromePath = opt('--chrome');
const pageUrl = `http://127.0.0.1:${port}${opt('--page') ?? '/'}`;

const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.dat': 'application/octet-stream',
};

const server = createServer(async (req, res) => {
  let path = decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname);
  if (path === '/') path = '/index.html';
  if (path.includes('..') || path.includes('\\')) {
    res.writeHead(403).end();
    return;
  }
  try {
    const data = await readFile(join(root, path));
    res.writeHead(200, { 'Content-Type': types[extname(path)] ?? 'application/octet-stream' });
    res.end(data);
  } catch {
    res.writeHead(404).end();
  }
});

server.listen(port, '127.0.0.1', async () => {
  console.log(`serving ${root} on http://127.0.0.1:${port}/`);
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
  const flags = [
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--remote-allow-origins=*',
    '--remote-debugging-port=0',
    `--user-data-dir=${join(tmpdir(), `s02-cdp-${process.pid}`)}`,
  ];
  // GitHub's ubuntu runners restrict unprivileged user namespaces, which Chrome's sandbox needs.
  if (process.platform === 'linux') flags.push('--no-sandbox');
  const chrome = spawn(chromePath, [...flags, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  let stderr = '';
  const cdpPort = await new Promise((resolve, reject) => {
    chrome.stderr.on('data', (b) => {
      stderr += b.toString();
      const m = stderr.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//);
      if (m) resolve(Number(m[1]));
    });
    chrome.on('exit', (code) => reject(new Error(`chrome exited ${code}: ${stderr.slice(-400)}`)));
  });

  const version = await (await fetch(`http://127.0.0.1:${cdpPort}/json/version`)).json();
  console.log(`CHROME=${version.Browser}`);
  const target = (await (await fetch(`http://127.0.0.1:${cdpPort}/json/list`)).json()).find((t) => t.type === 'page');
  if (!target) throw new Error('no page target');

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  const pending = new Map();
  let nextId = 0;
  const consoleLines = [];
  ws.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.method === 'Runtime.consoleAPICalled') {
      consoleLines.push(`console.${msg.params.type}: ${msg.params.args.map((a) => a.value ?? a.description ?? '').join(' ')}`);
    } else if (msg.method === 'Runtime.exceptionThrown') {
      const d = msg.params.exceptionDetails;
      consoleLines.push(`exception: ${d.exception?.description ?? d.text}`);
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
  const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true })).result?.result?.value;

  try {
    await send('Runtime.enable');
    await send('Page.enable');
    await send('Page.navigate', { url: pageUrl });
    let text = '';
    for (let i = 0; i < 600; i++) {
      text = String((await evaluate("document.getElementById('result')?.textContent ?? ''")) ?? '');
      if (/\bDONE\b|PANIC_TRAPPED=|ERROR=/.test(text)) break;
      await sleep(100);
    }
    await sleep(200); // let trailing console messages arrive
    for (const l of consoleLines) console.log(l);
    console.log(`RESULT: ${text}`);
  } finally {
    ws.close();
    chrome.kill();
  }
}
