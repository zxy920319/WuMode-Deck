# Run from the repository root with PowerShell 7 after building desktop/ui.
param([Parameter(Mandatory)][string]$Thumbprint,[Parameter(Mandatory)][string]$Client,[Parameter(Mandatory)][string]$ClientHash,
      [Parameter(Mandatory)][string]$DesktopRpcHash,[Parameter(Mandatory)][string]$SkillHash,[switch]$IncludeMft,
      [Parameter(Mandatory)][string]$SignTool)
$ErrorActionPreference='Stop'
$env:DEEPSEEK_API_KEY=$null
if($Thumbprint -notmatch '^[A-Fa-f0-9]{40}$' -or $ClientHash -notmatch '^[A-Fa-f0-9]{64}$'){throw 'Invalid pin'}
. "$PSScriptRoot/../desktop/installer/publisher.ps1"
Assert-WuModePublisher $Thumbprint
$cert=Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint"
if(!$cert.HasPrivateKey -or !$cert.Verify()){throw 'Missing signing identity'}
$commit=git rev-parse HEAD
if ($LASTEXITCODE -or $commit -notmatch '^[a-f0-9]{40}$' -or (git status --porcelain --untracked-files=no)) {throw 'Build from a clean commit'}
if((Get-FileHash -LiteralPath $Client).Hash -ne $ClientHash){throw 'Unexpected Client'}
Assert-WuModeFile $Client
if ($DesktopRpcHash -ne $ClientHash -or $SkillHash -notmatch '^[a-f0-9]{64}$' -or $SkillHash -match '^0+$') {
    throw 'Supply the reviewed RPC Client and embedded Skill hashes.'
}
$sig=Get-AuthenticodeSignature -LiteralPath $Client
if ($sig.Status -ne 'Valid') {throw 'CLIENT_SIGNATURE_INVALID'}
$policy=Get-Content "$PSScriptRoot/../desktop/installer/client-policy.json" -Raw | ConvertFrom-Json
Assert-ClientPolicy $policy $DesktopRpcHash $sig.SignerCertificate.Thumbprint
$env:WUMODE_DESKTOP_RPC_V1_SHA256=$DesktopRpcHash.ToLowerInvariant()
$env:WUMODE_INDEPENDENT_CLIENT_SHA256=$ClientHash.ToLowerInvariant()
$env:WUMODE_EMBEDDED_SKILL_SHA256=$SkillHash.ToLowerInvariant()
$env:WUMODE_WORKER_CERT_SHA256=$cert.GetCertHashString('SHA256')
$env:TAURI_CONFIG=$null
$env:WUMODE_MFT_IMAGE_SHA256=$null
$dir=(New-Item -ItemType Directory -Path ("target/rc-"+[guid]::NewGuid())).FullName
Write-Output $dir
cargo build --locked --release -p wumode-file-worker
if($LASTEXITCODE){throw 'Worker build failed'}
$worker=Join-Path $dir 'WuMode-File-Worker.exe'
Copy-Item target/release/WuMode-File-Worker.exe $worker
Set-CandidateSignature $worker $Thumbprint $SignTool
$env:WUMODE_WORKER_IMAGE_SHA256=(Get-FileHash $worker).Hash
$null=New-Item -ItemType Directory -Path "$dir/cli"
Copy-Item -LiteralPath $Client -Destination "$dir/cli/wumode.exe"
if ($IncludeMft) {
    cargo build --locked --release -p wumode-core --bin WuMode-MFT
    if($LASTEXITCODE){throw 'MFT build failed'}
    Copy-Item -LiteralPath target/release/WuMode-MFT.exe -Destination $dir
    Set-CandidateSignature "$dir/WuMode-MFT.exe" $Thumbprint $SignTool
    $env:WUMODE_MFT_IMAGE_SHA256=(Get-FileHash "$dir/WuMode-MFT.exe").Hash
}
cargo build --locked --release -p wumode-desktop --features local-rc -j 6
if($LASTEXITCODE){throw 'Desktop build failed'}
$app=Join-Path $dir 'WuMode.exe'
Copy-Item target/release/WuMode.exe $app
Set-CandidateSignature $app $Thumbprint $SignTool
Assert-LocalReceiver $dir
& $app doctor | Write-Output
if($LASTEXITCODE -ne 0){throw "Doctor failed $LASTEXITCODE"}
$commit | Set-Content -LiteralPath "$dir/source.commit"
Get-FileHash "$dir/*.exe","$dir/cli/wumode.exe" | Select-Object Hash,Path
