# Builds clearbar from the source in .\rust into .\app. The first time, cargo downloads the two libraries it needs from crates.io.
$ErrorActionPreference = 'Stop'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path += ";$env:USERPROFILE\.cargo\bin" }
Push-Location "$PSScriptRoot\rust"
try { cargo build --release --locked } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
New-Item "$PSScriptRoot\app" -ItemType Directory -Force | Out-Null
Copy-Item "$PSScriptRoot\rust\target\release\clearbar.exe" "$PSScriptRoot\app\clearbar.exe"
Write-Host "Built $PSScriptRoot\app\clearbar.exe"
