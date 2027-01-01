#!/usr/bin/env node
// Gives the browser package with the page "Touch" to a phone in the same network, for half an hour.
//
//   node tools/wasm/serve-lan.mjs --address ADDRESS [--port 8080] [--package target/wasm/touch]
//   node tools/wasm/serve-lan.mjs --check [--package target/wasm/touch]
//
// ADDRESS is the IPv4 address of this PC in the network of the phone. Only loopback and private
// addresses are taken, and no option allows more: a PC with a public address would open the server to
// the internet. Node's own modules only.
//
// It gives out the files that the manifest of the package lists, and not the manifest. A build has the
// paths of its PC in it, and with them the name of the user folder. They are overwritten with as many
// letters x, so that no offset in the wasm moves. When the name is still in a file after that, the
// server does not start, and says in which file and where, never the name itself.
//
// --check tries all of this on 127.0.0.1 and ends with SERVE_LAN_OK.
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, request } from 'node:http';
import { connect, isIPv4 } from 'node:net';
import { homedir, tmpdir } from 'node:os';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { Duplex } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const SELF = fileURLToPath(import.meta.url);
const REPO = resolve(dirname(SELF), '..', '..');
const LIFETIME_MS = 30 * 60 * 1000;
const NETS = [['127.0.0.0', 8], ['10.0.0.0', 8], ['172.16.0.0', 12], ['192.168.0.0', 16]];
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.wasm': 'application/wasm', '.txt': 'text/plain; charset=utf-8', '.data': 'application/octet-stream' };

// ---------------------------------------------------------------------------------------------
// Who may be reached and who may ask
// ---------------------------------------------------------------------------------------------

// An IPv4 address as one number. Never compare the beginning of the text.
const number = (address) => address.split('.').reduce((n, part) => n * 256 + Number(part), 0);

function isAllowed(address) {
  return isIPv4(address ?? '') && NETS.some(([net, bits]) => {
    const mask = -1 << (32 - bits);
    return (number(address) & mask) === (number(net) & mask);
  });
}

// ---------------------------------------------------------------------------------------------
// The paths of this PC
// ---------------------------------------------------------------------------------------------

const USER = basename(homedir());
if (!USER) throw new Error('this account has no home folder, so its name cannot be looked for');

// Bytes are searched as latin1 text: one letter is one byte, so places and lengths stay.
const pattern = (text) => Buffer.from(text).toString('latin1').replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// Between two folders stands /, \ or a doubled \.
const FOLDERS = [REPO, homedir()].map((folder) => new RegExp(folder.split(/[\\/]+/).map(pattern).join('[\\\\/]+'), 'gi'));
// %5C before the name is an encoded \, not the end of a word.
const NAME = new RegExp(`(?:(?<![a-z0-9])|(?<=%[0-9a-f]{2}))${pattern(USER)}(?![a-z0-9])`, 'gi');

function overwrite(bytes, patterns = FOLDERS) {
  let text = bytes.toString('latin1');
  for (const p of patterns) text = text.replace(p, (hit) => 'x'.repeat(hit.length));
  return Buffer.from(text, 'latin1');
}

// Throws when the name of the user folder is in the bytes, as a word of its own.
function refuseUserName(file, bytes) {
  const hits = [...bytes.toString('latin1').matchAll(NAME)];
  if (hits.length) throw new Error(`USER_FOLDER_NAME is still in ${file}, ${hits.length} time(s), first at byte ${hits[0].index}`);
}

// A message for the terminal; those of Node have whole paths in them.
const hide = (text) => overwrite(Buffer.from(text), [...FOLDERS, NAME]).toString();

// ---------------------------------------------------------------------------------------------
// The server
// ---------------------------------------------------------------------------------------------

// The files that the manifest lists, as they are given out.
function load(dir) {
  const manifest = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8').replace(/^\uFEFF/, ''));
  return new Map(manifest.files.map(({ path }) => {
    if (!/^[A-Za-z0-9_-][A-Za-z0-9._-]*$/.test(path) || /^manifest\.json$/i.test(path)) throw new Error('PACKAGE_NAME: the manifest lists something that is no file of the package');
    const body = overwrite(readFileSync(join(dir, path)));
    refuseUserName(path, body);
    return [`/${path}`, { type: MIME[extname(path)] ?? 'application/octet-stream', body }];
  }));
}

