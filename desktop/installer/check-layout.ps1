#requires -Version 7.2
# Read the compiled database in read-only mode. No installer actions are run.
param([Parameter(Mandatory)][string]$Msi, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$engine = New-Object -ComObject WindowsInstaller.Installer
$db = $engine.OpenDatabase((Resolve-Path -LiteralPath $Msi).Path, 0)
function Read-MsiRows([string]$Sql, [int]$Columns) {
    $view = $db.OpenView($Sql)
    try {
        [void]$view.Execute()
        while ($row = $view.Fetch()) {
            @(for ($i=1; $i -le $Columns; $i++) { $row.StringData($i) }) -join '|'
        }
    } finally {
        [void]$view.Close()
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($view)
    }
}
function Test-Layout {
$family = '{C0A1322D-4F85-48F9-8939-37AB03B32920}'
$props = Read-MsiRows 'SELECT `Property`, `Value` FROM `Property`' 2
if ($props -notcontains "ProductVersion|$Version" -or $props -notcontains "UpgradeCode|$family") {
    throw 'Unexpected version or upgrade family'
}
# MSI attribute bits: migrate features 1, detect only 2, inclusive bounds 256 and 512.
$rules = Read-MsiRows 'SELECT * FROM `Upgrade`' 7
$expected = @(
    "$family||$Version||513||WIX_UPGRADE_DETECTED"
    "$family|$Version|||2||WIX_DOWNGRADE_DETECTED"
)
if (Compare-Object $expected $rules) { throw 'Upgrade ranges do not protect existing installations' }
$conditions = Read-MsiRows 'SELECT `Condition` FROM `LaunchCondition`' 1
foreach ($condition in 'NOT WIX_DOWNGRADE_DETECTED','Installed OR NOT ALLUSERS','Installed OR VersionNT64') {
    if ($conditions -notcontains $condition) { throw "Missing launch condition $condition" }
}
$actions = Read-MsiRows 'SELECT `Action`, `Type`, `Source`, `Target` FROM `CustomAction`' 4
if (Compare-Object $actions @("SetINSTALLDIR|51|INSTALLDIR|[LocalAppDataFolder]Programs\WuMode $Version",
    'MigrateLogin|18|Desktop|--upgrade-login "[PREVIOUS_WUMODE_VERSION]"')) {throw 'Unexpected installer action'}
$dirs = Read-MsiRows 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`' 3
if ($dirs -notcontains 'PinnedCli|INSTALLDIR|cli' -or
    !($dirs -like "INSTALLDIR|LocalAppDataFolder|*WuMode $Version")) {throw 'Unexpected CLI or install directory'}
$sequence = @{}
foreach ($entry in (Read-MsiRows 'SELECT `Action`, `Sequence` FROM `InstallExecuteSequence`' 2)) {
    $action,$position = $entry.Split('|')
    $sequence[$action] = [int]$position
}
$last = 0
foreach ($action in 'FindRelatedProducts','AppSearch','LaunchConditions',
                     'InstallInitialize','RemoveExistingProducts','InstallFiles','InstallFinalize','MigrateLogin') {
    if ($sequence[$action] -le $last) { throw "Missing or misordered installer action $action" }
    $last = $sequence[$action]
}
$registry = Read-MsiRows 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`' 4
$key = '1|Software\WuMode\WuMode042'
if (Compare-Object $registry @("$key|Version|$Version","$key|CliVersion|$Version")) {
    throw 'Unexpected user registry changes'
}
# Verify the compiled ownership and key paths, not just the set of registry values.
$owners = @(Read-MsiRows 'SELECT `Component`.`Component`, `ComponentId`, `Directory_`, `Component`.`Attributes`, `Registry`.`Name` FROM `Component`, `Registry` WHERE `Component`.`KeyPath` = `Registry`.`Registry` AND `Component`.`Component` = `Registry`.`Component_`' 5)
$expectedOwners = @(
    'Candidate|{2C24BE29-6CE3-45B7-A70B-C9F9813C1828}|INSTALLDIR|260|Version'
    'BundledCli|{21A6CA73-A28A-4C96-ABE2-521ABA5C8946}|PinnedCli|260|CliVersion'
)
if (@(Read-MsiRows 'SELECT `Component` FROM `Component`' 1).Count -ne 2 -or
    (Compare-Object $expectedOwners $owners)) { throw 'Unexpected component ownership or registry key path' }
$files = @(Read-MsiRows 'SELECT `File`, `Component_`, `FileName` FROM `File`' 3 | ForEach-Object {
    # FileName optionally stores an 8.3 alias before the long name.
    $_ -replace '^([^|]+\|[^|]+\|)[^|]+\|', '$1'
})
$expectedFiles = 'Desktop|Candidate|WuMode.exe','Worker|Candidate|WuMode-File-Worker.exe',
    'Client|BundledCli|wumode.exe','Manifest|Candidate|components.json',
    'Notices|Candidate|ThirdPartyNotices.txt','Recovery|Candidate|Recovery.txt'
if ($files -ccontains 'MftHelper|Candidate|WuMode-MFT.exe') { $expectedFiles += 'MftHelper|Candidate|WuMode-MFT.exe' }
if (Compare-Object $expectedFiles $files -CaseSensitive) { throw 'Unexpected file ownership' }
$links = @(Read-MsiRows 'SELECT `Shortcut`, `Directory_`, `Component_`, `Target`, `WkDir`, `Arguments` FROM `Shortcut`' 6)
if ($links.Count -ne 1 -or $links[0] -cne 'Launch|ProgramMenuFolder|Candidate|[#Desktop]|INSTALLDIR|') {
    throw 'Unexpected shortcut target, working directory or arguments'
}
$identities = @(Read-MsiRows 'SELECT * FROM `MsiShortcutProperty`' 4)
if ($identities.Count -ne 1 -or $identities[0] -cnotlike '*|Launch|System.AppUserModel.ID|app.wumode.desktop.preview') {
    throw 'Unexpected shortcut notification identity'
}
$tables = Read-MsiRows 'SELECT `Name` FROM `_Tables`' 1
foreach ($table in 'Environment','ServiceInstall','ServiceControl') {
    if ($tables -contains $table) { throw "Unexpected installer table $table" }
}
}
try {
    Test-Layout
} finally {
    # SignTool needs an exclusive handle immediately after the table checks.
    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($db)
    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($engine)
}
