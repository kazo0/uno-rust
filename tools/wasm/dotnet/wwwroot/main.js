// 10-07 fixture page: start the .NET runtime (SDK bootstrap), let Program.cs write its markers into
// #result, then append the runMain exit status and the terminal DONE marker. `?expect=<hex>` is
// forwarded as an application argument (the forced-mismatch control).
import { dotnet } from './_framework/dotnet.js';

const result = document.getElementById('result');
let finished = false;
const finish = (suffix) => {
  if (finished) return;
  finished = true;
  result.textContent += ` ${suffix} DONE`;
};
const describe = (e) => (e instanceof Error ? `${e.name}: ${e.message}` : String(e)).replace(/\s+/g, ' ');
addEventListener('unhandledrejection', (e) => finish(`ERROR=unhandledrejection ${describe(e.reason)}`));
addEventListener('error', (e) => finish(`ERROR=error ${describe(e.error ?? e.message)}`));

const args = [];
const expect = new URLSearchParams(location.search).get('expect');
if (expect !== null) {
  if (!/^[0-9a-f]{16}$/.test(expect)) throw new Error('expect must be 16 lowercase hex digits');
  args.push(`expect=${expect}`);
}

try {
  const { setModuleImports, runMain } = await dotnet.withApplicationArguments(...args).create();
  setModuleImports('main.js', { dom: { setResult: (text) => { result.textContent = text; } } });
  const code = await runMain();
  finish(`EXIT=${code}`);
} catch (e) {
  // A nonzero exit may surface as an ExitStatus rejection rather than a resolved code.
  finish(typeof e?.status === 'number' ? `EXIT=${e.status}` : `ERROR=runMain ${describe(e)}`);
}
