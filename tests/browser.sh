#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
node tests/relay.mjs
node tests/handover.mjs
for suite in workflow planning dispatch drag touch vehicle browser persistence field acceptance vehicle_support; do
  node "tests/$suite.mjs"
done
