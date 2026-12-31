# Local component comparison

The installed Desktop can launch a separate update assistant from 更新准备.
Use x64 PowerShell 7.2+ in its standard Program Files location. Select the
independently approved .release.json from packaging, then choose the MSI for
offline or internal releases. Online releases use the fixed GitHub location.
The assistant survives Desktop exit and offers to reopen the verified version.
An unsuccessful MSI can return to the previous version via Windows Installer.
This does not support a forced downgrade after new writes.

For an update with exit 0 and failed target health, run switch-update.ps1
with the original pins and baseline, replacing -Package with -Recover
-RepairPackage <original MSI>. This permits one forced file repair of the
registered target only. Plain -Recover never initiates repair. Keep the
pending marker and repair receipts. After restart use plain -Recover.
Missing receipts require a new boot. A failed repair requires manual review.
Neither path restores history or authorizations.

The **组件版本** section of **设备与权限** opens a native folder picker on a verified installation. Select a local directory containing the extracted host, Worker, cli/wumode.exe, optional MFT helper and components.json. Desktop compares it to its own directory, checks its own running version and embedded Worker pin, and reports changed components. The directory selection does not establish a release source. The UI leaves new versions deferred while release evidence and task state remain unknown.

The UI samples live scan, copy, cleanup and delegated work plus a read-only transaction on the local coordination database. It displays categories only. A missing or unreadable database, incomplete ledger or unresolved outcome is marked unknown. This snapshot cannot authorize a switch or stop a writer.

The headless `WuMode.exe --update-check` accepts one JSON object on stdin, at most 16 KiB. Supply independent expected SHA-256 digests of the two inventory files from verified packages. Never use an untrusted download as its own release reference.

```powershell
@{
    current = @{directory=$current; manifest_sha256=$currentDigest}
    target = @{directory=$target; manifest_sha256=$targetDigest}
    pending = @{scans=0; transfers=0; holds=0; delegations=0; approvals=0; receipts=0; unknown=$false}
} | ConvertTo-Json -Compress -Depth 4 | & $desktop --update-check
```

Exit 50 rejects unreadable, incomplete or unverifiable inputs. Exit 0 means the comparison ran. The decision never authorizes switching. This command does not download, start a candidate, grant tool permissions, stop work or replay receipts. Caller-supplied counts are diagnostic only.

| Evidence | Decision or next check |
|---|---|
| Same version, revision and identical executable hashes | no_update |
| Same version with changed files, or a new version with unchanged files | conflicting_version |
| Different signer or internal versus release | review_source |
| Older target | rollback_review |
| Only the Worker changed | worker_requires_matching_host |
| Activity, pending approvals, outstanding receipts, unknown or omitted task state | defer |
| New host, with or without a new Worker, idle sample | staged_self_check_required |
| Wrong x64 PE, protocol other than WF01, digest failure, missing file or actual WinTrust publisher mismatch | verification_failed |

The separate optional check compares the Client and its Skill with the reviewed Client build. Different Skill bytes can mean another revision or local edits. Neither is overwritten. Native package matches identify only reviewed file sets. Missing or unknown versions do not authorize a protocol or disable Desktop. No external tool, wrapper, login or sync is launched by this check.

## After an interrupted update

Stop new writes and keep the original and updated stores separate. With writers closed, submit `{"operation":"checkpoint","directory":"D:\\test-data"}` before updating. Keep the returned checkpoint outside the directory. Use the same path on recovery. This reads wumode.db, optional inventory.db and their WAL and rollback journals. A busy writer or an unreadable input fails closed. Even ordinary checkpointing can change these bytes. A difference requires inspection and never establishes which version is newer.

For example, after a lost startup receipt and mismatched Windows registration:

```powershell
@{
    operation = 'reconcile'
    directory = $dataRoot
    checkpoint = $before.checkpoint
    installed = '0.1.0'
    registered = '0.1.1'
    running = $null
    launch = 'unknown'
    outcome_unknown = $true
    receipts_pending = $true
} | ConvertTo-Json -Compress | & $desktop --update-check
```

Supply observations from check-machine.ps1, the installed inventory and actual process checks. Launch can be verified, failed or unknown. Preserve changed databases and journals together. Check the original operation and process identity before any retry. Reconcile installer registrations and pending receipts independently. The report never copies databases, runs repairs, resubmits operations or restores grants. A match only describes the supplied observations and database bytes. It does not cover external file changes.

