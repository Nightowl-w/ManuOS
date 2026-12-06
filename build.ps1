# Builds ManuOS.apbx from the src folder.
# An .apbx is a 7-Zip archive with password "malte" (what AME Wizard expects).
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$src  = Join-Path $root 'src'
$out  = Join-Path $root 'ManuOS-Playbook.apbx'

$sevenZip = (Get-Command 7z -ErrorAction SilentlyContinue).Source
if (-not $sevenZip) {
    foreach ($p in "$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe") {
        if (Test-Path $p) { $sevenZip = $p; break }
    }
}
if (-not $sevenZip) { throw '7-Zip not found. Install it first: winget install 7zip.7zip' }

if (Test-Path $out) { Remove-Item $out -Force }
& $sevenZip a -pmalte -mhe=on $out "$src\*"
if ($LASTEXITCODE -ne 0) { throw "7-Zip failed with exit code $LASTEXITCODE" }
Write-Host "Built: $out"
