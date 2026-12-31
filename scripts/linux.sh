#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
profile=${1:-release}
case $profile in
    debug) flags=() ;;
    release) flags=(--release) ;;
    *) echo "Use debug or release" >&2; exit 2 ;;
esac
python3 scripts/prepare-servo.py "$(rustc -vV | sed -n 's/^host: //p')"
cargo build --locked --workspace --config scripts/servo.toml "${flags[@]}"
scripts/media-linux.sh "target/$profile"
stage=target/linux/obs-rust-page
install -Dm755 target/"$profile"/libobs_rust_page.so "$stage/bin/64bit/obs-rust-page.so"
install -Dm755 target/"$profile"/rust-page-renderer "$stage/data/rust-page-renderer"
install -m755 target/"$profile"/rust-page-media-*.so "$stage/data/"
tar -C target/linux -czf target/obs-rust-page-linux-x86_64.tar.gz obs-rust-page
