#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
for suite in planning dispatch drag touch vehicle browser persistence; do
  node "tests/$suite.mjs"
done
