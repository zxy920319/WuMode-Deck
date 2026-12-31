# Versioned Windows installer

Use the [local build procedure](../local-release.md). The single WiX source is WuMode.wxs. The upgrade family C0A1322D-4F85-48F9-8939-37AB03B32920 and HKCU/Software/WuMode/WuMode042 identify this per-user installation. The name of this registry key is permanent. The desktop, Worker, optional MFT helper and bundled cli/wumode.exe belong to one version. A separate CLI, the user profile, custom Skill files and grants remain untouched.

## Before installation

Check the full source commit, version, independently approved package and inventory SHA-256, Windows trust, RFC 3161 timestamp and publisher. The current local certificate thumbprint is 7659F19EFED17A64E7D5FF38842D7B8823412D34. Use self-signed builds only for internal offline verification. Do not install a certificate from a package. Re-signing a CLI changes its digest and requires review. Inspect the matching Client and embedded Skill approvals before building.

From the repository root run these checks against local build output on a test account.

```powershell
./desktop/installer/test-receiver.ps1
./desktop/installer/test-layout.ps1 -Msi $msi -Version $version
./desktop/installer/verify.ps1 -Msi $msi -SignerThumbprint $thumbprint
```

The layout test works on disposable copies. Verification extracts the package, checks signed files against the build, checks receiver readiness, and exercises the host with missing and damaged workers. The release descriptor supplies package and inventory digests for independent review. An unsigned descriptor alone cannot establish trust.

## Installation and recovery

Close Deck before an approved manual MSI upgrade. For a machine without an installed inventory, use the current signed MSI for the first upgrade. Check the versioned directory, registration, shortcut, exact startup target and unchanged Windows startup preference. Run WuMode.exe doctor and --local-client-info. Protocol 1 must report ready. From the checkout, run ./validation/test-installed-deck.ps1 with Deck closed and repeat with -ExpectedProcess running after launch. Verify the Hub connection and task receiver without creating new grants.

For future updates use [update preparation and recovery](updates.md). Preserve the previous signed installer for recovery. A failed transaction should be checked against the original registration and data. For an interrupted switch keep the marker and receipts until recovery verifies either installation. Uninstallation leaves the profile in place.

## Read-only migration

Use `--client-check` separately to inspect the independent Client. The expected path and hash are the same ones used by the native bridge. The PATH position refers to the directory only. A matching registry command does not prove that the browser permits link launches. The check never launches a handler, opens an authentication session, writes a Skill or requests a trust grant.

The Client check also reports presence, absence or unknown status for the current user's WuMode Vault and DiskSense Run entries and the current session's DiskSenseDesktop mutex. It does not retrieve the startup commands. These are diagnostic hints only. The Vault service can run independently of the desktop. Migration preflight checks the selected Vault roots for a write-open writer.lock before importing and after restore verification. A sharing conflict stops the check with exit 33. A stale unlocked file is preserved. These point-in-time checks neither stop services nor rule out intervening writes or other writers.

Pass only user-selected absolute local directories to the extracted host. Select Vault-data, DiskSense-data or the old source data directory directly as a vault source. Use public and internal for the two Assistant Homes. Provide the full exclusion list explicitly. An optional review path must point to a specific legacy review journal directly under a selected Vault root. The command does not search for private folders, read login keys or infer ownership. It reports counts and a verified in-memory restore. It cannot change a writer, apply a pending task or switch an installation.

```powershell
$plan = @{ sources = @(@{role='vault'; root='D:\Old App\Vault-data'}); exclusions = @() }
$plan | ConvertTo-Json -Depth 4 -Compress | & $desktop --migration-preflight
```

For flat quarantine stores, explicitly supply a `hold` path on the vault source. Only a direct .wumode-vault-hold or .disksense-hold child is accepted. Missing files, mismatched sizes or hashes, unselected holds and unmatched items are reported by count. No files are moved. Other layouts need separate reconciliation.

For a repeat check retain the first report outside both data stores. Add its 64-character `checkpoint` as `expected_checkpoint` to the same selection, preserving source and exclusion order. Exit 32 with `matches_checkpoint: false` takes precedence over pending rows. Stop recovery and reconcile both states. Never silently replace the first checkpoint. Invalid checkpoints or unreadable sources return 31. A match can still return 30. This compares the selected roots, inputs, staged records and quarantine counts across runs. It cannot detect writes outside the import coverage, attest to the target database, lock writers or authorize restoration.

For the two disposable datasets, build the release example with `cargo build --offline --locked --release -p wumode-core --example migrate`. Run the [legacy staging rehearsal](../README.md#legacy-staging-rehearsal) with `--desktop <extracted host>` appended. Only the fixture driver uses Python and pywin32.
