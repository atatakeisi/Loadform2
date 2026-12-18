#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p target
lean --run formal/Loadform.lean > target/lean-cases.csv
diff -u formal/cases.csv target/lean-cases.csv
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --manifest-path browser/Cargo.toml
cargo clippy --locked --manifest-path browser/Cargo.toml --target wasm32-unknown-unknown -- -D warnings
