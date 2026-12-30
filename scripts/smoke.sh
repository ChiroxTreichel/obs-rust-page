#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
build="${1:-target/debug}"
cc -std=gnu17 -Wall -I"$(pkg-config --variable=includedir libobs)/obs" $(pkg-config --cflags libobs) tests/smoke.c -o "$build/smoke" $(pkg-config --libs libobs) -lX11
"$build/smoke" "$PWD/$build/libobs_rust_page.so" "$PWD/$build" "$PWD/tests/pages/probe.html"
