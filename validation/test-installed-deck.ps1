#requires -Version 7.2
# Read-only post-install regression test for the versioned per-user MSI.
[CmdletBinding()]
param([ValidateSet('running','not_running')][string]$ExpectedProcess = 'not_running')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../desktop/installer/publisher.ps1"
$version = (Get-Content "$PSScriptRoot/../desktop/shell/tauri.conf.json" -Raw | ConvertFrom-Json).version
if ($version -notmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}$' -or
    (Get-ItemPropertyValue 'HKCU:\Software\WuMode\WuMode042' Version) -ne $version) {
    throw 'Unexpected per-user registration'
}
$base = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Programs/WuMode $version"
$client = Join-Path $base 'cli/wumode.exe'
$rpc = Join-Path $base 'wumode-client.exe'
Assert-DeckHost (Join-Path $base 'WuMode.exe') $version
foreach ($file in @($client, $rpc)) { Assert-WuModeFile $file }
$policy = Get-Content "$PSScriptRoot/../desktop/installer/client-policy.json" -Raw | ConvertFrom-Json
$pin = $policy.approved[-1].sha256
if ((Get-FileHash $client).Hash -ne $pin -or (Get-FileHash $rpc).Hash -ne $pin) { throw 'Unexpected CLI digest' }
$status = & $client deck status | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $status.installation -ne 'registered' -or
    $status.verified -isnot [bool] -or !$status.verified -or
    $status.registered_version -ne $version -or $status.process -ne $ExpectedProcess) {
    throw 'CLI did not detect the expected MSI and host state'
}
"PASS signed Deck $version discovery ($ExpectedProcess)"
