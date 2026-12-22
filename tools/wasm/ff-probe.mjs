// TEMPORARY (10-11): isolates the Firefox WebGL failure on the Ubuntu runner. Deleted before 10-11 closes.
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { join } from 'node:path';
const pw = createRequire(join(process.env.UNO_PLAYWRIGHT_DIR, 'package.json'))('playwright');
const [name, engine, headless, prefs, env, fakeX] = JSON.parse(process.argv[2]);
let xConnects = 0;
if (fakeX) { const s = createServer((c) => { xConnects++; c.on('error', () => {}); c.destroy(); }); await new Promise((r) => s.listen(6077, '127.0.0.1', r)); s.unref(); }
const draw = `(r,g,b)=>{const gl=window.gl; gl.clearColor(r,g,b,1); gl.clear(gl.COLOR_BUFFER_BIT); return gl.getError();}`;
const out = { name, engine, headless, prefs, env, DISPLAY: { ...process.env, ...env }.DISPLAY ?? '(unset)' };
let browser;
try {
  browser = await pw[engine].launch({ headless, env: { ...process.env, ...env }, ...(engine === 'firefox' ? { firefoxUserPrefs: prefs } : {}) });
  out.version = browser.version();
  const page = await browser.newPage({ viewport: { width: 400, height: 300 } });
  await page.setContent('<body style="margin:0"><canvas id=c width=400 height=300></canvas>');
  out.xBefore = xConnects;
  out.context = await page.evaluate(`(()=>{const c=document.getElementById('c');let m='no event';
    c.addEventListener('webglcontextcreationerror',(e)=>{m=e.statusMessage;});
    window.gl=c.getContext('webgl2'); if(!window.gl) return 'NULL: '+m;
    const x=gl.getExtension('WEBGL_debug_renderer_info'); return 'OK '+gl.getParameter(gl.VERSION)+' | '+(x?gl.getParameter(x.UNMASKED_RENDERER_WEBGL):gl.getParameter(gl.RENDERER));})()`);
  out.xAfter = xConnects;
  const pixel = async () => {
    await page.waitForTimeout(300);
    const b64 = (await page.screenshot({ type: 'png' })).toString('base64');
    return page.evaluate(async (s) => { const i = new Image(); i.src = 'data:image/png;base64,' + s; await i.decode(); const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const x = c.getContext('2d'); x.drawImage(i, 0, 0); return [...x.getImageData(200, 150, 1, 1).data].join(','); }, b64);
  };
  if (out.context.startsWith('OK')) {
    await page.evaluate(`(${draw})(1,0,0)`); out.red = await pixel();
    out.lost = await page.evaluate(`new Promise((r)=>{const c=document.getElementById('c');c.addEventListener('webglcontextlost',(e)=>{e.preventDefault();r(true)});window.lose=gl.getExtension('WEBGL_lose_context');lose.loseContext();setTimeout(()=>r(false),5000)})`);
    out.restored = await page.evaluate(`new Promise((r)=>{document.getElementById('c').addEventListener('webglcontextrestored',()=>r(true));lose.restoreContext();setTimeout(()=>r(false),5000)})`);
    await page.evaluate(`(${draw})(0,1,0)`); out.green = await pixel();
  }
  if (process.env.PROBE_SUPPORT && engine === 'firefox') {
    try {
      await page.goto('about:support', { timeout: 15000 }); await page.waitForTimeout(4000);
      const t = await page.evaluate(`['graphics-features-tbody','graphics-tbody','graphics-gpu-1-tbody','graphics-diagnostics-tbody','graphics-failures-tbody','graphics-decisions-tbody','graphics-crashguards-tbody'].map((i)=>{const e=document.getElementById(i);return '['+i+'] '+(e?e.innerText:'absent')}).join('\\n')`);
      console.log(`--- about:support (${name})\n${t}\n---`);
    } catch (e) { console.log(`about:support: ${e.message.split('\n')[0]}`); }
  }
} catch (e) { out.error = e.message.split('\n').slice(0, 6).join(' / '); }
finally { await browser?.close(); }
console.log(`RESULT ${JSON.stringify(out)}`);
