#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
profile=${1:-release}
case $profile in
    debug) cargo build --locked --workspace ;;
    release) cargo build --locked --workspace --release ;;
    *) echo "Use debug or release" >&2; exit 2 ;;
esac
stage=target/linux/obs-rust-page
install -Dm755 target/"$profile"/libobs_rust_page.so "$stage/bin/64bit/obs-rust-page.so"
install -Dm755 target/"$profile"/rust-page-renderer "$stage/data/rust-page-renderer"
tar -C target/linux -czf target/obs-rust-page-linux-x86_64.tar.gz obs-rust-page
