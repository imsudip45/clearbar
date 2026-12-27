# Makes the package for the Microsoft Store. store\README.md tells what to do with it.
#
#   .\store.ps1 -Test      registers it on this computer only, to try it out (needs Developer Mode)
#   .\store.ps1 -Name ... -Publisher ... -PublisherName ... -Version 1.0.0.0
#
# The first time, cargo downloads the two libraries that clearbar needs from crates.io.
# Every run makes a new folder in .\app-store and leaves the earlier ones alone.
param(
    [string]$Name = 'clearbar.test', [string]$Publisher = 'CN=clearbar-test', [string]$PublisherName = 'clearbar test',
    [string]$Version = '1.0.0.0', [switch]$Test
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^[1-9]\d*\.\d+\.\d+\.0$') { throw 'The Store wants a version such as 1.0.0.0: not starting with 0, and ending in .0' }
if (-not $Test -and -not $PSBoundParameters.ContainsKey('Name')) { throw 'Give -Name, -Publisher and -PublisherName as Partner Center shows them, or use -Test.' }

$out = "$PSScriptRoot\app-store\$(Get-Date -Format 'yyyy-MM-dd HH-mm-ss')"; $layout = "$out\layout"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path += ";$env:USERPROFILE\.cargo\bin" }
Push-Location "$PSScriptRoot\rust"
try { cargo build --release --locked } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
New-Item $layout -ItemType Directory | Out-Null
Copy-Item "$PSScriptRoot\rust\target\release\clearbar.exe" $layout

$manifest = [IO.File]::ReadAllText("$PSScriptRoot\store\AppxManifest.xml")
foreach ($p in @{ Name = $Name; Publisher = $Publisher; PublisherName = $PublisherName; Version = $Version }.GetEnumerator()) {
    $manifest = $manifest.Replace('$' + $p.Key + '$', [Security.SecurityElement]::Escape($p.Value))
}
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest)
New-Item "$layout\Assets" -ItemType Directory | Out-Null
Copy-Item "$PSScriptRoot\store\Assets\S*.png" "$layout\Assets"
Copy-Item "$PSScriptRoot\LICENSE" $layout

$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $kit) { throw 'The Windows SDK is missing: https://developer.microsoft.com/windows/downloads/windows-sdk/' }
$tools = $kit.DirectoryName
& "$tools\makepri.exe" createconfig /cf "$out\pri.xml" /dq en-US | Out-Null
& "$tools\makepri.exe" new /pr $layout /cf "$out\pri.xml" /mn "$layout\AppxManifest.xml" /of "$layout\resources.pri" | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makepri failed.' }

if ($Test) {
    Add-AppxPackage -Register "$layout\AppxManifest.xml"
    Write-Host 'Ready: start clearbar from the Start menu. To take it away again, right-click it there and choose Uninstall.'
} else {
    $file = "$out\clearbar-$Version.msix"
    & "$tools\makeappx.exe" pack /d $layout /p $file | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'makeappx failed.' }
    Write-Host "Made $file. It is not signed: the Store does that."
}
