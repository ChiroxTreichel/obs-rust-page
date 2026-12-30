#!/usr/bin/env bash
# Build and test the packaged plugin in a disposable Ubuntu 24.04 runner.
set -euo pipefail
cd "$(dirname "$0")/.."
sdk="$RUNNER_TEMP/obs-studio.deb"
curl -fsSL --retry 3 -o "$sdk" https://github.com/obsproject/obs-studio/releases/download/32.2.2/OBS-Studio-32.2.2-Ubuntu-24.04-x86_64.deb
echo "b6557ca2059287210332accc94c267094050489cffffc5c832e746e3a418dab0  $sdk" | sha256sum -c -
sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends "$sdk" build-essential clang libclang-dev \
    libsimde-dev libx11-dev libfontconfig1-dev libgl1-mesa-dri libegl1 libgl-dev \
    libxkbcommon-dev libssl-dev libfreetype-dev pkg-config cmake xauth xvfb
libdir=/usr/local/lib/x86_64-linux-gnu
export LD_LIBRARY_PATH="$libdir${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LIBRARY_PATH="$libdir${LIBRARY_PATH:+:$LIBRARY_PATH}"
export PKG_CONFIG_PATH="$libdir/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
pkg-config --exact-version=32.2.2 libobs
scripts/linux.sh release

# Validate the actual tarball in a fresh plugin directory with real libobs.
install="$(mktemp -d)"
tar -xzf target/obs-rust-page-linux-x86_64.tar.gz -C "$install"
cc -std=gnu17 -Wall -I"$(pkg-config --variable=includedir libobs)/obs" \
    $(pkg-config --cflags libobs) tests/smoke.c -o target/smoke $(pkg-config --libs libobs) -lX11
plugin="$install/obs-rust-page"
export LIBGL_ALWAYS_SOFTWARE=1
xvfb-run -a python3 tests/audio.py "$plugin/data/rust-page-renderer"
for mode in gl software; do
    if [[ $mode == software ]]; then export TEST_SOFTWARE=1; fi
    xvfb-run -a target/smoke "$plugin/bin/64bit/obs-rust-page.so" "$plugin/data" "$PWD/tests/pages/probe.html"
done
