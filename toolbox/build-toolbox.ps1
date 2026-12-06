# Compiles ManuToolbox.exe with the C# compiler that ships with Windows (no extra tools needed).
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$csc  = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path $csc)) { throw 'csc.exe not found (.NET Framework 4 is required).' }
$outDir = Join-Path (Split-Path $here -Parent) 'src\Executables'
New-Item -ItemType Directory -Force $outDir | Out-Null
$out = Join-Path $outDir 'ManuToolbox.exe'
& $csc /nologo /target:winexe /optimize+ /platform:anycpu "/out:$out" "/win32manifest:$here\app.manifest" `
    /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll "$here\ManuToolbox.cs"
if ($LASTEXITCODE -ne 0) { throw "Compilation failed ($LASTEXITCODE)" }
Write-Host "Built: $out"
