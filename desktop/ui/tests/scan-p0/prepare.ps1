# Run in a fresh PowerShell 7 process after building the UI and debug Worker.
# Only the disposable source copy gets a different disk provider and Hub fixture.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../../../..").Path
Set-Location $root
$nonce = [guid]::NewGuid().ToString('N').Substring(0,12)
$base = Join-Path $env:TEMP "DeckRun-$nonce"
$qa = Join-Path $base 'source'
$fixture = Join-Path $HOME "DeckTest-$nonce"
if ((Test-Path $fixture) -or (Test-Path $base)) {throw 'Expected fresh test directories'}
$env:WUMODE_PACKAGE_WORKER = (Resolve-Path 'target/debug/WuMode-File-Worker.exe').Path
$null = New-Item $base,$fixture -ItemType Directory
$null = New-Item $qa,"$base/bin" -ItemType Directory
Write-Output "Artifacts $base  Data $fixture"
git archive --output="$base/src.zip" HEAD
if ($LASTEXITCODE) {throw 'archive'}
tar -xf "$base/src.zip" -C $qa
if ($LASTEXITCODE) {throw 'extract'}
Copy-Item 'desktop/ui/dist' "$qa/desktop/ui" -Force -Recurse
$items = @{'Projects/Maple/README.md'=10000;'Projects/Orchid/package.json'=20000;'skills/sample/SKILL.md'=30000;'Models/sample.safetensors'=40000;'Art/frame.png'=50000;'Art/copy.txt'=60000;'Data/data.txt'=60000}
foreach ($item in $items.GetEnumerator()) {
    $path=Join-Path "$fixture/Alpha" $item.Key
    $null=New-Item (Split-Path $path) -ItemType Directory -Force
    [IO.File]::WriteAllBytes($path,[byte[]]::new($item.Value))
}
foreach ($name in 'Maple','Orchid') {
    git init --quiet "$fixture/Alpha/Projects/$name"
    if ($LASTEXITCODE) {throw 'git init'}
}
$null=New-Item "$fixture/Beta" -ItemType Directory
Set-Content "$fixture/Beta/NOT-SELECTED.txt" 'not part of Alpha'
$provider='desktop/core/src/scan/saved/disks.rs'
$source=Get-Content $provider -Raw
$source=$source.Replace('let root = PathBuf::from(format!("{letter}:\\"));', 'let root = PathBuf::from(r"'+$fixture+'").join(match letter { ''C''=>"Alpha", ''D''=>"Beta", _=>return Err("not a fixture".into()) });')
if (!$source.Contains('not a fixture')) {throw 'unexpected disk provider'}
$source=$source.Replace('actual != letter || total', 'actual != ''C'' || total')
$source | Set-Content "$qa/$provider" -Encoding utf8
$main='desktop/shell/src/main.rs'
$code=Get-Content $main -Raw
$code=$code.Replace('mod duplicates;', 'mod duplicates; mod test_hub;').Replace('project_link::deck_pairing,','test_hub::test_deck_pairing,').Replace('assistant_pause, assistant_connection,','assistant_pause, test_hub::test_assistant_connection,').Replace('            snapshot,','            test_hub::test_snapshot,')
if (!$code.Contains('test_hub::test_snapshot,')) {throw 'unexpected handler'}
$code | Set-Content "$qa/$main" -Encoding utf8
Copy-Item "$PSScriptRoot/test_hub.rs" "$qa/desktop/shell/src/"
$env:TAURI_CONFIG = @{identifier="app.wumode.desktop.scanfixture$nonce"} | ConvertTo-Json -Compress
Set-Location $qa
$env:CARGO_TARGET_DIR = if ($env:DECK_FIXTURE_TARGET) { $env:DECK_FIXTURE_TARGET } else { "$qa/target" }
if ([IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) -eq "$root/target".Replace('/','\')) {throw 'Use a separate test target'}
cargo build --offline --locked -p wumode-desktop
if ($LASTEXITCODE) {throw 'isolated native build'}
Copy-Item "$env:CARGO_TARGET_DIR/debug/WuMode.exe",$env:WUMODE_PACKAGE_WORKER "$base/bin/"
Set-Location $root
node "$PSScriptRoot/native.cjs" $nonce
if ($LASTEXITCODE) {throw 'native check'}
