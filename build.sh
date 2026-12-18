#!/bin/sh
set -eu
cd "$(dirname "$0")"
tool=wasm-bindgen
if [ -x target/tools/wasm-bindgen ]; then tool=target/tools/wasm-bindgen; fi
test "$("$tool" --version)" = 'wasm-bindgen 0.2.130' || { echo 'wasm-bindgen 0.2.130 required'; exit 1; }
# Keep absolute build paths (including local account names) out of public files.
cargo build --config "build.rustflags=['--remap-path-prefix=$HOME=/home/build','--remap-path-prefix=$PWD=/loadform']" --locked --manifest-path browser/Cargo.toml --release --target wasm32-unknown-unknown
"$tool" browser/target/wasm32-unknown-unknown/release/loadform.wasm --target web --no-typescript --out-dir docs/pkg
