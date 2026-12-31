# New Windows builds only. Historical verification keeps its own release pins.
. "$PSScriptRoot/receiver-gate.ps1"

function Assert-WuModeFile([string]$Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) {
        throw 'Expected a trusted timestamped signature'
    }
    Assert-WuModePublisher $signature.SignerCertificate.Thumbprint
}

function Assert-DeckHost([string]$Path, [string]$Version) {
    Assert-WuModeFile $Path
    $signer = (Get-AuthenticodeSignature -LiteralPath $Path).SignerCertificate
    if ($signer.GetCertHashString('SHA256') -ne (Get-PreviewCertificateHash $signer.Thumbprint)) {
        throw 'DECK_PUBLISHER_INVALID'
    }
    Assert-DeckProduct (Get-Item -LiteralPath $Path).VersionInfo $Version
}

function Set-CandidateSignature([string]$Path, [string]$Thumbprint, [string]$Tool) {
    Assert-WuModePublisher $Thumbprint
    $toolPath = (Get-Item -LiteralPath $Tool).FullName
    $sdk = Get-AuthenticodeSignature -LiteralPath $toolPath
    if ($sdk.Status -ne 'Valid' -or $sdk.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)' -or
        [IO.Path]::GetFileName($toolPath) -ne 'signtool.exe') { throw 'Expected Microsoft SDK SignTool' }
    & $toolPath sign /sha1 $Thumbprint /fd SHA256 /tr 'http://timestamp.digicert.com' /td SHA256 $Path
    if ($LASTEXITCODE) { throw 'Signing failed' }
    Assert-WuModeFile $Path
}
