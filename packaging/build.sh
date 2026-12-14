#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds the shell as one static file and prints where it is: packaging/build.sh [arm64 | armhf | amd64]
# Needs only Rust, with the target added: rustup target add aarch64-unknown-linux-musl
set -eu
cd "$(dirname "$0")/.."
case ${1:-$(uname -m)} in
	arm64 | aarch64) target=aarch64-unknown-linux-musl ;;
	amd64 | x86_64) target=x86_64-unknown-linux-musl ;;
	# Rust's own armv7 target needs no NEON and 16 double registers, which is all a Tegra 2 has. Naming
	# that processor instead (target-cpu=cortex-a9) would use registers the chip doesn't have.
	armhf | armv7*) target=armv7-unknown-linux-musleabihf ;;
	*) echo "Unknown processor: $1" >&2; exit 1 ;;
esac
lld=$(find "$(rustc --print sysroot)" -name rust-lld | head -1)
export "CARGO_TARGET_$(echo "$target" | tr a-z- A-Z_)_LINKER=$lld"
RUSTFLAGS="-C linker-flavor=ld.lld" cargo build --release --locked --target "$target" >&2
echo "${CARGO_TARGET_DIR:-target}/$target/release/pshell"
