#!/bin/sh
# Builds the shell as one file for 32-bit ARM, without NEON and with 16 double registers: Tegra 2 has no more.
# Naming the processor instead (target-cpu=cortex-a9) would use registers that chip doesn't have.
set -e
cd "$(dirname "$0")/.."
target=armv7-unknown-linux-musleabihf
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER="$(find "$(rustc --print sysroot)" -name rust-lld | head -1)"
RUSTFLAGS="-C linker-flavor=ld.lld -C strip=none" cargo build --release --target $target
out="${CARGO_TARGET_DIR:-target}/$target/release/pshell"
dump=$(command -v llvm-objdump || echo /opt/homebrew/opt/llvm/bin/llvm-objdump)
if [ -x "$dump" ]; then
    bad=$("$dump" -d --mattr=+neon,+d32 "$out" | grep -cE '[[:space:]{](q[0-9]+|d(1[6-9]|2[0-9]|3[01]))([],}[:space:]]|$)' || true)
    echo "instructions a Tegra 2 doesn't have: $bad"
fi
"$(find "$(rustc --print sysroot)" -name llvm-strip -o -name rust-objcopy | head -1)" --strip-all "$out" 2>/dev/null || true
echo "$out"
