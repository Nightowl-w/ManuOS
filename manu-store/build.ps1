# Builds the Rust Manu Store and copies it into the playbook (src\Executables\ManuStore.exe).
$ErrorActionPreference = 'Stop'
$env:PATH += ";$env:USERPROFILE\.cargo\bin"
Push-Location $PSScriptRoot
try {
    cargo test --release
    cargo build --release
    Copy-Item "$PSScriptRoot\target\release\manu-store.exe" "$PSScriptRoot\..\src\Executables\ManuStore.exe" -Force
    Write-Host 'Built: src\Executables\ManuStore.exe'
} finally { Pop-Location }
