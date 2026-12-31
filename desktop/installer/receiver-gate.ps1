#requires -Version 7.2
# The signed MSI carries this policy in components.json. A loose file never
# grants runtime trust. The executable pins the selected digest separately.
function Assert-WuModePublisher([string]$Thumbprint) {
    if ($Thumbprint -ne '7659F19EFED17A64E7D5FF38842D7B8823412D34') {
        throw 'Expected the WuMode code signing certificate'
    }
}

function Get-PreviewCertificateHash([string]$Thumbprint) {
    Assert-WuModePublisher $Thumbprint
    return '60B07EA8756FDB0A7C787FB4E2C8FA73F84DC3DE06535C38238B31342C90C6B4'
}

# The standalone Client checks these signed version resources in addition
# to the Windows trust chain and the SHA-256 publisher certificate pin.
function Assert-DeckProduct($Info, [string]$Version) {
    if ($Version -notmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}\z' -or
        $Info.CompanyName -cne 'wumode' -or $Info.ProductName -cne 'WuMode' -or
        $Info.FileDescription -cne 'WuMode' -or $Info.ProductVersion -cne $Version -or
        $Info.FileVersion -cne $Version) { throw 'DECK_IDENTITY_INVALID' }
}

function Assert-ClientPolicy($Policy, [string]$Digest, [string]$Publisher) {
    if ($Policy.schema -isnot [long] -or $Policy.schema -ne 1 -or
        $Policy.protocol -isnot [long] -or $Policy.protocol -ne 1 -or
        $Policy.min_protocol -isnot [long] -or $Policy.min_protocol -ne 1 -or
        $Policy.approved -isnot [array] -or $Policy.revoked -isnot [array]) {
        throw 'CLIENT_POLICY_INVALID'
    }
    if ($Digest -notmatch '^[a-f0-9]{64}\z' -or $Digest -match '^0+$' -or
        $Publisher -notmatch '^[a-f0-9]{40}\z') { throw 'CLIENT_IDENTITY_INVALID' }
    foreach ($hash in $Policy.revoked) {
        if ($hash -isnot [string] -or $hash -notmatch '^[a-f0-9]{64}\z') { throw 'CLIENT_POLICY_INVALID' }
        if ($hash -eq $Digest) { throw 'CLIENT_REVOKED' }
    }
    $match = @($Policy.approved | Where-Object { $_.sha256 -is [string] -and $_.sha256 -eq $Digest })
    if ($match.Count -ne 1 -or $match[0].publisher -isnot [string] -or
        $match[0].publisher -ne $Publisher) { throw 'CLIENT_NOT_APPROVED' }
}

function Assert-ReceiverReport([string]$Text, [int]$ExitCode) {
    $report = ConvertFrom-Json -InputObject $Text -ErrorAction Stop
    if ($report -isnot [pscustomobject] -or $report.protocol -isnot [long] -or
        $report.protocol -ne 1 -or $report.ready -isnot [bool] -or !$report.ready -or
        $report.reason -cne 'ready' -or $ExitCode -ne 0) {
        throw "Task receiver unavailable ($ExitCode): $($report.reason)"
    }
}

function Assert-LocalReceiver([string]$Directory, [switch]$StageOnly) {
    $app=Join-Path $Directory 'WuMode.exe'
    $bundled = Join-Path $Directory 'cli/wumode.exe'
    $client = Join-Path $Directory 'wumode-client.exe'
    if (!(Test-Path -LiteralPath $bundled -PathType Leaf) -or
        (Get-FileHash -LiteralPath $bundled).Hash -ne (Get-FileHash -LiteralPath $client).Hash) {
        throw 'Bundled CLI missing or mismatched'
    }
    $staged=& $app --verify-staged-rpc | Out-String
    if($LASTEXITCODE -ne 0 -or $staged.Trim() -cne 'staged_rpc_verified=true'){
        throw 'Staged RPC Client verification failed'
    }
    $report=& $app --local-client-info | Out-String
    $code=$LASTEXITCODE
    if($StageOnly){
        $check=ConvertFrom-Json -InputObject $report -ErrorAction Stop
        if($code -eq 45 -and $check.protocol -is [long] -and $check.protocol -eq 1 -and
           $check.ready -is [bool] -and !$check.ready -and $check.reason -is [string] -and
           $check.reason -cin 'CLIENT_HASH_MISMATCH','CLIENT_NOT_FOUND'){
            Write-Warning "Offline candidate only. Installed receiver not verified ($($check.reason))."
            return
        }
    }
    Assert-ReceiverReport $report $code
}

function Assert-TaskReceiver([string]$Directory, $Manifest) {
    $bin = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.local\bin'
    $client = Join-Path $bin 'wumode.exe'
    if (!(Test-Path -LiteralPath $client -PathType Leaf)) { throw 'CLIENT_NOT_FOUND' }
    $file = [IO.File]::Open($client,'Open','Read','Read')
    try {
        $hash = (Get-FileHash -InputStream $file).Hash
        $signature = Get-AuthenticodeSignature -LiteralPath $client
        if ($signature.Status -ne 'Valid') { throw 'CLIENT_SIGNATURE_INVALID' }
        Assert-ClientPolicy $Manifest.client_policy $hash $signature.SignerCertificate.Thumbprint
        if ($hash -ne $Manifest.desktop_rpc_sha256) { throw 'CLIENT_HASH_MISMATCH' }

        $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $Directory 'WuMode.exe'))
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.WorkingDirectory = $Directory
        $start.ArgumentList.Add('--local-client-info')
        $start.RedirectStandardOutput = $true
        $p = [Diagnostics.Process]::Start($start)
        try {
            $text = $p.StandardOutput.ReadToEndAsync()
            if (!$p.WaitForExit(30000)) { $p.Kill(); throw 'Receiver check timed out' }
            if (!$text.Wait(2000)) { throw 'Receiver output timed out' }
            Assert-ReceiverReport $text.Result $p.ExitCode
        } finally { $p.Dispose() }
    } finally { $file.Dispose() }
}
