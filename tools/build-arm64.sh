#!/bin/sh
# Static build for 64-bit Linux phones. No target C runtime required.
set -eu
cd "$(dirname "$0")/.."
target=aarch64-unknown-linux-musl
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$(find "$(rustc --print sysroot)" -name rust-lld | head -1)"
RUSTFLAGS="-C linker-flavor=ld.lld" cargo build --release --locked --target "$target"
echo "${CARGO_TARGET_DIR:-target}/$target/release/pshell"
