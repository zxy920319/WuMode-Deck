# Run from the repository root with PowerShell 7. Uses the official WiX 3.14.1 NuGet archive.
param([Parameter(Mandatory)][string]$Source,[Parameter(Mandatory)][string]$Thumbprint,[Parameter(Mandatory)][version]$Version,[switch]$StageOnly,
      [Parameter(Mandatory)][string]$SignTool)
$ErrorActionPreference='Stop'
$env:DEEPSEEK_API_KEY=$null
if($Thumbprint -notmatch '^[A-Fa-f0-9]{40}$'){throw 'Invalid signing pin'}
. "$PSScriptRoot/../desktop/installer/publisher.ps1"
Assert-WuModePublisher $Thumbprint
$src=(Resolve-Path $Source).Path
$commit=git rev-parse HEAD
if ($LASTEXITCODE -or $commit -notmatch '^[a-f0-9]{40}$' -or (git status --porcelain --untracked-files=no) -or
    $commit -cne (Get-Content -LiteralPath "$src/source.commit" -Raw).Trim()) {throw 'Use the same clean build commit'}
if($Version.ToString() -ne (Get-Content 'desktop/shell/tauri.conf.json' -Raw | ConvertFrom-Json).version){throw 'Use the current desktop version'}
$out=Join-Path $src "WuMode-$Version-x64.msi"
if($StageOnly){$out=Join-Path $src "WuMode-$Version-x64-candidate.msi"}
if(Test-Path $out){throw 'Use a new package version'}
$stage=(New-Item -ItemType Directory -Path "$src/build-$Version-$([guid]::NewGuid())").FullName
$zip='target/wix3141.zip'
if(!(Test-Path $zip)){Invoke-WebRequest 'https://api.nuget.org/v3-flatcontainer/wix/3.14.1/wix.3.14.1.nupkg' -OutFile $zip}
$hash=[Convert]::ToBase64String([Security.Cryptography.SHA512]::HashData([IO.File]::ReadAllBytes((Resolve-Path $zip))))
if($hash -cne 'UnChdB0hjeAgMK0v4C+QjEUhZB1OO1PLttenMhi4T3HV58TClIpk6s9nSMm2SLSqIsAaEmdBPD9APCBQ9nn70A=='){throw 'Unexpected WiX archive'}
Expand-Archive -LiteralPath $zip -DestinationPath "$stage/wix"
foreach($file in 'WuMode.exe','WuMode-File-Worker.exe','cli/wumode.exe'){
    Assert-WuModeFile "$src/$file"
}
Assert-DeckHost "$src/WuMode.exe" $Version.ToString()
$report=& "$src/WuMode.exe" doctor | Out-String
if($LASTEXITCODE -ne 0 -or $report -notmatch 'WebView2=true Worker=true signedPolicy=true' -or
   $report -notmatch 'Client=true'){throw "Self check failed $report"}
$cli=Join-Path $src 'cli/wumode.exe'
$signature=Get-AuthenticodeSignature -LiteralPath $cli
if($signature.Status -ne 'Valid'){throw 'CLIENT_SIGNATURE_INVALID'}
$policy=Get-Content "$PSScriptRoot/../desktop/installer/client-policy.json" -Raw | ConvertFrom-Json
Assert-ClientPolicy $policy (Get-FileHash $cli).Hash $signature.SignerCertificate.Thumbprint
Assert-LocalReceiver $src
$images=@('WuMode.exe','WuMode-File-Worker.exe')
$mft=Test-Path -LiteralPath "$src/WuMode-MFT.exe" -PathType Leaf
if ($mft) {
    Assert-WuModeFile "$src/WuMode-MFT.exe"
    $images+='WuMode-MFT.exe'
}
$components=foreach ($image in $images) {
    $protocol=if ($image -eq 'WuMode-MFT.exe') {'MFT1'} else {'WF01'}
    [ordered]@{
        path=$image; architecture='x86_64'; source_commit=$commit; version=$Version.ToString()
        signer=$Thumbprint; sha256=(Get-FileHash -LiteralPath "$src/$image").Hash
        protocol_min=$protocol; protocol_max=$protocol
    }
}
node desktop/installer/notices.mjs "$src/ThirdPartyNotices.txt"
if ($LASTEXITCODE) {throw 'Dependency notices failed'}
Copy-Item -LiteralPath desktop/installer/Recovery.txt -Destination $src
$internal=$signature.SignerCertificate.Subject -eq $signature.SignerCertificate.Issuer
[ordered]@{
    schema=1; source='https://github.com/zxy920319/WuMode-Deck'; source_commit=$commit
    version=$Version.ToString(); internal_signed=$internal; components=@($components)
    client='cli/wumode.exe'; client_policy=$policy; desktop_rpc_sha256=(Get-FileHash $cli).Hash
    migration='no automatic cutover'; recovery='Recovery.txt'
    notices='ThirdPartyNotices.txt'; notices_sha256=(Get-FileHash "$src/ThirdPartyNotices.txt").Hash
} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$src/components.json" -Encoding utf8NoBOM
& "$stage/wix/tools/candle.exe" -nologo "-dSource=$src" "-dVersion=$Version" "-dIncludeMft=$([int]$mft)" -out "$stage/deck.wixobj" desktop/installer/WuMode.wxs
if($LASTEXITCODE){throw 'Candle failed'}
& "$stage/wix/tools/light.exe" -nologo -out $out "$stage/deck.wixobj"
if($LASTEXITCODE){throw 'Light failed'}
& "$PSScriptRoot/../desktop/installer/check-layout.ps1" $out $Version.ToString()
Set-CandidateSignature $out $Thumbprint $SignTool
if (!$StageOnly) {
    [ordered]@{
        schema=1; version=$Version.ToString(); channel=$(if ($internal) {'internal'} else {'release'})
        package=[IO.Path]::GetFileName($out); sha256=(Get-FileHash $out).Hash
        manifest_sha256=(Get-FileHash "$src/components.json").Hash; publisher=$Thumbprint; commit=$commit
    } | ConvertTo-Json | Set-Content -LiteralPath "$out.release.json" -Encoding utf8NoBOM
}
Get-FileHash $out
