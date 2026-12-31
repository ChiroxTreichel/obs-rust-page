# Use the same FFmpeg headers/import libraries as OBS 32.2.2. At runtime,
# load the DLLs bundled with OBS. No separate codec pack is distributed.
$ErrorActionPreference = 'Stop'
$root = 'target/ffmpeg-sdk'
$archive = 'target/ffmpeg-sdk.zip'
$hash = '6f90e9598fa10cff5ad23cdcfae49b87868c07bf896b02cd464582b4ce2f2ba9'
if (!(Test-Path $archive)) {
    curl.exe -fsSL --retry 3 -o $archive 'https://github.com/obsproject/obs-deps/releases/download/2026-07-15/windows-deps-2026-07-15-x64.zip'
    if ($LASTEXITCODE) { throw 'Could not download obs-deps' }
}
if ((Get-FileHash $archive).Hash -ne $hash) { throw 'Unexpected obs-deps SHA-256' }
New-Item -ItemType Directory -Force $root,'target/portable/bin/64bit' | Out-Null
tar.exe -xf $archive -C $root include lib
if ($LASTEXITCODE) { throw 'Could not extract FFmpeg SDK' }
cl.exe /nologo /O2 /MD /std:c17 /LD "/I$root/include" /Fotarget/media.obj renderer/src/media.c /link "/LIBPATH:$root/lib" avformat.lib avcodec.lib avutil.lib swscale.lib swresample.lib /IMPLIB:target/media.lib /OUT:target/portable/bin/64bit/rust-page-media.dll
if ($LASTEXITCODE) { throw 'Could not build FFmpeg adapter' }
