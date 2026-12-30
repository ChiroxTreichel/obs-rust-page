# Prepare a minimal import library from the actual OBS release exports.
param([Parameter(Mandatory)][string]$Root)
$ErrorActionPreference = 'Stop'
$Root = (New-Item -ItemType Directory -Force $Root).FullName
$src = Join-Path $Root 'obs'
$build = Join-Path $src 'build_x64'
$archive = Join-Path $Root 'obs.zip'
$runtime = Join-Path $Root 'runtime'
git clone --depth 1 --branch 32.2.2 https://github.com/obsproject/obs-studio.git $src
if ($LASTEXITCODE -or (git -C $src rev-parse HEAD) -ne 'ba2f32bdf791005443988a4955e963663e16b1ed') {
    throw 'Unexpected OBS revision'
}
curl.exe -fsSL --retry 3 -o $archive 'https://github.com/obsproject/obs-studio/releases/download/32.2.2/OBS-Studio-32.2.2-Windows-x64.zip'
if ($LASTEXITCODE -or (Get-FileHash $archive).Hash -ne '4d6e40e3ab155f56b30de517380566a206d74b63cdf5ad49aa596924768f97e1') {
    throw 'OBS release download or checksum failed'
}
New-Item -ItemType Directory -Force $runtime | Out-Null
tar.exe -xf $archive -C $runtime
if ($LASTEXITCODE) { throw 'Cannot extract OBS' }
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$msvc = Get-ChildItem "$vs/VC/Tools/MSVC" -Directory | Sort-Object Name -Descending |
    Where-Object { Test-Path "$_/bin/Hostx64/x64/dumpbin.exe" } | Select-Object -First 1
if (!$msvc) { throw 'MSVC x64 tools not found' }
$bin = "$msvc/bin/Hostx64/x64"
$exports = & "$bin/dumpbin.exe" /nologo /exports "$runtime/bin/64bit/obs.dll" |
    ForEach-Object { if ($_ -match '^\s*\d+\s+\w+\s+\w+\s+(\w+)\s*$') { $Matches[1] } }
if ($LASTEXITCODE -or $exports -notcontains 'obs_register_source_s') { throw 'Cannot read OBS exports' }
$lib = (New-Item -ItemType Directory -Force "$build/libobs/Release").FullName
@('LIBRARY obs.dll', 'EXPORTS') + $exports | Set-Content -Encoding ascii "$lib/obs.def"
& "$bin/lib.exe" /nologo /machine:x64 "/def:$lib/obs.def" "/out:$lib/obs.lib"
if ($LASTEXITCODE) { throw 'Import library generation failed' }

# Only the version and Windows path values from the SDK template are needed.
@'
set(OBS_RELEASE_CANDIDATE 0)
set(OBS_BETA 0)
set(OBS_DATA_PATH "../../data")
set(OBS_PLUGIN_PATH "../../obs-plugins/64bit")
set(OBS_PLUGIN_DESTINATION "obs-plugins/64bit")
configure_file(libobs/obsconfig.h.in build_x64/config/obsconfig.h @ONLY)
'@ | Set-Content "$build/headers.cmake"
Push-Location $src
try {
    cmake -P "$build/headers.cmake"
    if ($LASTEXITCODE) { throw 'OBS header generation failed' }
} finally { Pop-Location }
