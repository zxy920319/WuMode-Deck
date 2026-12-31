# WuMode Deck for Windows x64

Build from the complete reviewed main commit in a clean checkout. Confirm the full SHA before the build and again before switching. Rebuild if main moved. The per-user MSI installs to %LOCALAPPDATA%/Programs/WuMode <version> and keeps the existing app.wumode.desktop.preview data directory.

Use PowerShell 7.2+, Rust MSVC, Node, the Windows SDK and the approved signing identity. From the repository root, use the SHA-256 values from the reviewed build record. The signed CLI must include the current Hub location and workspace fields. Register its digest in desktop/installer/client-policy.json only after review. The RPC and discovery approvals must refer to the same signed file. The Skill digest identifies that CLI’s embedded Skill.

```powershell
npm ci --prefix desktop/ui
npm run build --prefix desktop/ui
./validation/local-rc.ps1 -SignTool $tool -Thumbprint $thumbprint -Client $client -ClientHash $expected -DesktopRpcHash $rpc -SkillHash $skill
```

Use the printed candidate folder as $source. The build supports -IncludeMft for the signed MFT helper. Use a fresh PowerShell process for packaging. WiX 3.14.1 is checked against its pinned SHA-512 before extraction.

```powershell
$version = (Get-Content desktop/shell/tauri.conf.json -Raw | ConvertFrom-Json).version
./validation/local-msi.ps1 -SignTool $tool -Thumbprint $thumbprint -Source $source -Version $version
./desktop/installer/verify.ps1 -Msi "$source/WuMode-$version-x64.msi" -SignerThumbprint $thumbprint
```

For an offline review only, supply -StageOnly to local-msi.ps1. A candidate has the -candidate suffix and no release descriptor. For an update, independently verify the signed MSI, inventory and release descriptor. See [installation checks](installer/README.md).

## Check the build

1. Run the installed desktop executable with the doctor argument. Check WebView2, Worker, signature policy and Client.
2. Open 文件盘点 and choose a disposable folder. Check the result after quitting and reopening.
3. In 受托任务 open 本机任务工作树. Choose a trusted repository and a separate destination. Approve only the intended action. A native Codex task sends relevant code to the provider and can edit files. Check the actual Git changes even when a session completes.
4. Dependency installation runs package scripts with the current user's privileges. Use trusted projects only. Git removal keeps the branch. Forced removal permanently deletes uncommitted and ignored files.
5. Check the upgrade, shortcut and uninstall using a dedicated candidate installation. Keep production data and credentials out of fixtures.

An upgrade captures the previous per-user MSI version and asks the signed
new host to migrate only the exact old login command. The Windows startup
approval flag, missing entries, other installations and custom arguments
remain untouched. Verify the login target after installation or rollback
and check the instance count and Hub connection after a natural sign-in.
