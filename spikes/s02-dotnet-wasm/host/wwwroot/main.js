// SPIKE-02 page glue: start the .NET runtime and let Program.cs write its markers into #result.
import { dotnet } from './_framework/dotnet.js';

const result = document.getElementById('result');

try {
  const { setModuleImports, runMain } = await dotnet.create();
  setModuleImports('main.js', { dom: { setResult: (text) => { result.textContent = text; } } });
  await runMain();
} catch (e) {
  result.textContent += ` ERROR=${e?.message ?? e}`;
}
