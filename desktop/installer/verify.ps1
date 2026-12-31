#requires -Version 7.2
# Extract a local, approved versioned MSI into a new directory without installing.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Msi, [Parameter(Mandatory)][string]$SignerThumbprint)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. "$PSScriptRoot/publisher.ps1"
Assert-WuModePublisher $SignerThumbprint
$Msi = (Resolve-Path -LiteralPath $Msi).Path
Assert-WuModeFile $Msi
$out = Split-Path -Parent $Msi
$payload = $out
$inventory = Get-Content -LiteralPath (Join-Path $payload 'components.json') -Raw | ConvertFrom-Json
$images = @('WuMode.exe','WuMode-File-Worker.exe')
$includeMft = $inventory.components.path -ccontains 'WuMode-MFT.exe'
if ($includeMft) { $images += 'WuMode-MFT.exe' }
& "$PSScriptRoot/check-layout.ps1" -Msi $Msi -Version $inventory.version
$root = Join-Path $out ('自检 空间 ' + [guid]::NewGuid().ToString('N'))
$log = "$root.log"
$task = Start-Process -FilePath msiexec.exe -ArgumentList "/a `"$Msi`" /qn /norestart TARGETDIR=`"$root`" /L*v `"$log`"" -PassThru -WindowStyle Hidden -Wait
if ($task.ExitCode) { throw "Administrative extraction failed ($($task.ExitCode))" }
$files = @(Get-ChildItem -LiteralPath $root -File -Recurse | Where-Object Extension -ne '.msi')
$expected = $images + @('wumode.exe','components.json','ThirdPartyNotices.txt','Recovery.txt')
if (Compare-Object $files.Name $expected -CaseSensitive) { throw 'Unexpected package contents' }
$dir = ($files | Where-Object Name -eq 'components.json').DirectoryName
foreach ($file in $files) {
    $relative = if ($file.Name -ceq 'wumode.exe' -and $file.DirectoryName -eq (Join-Path $dir 'cli')) { 'cli/wumode.exe' } else { $file.Name }
    $reference = Join-Path $payload $relative
    if ($file.FullName -ne (Join-Path $dir $relative) -or (Get-FileHash -LiteralPath $reference).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
        throw 'Layout mismatch'
    }
}
$manifest = Get-Content -LiteralPath (Join-Path $dir 'components.json') -Raw | ConvertFrom-Json
if ($manifest.components.Count -ne $images.Count -or $manifest.source_commit -notmatch '^[a-f0-9]{40}$') { throw 'Invalid inventory' }
if (Compare-Object $manifest.components.path $images -CaseSensitive) {throw 'Unexpected inventory paths'}
foreach ($component in $manifest.components) {
    $path = Join-Path $dir $component.path
    Assert-WuModeFile $path
    if ($component.signer -ne $SignerThumbprint -or
        $component.sha256 -ne (Get-FileHash -LiteralPath $path).Hash) {throw 'Invalid component metadata'}
}
Assert-DeckHost "$dir/WuMode.exe" $manifest.version
Assert-WuModeFile "$dir/cli/wumode.exe"
Assert-TaskReceiver $dir $manifest
function Test-DesktopCheck([string]$Exe,[int]$ExpectedCode) {
    $result = & $Exe --self-check | ConvertFrom-Json
    if ($LASTEXITCODE -ne $ExpectedCode -or $result.exit_code -ne $ExpectedCode -or
        $result.version -ne $manifest.version -or $result.protocol -ne 'WF01' -or
        $result.tool_trust -ne 'not_granted') { throw "Unexpected self-check for $Exe" }
}
$exe = Join-Path $dir 'WuMode.exe'
$isolated = Join-Path $root '独立测试'
New-Item -ItemType Directory -Path $isolated | Out-Null
$copy = Join-Path $isolated 'WuMode.exe'
Copy-Item -LiteralPath $exe -Destination $copy
$oldPath = $env:PATH
Push-Location $isolated
try {
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    Test-DesktopCheck $exe 0
    Test-DesktopCheck $copy 21
    [IO.File]::WriteAllText((Join-Path $isolated 'WuMode-File-Worker.exe'),'invalid fixture')
    Test-DesktopCheck $copy 21
    $denied = '{"sources":[],"exclusions":[]}' | & $exe --migration-preflight | ConvertFrom-Json
    if ($LASTEXITCODE -ne 31 -or $denied.cutover -ne $false) {throw 'Unexpected activation'}
} finally {
    $env:PATH = $oldPath
    Pop-Location
}
Write-Output "PASS hashes, signatures, restricted PATH, missing and corrupt worker, invalid migration plan"
Write-Output $exe