// The only way to a listening server, so the address is checked here, before anything else.
function serve(dir, { address, port, lifetimeMs = LIFETIME_MS }) {
  if (!isAllowed(address)) {
    throw new Error(`ADDRESS_REFUSED: --address needs an IPv4 address of this PC in ${NETS.map(([net, bits]) => `${net}/${bits}`).join(', ')}`);
  }
  const files = load(dir);
  let host;
  const server = createServer((req, res) => {
    if (req.headers.host !== host) return res.writeHead(421).end();
    if (req.method !== 'GET' && req.method !== 'HEAD') return res.writeHead(405, { Allow: 'GET, HEAD' }).end();
    // The text of the request is only looked up. No path is made from it.
    const path = req.url.split('?')[0];
    const file = files.get(path === '/' ? '/index.html' : path);
    if (!file) return res.writeHead(404).end();
    res.writeHead(200, { 'Content-Type': file.type, 'Content-Length': file.body.length, 'Cache-Control': 'no-store' });
    res.end(req.method === 'HEAD' ? undefined : file.body);
  });
  server.on('connection', (socket) => { if (!isAllowed(socket.remoteAddress)) socket.destroy(); });
  const closed = new Promise((done) => { server.on('close', done); });
  return new Promise((done, fail) => {
    server.on('error', fail);
    server.listen(port, address, () => {
      const timer = setTimeout(() => { server.close(); server.closeAllConnections(); }, lifetimeMs);
      server.on('close', () => clearTimeout(timer));
      host = new URL(`http://${address}:${server.address().port}`).host; // without the port when it is 80, as browsers do
      done({ server, port: server.address().port, ends: new Date(Date.now() + lifetimeMs), closed });
    });
  });
}

// ---------------------------------------------------------------------------------------------
// --check
// ---------------------------------------------------------------------------------------------

const ALLOWED = ['127.0.0.1', '10.0.0.1', '172.16.0.1', '172.31.255.254', '192.168.0.1'];
const REFUSED = ['0.0.0.0', '::', '::1', '169.254.1.1', '172.15.0.1', '172.32.0.1', '192.169.0.1', '11.0.0.1', '100.64.0.1', '8.8.8.8',
  '010.0.0.1', '10.0.0', '10.0.0.1.example.com', '::ffff:10.0.0.1', '167772161', 'localhost', '', undefined];

function ask(port, path, { method = 'GET', host = `127.0.0.1:${port}` } = {}) {
  return new Promise((done, fail) => {
    const req = request({ host: '127.0.0.1', port, path, method, headers: { host }, agent: false }, (res) => {
      const parts = [];
      res.on('data', (b) => parts.push(b));
      res.on('end', () => done({ status: res.statusCode, headers: res.headers, body: Buffer.concat(parts) }));
    });
    req.on('error', fail);
    req.end();
  });
}

// The three forms of a folder, looked for in another way than `overwrite` does it.
function hasFolder(bytes, folder) {
  const text = bytes.toString('latin1').toLowerCase();
  const parts = folder.split(/[\\/]/).map((p) => Buffer.from(p).toString('latin1').toLowerCase());
  return ['/', '\\', '\\\\'].some((separator) => text.includes(parts.join(separator)));
}

