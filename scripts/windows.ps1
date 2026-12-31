# Run in a Developer PowerShell (x64) with a built OBS 32.2.2 libobs target.
param([Parameter(Mandatory)][string]$ObsSource, [string]$ObsBuild)
$ErrorActionPreference = 'Stop'
# Bindgen uses clang.exe to find headers and libclang.dll to parse them.
# A VS developer shell may put an incompatible copy of clang first on PATH.
if (!$env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = "$env:ProgramFiles\LLVM\bin" }
$env:CLANG_PATH = (Resolve-Path "$env:LIBCLANG_PATH/clang.exe").Path
if (!(Test-Path "$env:LIBCLANG_PATH/libclang.dll")) { throw 'Matching libclang.dll is missing' }
$env:PATH = "$env:LIBCLANG_PATH;$env:PATH"
& $env:CLANG_PATH --version
if ($LASTEXITCODE) { throw 'Could not start Clang' }
if (!$ObsBuild) { $ObsBuild = Join-Path $ObsSource 'build_x64' }
$env:OBS_INCLUDE_DIR = (Resolve-Path "$ObsSource/libobs").Path
$env:OBS_CONFIG_DIR = (Resolve-Path "$ObsBuild/config").Path
$env:OBS_PTHREAD_DIR = (Resolve-Path "$ObsSource/deps/w32-pthreads").Path
$lib = Get-ChildItem "$ObsBuild/libobs" -Recurse -Filter obs.lib |
    Where-Object { $_.Directory.Name -in 'Release','RelWithDebInfo' } | Select-Object -First 1
if (!$lib) { throw 'Build the libobs Release target first.' }
$env:OBS_LIB_DIR = $lib.DirectoryName
Push-Location "$PSScriptRoot/.."
try {
    New-Item -ItemType Directory -Force target | Out-Null
    ./scripts/media-windows.ps1
    python scripts/prepare-servo.py x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Could not prepare Servo' }
    cargo build --locked --release --workspace --config scripts/servo.toml --target x86_64-pc-windows-msvc 2>&1 | Tee-Object -FilePath target/build.log
    if ($LASTEXITCODE) {
        if ($env:GITHUB_ACTIONS) {
            $log = Get-Content target/build.log
            [array]$errors = $log | Where-Object { $_ -match 'error:|error [A-Z]|error\[|failed to|panicked at|not found' } | Select-Object -First 12
            $summary = ($errors + @($log | Select-Object -Last 12)) -join '%0A'
            Write-Output "::error::$($summary.Substring(0, [Math]::Min(12000, $summary.Length)))"
        }
        throw "Cargo build failed"
    }
    $build = 'target/x86_64-pc-windows-msvc/release'
    $stage = 'target/portable'
    New-Item -ItemType Directory -Force "$stage/obs-plugins/64bit","$stage/data/obs-plugins/obs-rust-page" | Out-Null
    Copy-Item "$build/obs_rust_page.dll" "$stage/obs-plugins/64bit/obs-rust-page.dll"
    Copy-Item "$build/rust-page-renderer.exe" "$stage/data/obs-plugins/obs-rust-page/"
    Compress-Archive -Path "$stage/bin","$stage/obs-plugins","$stage/data" -DestinationPath 'target/obs-rust-page-win64.zip' -Force
} finally { Pop-Location }
