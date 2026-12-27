# Installs clearbar, looks whether everything is in its place, and removes it again. For GitHub's machines: it takes the place of an installed clearbar.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
$exe = "$env:LOCALAPPDATA\Programs\clearbar\clearbar.exe"; $data = "$env:LOCALAPPDATA\clearbar"
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\clearbar'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$link = "$([Environment]::GetFolderPath('Programs'))\clearbar.lnk"
function Check([string]$what, [bool]$ok) { if (-not $ok) { if (Test-Path "$data\clearbar.log") { Get-Content "$data\clearbar.log" -TotalCount 30 }; throw "Not so: $what" }; Write-Host "ok  $what" }
function Wait-For([scriptblock]$what, [int]$seconds = 60) { for ($i = 0; $i -lt $seconds * 4 -and -not (& $what); $i++) { Start-Sleep -Milliseconds 250 }; [bool](& $what) }

function Run([string]$what, [string[]]$with) { $p = Start-Process $what $with -PassThru; $null = $p.Handle; $p.WaitForExit(); $p.ExitCode } # -Wait would also wait for the clearbar that it starts

$code = Run $Setup '--install', '--quiet'
Check 'the installer ended well' ($code -eq 0)
Check 'the program is there' (Test-Path $exe)
Check 'it is in the Start menu' (Test-Path $link)
Check 'it is in the list of installed apps' (Test-Path $listed)
Check 'it runs' (Wait-For { Get-Process clearbar -ErrorAction SilentlyContinue })
Check 'it starts with Windows' (Wait-For { (Get-ItemProperty $run).clearbar -like '*Programs\clearbar\clearbar.exe*' })
Check 'it takes the place of the taskbar' (Wait-For { (Test-Path "$data\settings.json") -and (Get-Content "$data\settings.json" -Raw | ConvertFrom-Json).ReplaceTaskbar })
Start-Sleep 5
Check 'it still runs' ([bool](Get-Process clearbar -ErrorAction SilentlyContinue))
if (Test-Path "$data\clearbar.log") { Write-Host 'Logged:'; Get-Content "$data\clearbar.log" -TotalCount 30 }

$code = Run $exe '--uninstall', '--quiet', '--all'
Check 'the removal ended well' ($code -eq 0)
Check 'nothing of it runs' (Wait-For { -not (Get-Process clearbar -ErrorAction SilentlyContinue) })
foreach ($rest in $exe, $link, $listed, "$data\settings.json") { Check "gone: $rest" (-not (Test-Path $rest)) }
Check 'it no longer starts with Windows' (-not (Get-ItemProperty $run).clearbar)
