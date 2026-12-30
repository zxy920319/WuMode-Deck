#requires -Version 7.2
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. "$PSScriptRoot/receiver-gate.ps1"
function Expect-Rejection([scriptblock]$Test, [string]$Pattern) {
    try { & $Test } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        return
    }
    throw "Accepted unsafe input: $Pattern"
}
$policy = Get-Content "$PSScriptRoot/client-policy.json" -Raw | ConvertFrom-Json
$hash = 'b'*64
$signer = '75809A309210F8FA716BA6BA331E6A0A873075DD'
$current = '7659F19EFED17A64E7D5FF38842D7B8823412D34'
$client = '7f6416a68d90556337c4b2679bda7873df0c8936e799790be9726352437ad222'
Assert-ClientPolicy $policy $client $current
Expect-Rejection { Assert-ClientPolicy $policy $client $signer } 'NOT_APPROVED'
Expect-Rejection { Assert-ClientPolicy $policy $hash $current } 'NOT_APPROVED'
Expect-Rejection { Get-PreviewCertificateHash $signer } 'WuMode code signing'
Expect-Rejection {
    & "$PSScriptRoot/stage-update.ps1" -Version '0.1.70' -Sha256 $hash -SignerThumbprint $signer -InternalSigned
} 'WuMode code signing'
Expect-Rejection {
    & "$PSScriptRoot/stage-update.ps1" -Version '0.1.70' -Sha256 $hash -SignerThumbprint $current -InternalSigned
} 'supplied offline'
if ((Get-PreviewCertificateHash $current) -ne '60B07EA8756FDB0A7C787FB4E2C8FA73F84DC3DE06535C38238B31342C90C6B4') {
    throw 'Signer mismatch'
}
$policy.revoked = @($client)
Expect-Rejection { Assert-ClientPolicy $policy $client $current } 'REVOKED'
$policy.revoked = @()
$sample = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
try {
    Set-Content -LiteralPath "$sample/wumode-client.exe" -Value 'client'
    Expect-Rejection { Assert-LocalReceiver $sample.FullName -StageOnly } 'Bundled CLI'
    $null = New-Item -ItemType Directory -Path "$sample/cli"
    Set-Content -LiteralPath "$sample/cli/wumode.exe" -Value 'mismatch'
    Expect-Rejection { Assert-LocalReceiver $sample.FullName -StageOnly } 'Bundled CLI'
} finally {
    Remove-Item -LiteralPath "$sample/cli/wumode.exe", "$sample/wumode-client.exe" -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath "$sample/cli", $sample.FullName -ErrorAction SilentlyContinue
}
Expect-Rejection { Assert-ClientPolicy $policy ('a'*64) $signer } 'NOT_APPROVED'
Expect-Rejection { Assert-ClientPolicy $policy $hash ('b'*40) } 'NOT_APPROVED'
$policy.revoked = @($hash.ToUpperInvariant())
Expect-Rejection { Assert-ClientPolicy $policy $hash $signer } 'REVOKED'
$policy.min_protocol = 2
Expect-Rejection { Assert-ClientPolicy $policy $hash $signer } 'INVALID'
$ok = '{"protocol":1,"ready":true,"reason":"ready"}'
Assert-ReceiverReport $ok 0
Expect-Rejection { Assert-ReceiverReport $ok 45 } 'unavailable'
foreach ($bad in @($ok.Replace('true','false'), $ok.Replace('true','"true"'), $ok.Replace('1','2'), $ok.Replace('"ready"}','"client"}'))) {
    Expect-Rejection { Assert-ReceiverReport $bad 0 } 'unavailable'
}
Expect-Rejection { & "$PSScriptRoot/package.ps1" -ClientHash $hash -DesktopRpcHash '' } 'DesktopRpcHash'
'PASS receiver policy, revocation, startup protocol, readiness and missing RPC pin'
