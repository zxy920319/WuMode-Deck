# Run from the repository root with PowerShell 7 after building desktop/ui.
param([Parameter(Mandatory)][string]$Thumbprint,[Parameter(Mandatory)][string]$Client,[Parameter(Mandatory)][string]$ClientHash,
      [switch]$Worktree042,[string]$DesktopRpcHash,[string]$SkillHash,[switch]$StageOnly,
      [Parameter(Mandatory)][string]$SignTool)
$ErrorActionPreference='Stop'
$env:DEEPSEEK_API_KEY=$null
if($Thumbprint -notmatch '^[A-Fa-f0-9]{40}$' -or $ClientHash -notmatch '^[A-Fa-f0-9]{64}$'){throw 'Invalid pin'}
. "$PSScriptRoot/../desktop/installer/publisher.ps1"
Assert-WuModePublisher $Thumbprint
$cert=Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint"
if(!$cert.HasPrivateKey -or !$cert.Verify()){throw 'Missing signing identity'}
if((Get-FileHash -LiteralPath $Client).Hash -ne $ClientHash){throw 'Unexpected Client'}
Assert-WuModeFile $Client
if($Worktree042){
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
}
$env:WUMODE_CLIENT_SHA256=$ClientHash.ToLowerInvariant()
$env:WUMODE_WORKER_CERT_SHA256=$cert.GetCertHashString('SHA256')
$env:TAURI_CONFIG='{"identifier":"app.wumode.desktop.localrc","productName":"WuMode RC","app":{"windows":[{"title":"WuMode RC","width":1140,"height":760,"minWidth":840,"minHeight":570}]}}'
if($Worktree042){$env:TAURI_CONFIG=$null}
$dir=(New-Item -ItemType Directory -Path ("target/rc-"+[guid]::NewGuid())).FullName
Write-Output $dir
cargo build --locked --release -p wumode-file-worker
if($LASTEXITCODE){throw 'Worker build failed'}
$worker=Join-Path $dir 'WuMode-File-Worker.exe'
Copy-Item target/release/WuMode-File-Worker.exe $worker
Set-CandidateSignature $worker $Thumbprint $SignTool
$env:WUMODE_WORKER_IMAGE_SHA256=(Get-FileHash $worker).Hash
Copy-Item -LiteralPath $Client -Destination "$dir/wumode-client.exe"
if($Worktree042){
    $null=New-Item -ItemType Directory -Path "$dir/cli"
    Copy-Item -LiteralPath "$dir/wumode-client.exe" -Destination "$dir/cli/wumode.exe"
}
cargo build --locked --release -p wumode-desktop --features local-rc -j 6
if($LASTEXITCODE){throw 'Desktop build failed'}
$app=Join-Path $dir 'WuMode.exe'
Copy-Item target/release/WuMode.exe $app
Set-CandidateSignature $app $Thumbprint $SignTool
if($Worktree042){
    Assert-LocalReceiver $dir -StageOnly:$StageOnly
}
& $app doctor | Write-Output
if($LASTEXITCODE -ne 0){throw "Doctor failed $LASTEXITCODE"}
Get-FileHash "$dir/*.exe" | Select-Object Hash,Path
