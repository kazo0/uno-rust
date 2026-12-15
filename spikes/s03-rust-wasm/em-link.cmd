@echo off
rem SPIKE-03 linker wrapper: rustc -> this script -> .NET's bundled em++.py.
rem The pack's em++.bat breaks under cmd quoting, so call the .py through the pack's Python.
setlocal
set "PACK=C:\Program Files\dotnet\packs"
set "SDK=%PACK%\Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64\11.0.0\tools"
set "PY=%PACK%\Microsoft.NET.Runtime.Emscripten.6.0.2.Python.win-x64\11.0.0\tools\python.exe"
set "DOTNET_EMSCRIPTEN_LLVM_ROOT=%SDK%\bin"
set "DOTNET_EMSCRIPTEN_BINARYEN_ROOT=%SDK%"
set "DOTNET_EMSCRIPTEN_NODE_JS=C:\Program Files\nodejs\node.exe"
set "EM_CACHE=%PACK%\Microsoft.NET.Runtime.Emscripten.6.0.2.Cache.win-x64\11.0.0\tools\emscripten\cache"
"%PY%" "%SDK%\emscripten\em++.py" %*
exit /b %ERRORLEVEL%