## Reproduce the signed fixture matrix

Use the two verified versioned payloads with the bundled CLI and no optional MFT helper in ascending version order. The test driver runs only copies of the supplied lab binaries. Verify their source and supply the recorded inventory digests before running it. Do not pass an arbitrary download.

```powershell
cargo build --locked --offline -p wumode-file-worker
cargo build --locked --offline -p wumode-core --example update_check
python -I validation/update.py target/debug/examples/update_check.exe $current $target $currentDigest $targetDigest
```

The same driver accepts the built desktop binary as its first argument. It checks both runtime versions, restricted PATH, valid pairs and a mixed pair of signed components. The mixed host rejects the wrong Worker with code 21 even when both signatures are valid and metadata has been rewritten to describe those bytes. The driver also changes a binary and recomputes its digest to exercise signature rejection.

## Failure evidence

### Stage a release without installing it

Use PowerShell 7.2 or newer. Supply the approved version, package SHA-256 and publisher thumbprint independently of the download.

```powershell
./stage-update.ps1 -Version $version -Sha256 $digest -SignerThumbprint $publisher
```

The script requests the x64 MSI from the WuMode GitHub release tagged v followed by the version. It allows HTTPS redirects only to GitHub asset hosts. Add `-OfflineMsi $path` for a local copy. Internal self-signed samples also require `-InternalSigned`. The output identifies a unique per-user staging slot. A staged file does not authorize installation. Recheck the file and publisher before use. An interrupted attempt can leave pending.msi, which must never be treated as ready.

### Check the selected version after switching

Run the probe from a trusted copy of the installer scripts. Use the independently recorded inventory digest and the baseline from check-machine.ps1.

```powershell
./update-health.ps1 -Directory $dir -Version $version -ManifestSha256 $inventoryDigest -SignerThumbprint $publisher -Baseline $baseline
```

The installed mode checks registration and preserved settings before running the host self-check and the Worker version command with a restricted environment. For isolated payloads use `-PayloadOnly` instead of `-Baseline`. This explicitly reports registration as unverified. Add `-InternalSigned` for signed internal fixtures. On any failure preserve both payloads and the current data. Do not retry pending work or restore an older database.

### Switch a registered per-user installation

For an existing installation without a pre-install baseline, capture its current registration and preserved settings before switching. Store this file outside the program directory. It only covers changes since this capture. Clean installation and uninstall checks still require the original Before record.

```powershell
./check-machine.ps1 BeforeUpdate $installedDirectory -Version $installedVersion -SignerThumbprint $approvedPublisher |
    Out-File -LiteralPath $originalBaseline -Encoding utf8 -NoClobber
```

The switch controller is pending validation. It requires a source and target built with the startup gate and quiescence command. Earlier fixtures cannot be upgraded by this controller. Start from an independently approved release and an original clean machine baseline. Use the update preparation panel to stop accepting new work, resolve any pending receipts and exit Desktop. Launch the coordinator separately from the installation directory.

```powershell
$switch = @{
    Directory = $installedDirectory
    Baseline = $originalBaseline
    From = $installedVersion
    To = $releaseVersion
    FromManifest = $installedInventorySha256
    ToManifest = $releaseInventorySha256
    SignerThumbprint = $approvedPublisher
    PackageSha256 = $releaseMsiSha256
}
./switch-update.ps1 @switch -Package $stagedMsi
```

For a self-signed package, use the offline file and pass -InternalSigned consistently for staging, baseline, switch and recovery. Verify the versioned target folder, bundled CLI, inventory and registered product. The source folder may disappear after a successful transaction.

The controller holds the startup gate while it checks the installed product, fingerprints closed databases and runs a single Windows Installer transaction. A pending marker prevents normal startup after an interruption. Only a verified target or a verified original installation with unchanged data clears the marker. Failure after MSI commit is not permission to uninstall or downgrade. Keep the current databases, original packages, update record and installer log for recovery.

If an installer exit needs reconciliation, use `./switch-update.ps1 @switch -Recover` with the original inputs. This path does not invoke msiexec. A restart request or missing exit receipt requires a new Windows boot before recovery. The updater compares the recorded process ID and creation time to distinguish an active installer. After a reboot without an exit receipt it reports only the verified installed state and leaves the exit code null. Changed data, an unknown manifest or a failed health probe keeps startup blocked pending manual reconciliation. Never clear a pending marker to force startup.
