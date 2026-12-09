#!/usr/bin/env bash
# Installs the two tools the web build needs into ~/.cargo/bin: wasm-bindgen at the exact version
# of Cargo.lock, and a recent wasm-opt (old ones, like Ubuntu's, break the module).
set -euo pipefail
cd "$(dirname "$0")/.."
bin="$HOME/.cargo/bin"
mkdir -p "$bin"

version=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
if [[ "$(wasm-bindgen --version 2>/dev/null | awk '{print $NF}')" != "$version" ]]; then
    dir="wasm-bindgen-$version-x86_64-unknown-linux-musl"
    curl -fsSL "https://github.com/rustwasm/wasm-bindgen/releases/download/$version/$dir.tar.gz" | tar -xz -C /tmp
    cp "/tmp/$dir/wasm-bindgen" "$bin/"
fi

binaryen=125
if ! wasm-opt --version 2>/dev/null | grep -q "version $binaryen"; then
    curl -fsSL "https://github.com/WebAssembly/binaryen/releases/download/version_$binaryen/binaryen-version_$binaryen-x86_64-linux.tar.gz" | tar -xz -C /tmp
    cp "/tmp/binaryen-version_$binaryen/bin/wasm-opt" "$bin/"
fi
wasm-bindgen --version
wasm-opt --version
