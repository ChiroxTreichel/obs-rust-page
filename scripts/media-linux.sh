#!/usr/bin/env bash
# Build the small version-specific adapter separately from the Servo binary.
set -euo pipefail
dest=$1
major=$(pkg-config --modversion libavcodec | cut -d. -f1)
case $major in
    60|61|62) ;;
    *) echo "Unsupported libavcodec major $major" >&2; exit 1;;
esac
mkdir -p "$dest"
cc -std=c17 -O2 -Wall -Wextra -fPIC -shared -fvisibility=hidden -Wl,-z,defs \
    renderer/src/media.c -o "$dest/rust-page-media-$major.so" \
    $(pkg-config --cflags --libs libavformat libavcodec libavutil libswscale libswresample)
