# Builds clearbar from the source in .\src into .\app. Nothing is downloaded.
$ErrorActionPreference = 'Stop'
dotnet publish "$PSScriptRoot\src\clearbar.csproj" -c Release -o "$PSScriptRoot\app" --nologo -v quiet
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
Write-Host "Built $PSScriptRoot\app\clearbar.exe"
