// SPIKE-02 page glue: start the .NET runtime and let Program.cs write its markers into #result.
// With ?panic=1, Program.cs calls uno_spike_panic; the runtime error that ends the run is
// recorded as PANIC_TRAPPED=<message>.
import { dotnet } from './_framework/dotnet.js';

const result = document.getElementById('result');
const panicMode = new URLSearchParams(location.search).has('panic');
let reported = false;
// Keep stderr lines (the Rust panic hook prints through emscripten's stderr -> console.error).
const stderr = [];
const consoleError = console.error.bind(console);
console.error = (...a) => { stderr.push(a.join(' ')); consoleError(...a); };
const describe = (e) =>
  e instanceof Error ? `${e.name}: ${e.message}`
  : e && typeof e === 'object' ? `${e.constructor?.name ?? 'object'} ${JSON.stringify(e)}`
  : String(e);
const report = (source, e) => {
  if (reported) return;
  reported = true;
  const panic = stderr.join(' ').match(/UNO_PANIC:.*/)?.[0];
  const msg = `[${source}] ${describe(e)}${panic ? ` stderr: ${panic}` : ''}`.replace(/\s+/g, ' ');
  result.textContent += panicMode ? ` PANIC_TRAPPED=${msg}` : ` ERROR=${msg}`;
};
addEventListener('unhandledrejection', (e) => report('unhandledrejection', e.reason));
addEventListener('error', (e) => report('error', e.error ?? e.message));

try {
  const { setModuleImports, runMain } = await dotnet.withApplicationArguments(...(panicMode ? ['panic'] : [])).create();
  setModuleImports('main.js', { dom: { setResult: (text) => { result.textContent = text; } } });
  const code = await runMain();
  if (panicMode && !reported) {
    reported = true;
    result.textContent += ` ERROR=runMain returned ${code} without trapping`;
  }
} catch (e) {
  report('runMain', e);
}
