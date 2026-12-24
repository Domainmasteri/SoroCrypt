$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path "$PSScriptRoot/..")
Get-ChildItem Env: | Where-Object Name -Match '^(SOROCRYPT|VERACRYPT)_(SIGNING|KEY)' | ForEach-Object {Remove-Item "Env:$($_.Name)"}
$env:CARGO_BUILD_JOBS = '2'
$env:RUST_TEST_THREADS = '1'
foreach ($tool in 'cargo','rustup','node','npm.cmd','python','cl.exe','link.exe') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "Missing $tool. Use an x64 Visual Studio Developer PowerShell with C++ and Windows SDK."
    }
}
function Invoke-Checked {
    param([string]$Tool, [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed" }
}
$target = 'x86_64-pc-windows-msvc'
Invoke-Checked rustup @('target','add',$target)
Invoke-Checked cargo @('test','--workspace','--release','--locked')
Invoke-Checked cargo @('build','--release','--locked','--target',$target)
$version = (Get-Content apps/desktop/package.json -Raw | ConvertFrom-Json).version
$dest = New-Item -ItemType Directory -Force "artifacts/$version"
Copy-Item docs/TESTAUSOHJE.md $dest
$config = $null
if (-not (Test-Path '.cache/pdfjs-dist-6.5.438.tgz')) {
    Invoke-Checked python @('scripts/pdf_assets.py','--fetch')
}
Push-Location apps/desktop
try {
    Invoke-Checked npm.cmd @('ci')
    Invoke-Checked node @('node_modules/typescript/bin/tsc')
    Invoke-Checked python @('../../scripts/locales.py','--build')
    $config = Join-Path (Get-Location) ("build-" + [guid]::NewGuid().ToString() + ".json")
    '{"build":{"beforeBuildCommand":""}}' | Set-Content -Encoding ascii $config
    Invoke-Checked npm.cmd @('run','desktop','--','--target',$target,'--bundles','nsis,msi','--config',$config)
    $out = "src-tauri/target/$target/release"
    Copy-Item "$out/sorocrypt-desktop.exe" "$dest/SoroCrypt.exe"
    $installer = @(Get-ChildItem "$out/bundle/nsis/*$version*.exe")
    if ($installer.Count -ne 1) { throw "Expected one NSIS installer for $version" }
    Copy-Item $installer[0].FullName "$dest/SoroCrypt-$version-Setup.exe"
    Copy-Item "$out/bundle/msi/*$version*.msi" $dest
} finally {
    if ($config -and (Test-Path $config)) { Remove-Item $config }
    Pop-Location
}
Get-ChildItem $dest -File | Where-Object Extension -In '.exe','.msi','.deb','.apk','.AppImage','' |
    Sort-Object Name | ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)" } |
    Set-Content -Encoding ascii "$dest/SHA256SUMS"