async function check(dir) {
  const failed = [];
  let count = 0;
  const expect = (name, ok) => {
    count++;
    if (!ok) failed.push(name);
    console.log(`${ok ? 'PASS' : 'FAIL'} ${name}`);
  };
  const thrown = (f) => { try { f(); return ''; } catch (e) { return e.message; } };
  const named = (text) => text.toLowerCase().includes(USER.toLowerCase());

  // Addresses, by the function and by the command. The package of the command does not exist, so
  // nothing can listen, whatever the answer is.
  for (const [list, want] of [[ALLOWED, true], [REFUSED, false]]) {
    for (const address of list) {
      const args = [SELF, ...(address === undefined ? [] : ['--address', address]), '--package', join(homedir(), 'no-such-package')];
      const run = spawnSync(process.execPath, args, { encoding: 'utf8' });
      const said = run.stdout + run.stderr;
      const right = run.status === 1 && said.includes('ADDRESS_REFUSED') === !want && said.includes('no-such-package') === want;
      expect(`address ${address === undefined ? 'none' : `"${address}"`} is ${want ? 'allowed' : 'refused'}`, isAllowed(address) === want && right);
      if (named(said)) expect('a message of the command without the name of the user folder', false);
    }
  }

  // The paths of the PC. These texts stay in memory: they have the real name in them.
  for (const [what, folder] of [['home folder', homedir()], ['folder of the repository', REPO]]) {
    for (const [form, separator] of [['/', '/'], ['\\', '\\'], ['doubled \\', '\\\\']]) {
      for (const [letters, change] of [['as it is', (t) => t], ['in capitals', (t) => t.toUpperCase()], ['in small letters', (t) => t.toLowerCase()]]) {
        const path = change(folder.split(/[\\/]/).join(separator));
        const before = Buffer.from(`\0\xff${path}${separator}a.rs${path}`);
        const after = overwrite(before);
        expect(`the ${what} with ${form}, ${letters}, is overwritten and the length stays`, hasFolder(before, folder) && !hasFolder(after, folder)
          && after.length === before.length && after.includes(`${separator}a.rs`));
      }
    }
  }
  for (const text of [`/c/Users/${USER}/a.rs`, `%5C${USER.toUpperCase()}%5C`, USER]) {
    const message = thrown(() => refuseUserName('catalog.js', overwrite(Buffer.from(`abc ${text}`))));
    expect('the name of the user folder in another form stops the server, and is not printed', /catalog\.js.*1 time/.test(message) && !named(message));
  }
  expect('a longer word with that name in it does not stop it', thrown(() => refuseUserName('a.js', Buffer.from(`q${USER}q`))) === '');

  const temp = mkdtempSync(join(tmpdir(), 'uno-serve-lan-'));
  const open = [];
  const start = async (from, options) => { const s = await serve(from, { address: '127.0.0.1', port: 0, ...options }); open.push(s.server); return s; };
  try {
    // What is asked for. Everything that must not come out is really there on the disk.
    const fixture = join(temp, 'package');
    mkdirSync(join(fixture, 'folder'), { recursive: true });
    writeFileSync(join(temp, 'secret.txt'), 'secret');
    writeFileSync(join(fixture, 'folder', 'secret.txt'), 'secret');
    writeFileSync(join(fixture, 'unlisted.txt'), 'secret');
    writeFileSync(join(fixture, 'index.html'), 'page');
    const manifest = (...names) => writeFileSync(join(fixture, 'manifest.json'), JSON.stringify({ files: names.map((path) => ({ path })) }));
    for (const name of ['../secret.txt', 'folder/secret.txt', 'folder\\secret.txt', '..', 'manifest.json', 'Manifest.JSON', '']) {
      manifest('index.html', name);
      expect(`a manifest that lists "${name}" stops the server`, thrown(() => load(fixture)).includes('PACKAGE_NAME'));
    }
    manifest('index.html');
    const small = await start(fixture);
    expect('the lifetime is 30 minutes', Math.abs(small.ends - Date.now() - 30 * 60 * 1000) < 5000);
    for (const path of ['/', '/index.html', '/?a=b']) {
      const r = await ask(small.port, path);
      expect(`GET ${path} gives the page`, r.status === 200 && r.body.toString() === 'page' && r.headers['cache-control'] === 'no-store' && r.headers['content-type'] === MIME['.html']);
    }
    const head = await ask(small.port, '/', { method: 'HEAD' });
    expect('HEAD / gives no body', head.status === 200 && head.headers['content-length'] === '4' && head.body.length === 0);
    for (const path of ['/manifest.json', '/unlisted.txt', '/nothing.txt', '/../secret.txt', '/%2e%2e/secret.txt', '/..%2fsecret.txt', '/..%5csecret.txt',
      '/folder/../../secret.txt', '/folder', '/folder/', '/folder/secret.txt', '//secret.txt', '/%', '/index%2ehtml', `http://127.0.0.1:${small.port}/`]) {
      const r = await ask(small.port, path).catch((e) => ({ status: e.code }));
      expect(`GET ${path.replace(/:\d+/, ':PORT')} gives 404`, r.status === 404 && r.body.length === 0);
    }
    for (const method of ['POST', 'PUT', 'DELETE', 'OPTIONS']) expect(`${method} / gives 405`, (await ask(small.port, '/', { method })).status === 405);
    for (const host of ['example.com', `example.com:${small.port}`, '127.0.0.1', `127.0.0.1:${small.port + 1}`, `localhost:${small.port}`]) {
      expect(`Host ${host.replace(String(small.port + 1), 'OTHER').replace(String(small.port), 'PORT')} gives 421`, (await ask(small.port, '/', { host })).status === 421);
    }

    // Who asks. A connection from elsewhere cannot be made here, so one is handed to the server.
    for (const [remoteAddress, want] of [['8.8.8.8', false], [undefined, false], ['10.0.0.1', true]]) {
      const socket = Object.assign(new Duplex({ read() {}, write(chunk, encoding, next) { next(); } }), { remoteAddress });
      small.server.emit('connection', socket);
      expect(`a connection from ${remoteAddress} is ${want ? 'kept' : 'closed'}`, socket.destroyed === !want);
      socket.destroy();
    }

    // The package itself.
    const real = await start(dir);
    const files = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8').replace(/^\uFEFF/, '')).files;
    for (const { path, bytes } of files) {
      const r = await ask(real.port, `/${path}`);
      const disk = readFileSync(join(dir, path));
      let changed = 0;
      let wrong = 0;
      for (let i = 0; i < disk.length; i++) if (disk[i] !== r.body[i]) { changed++; if (r.body[i] !== 0x78) wrong++; }
      expect(`/${path} comes with its length, ${changed} bytes are an x now and all others as they were`, r.status === 200 && r.body.length === bytes && disk.length === bytes && wrong === 0);
      expect(`/${path} has no path of this PC`, !hasFolder(r.body, homedir()) && !hasFolder(r.body, REPO) && thrown(() => refuseUserName(path, r.body)) === '');
    }
    expect('/manifest.json of the package gives 404', (await ask(real.port, '/manifest.json')).status === 404);

    // The end: one connection that says nothing, one in the middle of a request.
    const short = await start(fixture, { lifetimeMs: 1000 });
    const began = Date.now();
    const quiet = [connect(short.port, '127.0.0.1'), connect(short.port, '127.0.0.1')];
    for (const s of quiet) s.on('error', () => {});
    quiet[1].write('GET / HTTP/1.1\r\n');
    const ended = await Promise.race([short.closed.then(() => true), new Promise((r) => { setTimeout(r, 10_000, false).unref(); })]);
    const took = Date.now() - began;
    expect('after its lifetime of one second all connections are closed', ended && took > 800);
    expect('and the port does not answer any more', await ask(short.port, '/').then(() => false, (e) => e.code === 'ECONNREFUSED'));
    for (const s of quiet) s.destroy();
  } finally {
    for (const server of open) { server.close(); server.closeAllConnections(); }
    rmSync(temp, { recursive: true, force: true });
  }
  if (failed.length) throw new Error(`SERVE_LAN_FAILED ${failed.length} of ${count}`);
  console.log(`SERVE_LAN_OK ${count} cases`);
}

// ---------------------------------------------------------------------------------------------

async function main() {
  const { values } = parseArgs({ options: {
    address: { type: 'string' },
    port: { type: 'string', default: '8080' },
    package: { type: 'string', default: join(REPO, 'target/wasm/touch') },
    check: { type: 'boolean', default: false },
  } });
  const dir = resolve(values.package);
  if (values.check) return check(dir);
  const port = Number(values.port);
  if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('--port is a number from 1 to 65535');
  const { ends, closed } = await serve(dir, { address: values.address, port });
  console.log(`Open http://${values.address}:${port}/ on the phone.`);
  console.log(`It ends by itself at ${ends.toLocaleTimeString()}; Ctrl+C ends it before.`);
  await closed;
}

// Without a stack: that of Node has the path of this file.
process.on('uncaughtException', (e) => { console.error(hide(e.message)); process.exit(1); });
main().catch((e) => { console.error(hide(e.message)); process.exitCode = 1; });
